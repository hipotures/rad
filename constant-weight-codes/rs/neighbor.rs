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
    AffineHullF2, CwcParams, Rng, canonical_code_hash, load_seed, save_canonical_hex, save_raw_hex,
    verify_code,
};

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
        let h = canonical_code_hash(&slice);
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
        let h = canonical_code_hash(&slice);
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
            let aug = greedy_augment_to_target(&slice, target_p, target_m, &[], 128, &mut rng);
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
