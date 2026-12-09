//! Neighbor-derived seed generator (`cwc seed-neighbor`) for breaking out of
//! the target seed's GF(2) affine hull.
//!
//! Supports:
//!   - Shorten-0 from (n+1, d, w): words with bit i == 0, delete bit i
//!   - Shorten-1 from (n+1, d, w+1): words with bit i == 1, delete bit i
//!   - Lengthen-0 from (n-1, d, w): embed into n bits + coordinate permutations
//!   - Greedy conflict-minimizing augmentation / packing to exact target_m

use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

use crate::code::{
    AffineHullF2, CwcParams, Rng, load_seed, save_canonical_hex, save_raw_hex,
    verify_code,
};

/// Coordinate-permutation invariant of a code (L-3): word count, sorted column weights, and the
/// sorted multiset of per-word overlap profiles. Isomorphic codes always share it; equal values
/// make isomorphism very likely (used to drop isomorphic copies among neighbor slices).
pub fn isomorphism_invariant(words: &[u32], n: u32) -> u64 {
    let mut cols: Vec<u32> = (0..n).map(|b| words.iter().filter(|&&x| (x >> b) & 1 == 1).count() as u32).collect();
    cols.sort_unstable();
    let mut profiles: Vec<Vec<u32>> = words
        .iter()
        .map(|&x| {
            let mut h = vec![0u32; 33];
            for &y in words {
                if y != x {
                    h[(x & y).count_ones() as usize] += 1;
                }
            }
            h
        })
        .collect();
    profiles.sort_unstable();
    let mut buf: Vec<u32> = vec![words.len() as u32, n];
    buf.extend_from_slice(&cols);
    for pr in &profiles {
        buf.extend_from_slice(pr);
    }
    // Order-sensitive hash (canonical_code_hash would sort the buffer and lose its structure).
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for &v in &buf {
        let mut z = (v as u64).wrapping_add(0x9E37_79B9_7F4A_7C15) ^ h;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        h = (z ^ (z >> 31)).wrapping_mul(0x0000_0100_0000_01b3);
    }
    h
}

/// Delete coordinate `bit` from `x`, packing higher bits down by 1.
#[inline]
pub fn delete_bit(x: u32, bit: u32) -> u32 {
    let low_mask = if bit == 0 { 0 } else { (1u32 << bit) - 1 };
    let low = x & low_mask;
    let high = if bit >= 31 {
        0
    } else {
        (x >> (bit + 1)) << bit
    };
    low | high
}

/// Apply coordinate permutation `perm` (`perm[old_bit] = new_bit`) to a `u32` word.
#[inline]
pub fn permute_word(x: u32, perm: &[u8]) -> u32 {
    let mut y = 0u32;
    let mut rem = x;
    while rem != 0 {
        let b = rem.trailing_zeros() as usize;
        y |= 1u32 << (perm[b] as u32);
        rem &= rem - 1;
    }
    y
}

/// Bitwise complement within `n` bits (maps weight `w` <-> weight `n - w`).
pub fn complement_code(words: &[u32], p: CwcParams) -> Vec<u32> {
    let mask = p.word_mask();
    let mut out: Vec<u32> = words.iter().map(|&x| (!x) & mask).collect();
    out.sort_unstable();
    out
}

/// Shorten-0 from `(n+1, d, w)` -> `(n, d, w)`: for every coordinate `i in 0..src_p.n`,
/// extract words with bit `i == 0` and delete bit `i`. Returns distinct valid slices
/// sorted descending by size: `(coord_i, slice_words)`.
pub fn shorten_0(
    src_words: &[u32],
    src_p: CwcParams,
    target_p: CwcParams,
) -> Result<Vec<(u32, Vec<u32>)>, String> {
    if src_p.n != target_p.n + 1 || src_p.d < target_p.d || src_p.w != target_p.w {
        return Err(format!(
            "shorten_0 requires src=({},{},{}) -> target=({},{},{})",
            target_p.n + 1,
            target_p.d,
            target_p.w,
            target_p.n,
            target_p.d,
            target_p.w
        ));
    }
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for bit in 0..src_p.n {
        let mut slice: Vec<u32> = src_words
            .iter()
            .copied()
            .filter(|&x| ((x >> bit) & 1) == 0)
            .map(|x| delete_bit(x, bit))
            .collect();
        if slice.is_empty() {
            continue;
        }
        slice.sort_unstable();
        verify_code(target_p, &slice)?;
        // L-3: dedupe up to coordinate permutation (isomorphism invariant), not only exact sets.
        let h = isomorphism_invariant(&slice, target_p.n);
        if seen.insert(h) {
            out.push((bit, slice));
        }
    }
    out.sort_by(|a, b| b.1.len().cmp(&a.1.len()).then_with(|| a.0.cmp(&b.0)));
    Ok(out)
}

/// Shorten-1 from `(n+1, d, w+1)` -> `(n, d, w)`: for every coordinate `i in 0..src_p.n`,
/// extract words with bit `i == 1` and delete bit `i`. Returns distinct valid slices
/// sorted descending by size: `(coord_i, slice_words)`.
pub fn shorten_1(
    src_words: &[u32],
    src_p: CwcParams,
    target_p: CwcParams,
) -> Result<Vec<(u32, Vec<u32>)>, String> {
    if src_p.n != target_p.n + 1 || src_p.d < target_p.d || src_p.w != target_p.w + 1 {
        return Err(format!(
            "shorten_1 requires src=({},{},{}) -> target=({},{},{})",
            target_p.n + 1,
            target_p.d,
            target_p.w + 1,
            target_p.n,
            target_p.d,
            target_p.w
        ));
    }
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for bit in 0..src_p.n {
        let mut slice: Vec<u32> = src_words
            .iter()
            .copied()
            .filter(|&x| ((x >> bit) & 1) == 1)
            .map(|x| delete_bit(x, bit))
            .collect();
        if slice.is_empty() {
            continue;
        }
        slice.sort_unstable();
        verify_code(target_p, &slice)?;
        // L-3: dedupe up to coordinate permutation (isomorphism invariant), not only exact sets.
        let h = isomorphism_invariant(&slice, target_p.n);
        if seen.insert(h) {
            out.push((bit, slice));
        }
    }
    out.sort_by(|a, b| b.1.len().cmp(&a.1.len()).then_with(|| a.0.cmp(&b.0)));
    Ok(out)
}

/// Lengthen-0 from `(n-1, d, w)` -> `(n, d, w)`: embed into `n` bits with bit `n-1 = 0`,
/// plus `n_perms` random coordinate permutations to break bit alignment and escape any
/// target-seed GF(2) affine hull.
pub fn lengthen_0(
    src_words: &[u32],
    src_p: CwcParams,
    target_p: CwcParams,
    n_perms: usize,
    rng: &mut Rng,
) -> Result<Vec<Vec<u32>>, String> {
    if src_p.n + 1 != target_p.n || src_p.d < target_p.d || src_p.w != target_p.w {
        return Err(format!(
            "lengthen_0 requires src=({},{},{}) -> target=({},{},{})",
            target_p.n - 1,
            target_p.d,
            target_p.w,
            target_p.n,
            target_p.d,
            target_p.w
        ));
    }
    let mut out = Vec::with_capacity(n_perms + 1);
    let mut base = src_words.to_vec();
    base.sort_unstable();
    verify_code(target_p, &base)?;
    out.push(base.clone());

    let mut perm: Vec<u8> = (0..target_p.n as u8).collect();
    for _ in 0..n_perms {
        rng.shuffle(&mut perm);
        let mut permuted: Vec<u32> = base.iter().map(|&x| permute_word(x, &perm)).collect();
        permuted.sort_unstable();
        verify_code(target_p, &permuted)?;
        out.push(permuted);
    }
    Ok(out)
}

fn random_cw_word(p: CwcParams, rng: &mut Rng) -> u32 {
    let mut x = 0u32;
    let mut set = 0u32;
    while set < p.w {
        let b = rng.below(p.n as usize) as u32;
        if ((x >> b) & 1) == 0 {
            x |= 1u32 << b;
            set += 1;
        }
    }
    x
}

/// Fast conflict-minimizing greedy augmentation/packing to exact `target_m` distinct weight-`w` words.
/// If `pool_candidates` is non-empty (e.g. from an R_{<=K} reservoir), draws lowest-conflict
/// words from it first before sampling random weight-`w` candidates.
pub fn greedy_augment_to_target(
    base: &[u32],
    p: CwcParams,
    target_m: usize,
    pool_candidates: &[u32],
    samples_per_word: usize,
    rng: &mut Rng,
) -> Vec<u32> {
    let max_ov = p.max_overlap();
    let mut code: Vec<u32> = Vec::with_capacity(target_m);
    let mut used: HashSet<u32> = HashSet::with_capacity(target_m * 2);
    for &x in base {
        if code.len() < target_m && x.count_ones() == p.w && (x & !p.word_mask()) == 0 && used.insert(x) {
            code.push(x);
        }
    }

    // 1. Optional reservoir-pool pass: greedily add 0-conflict words first.
    if !pool_candidates.is_empty() && code.len() < target_m {
        let mut idxs: Vec<usize> = (0..pool_candidates.len()).collect();
        rng.shuffle(&mut idxs);
        for &idx in &idxs {
            if code.len() >= target_m {
                break;
            }
            let cand = pool_candidates[idx];
            if used.contains(&cand) || cand.count_ones() != p.w {
                continue;
            }
            if code.iter().all(|&c| (cand & c).count_ones() <= max_ov) {
                used.insert(cand);
                code.push(cand);
            }
        }
    }

    // 2. Fast conflict-minimizing random sampling to reach exact target_m.
    let tries = samples_per_word.max(16);
    while code.len() < target_m {
        let mut best_word = 0u32;
        let mut best_e = u32::MAX;
        for _ in 0..tries {
            let cand = random_cw_word(p, rng);
            if used.contains(&cand) {
                continue;
            }
            let mut e = 0u32;
            for &c in &code {
                let ov = (cand & c).count_ones();
                if ov > max_ov {
                    e += ov - max_ov;
                    if e >= best_e {
                        break;
                    }
                }
            }
            if e < best_e {
                best_e = e;
                best_word = cand;
                if e == 0 {
                    break;
                }
            }
        }
        if best_e == u32::MAX {
            // Fallback guarantee: pick any unused weight-w word
            loop {
                let cand = random_cw_word(p, rng);
                if !used.contains(&cand) {
                    best_word = cand;
                    break;
                }
            }
        }
        used.insert(best_word);
        code.push(best_word);
    }

    code.sort_unstable();
    code
}

/// Exact cavity pool for one code: `words` holds `(x, E(x, code))` and contains *every*
/// weight-w word with `E <= complete_upto` (E = sum of overlap excess over `max_ov`).
pub struct CavityPool {
    pub words: Vec<(u32, u32)>,
    pub complete_upto: u32,
}

/// Turn a `GpuScanner::scan_min_e_cavities` result into a `CavityPool` with a sound
/// completeness bound (an overflowed scan is complete only for its exact `e_min`).
pub fn cavity_pool_from_scan(e_min: u32, res: &crate::gpu::CavityScanResult) -> CavityPool {
    CavityPool {
        words: res.words.iter().map(|&(x, e)| (x, e as u32)).collect(),
        complete_upto: if res.overflowed { e_min } else { res.max_e.max(e_min) },
    }
}

/// M-4: exact greedy min-E augmentation. Each added word has the exact minimum insertion
/// energy E(x, code) over all C(n, w) weight-w words (ties broken at random), using an exact
/// cavity scan `scan(code)` that is re-run only when the cached pool can no longer certify the
/// minimum. Falls back to `greedy_augment_to_target` (random sampling) if a scan fails.
/// Returns the code (sorted) and the insertion energy of each added word, in order.
pub fn cavity_augment_to_target<F>(
    base: &[u32],
    p: CwcParams,
    target_m: usize,
    mut scan: F,
    rng: &mut Rng,
) -> (Vec<u32>, Vec<u32>, Option<String>)
where
    F: FnMut(&[u32]) -> Result<CavityPool, String>,
{
    let max_ov = p.max_overlap();
    let mut code: Vec<u32> = Vec::with_capacity(target_m);
    let mut used: HashSet<u32> = HashSet::with_capacity(target_m * 2);
    for &x in base {
        if code.len() < target_m && x.count_ones() == p.w && (x & !p.word_mask()) == 0 && used.insert(x) {
            code.push(x);
        }
    }
    let mut added_e = Vec::new();
    let mut pool: Option<CavityPool> = None;
    let mut since_scan: Vec<u32> = Vec::new();
    let excess = |a: u32, b: u32| (a & b).count_ones().saturating_sub(max_ov);
    while code.len() < target_m {
        let fresh = pool.is_none();
        if fresh {
            match scan(&code) {
                Ok(pl) => pool = Some(pl),
                Err(e) => {
                    let mut out = greedy_augment_to_target(&code, p, target_m, &[], 128, rng);
                    out.sort_unstable();
                    return (out, added_e, Some(e));
                }
            }
            since_scan.clear();
        }
        let pl = pool.as_ref().unwrap();
        let mut best_e = u32::MAX;
        let mut ties: Vec<u32> = Vec::new();
        for &(x, e0) in &pl.words {
            if used.contains(&x) {
                continue;
            }
            let e = e0 + since_scan.iter().map(|&a| excess(x, a)).sum::<u32>();
            if e < best_e {
                best_e = e;
                ties.clear();
            }
            if e == best_e {
                ties.push(x);
            }
        }
        // Words outside the pool had E > complete_upto at scan time and E never decreases
        // while words are added, so a pool word with E <= complete_upto is a global minimum.
        if !ties.is_empty() && best_e <= pl.complete_upto {
            let x = ties[rng.below(ties.len())];
            used.insert(x);
            code.push(x);
            since_scan.push(x);
            added_e.push(best_e);
        } else if fresh {
            let mut out = greedy_augment_to_target(&code, p, target_m, &[], 128, rng);
            out.sort_unstable();
            return (out, added_e, Some("cavity scan returned no usable word".into()));
        } else {
            pool = None;
        }
    }
    code.sort_unstable();
    (code, added_e, None)
}

/// Exact cavity augmentation with a GPU scanner when one is available (`slack` E-levels of
/// cavities per scan, at most `cap` words), otherwise the random-sampling greedy fallback.
pub fn augment_to_target_best(
    base: &[u32],
    p: CwcParams,
    target_m: usize,
    scanner: Option<&crate::gpu::GpuScanner>,
    rng: &mut Rng,
) -> (Vec<u32>, Vec<u32>, Option<String>) {
    match scanner {
        Some(sc) => cavity_augment_to_target(
            base,
            p,
            target_m,
            |c: &[u32]| sc.scan_min_e_cavities(c, 2, 65_536).map(|(e, r)| cavity_pool_from_scan(e, &r)),
            rng,
        ),
        None => (
            greedy_augment_to_target(base, p, target_m, &[], 128, rng),
            Vec::new(),
            Some("no GPU scanner".into()),
        ),
    }
}

/// From-scratch greedy constant-weight packing of `target_m` distinct words.
pub fn greedy_pack_from_scratch(
    p: CwcParams,
    target_m: usize,
    samples_per_word: usize,
    rng: &mut Rng,
) -> Vec<u32> {
    greedy_augment_to_target(&[], p, target_m, &[], samples_per_word, rng)
}

#[derive(Clone, Debug)]
pub struct SeedNeighborReport {
    pub operation: &'static str,
    pub saved_files: Vec<PathBuf>,
}

/// CLI driver for `cwc seed-neighbor`.
#[allow(clippy::too_many_arguments)]
pub fn run_seed_neighbor(
    target_p: CwcParams,
    target_m: usize,
    from_path: &Path,
    from_p: CwcParams,
    ref_seed_path: Option<&Path>,
    top: usize,
    out_dir: &Path,
    augment: bool,
    seed: u64,
) -> Result<SeedNeighborReport, String> {
    fs::create_dir_all(out_dir).map_err(|e| format!("creating {}: {e}", out_dir.display()))?;
    let src_words = load_seed(from_path, from_p)?;
    let mut rng = Rng::new(seed);

    let hull: Option<AffineHullF2> = match ref_seed_path {
        Some(rp) => Some(AffineHullF2::from_seed(&load_seed(rp, target_p)?)),
        None => None,
    };

    // Determine operation automatically (supporting complement symmetry if needed).
    let (op_name, slices): (&'static str, Vec<(String, Vec<u32>)>) =
        if from_p.n == target_p.n + 1 && from_p.w == target_p.w && from_p.d >= target_p.d {
            let s = shorten_0(&src_words, from_p, target_p)?;
            (
                "shorten-0",
                s.into_iter()
                    .map(|(bit, v)| (format!("s0_b{bit:02}"), v))
                    .collect(),
            )
        } else if from_p.n == target_p.n + 1 && from_p.w == target_p.w + 1 && from_p.d >= target_p.d
        {
            let s = shorten_1(&src_words, from_p, target_p)?;
            (
                "shorten-1",
                s.into_iter()
                    .map(|(bit, v)| (format!("s1_b{bit:02}"), v))
                    .collect(),
            )
        } else if from_p.n == target_p.n + 1
            && (from_p.n - from_p.w) == target_p.w
            && from_p.d >= target_p.d
        {
            let comp_p = CwcParams::new(from_p.n, from_p.d, from_p.n - from_p.w)?;
            let comp_w = complement_code(&src_words, from_p);
            let s = shorten_0(&comp_w, comp_p, target_p)?;
            (
                "comp+shorten-0",
                s.into_iter()
                    .map(|(bit, v)| (format!("cs0_b{bit:02}"), v))
                    .collect(),
            )
        } else if from_p.n == target_p.n + 1
            && (from_p.n - from_p.w) == target_p.w + 1
            && from_p.d >= target_p.d
        {
            let comp_p = CwcParams::new(from_p.n, from_p.d, from_p.n - from_p.w)?;
            let comp_w = complement_code(&src_words, from_p);
            let s = shorten_1(&comp_w, comp_p, target_p)?;
            (
                "comp+shorten-1",
                s.into_iter()
                    .map(|(bit, v)| (format!("cs1_b{bit:02}"), v))
                    .collect(),
            )
        } else if from_p.n + 1 == target_p.n && from_p.w == target_p.w && from_p.d >= target_p.d {
            let s = lengthen_0(&src_words, from_p, target_p, top.max(4), &mut rng)?;
            (
                "lengthen-0",
                s.into_iter()
                    .enumerate()
                    .map(|(i, v)| (format!("l0_p{i:02}"), v))
                    .collect(),
            )
        } else {
            return Err(format!(
                "Incompatible neighbor transition A({},{},{}) -> A({},{},{}); expected shorten-0 (n+1,d,w), shorten-1 (n+1,d,w+1), or lengthen-0 (n-1,d,w)",
                from_p.n, from_p.d, from_p.w, target_p.n, target_p.d, target_p.w
            ));
        };

    println!(
        "=== Neighbor Seed Generator [{op_name}]: A({},{},{}) M={} -> A({},{},{}) target_m={} ===",
        from_p.n,
        from_p.d,
        from_p.w,
        src_words.len(),
        target_p.n,
        target_p.d,
        target_p.w,
        target_m
    );

    // M-4: exact cavity augmentation needs the GPU scanner; fall back to random greedy without it.
    let scanner = if augment {
        match crate::gpu::GpuScanner::new(target_p, 65_536) {
            Ok(sc) => Some(sc),
            Err(e) => {
                eprintln!("seed-neighbor: GPU cavity scanner unavailable ({e}); using random greedy augmentation");
                None
            }
        }
    } else {
        None
    };
    let mut saved_files = Vec::new();
    for (idx, (tag, slice)) in slices.into_iter().take(top.max(1)).enumerate() {
        let ooh_slice = hull.as_ref().map(|h| h.out_of_hull_count(&slice));
        let valid_name = format!(
            "nb_a{}_{}_{}_{tag}_M{}.hex",
            target_p.n,
            target_p.d,
            target_p.w,
            slice.len()
        );
        let valid_path = out_dir.join(&valid_name);
        save_canonical_hex(&valid_path, target_p, &slice)?;

        if augment && target_m > slice.len() {
            let (aug, add_e, fb) = augment_to_target_best(&slice, target_p, target_m, scanner.as_ref(), &mut rng);
            if let Some(why) = fb {
                eprintln!("  {tag}: exact cavity augmentation unavailable ({why}); random greedy fallback used");
            }
            let aug_e: u32 = crate::mode_b::cpu_recompute_energy(target_p, &aug, 1).0;
            println!("  {tag}: augmentation insertion energies {add_e:?} -> strict E={aug_e}");
            let ooh_aug = hull.as_ref().map(|h| h.out_of_hull_count(&aug));
            let aug_name = format!(
                "nb_a{}_{}_{}_{tag}_augM{}.hex",
                target_p.n, target_p.d, target_p.w, target_m
            );
            let aug_path = out_dir.join(&aug_name);
            save_raw_hex(&aug_path, target_p, &aug)?;
            println!(
                "  #{:02} {tag}: valid M={} (ooh={:?}) -> augmented M={} (ooh={:?}) | {}",
                idx + 1,
                slice.len(),
                ooh_slice,
                aug.len(),
                ooh_aug,
                aug_path.display()
            );
            saved_files.push(aug_path);
        } else {
            println!(
                "  #{:02} {tag}: valid M={} (ooh={:?}) | {}",
                idx + 1,
                slice.len(),
                ooh_slice,
                valid_path.display()
            );
            saved_files.push(valid_path);
        }
    }

    Ok(SeedNeighborReport {
        operation: op_name,
        saved_files,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::code::greedy_code;

    #[test]
    fn shorten_and_lengthen_produce_valid_codes_and_distinct_augment() {
        let p_big = CwcParams::new(18, 6, 7).unwrap();
        let big = greedy_code(p_big, 777, 80);
        verify_code(p_big, &big).unwrap();

        let p_s0 = CwcParams::new(17, 6, 7).unwrap();
        let s0 = shorten_0(&big, p_big, p_s0).unwrap();
        assert!(!s0.is_empty());
        for (_, v) in &s0 {
            verify_code(p_s0, v).unwrap();
        }

        let p_s1 = CwcParams::new(17, 6, 6).unwrap();
        let s1 = shorten_1(&big, p_big, p_s1).unwrap();
        assert!(!s1.is_empty());
        for (_, v) in &s1 {
            verify_code(p_s1, v).unwrap();
        }

        let p_len = CwcParams::new(19, 6, 7).unwrap();
        let mut rng = Rng::new(123);
        let l0 = lengthen_0(&big, p_big, p_len, 4, &mut rng).unwrap();
        assert_eq!(l0.len(), 5);
        for v in &l0 {
            verify_code(p_len, v).unwrap();
            assert_eq!(v.len(), big.len());
        }

        // Greedy augmentation must produce exact target_m distinct weight-w words.
        let aug = greedy_augment_to_target(&s0[0].1, p_s0, s0[0].1.len() + 15, &[], 64, &mut rng);
        assert_eq!(aug.len(), s0[0].1.len() + 15);
        let uniq: HashSet<u32> = aug.iter().copied().collect();
        assert_eq!(uniq.len(), aug.len());
        assert!(aug.iter().all(|&x| x.count_ones() == p_s0.w && (x & !p_s0.word_mask()) == 0));
    }
}
