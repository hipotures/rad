//! Constant-weight code representation, generic seed loader, canonical hashing,
//! Hamming-set drift tracking, and inline zero-trust verification.

use std::collections::{BTreeMap, HashSet};
use std::fs;
use std::path::Path;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CwcParams {
    pub n: u32,
    pub d: u32,
    pub w: u32,
}

impl CwcParams {
    pub fn new(n: u32, d: u32, w: u32) -> Result<Self, String> {
        if !(16..=32).contains(&n) {
            return Err(format!("n={n} out of supported u32 16+16 range [16..=32]"));
        }
        if w == 0 || w >= n {
            return Err(format!("w={w} invalid for n={n}"));
        }
        if d == 0 || d > 2 * w {
            return Err(format!("d={d} invalid for w={w}"));
        }
        Ok(Self { n, d, w })
    }

    /// Maximum allowed bitwise intersection popcount(x & y) <= max_overlap.
    /// d_H(x, y) = 2w - 2*popc(x & y) >= d  <=>  popc(x & y) <= w - ceil(d/2).
    #[inline]
    pub fn max_overlap(&self) -> u32 {
        self.w - self.d.div_ceil(2)
    }

    #[inline]
    pub fn word_mask(&self) -> u32 {
        if self.n == 32 {
            u32::MAX
        } else {
            (1u32 << self.n) - 1
        }
    }

    #[inline]
    pub fn compatible(&self, x: u32, y: u32) -> bool {
        (x & y).count_ones() <= self.max_overlap()
    }
}

/// Fast, deterministic splitmix64/xorshift64* PRNG (zero external dependencies).
#[derive(Clone, Debug)]
pub struct Rng {
    state: u64,
}

impl Rng {
    pub fn new(seed: u64) -> Self {
        let mut s = seed.wrapping_add(0x9E37_79B9_7F4A_7C15);
        s = (s ^ (s >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        s = (s ^ (s >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        s ^= s >> 31;
        Self {
            state: if s == 0 { 0xA5A5_5A5A_1234_5678 } else { s },
        }
    }

    #[inline]
    pub fn next_u64(&mut self) -> u64 {
        let mut x = self.state;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.state = x;
        x.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    #[inline]
    pub fn below(&mut self, bound: usize) -> usize {
        debug_assert!(bound > 0);
        ((self.next_u64() as u128 * bound as u128) >> 64) as usize
    }

    pub fn shuffle<T>(&mut self, slice: &mut [T]) {
        for i in (1..slice.len()).rev() {
            let j = self.below(i + 1);
            slice.swap(i, j);
        }
    }

    #[inline]
    pub fn state(&self) -> u64 {
        self.state
    }

    #[inline]
    pub fn from_state(state: u64) -> Self {
        Self {
            state: if state == 0 { 0xA5A5_5A5A_1234_5678 } else { state },
        }
    }
}

/// Order-independent canonical 64-bit hash of a code (sorted FNV-1a + splitmix64 avalanche).
pub fn canonical_code_hash(words: &[u32]) -> u64 {
    let mut sorted = words.to_vec();
    sorted.sort_unstable();
    let mut h: u64 = 0xcbf2_9ce4_8422_2325 ^ (sorted.len() as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15);
    for &w in &sorted {
        let mut z = (w as u64).wrapping_add(0x9E37_79B9_7F4A_7C15);
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        h ^= z ^ (z >> 31);
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
    }
    h
}

/// Exact GF(2) affine hull `origin + span{s_i ^ origin}` over u32 codewords.
/// Uses MSB-pivot Gaussian elimination; membership test runs in O(dim <= 32) bit operations.
#[derive(Clone, Debug)]
pub struct AffineHullF2 {
    pub origin: u32,
    /// Row-echelon basis vectors (each with distinct MSB pivot bit), sorted descending.
    pub basis: Vec<u32>,
    /// Dimension of the affine hull `dim(span{s_i ^ s_0})`.
    pub dim: usize,
    /// Linear span rank `dim(span{s_i})` over GF(2).
    pub linear_rank: usize,
}

fn gf2_insert_basis(basis: &mut Vec<u32>, mut v: u32) {
    for &b in basis.iter() {
        let piv = 31 - b.leading_zeros();
        if ((v >> piv) & 1) != 0 {
            v ^= b;
        }
    }
    if v != 0 {
        basis.push(v);
        basis.sort_unstable_by(|a, b| b.cmp(a));
    }
}

impl AffineHullF2 {
    pub fn from_seed(seed_words: &[u32]) -> Self {
        if seed_words.is_empty() {
            return Self {
                origin: 0,
                basis: Vec::new(),
                dim: 0,
                linear_rank: 0,
            };
        }
        let origin = seed_words[0];
        let mut basis = Vec::with_capacity(32);
        let mut lin_basis = Vec::with_capacity(32);
        for &w in seed_words {
            gf2_insert_basis(&mut basis, w ^ origin);
            gf2_insert_basis(&mut lin_basis, w);
        }
        let dim = basis.len();
        let linear_rank = lin_basis.len();
        Self {
            origin,
            basis,
            dim,
            linear_rank,
        }
    }

    #[inline]
    pub fn contains(&self, x: u32) -> bool {
        let mut v = x ^ self.origin;
        for &b in &self.basis {
            let piv = 31 - b.leading_zeros();
            if ((v >> piv) & 1) != 0 {
                v ^= b;
            }
        }
        v == 0
    }

    #[inline]
    pub fn out_of_hull_count(&self, words: &[u32]) -> usize {
        words.iter().filter(|&&w| !self.contains(w)).count()
    }
}

#[derive(Clone, Debug)]
pub struct CodeStructureStats {
    pub size: usize,
    pub duplicates: usize,
    pub non_mod4_pairs: u64,
    pub total_pairs: u64,
    pub out_of_hull: usize,
    pub hull_dim: usize,
    pub linear_rank: usize,
    pub dist_hist: BTreeMap<u32, u64>,
}

pub fn analyze_structure(words: &[u32], hull: &AffineHullF2) -> CodeStructureStats {
    let m = words.len();
    let mut uniq = HashSet::with_capacity(m);
    let mut duplicates = 0usize;
    for &w in words {
        if !uniq.insert(w) {
            duplicates += 1;
        }
    }
    let mut dist_hist: BTreeMap<u32, u64> = BTreeMap::new();
    let mut non_mod4_pairs = 0u64;
    for i in 0..m {
        let xi = words[i];
        for j in (i + 1)..m {
            let d = (xi ^ words[j]).count_ones();
            *dist_hist.entry(d).or_insert(0) += 1;
            if (d & 3) != 0 {
                non_mod4_pairs += 1;
            }
        }
    }
    let out_of_hull = hull.out_of_hull_count(words);
    CodeStructureStats {
        size: m,
        duplicates,
        non_mod4_pairs,
        total_pairs: (m as u64) * (m.saturating_sub(1) as u64) / 2,
        out_of_hull,
        hull_dim: hull.dim,
        linear_rank: hull.linear_rank,
        dist_hist,
    }
}

/// Format distance histogram compactly as JSON object string, e.g. `{"12":55327,"16":108243}`.
pub fn dist_hist_json(dist_hist: &BTreeMap<u32, u64>) -> String {
    let mut s = String::from("{");
    for (idx, (d, c)) in dist_hist.iter().enumerate() {
        if idx > 0 {
            s.push(',');
        }
        s.push_str(&format!("\"{d}\":{c}"));
    }
    s.push('}');
    s
}

/// Number of codewords in `curr` not present in `seed_set` (i.e., |C_curr \ C_seed|).
pub fn seed_drift(curr: &[u32], seed_set: &HashSet<u32>) -> usize {
    curr.iter().filter(|w| !seed_set.contains(w)).count()
}

/// Johnson upper bound for A(n, d, w): A(n, 2t, w) <= floor(n / w * A(n - 1, 2t, w - 1)),
/// with A(n, 2t, w) = 1 for w < t, applied to both w and n - w (complement) and minimised.
pub fn johnson_upper_bound(n: u32, d: u32, w: u32) -> u64 {
    fn rec(n: u32, t: u32, w: u32) -> u64 {
        if w < t {
            return 1;
        }
        if w == 0 || w > n {
            return 1;
        }
        (n as u64 * rec(n - 1, t, w - 1)) / w as u64
    }
    let t = d.div_ceil(2);
    if w > n {
        return 0;
    }
    rec(n, t, w).min(rec(n, t, n - w))
}

/// Full O(M^2) inline verification of a constant-weight code.
pub fn verify_code(p: CwcParams, words: &[u32]) -> Result<(), String> {
    if words.is_empty() {
        return Err("code is empty".into());
    }
    let mask = p.word_mask();
    let max_ov = p.max_overlap();
    let mut seen = HashSet::with_capacity(words.len());
    for (i, &x) in words.iter().enumerate() {
        if (x & !mask) != 0 {
            return Err(format!("word {i} ({x:#x}) exceeds n={}", p.n));
        }
        if x.count_ones() != p.w {
            return Err(format!(
                "word {i} ({x:#x}) has weight {}, expected {}",
                x.count_ones(),
                p.w
            ));
        }
        if !seen.insert(x) {
            return Err(format!("duplicate codeword {x:#x}"));
        }
    }
    for i in 0..words.len() {
        let xi = words[i];
        for j in (i + 1)..words.len() {
            let ov = (xi & words[j]).count_ones();
            if ov > max_ov {
                return Err(format!(
                    "distance violation between {xi:#x} and {:#x}: overlap={ov} > max_ov={max_ov}",
                    words[j]
                ));
            }
        }
    }
    Ok(())
}

/// Generic seed loader supporting:
/// - Brouwer/TU/e `$BASE=16` hex files
/// - Raw hex lists (with or without `0x`)
/// - Binary `0/1` strings of exact length `n`
pub fn load_seed(path: &Path, p: CwcParams) -> Result<Vec<u32>, String> {
    let text = fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let mut mode = 0u8; // 0 = auto, 16 = hex, 2 = bin
    let mut words = Vec::new();
    for (lineno, raw) in text.lines().enumerate() {
        let s = raw.trim();
        if s.is_empty() || s.starts_with('#') || s.starts_with("//") {
            continue;
        }
        if let Some(rest) = s.strip_prefix("$BASE=") {
            let base: u8 = rest
                .trim()
                .parse()
                .map_err(|_| format!("line {}: invalid $BASE={rest}", lineno + 1))?;
            if base != 16 && base != 2 {
                return Err(format!("line {}: unsupported $BASE={base}", lineno + 1));
            }
            mode = base;
            continue;
        }
        if s.starts_with('$') {
            return Err(format!(
                "line {}: unsupported directive `{s}` (convert via scripts/fetch_brouwer.py)",
                lineno + 1
            ));
        }
        for tok in s.split_whitespace() {
            let val = if let Some(hex) = tok.strip_prefix("0x").or_else(|| tok.strip_prefix("0X")) {
                u32::from_str_radix(hex, 16)
            } else if mode == 16 {
                u32::from_str_radix(tok, 16)
            } else if mode == 2 {
                u32::from_str_radix(tok, 2)
            } else if tok.len() == p.n as usize && tok.bytes().all(|b| b == b'0' || b == b'1') {
                u32::from_str_radix(tok, 2)
            } else {
                u32::from_str_radix(tok, 16)
            }
            .map_err(|e| format!("line {}: invalid token `{tok}`: {e}", lineno + 1))?;
            words.push(val);
        }
    }
    words.sort_unstable();
    verify_code(p, &words)?;
    Ok(words)
}

/// Load constant-weight words without enforcing pairwise distance (for Mode B near-valid seeds).
pub fn load_words_unchecked(path: &Path, p: CwcParams) -> Result<Vec<u32>, String> {
    let text = fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let mut mode = 0u8;
    let mut words = Vec::new();
    let mask = p.word_mask();
    for (lineno, raw) in text.lines().enumerate() {
        let s = raw.trim();
        if s.is_empty() || s.starts_with('#') || s.starts_with("//") {
            continue;
        }
        if let Some(rest) = s.strip_prefix("$BASE=") {
            let base: u8 = rest
                .trim()
                .parse()
                .map_err(|_| format!("line {}: invalid $BASE={rest}", lineno + 1))?;
            if base != 16 && base != 2 {
                return Err(format!("line {}: unsupported $BASE={base}", lineno + 1));
            }
            mode = base;
            continue;
        }
        if s.starts_with('$') {
            return Err(format!("line {}: unsupported directive `{s}`", lineno + 1));
        }
        for tok in s.split_whitespace() {
            let val = if let Some(hex) = tok.strip_prefix("0x").or_else(|| tok.strip_prefix("0X")) {
                u32::from_str_radix(hex, 16)
            } else if mode == 16 {
                u32::from_str_radix(tok, 16)
            } else if mode == 2 {
                u32::from_str_radix(tok, 2)
            } else if tok.len() == p.n as usize && tok.bytes().all(|b| b == b'0' || b == b'1') {
                u32::from_str_radix(tok, 2)
            } else {
                u32::from_str_radix(tok, 16)
            }
            .map_err(|e| format!("line {}: invalid token `{tok}`: {e}", lineno + 1))?;
            if (val & !mask) != 0 || val.count_ones() != p.w {
                return Err(format!(
                    "line {}: word {val:#x} invalid for n={}, w={}",
                    lineno + 1,
                    p.n,
                    p.w
                ));
            }
            words.push(val);
        }
    }
    Ok(words)
}

/// Write constant-weight words in `$BASE=16` hex without enforcing distance (for near-valid Mode B seeds).
pub fn save_raw_hex(path: &Path, p: CwcParams, words: &[u32]) -> Result<(), String> {
    let mut sorted = words.to_vec();
    sorted.sort_unstable();
    let hex_w = (p.n as usize).div_ceil(4);
    let mut out = String::with_capacity(10 + sorted.len() * (hex_w + 1));
    out.push_str("$BASE=16\n");
    for w in sorted {
        out.push_str(&format!("{w:0hex_w$X}\n"));
    }
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("{}: {e}", parent.display()))?;
    }
    fs::write(path, out).map_err(|e| format!("{}: {e}", path.display()))
}

/// Write a verified code in canonical sorted `$BASE=16` Brouwer hex format.
pub fn save_canonical_hex(path: &Path, p: CwcParams, words: &[u32]) -> Result<(), String> {
    verify_code(p, words)?;
    let mut sorted = words.to_vec();
    sorted.sort_unstable();
    let hex_w = (p.n as usize).div_ceil(4);
    let mut out = String::with_capacity(10 + sorted.len() * (hex_w + 1));
    out.push_str("$BASE=16\n");
    for w in sorted {
        out.push_str(&format!("{w:0hex_w$X}\n"));
    }
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("{}: {e}", parent.display()))?;
    }
    fs::write(path, out).map_err(|e| format!("{}: {e}", path.display()))
}

/// Build a valid greedy code on small (n, d, w) for unit/parity tests.
pub fn greedy_code(p: CwcParams, seed: u64, target_cap: usize) -> Vec<u32> {
    let mut rng = Rng::new(seed);
    let mut code: Vec<u32> = Vec::new();
    let mut cands: Vec<u32> = Vec::new();
    let max_val = p.word_mask();
    for x in 0..=max_val {
        if x.count_ones() == p.w {
            cands.push(x);
        }
        if x == u32::MAX {
            break;
        }
    }
    rng.shuffle(&mut cands);
    let max_ov = p.max_overlap();
    for x in cands {
        if code.iter().all(|&c| (x & c).count_ones() <= max_ov) {
            code.push(x);
            if code.len() >= target_cap {
                break;
            }
        }
    }
    code.sort_unstable();
    code
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gf2_affine_hull_exact_synthetic_and_seeds() {
        // Affine shift 0b10000 + span{0b00011, 0b00110, 0b01100} (dim 3, linear rank 4)
        let origin = 0b10000u32;
        let g = [0b00011u32, 0b00110u32, 0b01100u32];
        let mut pts = Vec::new();
        for mask in 0u32..8 {
            let mut v = origin;
            for b in 0..3 {
                if ((mask >> b) & 1) != 0 {
                    v ^= g[b];
                }
            }
            pts.push(v);
        }
        let hull = AffineHullF2::from_seed(&pts);
        assert_eq!(hull.dim, 3);
        assert_eq!(hull.linear_rank, 4);
        for &p in &pts {
            assert!(hull.contains(p));
        }
        assert!(!hull.contains(0));
        assert!(!hull.contains(origin ^ 0b00001));
        assert_eq!(hull.out_of_hull_count(&[pts[0], 0, origin ^ 0b00001]), 2);

        // Verify known Brouwer seed GF(2) hull dimensions when seeds are present.
        let p32_15 = Path::new("seeds/a32_12_15_646.hex");
        if p32_15.is_file() {
            let c = load_seed(p32_15, CwcParams::new(32, 12, 15).unwrap()).unwrap();
            let h = AffineHullF2::from_seed(&c);
            assert_eq!(h.dim, 16);
            assert_eq!(h.linear_rank, 17);
            assert_eq!(h.out_of_hull_count(&c), 0);
        }
        let p32_13 = Path::new("seeds/a32_12_13_441.hex");
        if p32_13.is_file() {
            let c = load_seed(p32_13, CwcParams::new(32, 12, 13).unwrap()).unwrap();
            let h = AffineHullF2::from_seed(&c);
            assert_eq!(h.dim, 22);
            assert_eq!(h.linear_rank, 23);
            assert_eq!(h.out_of_hull_count(&c), 0);
        }
    }
}
