//! Track B: Prescribed-Automorphism Orbit Search (`cwc orbit-search`) in 100% pure Rust.
//!
//! Generates non-local constant-weight code basins by:
//!   1. Parameterizing coordinate permutation subgroups G <= S_n:
//!      - Cyclic Z_m (m active bits, n - m fixed bits)
//!      - Block-Cyclic Z_k acting on r disjoint k-cycles (n - r*k fixed bits)
//!      - Dihedral D_m (m active bits, n - m fixed bits)
//!      - Affine AGL(1, p) and subgroups Z_p \rtimes Z_q (prime p <= n, q | (p-1))
//!   2. Parallel exact orbit enumeration with early canonicality & internal-distance pruning
//!   3. Weighted orbit compatibility graph construction (w_i = |O_i|)
//!   4. Weighted MaxClique solver: Exact Weighted BBMC + Multi-Start Weighted Tabu Local Search
//!   5. Full expansion + verify_code() + export to `work/orbits/` ready for GPU polishing.

use std::fs;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use crate::code::{
    AffineHullF2, CwcParams, Rng, analyze_structure, canonical_code_hash, dist_hist_json,
    save_canonical_hex, verify_code,
};
use crate::telemetry::{
    HeartbeatTimer, RunEndSummary, RunMeta, RunTelemetryWriter, comb_u64, emit_end_summary,
    emit_stderr_line, fmt_budget, fmt_commas, stop_requested, utc_now_iso_and_epoch,
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum GroupSpec {
    /// Cyclic Z_m on bits 0..m with n - m fixed bits.
    Cyclic { m: u32 },
    /// Equal-length multi-cycle Z_k acting simultaneously on r disjoint k-cycles.
    BlockCyclic { k: u32, r: u32 },
    /// Dihedral D_m on bits 0..m with n - m fixed bits.
    Dihedral { m: u32 },
    /// Affine subgroup of AGL(1, p): x -> a*x + b (mod p) for prime p <= n,
    /// where `mul_order` divides `p - 1` (None => full AGL(1, p) of order p*(p-1)).
    Affine { p: u32, mul_order: Option<u32> },
}

fn is_prime(p: u32) -> bool {
    if p < 2 {
        return false;
    }
    let mut d = 2u32;
    while d * d <= p {
        if p % d == 0 {
            return false;
        }
        d += 1;
    }
    true
}

fn mod_pow(mut base: u32, mut exp: u32, modu: u32) -> u32 {
    let mut res = 1u32;
    base %= modu;
    while exp > 0 {
        if (exp & 1) != 0 {
            res = ((res as u64 * base as u64) % modu as u64) as u32;
        }
        base = ((base as u64 * base as u64) % modu as u64) as u32;
        exp >>= 1;
    }
    res
}

fn primitive_root_prime(p: u32) -> u32 {
    let phi = p - 1;
    let mut factors = Vec::new();
    let mut tmp = phi;
    let mut d = 2u32;
    while d * d <= tmp {
        if tmp % d == 0 {
            factors.push(d);
            while tmp % d == 0 {
                tmp /= d;
            }
        }
        d += 1;
    }
    if tmp > 1 {
        factors.push(tmp);
    }
    for g in 2..p {
        if factors.iter().all(|&f| mod_pow(g, phi / f, p) != 1) {
            return g;
        }
    }
    1
}

impl GroupSpec {
    pub fn parse(spec: &str, n: u32) -> Result<Self, String> {
        let s = spec.trim().to_ascii_lowercase();
        if let Some(rest) = s.strip_prefix("cyclic:") {
            let m: u32 = rest.parse().map_err(|_| format!("invalid cyclic spec `{spec}`"))?;
            if m < 2 || m > n {
                return Err(format!("cyclic m={m} out of range 2..={n}"));
            }
            return Ok(GroupSpec::Cyclic { m });
        }
        if let Some(rest) = s.strip_prefix("block:") {
            let (ks, rs) = rest
                .split_once('x')
                .ok_or_else(|| format!("block spec expects block:<k>x<r>, got `{spec}`"))?;
            let k: u32 = ks.parse().map_err(|_| format!("invalid k in `{spec}`"))?;
            let r: u32 = rs.parse().map_err(|_| format!("invalid r in `{spec}`"))?;
            if k < 2 || r < 1 || k * r > n {
                return Err(format!("block {k}x{r} exceeds n={n}"));
            }
            return Ok(GroupSpec::BlockCyclic { k, r });
        }
        if let Some(rest) = s.strip_prefix("dihedral:") {
            let m: u32 = rest.parse().map_err(|_| format!("invalid dihedral spec `{spec}`"))?;
            if m < 3 || m > n {
                return Err(format!("dihedral m={m} out of range 3..={n}"));
            }
            return Ok(GroupSpec::Dihedral { m });
        }
        if let Some(rest) = s.strip_prefix("agl:") {
            let parts: Vec<&str> = rest.split(':').collect();
            let p: u32 = parts[0]
                .parse()
                .map_err(|_| format!("invalid prime in `{spec}`"))?;
            if !is_prime(p) || p > n {
                return Err(format!("agl prime p={p} must be prime and <= n={n}"));
            }
            let mul_order = if parts.len() >= 2 {
                let q: u32 = parts[1]
                    .parse()
                    .map_err(|_| format!("invalid mul_order in `{spec}`"))?;
                if q == 0 || (p - 1) % q != 0 {
                    return Err(format!("agl mul_order={q} must divide p-1={}", p - 1));
                }
                Some(q)
            } else {
                None
            };
            return Ok(GroupSpec::Affine { p, mul_order });
        }
        Err(format!(
            "unknown --group `{spec}`; expected cyclic:<m>, block:<k>x<r>, dihedral:<m>, agl:<p>[:<q>], or auto"
        ))
    }

    pub fn short_name(&self) -> String {
        match *self {
            GroupSpec::Cyclic { m } => format!("Z{m}"),
            GroupSpec::BlockCyclic { k, r } => format!("Z{k}x{r}"),
            GroupSpec::Dihedral { m } => format!("D{m}"),
            GroupSpec::Affine { p, mul_order: None } => format!("AGL1_{p}"),
            GroupSpec::Affine {
                p,
                mul_order: Some(q),
            } => format!("AGL1_{p}_q{q}"),
        }
    }

    /// Active prefix length `m` (bits `m..n` are fixed by every element of G).
    pub fn active_bits(&self) -> u32 {
        match *self {
            GroupSpec::Cyclic { m } => m,
            GroupSpec::BlockCyclic { k, r } => k * r,
            GroupSpec::Dihedral { m } => m,
            GroupSpec::Affine { p, .. } => p,
        }
    }

    /// True if G acts transitively on `0..active_bits()`.
    pub fn is_transitive_on_active(&self) -> bool {
        match *self {
            GroupSpec::Cyclic { .. } | GroupSpec::Dihedral { .. } | GroupSpec::Affine { .. } => {
                true
            }
            GroupSpec::BlockCyclic { r, .. } => r == 1,
        }
    }

    /// True if G acts 2-transitively on `0..active_bits()` (full AGL(1, p)).
    pub fn is_two_transitive_on_active(&self) -> bool {
        match *self {
            GroupSpec::Affine { p, mul_order } => mul_order.map_or(true, |q| q == p - 1),
            _ => false,
        }
    }

    /// Generate explicit permutation elements `perm[old_bit] = new_bit` (index 0 = identity).
    pub fn generate_elements(&self, n: u32) -> Vec<[u8; 32]> {
        let mut elems = Vec::new();
        let id = {
            let mut a = [0u8; 32];
            for i in 0..32 {
                a[i] = i as u8;
            }
            a
        };
        match *self {
            GroupSpec::Cyclic { m } => {
                for s in 0..m {
                    let mut p = id;
                    for i in 0..m {
                        p[i as usize] = ((i + s) % m) as u8;
                    }
                    elems.push(p);
                }
            }
            GroupSpec::BlockCyclic { k, r } => {
                for s in 0..k {
                    let mut p = id;
                    for blk in 0..r {
                        let base = blk * k;
                        for i in 0..k {
                            p[(base + i) as usize] = (base + ((i + s) % k)) as u8;
                        }
                    }
                    elems.push(p);
                }
            }
            GroupSpec::Dihedral { m } => {
                for s in 0..m {
                    let mut p = id;
                    for i in 0..m {
                        p[i as usize] = ((i + s) % m) as u8;
                    }
                    elems.push(p);
                }
                for s in 0..m {
                    let mut p = id;
                    for i in 0..m {
                        p[i as usize] = ((m + s - (i % m)) % m) as u8;
                    }
                    elems.push(p);
                }
            }
            GroupSpec::Affine { p: prime, mul_order } => {
                let q = mul_order.unwrap_or(prime - 1);
                let g = primitive_root_prime(prime);
                let gen_a = mod_pow(g, (prime - 1) / q, prime);
                let mut a = 1u32;
                for _ in 0..q {
                    for b in 0..prime {
                        let mut perm = id;
                        for x in 0..prime {
                            perm[x as usize] = ((a * x + b) % prime) as u8;
                        }
                        elems.push(perm);
                    }
                    a = (a * gen_a) % prime;
                }
            }
        }
        let _ = n;
        elems
    }
}

/// Curated menu of strong subgroups for `--group auto`.
pub fn default_auto_groups(n: u32) -> Vec<GroupSpec> {
    let mut out = Vec::new();
    // Highest prime p <= n: full AGL(1, p) plus rich medium subgroups
    for p in (n.saturating_sub(3)..=n).rev() {
        if is_prime(p) && p >= 11 {
            out.push(GroupSpec::Affine { p, mul_order: None });
            for &q in &[6u32, 5, 4, 3, 2] {
                if (p - 1) % q == 0 && q < p - 1 {
                    out.push(GroupSpec::Affine {
                        p,
                        mul_order: Some(q),
                    });
                }
            }
            break;
        }
    }
    // Dihedral & block-cyclic subgroups
    if n >= 16 {
        out.push(GroupSpec::Dihedral { m: n });
        if n > 16 {
            out.push(GroupSpec::Dihedral { m: n - 1 });
        }
        let half = n / 2;
        if half >= 6 {
            out.push(GroupSpec::BlockCyclic { k: half, r: 2 });
        }
    }
    out
}

#[derive(Clone, Debug)]
pub struct Orbit {
    pub rep: u32,
    pub members: Vec<u32>,
    pub weight: u32,
}

#[derive(Clone, Debug)]
pub struct OrbitGraph {
    pub orbits: Vec<Orbit>,
    pub adj_bits: Vec<Vec<u64>>,
    pub n_words: usize,
}

/// Byte-sliced lookup table for one bit permutation (C1 optimization).
///
/// `apply(x)` is bit-for-bit identical to `permute_word(x, perm)` for every `x: u32`: a
/// permutation of bit positions distributes over OR, so the image of `x` is the OR of the images
/// of its four bytes. Each table is 4 x 256 x u32 = 4 KiB; e.g. AGL(1,31) (|G| = 930) needs
/// 3.6 MiB, built once per group and shared read-only across worker threads via `Arc`.
pub struct PermLut {
    t: Box<[[u32; 256]; 4]>,
}

impl PermLut {
    pub fn new(perm: &[u8; 32]) -> Self {
        let mut t = Box::new([[0u32; 256]; 4]);
        for (byte, tb) in t.iter_mut().enumerate() {
            // tb[v] = tb[v without its lowest set bit] | image of that bit (v ascending).
            for v in 1..256usize {
                let low = v.trailing_zeros() as usize;
                tb[v] = tb[v & (v - 1)] | (1u32 << perm[byte * 8 + low]);
            }
        }
        PermLut { t }
    }

    #[inline(always)]
    pub fn apply(&self, x: u32) -> u32 {
        let t = &*self.t;
        t[0][(x & 0xFF) as usize]
            | t[1][((x >> 8) & 0xFF) as usize]
            | t[2][((x >> 16) & 0xFF) as usize]
            | t[3][(x >> 24) as usize]
    }
}

/// Advance a k-bit mask to the next k-bit mask in lexicographic order (Gosper's hack).
#[inline]
fn next_comb_u32(v: u32) -> Option<u32> {
    if v == 0 {
        return None;
    }
    let t = v | (v - 1);
    let next = t.checked_add(1)?;
    let low = (!t & t.wrapping_add(1)).wrapping_sub(1);
    let shift = v.trailing_zeros() + 1;
    Some(next | (low >> shift))
}

/// Exact parallel orbit enumeration of weight-`w` words under `spec`, discarding any orbit
/// whose internal pairwise Hamming distance is `< p.d`.
pub fn enumerate_valid_orbits(
    p: CwcParams,
    spec: &GroupSpec,
    max_orbits: usize,
    threads: usize,
) -> (Vec<Orbit>, u64) {
    // C1: byte-sliced permutation LUTs (exact replacement for the bit-loop `permute_word`).
    let elems: Arc<Vec<PermLut>> =
        Arc::new(spec.generate_elements(p.n).iter().map(PermLut::new).collect());
    let m = spec.active_bits();
    let f = p.n - m;
    let max_ov = p.max_overlap();
    let is_trans = spec.is_transitive_on_active();
    let is_2trans = spec.is_two_transitive_on_active();

    // Build work units: (fixed_mask_shifted, w_act, prefix_bits, rem_bits, rem_w).
    // For transitive groups on 0..m with w_act >= 1, every orbit meets {bit 0 == 1},
    // and for 2-transitive groups with w_act >= 2, every orbit meets {bit 0 == 1 && bit 1 == 1}!
    // We define the canonical representative of an orbit as the MINIMUM element inside the
    // restricted slice S*, which is 100% unique and exact.
    #[derive(Clone, Copy)]
    struct SliceTask {
        fixed_shifted: u32,
        req_mask: u32, // required bits set in S* (0, 1, or 3)
        free_start: u32,
        free_len: u32,
        free_w: u32,
        hi_prefix: u32,
        hi_shift: u32,
        lo_len: u32,
        lo_w: u32,
    }

    let mut tasks: Vec<SliceTask> = Vec::new();
    let f_limit = 1u32 << f;
    for fix_raw in 0..f_limit {
        let w_fix = fix_raw.count_ones();
        if w_fix > p.w {
            continue;
        }
        let w_act = p.w - w_fix;
        if w_act > m {
            continue;
        }
        let fixed_shifted = fix_raw << m;
        let (req_mask, free_start, free_len, free_w) = if is_2trans && w_act >= 2 && m >= 2 {
            (0b11u32, 2u32, m - 2, w_act - 2)
        } else if is_trans && w_act >= 1 && m >= 1 {
            (0b01u32, 1u32, m - 1, w_act - 1)
        } else {
            (0u32, 0u32, m, w_act)
        };

        // Split `free_len` into (hi_len, lo_len) so parallel workers have balanced chunks.
        let split_hi = if free_len > 14 { free_len - 14 } else { 0 };
        let lo_len = free_len - split_hi;
        let hi_shift = free_start + lo_len;

        if split_hi == 0 {
            tasks.push(SliceTask {
                fixed_shifted,
                req_mask,
                free_start,
                free_len,
                free_w,
                hi_prefix: 0,
                hi_shift,
                lo_len,
                lo_w: free_w,
            });
        } else {
            let hi_max = 1u32 << split_hi;
            for h in 0..hi_max {
                let hw = h.count_ones();
                if hw > free_w {
                    continue;
                }
                let lw = free_w - hw;
                if lw > lo_len {
                    continue;
                }
                tasks.push(SliceTask {
                    fixed_shifted,
                    req_mask,
                    free_start,
                    free_len,
                    free_w,
                    hi_prefix: h << hi_shift,
                    hi_shift,
                    lo_len,
                    lo_w: lw,
                });
            }
        }
    }

    let n_threads = threads.max(1).min(tasks.len().max(1));
    let next_idx = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let tasks = Arc::new(tasks);
    let mut handles = Vec::with_capacity(n_threads);

    for _ in 0..n_threads {
        let tasks_c = Arc::clone(&tasks);
        let elems_c = Arc::clone(&elems);
        let next_c = Arc::clone(&next_idx);
        handles.push(std::thread::spawn(move || {
            let mut local_orbits: Vec<Orbit> = Vec::new();
            let mut local_tested: u64 = 0;
            let mut members_scratch: Vec<u32> = Vec::with_capacity(elems_c.len());

            loop {
                if stop_requested() {
                    break;
                }
                let ti = next_c.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                if ti >= tasks_c.len() {
                    break;
                }
                let t = tasks_c[ti];
                let _ = (t.free_len, t.free_w, t.hi_shift);
                let lo_limit = 1u64 << t.lo_len;
                let mut cur_lo: Option<u32> = if t.lo_w == 0 {
                    Some(0)
                } else if t.lo_w <= t.lo_len {
                    Some((1u32 << t.lo_w) - 1)
                } else {
                    None
                };

                while let Some(lo) = cur_lo {
                    if (lo as u64) >= lo_limit {
                        break;
                    }
                    let x = t.fixed_shifted | t.hi_prefix | (lo << t.free_start) | t.req_mask;
                    local_tested += 1;

                    // Check canonicality within S* AND internal pairwise distance >= d in one pass!
                    let mut keep = true;
                    members_scratch.clear();
                    members_scratch.push(x);
                    for g in elems_c.iter().skip(1) {
                        let y = g.apply(x);
                        if y == x {
                            continue;
                        }
                        if (y & t.req_mask) == t.req_mask && y < x {
                            keep = false;
                            break;
                        }
                        if (x & y).count_ones() > max_ov {
                            keep = false;
                            break;
                        }
                        members_scratch.push(y);
                    }
                    if keep {
                        members_scratch.sort_unstable();
                        members_scratch.dedup();
                        let w = members_scratch.len() as u32;
                        local_orbits.push(Orbit {
                            rep: x,
                            members: members_scratch.clone(),
                            weight: w,
                        });
                    }

                    cur_lo = if t.lo_w == 0 {
                        None
                    } else {
                        next_comb_u32(lo)
                    };
                }
            }
            (local_orbits, local_tested)
        }));
    }

    let mut all_orbits = Vec::new();
    let mut total_tested = 0u64;
    for h in handles {
        let (mut lo, lt) = h.join().unwrap();
        total_tested += lt;
        all_orbits.append(&mut lo);
    }

    // Sort deterministically: highest orbit weight first, then canonical rep.
    all_orbits.sort_unstable_by(|a, b| b.weight.cmp(&a.weight).then_with(|| a.rep.cmp(&b.rep)));
    if max_orbits > 0 && all_orbits.len() > max_orbits {
        all_orbits.truncate(max_orbits);
    }
    (all_orbits, total_tested)
}

/// Build the exact weighted orbit compatibility graph in parallel across CPU threads.
/// Edge (i, j) exists iff `min_{x in O_i} d_H(x, rep(O_j)) >= d` (i.e. `max overlap <= max_ov`).
pub fn build_orbit_graph(orbits: Vec<Orbit>, p: CwcParams, threads: usize) -> OrbitGraph {
    let nv = orbits.len();
    let n_words = nv.div_ceil(64);
    let max_ov = p.max_overlap();
    if nv == 0 {
        return OrbitGraph {
            orbits,
            adj_bits: Vec::new(),
            n_words: 0,
        };
    }

    let orbits_arc = Arc::new(orbits);
    let n_threads = threads.max(1).min(nv);
    let next_row = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let mut handles = Vec::with_capacity(n_threads);

    for _ in 0..n_threads {
        let orb_c = Arc::clone(&orbits_arc);
        let row_c = Arc::clone(&next_row);
        handles.push(std::thread::spawn(move || {
            let mut local_rows: Vec<(usize, Vec<u64>)> = Vec::new();
            loop {
                if stop_requested() {
                    break;
                }
                let i = row_c.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                if i >= nv {
                    break;
                }
                let mut row = vec![0u64; n_words];
                let oi_members = &orb_c[i].members;
                for j in 0..nv {
                    if i == j {
                        continue;
                    }
                    let rj = orb_c[j].rep;
                    if oi_members.iter().all(|&x| (x & rj).count_ones() <= max_ov) {
                        row[j >> 6] |= 1u64 << (j & 63);
                    }
                }
                local_rows.push((i, row));
            }
            local_rows
        }));
    }

    let mut adj_bits = vec![vec![0u64; n_words]; nv];
    for h in handles {
        for (i, row) in h.join().unwrap() {
            adj_bits[i] = row;
        }
    }

    let orbits = Arc::try_unwrap(orbits_arc).unwrap_or_else(|a| (*a).clone());
    OrbitGraph {
        orbits,
        adj_bits,
        n_words,
    }
}

/// Exact Weighted BBMC (bit-parallel branch-and-bound) for Weighted Maximum Clique.
/// Uses greedy weighted color-class upper bound (sum over color classes of max vertex weight
/// in each independent set), guaranteeing admissibility and exactness when not timed out.
pub fn solve_weighted_bbmc(
    graph: &OrbitGraph,
    deadline: Instant,
    node_budget: u64,
) -> (Vec<usize>, u32, bool) {
    let nv = graph.orbits.len();
    if nv == 0 {
        return (Vec::new(), 0, false);
    }

    // Order vertices by descending (weight, weighted_degree) for tight initial coloring bounds.
    let mut order: Vec<usize> = (0..nv).collect();
    let wdeg: Vec<u64> = (0..nv)
        .map(|i| {
            let mut s = 0u64;
            for (wi, &word) in graph.adj_bits[i].iter().enumerate() {
                let mut m = word;
                while m != 0 {
                    let b = m.trailing_zeros() as usize;
                    s += graph.orbits[wi * 64 + b].weight as u64;
                    m &= m - 1;
                }
            }
            s
        })
        .collect();
    order.sort_unstable_by(|&a, &b| {
        graph.orbits[b]
            .weight
            .cmp(&graph.orbits[a].weight)
            .then_with(|| wdeg[b].cmp(&wdeg[a]))
    });

    let mut inv_order = vec![0usize; nv];
    for (new_i, &old_i) in order.iter().enumerate() {
        inv_order[old_i] = new_i;
    }
    let n_words = nv.div_ceil(64);
    let weights: Vec<u32> = order.iter().map(|&old| graph.orbits[old].weight).collect();
    let mut adj = vec![vec![0u64; n_words]; nv];
    for (new_i, &old_i) in order.iter().enumerate() {
        for (wi, &word) in graph.adj_bits[old_i].iter().enumerate() {
            let mut m = word;
            while m != 0 {
                let b = m.trailing_zeros() as usize;
                let new_j = inv_order[wi * 64 + b];
                adj[new_i][new_j >> 6] |= 1u64 << (new_j & 63);
                m &= m - 1;
            }
        }
    }

    struct BbmcState<'a> {
        adj: &'a [Vec<u64>],
        weights: &'a [u32],
        n_words: usize,
        best_w: u32,
        best_clq: Vec<usize>,
        cur_clq: Vec<usize>,
        nodes: u64,
        node_budget: u64,
        deadline: Instant,
        timed_out: bool,
    }

    fn weighted_color_sort(
        st: &BbmcState<'_>,
        cand: &[u64],
        verts: &mut Vec<usize>,
        bounds: &mut Vec<u32>,
    ) {
        verts.clear();
        bounds.clear();
        let mut rem = cand.to_vec();
        let mut cum_ub = 0u32;
        let mut class_rem = vec![0u64; st.n_words];

        loop {
            let mut any = false;
            for &w in &rem {
                if w != 0 {
                    any = true;
                    break;
                }
            }
            if !any {
                break;
            }
            class_rem.copy_from_slice(&rem);
            let mut class_max_w = 0u32;
            let start_len = verts.len();
            // Build one independent set color class (vertices are ordered by descending weight,
            // so the FIRST vertex chosen in the color class carries the maximum weight!).
            for wi in 0..st.n_words {
                while class_rem[wi] != 0 {
                    let b = class_rem[wi].trailing_zeros() as usize;
                    let v = wi * 64 + b;
                    let bit = 1u64 << b;
                    rem[wi] &= !bit;
                    class_rem[wi] &= !bit;
                    // Exclude neighbors of v from this independent set
                    for k in wi..st.n_words {
                        class_rem[k] &= !st.adj[v][k];
                    }
                    let vw = st.weights[v];
                    if vw > class_max_w {
                        class_max_w = vw;
                    }
                    verts.push(v);
                }
            }
            cum_ub += class_max_w;
            for _ in start_len..verts.len() {
                bounds.push(cum_ub);
            }
        }
    }

    fn expand(st: &mut BbmcState<'_>, cand: &mut Vec<u64>, cur_w: u32) {
        if st.timed_out {
            return;
        }
        st.nodes += 1;
        if (st.nodes & 255) == 0 {
            if stop_requested() || st.nodes >= st.node_budget || Instant::now() >= st.deadline {
                st.timed_out = true;
                return;
            }
        }

        let mut verts = Vec::new();
        let mut bounds = Vec::new();
        weighted_color_sort(st, cand, &mut verts, &mut bounds);

        for idx in (0..verts.len()).rev() {
            if cur_w + bounds[idx] <= st.best_w {
                return;
            }
            let v = verts[idx];
            let vw = st.weights[v];
            let mut next_cand = vec![0u64; st.n_words];
            let mut next_max_sum = 0u32;
            let mut any_next = false;
            for k in 0..st.n_words {
                let m = cand[k] & st.adj[v][k];
                next_cand[k] = m;
                if m != 0 {
                    any_next = true;
                    let mut tmp = m;
                    while tmp != 0 {
                        let b = tmp.trailing_zeros() as usize;
                        next_max_sum += st.weights[k * 64 + b];
                        tmp &= tmp - 1;
                    }
                }
            }
            st.cur_clq.push(v);
            let new_w = cur_w + vw;
            if new_w > st.best_w {
                st.best_w = new_w;
                st.best_clq = st.cur_clq.clone();
            }
            if any_next && new_w + next_max_sum > st.best_w {
                expand(st, &mut next_cand, new_w);
            }
            st.cur_clq.pop();
            cand[v >> 6] &= !(1u64 << (v & 63));
            if st.timed_out {
                return;
            }
        }
    }

    let mut init_cand = vec![0u64; n_words];
    for v in 0..nv {
        init_cand[v >> 6] |= 1u64 << (v & 63);
    }

    let mut st = BbmcState {
        adj: &adj,
        weights: &weights,
        n_words,
        best_w: 0,
        best_clq: Vec::new(),
        cur_clq: Vec::new(),
        nodes: 0,
        node_budget,
        deadline,
        timed_out: false,
    };
    expand(&mut st, &mut init_cand, 0);

    let orig_clq: Vec<usize> = st.best_clq.into_iter().map(|i| order[i]).collect();
    (orig_clq, st.best_w, st.timed_out)
}

/// Multi-Start Weighted Tabu Local Search (BLS-style) for large orbit compatibility graphs
/// (handles 2,000–20,000+ valid orbits effortlessly).
pub fn solve_weighted_tabu(
    graph: &OrbitGraph,
    init_clq: &[usize],
    deadline: Instant,
    seed: u64,
) -> (Vec<usize>, u32, u64) {
    let nv = graph.orbits.len();
    if nv == 0 {
        return (Vec::new(), 0, 0);
    }
    let mut rng = Rng::new(seed);
    let weights: Vec<u32> = graph.orbits.iter().map(|o| o.weight).collect();

    #[inline]
    fn is_adj(graph: &OrbitGraph, u: usize, v: usize) -> bool {
        ((graph.adj_bits[u][v >> 6] >> (v & 63)) & 1) != 0
    }

    let mut best_clq: Vec<usize> = init_clq.to_vec();
    let mut best_w: u32 = best_clq.iter().map(|&v| weights[v]).sum();

    let mut in_clq = vec![false; nv];
    let mut clq: Vec<usize> = Vec::with_capacity(256);
    // miss_cnt[v] = number of vertices in `clq` that are NOT adjacent to v.
    let mut miss_cnt = vec![0u32; nv];
    // miss_xor[v] = XOR of vertex indices in `clq` that are NOT adjacent to v
    // (when miss_cnt[v] == 1, miss_xor[v] is the EXACT unique blocker u in O(1) time!).
    let mut miss_xor = vec![0usize; nv];
    let mut tabu_until = vec![0u64; nv];

    let add_vertex = |v: usize,
                      in_clq: &mut [bool],
                      clq: &mut Vec<usize>,
                      miss_cnt: &mut [u32],
                      miss_xor: &mut [usize]| {
        in_clq[v] = true;
        clq.push(v);
        let row = &graph.adj_bits[v];
        for u in 0..nv {
            if u != v && ((row[u >> 6] >> (u & 63)) & 1) == 0 {
                miss_cnt[u] += 1;
                miss_xor[u] ^= v;
            }
        }
    };

    let drop_vertex = |v: usize,
                       in_clq: &mut [bool],
                       clq: &mut Vec<usize>,
                       miss_cnt: &mut [u32],
                       miss_xor: &mut [usize]| {
        in_clq[v] = false;
        if let Some(pos) = clq.iter().position(|&x| x == v) {
            clq.swap_remove(pos);
        }
        let row = &graph.adj_bits[v];
        for u in 0..nv {
            if u != v && ((row[u >> 6] >> (u & 63)) & 1) == 0 {
                miss_cnt[u] -= 1;
                miss_xor[u] ^= v;
            }
        }
    };

    // Seed initial clique
    let mut cur_w = 0u32;
    if !best_clq.is_empty() {
        for &v in &best_clq {
            add_vertex(v, &mut in_clq, &mut clq, &mut miss_cnt, &mut miss_xor);
            cur_w += weights[v];
        }
    }

    let mut step = 0u64;
    let mut stall = 0u64;

    while Instant::now() < deadline && !stop_requested() {
        step += 1;

        // 1. Greedy maximal expansion: add best 0-miss vertex if any exists!
        let mut best_add: Option<(u32, u64, usize)> = None;
        for v in 0..nv {
            if !in_clq[v] && miss_cnt[v] == 0 {
                let k = (weights[v], rng.next_u64(), v);
                if best_add.map_or(true, |b| k > b) {
                    best_add = Some(k);
                }
            }
        }
        if let Some((_, _, v)) = best_add {
            add_vertex(v, &mut in_clq, &mut clq, &mut miss_cnt, &mut miss_xor);
            cur_w += weights[v];
            if cur_w > best_w {
                best_w = cur_w;
                best_clq = clq.clone();
                stall = 0;
            }
            continue;
        }

        // 2. Best 1<->1 swap among 1-miss vertices (with aspiration if cur_w + delta > best_w).
        let mut best_swap: Option<(i64, u64, usize, usize)> = None;
        for v in 0..nv {
            if !in_clq[v] && miss_cnt[v] == 1 {
                let u = miss_xor[v];
                debug_assert!(in_clq[u] && !is_adj(graph, u, v));
                let delta = weights[v] as i64 - weights[u] as i64;
                let asp = (cur_w as i64 + delta) > best_w as i64;
                if tabu_until[v] > step && !asp {
                    continue;
                }
                let k = (delta, rng.next_u64(), v, u);
                if best_swap.map_or(true, |b| k > b) {
                    best_swap = Some(k);
                }
            }
        }

        if let Some((delta, _, v, u)) = best_swap
            && (delta >= 0 || stall < 40)
        {
            drop_vertex(u, &mut in_clq, &mut clq, &mut miss_cnt, &mut miss_xor);
            add_vertex(v, &mut in_clq, &mut clq, &mut miss_cnt, &mut miss_xor);
            cur_w = (cur_w as i64 + delta) as u32;
            tabu_until[u] = step + 7 + (rng.below(9) as u64);
            if cur_w > best_w {
                best_w = cur_w;
                best_clq = clq.clone();
                stall = 0;
            } else {
                stall += 1;
            }
            continue;
        }

        // 3. Perturbation / restart when stuck at local optimum.
        stall = 0;
        if clq.is_empty() || rng.below(10) == 0 {
            // Fresh random seed restart
            in_clq.fill(false);
            clq.clear();
            miss_cnt.fill(0);
            miss_xor.fill(0);
            cur_w = 0;
            let start_v = rng.below(nv);
            add_vertex(start_v, &mut in_clq, &mut clq, &mut miss_cnt, &mut miss_xor);
            cur_w += weights[start_v];
        } else {
            let n_drop = (1 + rng.below(3)).min(clq.len());
            for _ in 0..n_drop {
                let u = clq[rng.below(clq.len())];
                drop_vertex(u, &mut in_clq, &mut clq, &mut miss_cnt, &mut miss_xor);
                cur_w -= weights[u];
                tabu_until[u] = step + 10;
            }
        }
    }

    (best_clq, best_w, step)
}

/// Expand a set of selected orbit indices to an explicit sorted constant-weight code.
pub fn expand_orbit_clique(orbits: &[Orbit], clq: &[usize]) -> Vec<u32> {
    let mut code = Vec::new();
    for &idx in clq {
        code.extend_from_slice(&orbits[idx].members);
    }
    code.sort_unstable();
    code
}

pub struct OrbitSearchConfig {
    pub params: CwcParams,
    pub groups: Vec<GroupSpec>,
    pub seconds: f64,
    pub threads: usize,
    pub max_orbits: usize,
    pub bbmc_exact_cap: usize,
    pub out_dir: PathBuf,
    pub label: String,
    pub seed: u64,
    pub report_sec: u64,
    pub run_dir: Option<PathBuf>,
    pub metrics_sec: u64,
    pub base_record_m: usize,
    pub argv: Vec<String>,
}

#[derive(Debug)]
pub struct OrbitSearchSummary {
    pub best_size: usize,
    pub best_group: String,
    pub best_path: Option<PathBuf>,
    pub groups_tested: usize,
    pub elapsed_sec: f64,
}

pub fn run_orbit_search(cfg: &OrbitSearchConfig) -> Result<OrbitSearchSummary, String> {
    let p = cfg.params;
    fs::create_dir_all(&cfg.out_dir)
        .map_err(|e| format!("creating {}: {e}", cfg.out_dir.display()))?;

    let t0 = Instant::now();
    let total_deadline = t0 + Duration::from_secs_f64(cfg.seconds);
    let mut hb = HeartbeatTimer::new(cfg.report_sec);

    let mut tel = if let Some(ref rdir) = cfg.run_dir {
        let meta = RunMeta {
            run_id: String::new(),
            label: cfg.label.clone(),
            mode: "orbit-search".into(),
            n: p.n,
            d: p.d,
            w: p.w,
            base_record_m: cfg.base_record_m,
            target_m: cfg.base_record_m + 1,
            islands: cfg.groups.len(),
            budget_sec: cfg.seconds,
            seed_path: "prescribed-automorphism".into(),
            seed_sha256: String::new(),
            seed_hash: 0,
            seed_hull_dim: 0,
            seed_linear_rank: 0,
            argv: cfg.argv.clone(),
            started_utc: String::new(),
            resumed_count: 0,
        };
        Some(RunTelemetryWriter::open(rdir, meta, cfg.metrics_sec, false)?)
    } else {
        None
    };

    let mut best_size = 0usize;
    let mut best_group = String::new();
    let mut best_code: Vec<u32> = Vec::new();
    let mut best_path: Option<PathBuf> = None;
    let mut groups_tested = 0usize;

    let n_groups = cfg.groups.len().max(1);
    for (gi, spec) in cfg.groups.iter().enumerate() {
        if Instant::now() >= total_deadline || stop_requested() {
            break;
        }
        groups_tested += 1;
        let gname = spec.short_name();
        let g_order = spec.generate_elements(p.n).len();
        let rem_sec = total_deadline
            .saturating_duration_since(Instant::now())
            .as_secs_f64();
        let groups_left = (n_groups - gi).max(1) as f64;
        let slice_sec = (rem_sec / groups_left).max(0.5);
        let group_deadline = Instant::now() + Duration::from_secs_f64(slice_sec);

        let te0 = Instant::now();
        let (orbits, tested) = enumerate_valid_orbits(p, spec, cfg.max_orbits, cfg.threads);
        let enum_ms = te0.elapsed().as_secs_f64() * 1e3;
        if stop_requested() {
            break;
        }

        let tg0 = Instant::now();
        let n_orb = orbits.len();
        let graph = build_orbit_graph(orbits, p, cfg.threads);
        let graph_ms = tg0.elapsed().as_secs_f64() * 1e3;
        if stop_requested() {
            break;
        }

        // Exact Weighted BBMC (when graph <= bbmc_exact_cap), followed by Multi-Start Tabu
        // for any remaining time slice!
        let mut clq_idx = Vec::new();
        let mut clq_w = 0u32;
        let mut exact_proven = false;
        if n_orb > 0 && n_orb <= cfg.bbmc_exact_cap {
            let bbmc_dl = Instant::now()
                + Duration::from_secs_f64((slice_sec * 0.6).min(15.0))
                    .min(group_deadline.saturating_duration_since(Instant::now()));
            let (bc, bw, timed_out) = solve_weighted_bbmc(&graph, bbmc_dl, 2_000_000);
            clq_idx = bc;
            clq_w = bw;
            exact_proven = !timed_out;
        }

        let mut tabu_steps = 0u64;
        if !exact_proven && n_orb > 0 && Instant::now() < group_deadline && !stop_requested() {
            let (tc, tw, st) = solve_weighted_tabu(
                &graph,
                &clq_idx,
                group_deadline,
                cfg.seed ^ ((gi as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15)),
            );
            tabu_steps = st;
            if tw > clq_w {
                clq_idx = tc;
                let _ = tw;
            }
        }

        if !clq_idx.is_empty() {
            let code = expand_orbit_clique(&graph.orbits, &clq_idx);
            verify_code(p, &code)?;
            let m_found = code.len();
            let h = canonical_code_hash(&code);
            let out_path = cfg.out_dir.join(format!(
                "orbit_a{}_{}_{}_{gname}_M{m_found}_{h:08x}.hex",
                p.n, p.d, p.w
            ));
            save_canonical_hex(&out_path, p, &code)?;

            println!(
                "  [{}/{n_groups}] {gname} (|G|={g_order}): orbits={n_orb} (tested={}, enum={enum_ms:.1}ms, graph={graph_ms:.1}ms) -> M={m_found} (orbits_used={}, exact={exact_proven}, tabu={tabu_steps}) | {}",
                gi + 1,
                fmt_commas(tested),
                clq_idx.len(),
                out_path.display()
            );

            if m_found > best_size {
                best_size = m_found;
                best_group = gname.clone();
                best_code = code;
                best_path = Some(out_path.clone());
                if let Some(ref mut tw) = tel {
                    tw.emit_event(
                        "ORBIT_BEST",
                        &format!("Group {gname} reached valid M={m_found} (saved to {})", out_path.display()),
                        &format!("\"m\":{m_found},\"group\":\"{gname}\",\"orbits\":{n_orb}"),
                    );
                }
            }
        } else {
            println!(
                "  [{}/{n_groups}] {gname} (|G|={g_order}): orbits={n_orb} (enum={enum_ms:.1}ms) -> M=0",
                gi + 1
            );
        }

        if hb.due() {
            let el = t0.elapsed().as_secs_f64();
            emit_stderr_line(&format!(
                "{} orbit-search {}/{n_groups} groups | cur={gname} | best M={best_size} ({best_group})",
                fmt_budget(el, cfg.seconds),
                gi + 1
            ));
        }

        if let Some(ref mut tw) = tel {
            let (ts, epoch) = utc_now_iso_and_epoch();
            let el = t0.elapsed().as_secs_f64();
            let hull = AffineHullF2::from_seed(&best_code);
            let st = analyze_structure(&best_code, &hull);
            let line = format!(
                "{{\"ts\":\"{ts}\",\"ts_epoch\":{epoch},\"mode\":\"orbit-search\",\"target\":\"A({},{},{})\",\"elapsed_sec\":{el:.2},\"budget_sec\":{:.1},\"best_m\":{best_size},\"base_m\":{},\"valid_ooh\":0,\"valid_non_mod4\":{},\"unique_states\":{},\"gpu_busy_pct\":0.0,\"ovf_pct\":0.0,\"timeout_pct\":0.0,\"duplicates_seen\":0,\"policies\":{{}}}}",
                p.n,
                p.d,
                p.w,
                cfg.seconds,
                cfg.base_record_m,
                st.non_mod4_pairs,
                groups_tested,
            );
            tw.append_timeseries(&line);
            if !best_code.is_empty() {
                let djson = dist_hist_json(&st.dist_hist);
                let spec_txt = format!(
                    "{{\"ts\":\"{ts}\",\"ts_epoch\":{epoch},\"n\":{},\"d\":{},\"w\":{},\"seed_m\":{},\"best_m\":{best_size},\"seed_non_mod4_pairs\":0,\"best_non_mod4_pairs\":{},\"seed_dist_hist\":{{}},\"best_dist_hist\":{djson},\"islands\":[]}}",
                    p.n,
                    p.d,
                    p.w,
                    cfg.base_record_m,
                    st.non_mod4_pairs
                );
                tw.write_spectrum_atomic(&spec_txt);
            }
        }
    }

    let elapsed_sec = t0.elapsed().as_secs_f64();
    if let Some(ref mut tw) = tel {
        tw.finish(
            stop_requested(),
            &format!("Orbit search finished: best M={best_size} ({best_group}) across {groups_tested} groups"),
        );
    }

    let mut saved_paths = Vec::new();
    if let Some(ref bp) = best_path {
        saved_paths.push(bp.display().to_string());
    }
    let best_nm4 = if !best_code.is_empty() {
        let hull = AffineHullF2::from_seed(&best_code);
        analyze_structure(&best_code, &hull).non_mod4_pairs
    } else {
        0
    };
    emit_end_summary(&RunEndSummary {
        mode: "orbit-search",
        label: &cfg.label,
        n: p.n,
        d: p.d,
        w: p.w,
        elapsed_sec,
        interrupted: stop_requested(),
        work_desc: format!(
            "{groups_tested} symmetry groups evaluated (space={}) | best group={best_group}",
            fmt_commas(comb_u64(p.n, p.w)),
        ),
        gpu_busy_pct: 0.0,
        ovf_pct: 0.0,
        timeout_pct: 0.0,
        valid_run: true,
        base_m: cfg.base_record_m,
        best_m: best_size,
        max_out_of_hull: 0,
        non_mod4_pairs: best_nm4,
        drift: 0,
        saved_paths,
        checkpoint_path: None,
    });

    Ok(OrbitSearchSummary {
        best_size,
        best_group,
        best_path,
        groups_tested,
        elapsed_sec,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::neighbor::permute_word;
    use std::collections::HashSet;

    /// Brute-force reference orbit enumeration over ALL C(n, w) words without any symmetry
    /// slice reduction, to verify 100% exactness of `enumerate_valid_orbits` and `build_orbit_graph`.
    fn brute_force_valid_orbits(p: CwcParams, spec: &GroupSpec) -> Vec<Vec<u32>> {
        let elems = spec.generate_elements(p.n);
        let max_ov = p.max_overlap();
        let mut seen = HashSet::new();
        let mut out = Vec::new();
        let max_v = p.word_mask();
        for x in 0..=max_v {
            if x.count_ones() != p.w || seen.contains(&x) {
                continue;
            }
            let mut orb: Vec<u32> = elems.iter().map(|g| permute_word(x, g)).collect();
            orb.sort_unstable();
            orb.dedup();
            for &y in &orb {
                seen.insert(y);
            }
            let mut valid = true;
            'outer: for i in 0..orb.len() {
                for j in (i + 1)..orb.len() {
                    if (orb[i] & orb[j]).count_ones() > max_ov {
                        valid = false;
                        break 'outer;
                    }
                }
            }
            if valid {
                out.push(orb);
            }
        }
        out.sort();
        out
    }

    /// C1 parity: the byte-sliced LUT equals the bit-loop `permute_word` bit-for-bit for every
    /// element of cyclic, block-cyclic, dihedral and affine (AGL) groups, on structured and
    /// pseudo-random words covering all 32 bit positions.
    #[test]
    fn perm_lut_matches_permute_word_exact() {
        let cases: [(u32, &str); 8] = [
            (31, "cyclic:31"),
            (32, "cyclic:16"),
            (30, "block:15x2"),
            (32, "block:8x4"),
            (31, "dihedral:31"),
            (30, "dihedral:30"),
            (31, "agl:31"),
            (31, "agl:31:6"),
        ];
        let mut words: Vec<u32> = vec![0, u32::MAX, 0x5555_5555, 0xAAAA_AAAA, 0x8000_0001];
        words.extend((0..32).map(|b| 1u32 << b));
        let mut state = 0x9E37_79B9_7F4A_7C15u64;
        for _ in 0..2000 {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            words.push(state as u32);
        }
        for (n, spec_s) in cases {
            let spec = GroupSpec::parse(spec_s, n).unwrap();
            let elems = spec.generate_elements(n);
            assert!(elems.len() > 1, "{spec_s}: trivial group");
            let word_mask = if n == 32 { u32::MAX } else { (1u32 << n) - 1 };
            for g in &elems {
                let lut = PermLut::new(g);
                for &x in &words {
                    assert_eq!(lut.apply(x), permute_word(x, g), "{spec_s}: x={x:#010x}");
                    let xn = x & word_mask;
                    assert_eq!(lut.apply(xn), permute_word(xn, g), "{spec_s}: x={xn:#010x}");
                }
            }
        }
    }

    #[test]
    fn orbit_enumeration_and_compatibility_graph_match_bruteforce_exact() {
        let p = CwcParams::new(16, 6, 5).unwrap();
        let specs = [
            GroupSpec::Cyclic { m: 15 },
            GroupSpec::BlockCyclic { k: 7, r: 2 },
            GroupSpec::Dihedral { m: 15 },
            GroupSpec::Affine {
                p: 13,
                mul_order: Some(4),
            },
            GroupSpec::Affine {
                p: 13,
                mul_order: None,
            },
        ];
        for spec in &specs {
            let (orbs, _) = enumerate_valid_orbits(p, spec, 0, 2);
            let mut fast_sets: Vec<Vec<u32>> = orbs.iter().map(|o| o.members.clone()).collect();
            fast_sets.sort();
            let bf_sets = brute_force_valid_orbits(p, spec);
            assert_eq!(
                fast_sets,
                bf_sets,
                "orbit mismatch for group {:?}",
                spec
            );

            // Verify compatibility graph edges against all-pairs brute force.
            let graph = build_orbit_graph(orbs, p, 2);
            let nv = graph.orbits.len();
            let max_ov = p.max_overlap();
            for i in 0..nv {
                for j in 0..nv {
                    if i == j {
                        continue;
                    }
                    let bf_compat = graph.orbits[i].members.iter().all(|&x| {
                        graph.orbits[j]
                            .members
                            .iter()
                            .all(|&y| (x & y).count_ones() <= max_ov)
                    });
                    let bit_compat = ((graph.adj_bits[i][j >> 6] >> (j & 63)) & 1) != 0;
                    assert_eq!(bit_compat, bf_compat, "edge ({i},{j}) mismatch for {spec:?}");
                }
            }

            // Verify Weighted BBMC expands to a 100% valid constant-weight code.
            let dl = Instant::now() + Duration::from_secs(2);
            let (clq, w, _) = solve_weighted_bbmc(&graph, dl, 200_000);
            let code = expand_orbit_clique(&graph.orbits, &clq);
            assert_eq!(code.len() as u32, w);
            if !code.is_empty() {
                verify_code(p, &code).unwrap();
            }
        }
    }
}
