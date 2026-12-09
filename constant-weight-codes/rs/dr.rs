//! Pipelined Destroy & Repair engine (Phase 1 baseline + Phase 2 surgical core-melting policies):
//!   - Visited-state anti-cycling & seed/core Hamming-set drift tracking
//!   - Tight Spatial Cavities + Shell Lock (targeting unmoved rigid core kissing cages)
//!   - Reservoir-Guided Co-Conflict Holes from R_{<=8}(C) (mutually compatible external ghost clusters)
//!   - Controlled Dip (M -> M - Delta -> M -> M + 1) with banned-core eviction to crack rigid lattices

use crate::checkpoint::{DrCheckpoint, DrIslandCheckpoint};
use crate::code::{
    AffineHullF2, CodeStructureStats, CwcParams, Rng, analyze_structure, canonical_code_hash,
    dist_hist_json, save_canonical_hex, seed_drift, verify_code,
};
use crate::gpu::{GpuScanner, Reservoir};
use crate::maxclique::{CliqueResult, solve_hole_repair_budgeted};
use crate::telemetry::{
    HeartbeatTimer, RunEndSummary, RunMeta, RunTelemetryWriter, comb_u64, emit_end_summary,
    emit_hull_escape, emit_new_record, emit_stderr_line, fmt_budget, fmt_commas, stop_flag,
    stop_requested, utc_now_iso_and_epoch,
};
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DestroyKind {
    Ball,
    Bridge,
    Tension,
    Slice,
    /// Phase 2: Tight spatial cavity around an unmoved core pivot with rattled shell locked out.
    CoreCavity,
    /// Phase 2: Two-pivot tight kissing core cavity with rattled shell locked out.
    CoreBall2,
    /// Phase 2: Reservoir R_{<=8}(C) mutually compatible external ghost cluster hole S = U F(g).
    ReservoirCluster,
}

impl DestroyKind {
    pub const ALL: [DestroyKind; 7] = [
        DestroyKind::Ball,
        DestroyKind::Bridge,
        DestroyKind::Tension,
        DestroyKind::Slice,
        DestroyKind::CoreCavity,
        DestroyKind::CoreBall2,
        DestroyKind::ReservoirCluster,
    ];

    pub fn index(self) -> usize {
        match self {
            DestroyKind::Ball => 0,
            DestroyKind::Bridge => 1,
            DestroyKind::Tension => 2,
            DestroyKind::Slice => 3,
            DestroyKind::CoreCavity => 4,
            DestroyKind::CoreBall2 => 5,
            DestroyKind::ReservoirCluster => 6,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            DestroyKind::Ball => "ball",
            DestroyKind::Bridge => "bridge",
            DestroyKind::Tension => "tension",
            DestroyKind::Slice => "slice",
            DestroyKind::CoreCavity => "core_cavity",
            DestroyKind::CoreBall2 => "core_ball2",
            DestroyKind::ReservoirCluster => "res_cluster",
        }
    }
}

/// `base_code` -> current-code index map of a `ReservoirGuide` (see `cluster_map`).
pub struct ClusterMap {
    base_to_curr: Vec<usize>,
    matched: usize,
}

/// Multiplicative hasher for small integer keys (ghost ids). Set membership results do not depend
/// on the hasher, so this only replaces SipHash cost.
#[derive(Default)]
pub struct MulHasher(u64);

impl std::hash::Hasher for MulHasher {
    fn finish(&self) -> u64 {
        self.0
    }
    fn write(&mut self, bytes: &[u8]) {
        for &b in bytes {
            self.0 = (self.0.rotate_left(8) ^ b as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15);
        }
    }
    fn write_u32(&mut self, x: u32) {
        self.0 = (self.0 ^ x as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15);
    }
}

/// Compact ghost-cluster guide built from GPU reservoir R_{<=K}(C) (external words only).
pub struct ReservoirGuide {
    pub base_code: Vec<u32>,
    pub max_k: usize,
    pub ghost_words: Vec<u32>,
    pub ghost_nconf: Vec<u8>,
    pub ghost_cidx: Vec<u16>, // flat [ghosts * max_k]
    /// Inverted index: codeword index in `base_code` -> ghost indices conflicting with it.
    pub inv_by_code: Vec<Vec<u32>>,
    /// External c=1 and c=2 touched codeword values (initial shell signature).
    pub shell_words: HashSet<u32>,
}

impl ReservoirGuide {
    pub fn from_reservoir(base_code: &[u32], res: &Reservoir) -> Self {
        let code_set: HashSet<u32> = base_code.iter().copied().collect();
        let max_k = res.max_k;
        let mut ghost_words = Vec::new();
        let mut ghost_nconf = Vec::new();
        let mut ghost_cidx = Vec::new();
        let mut inv_by_code = vec![Vec::new(); base_code.len()];
        let mut shell_words = HashSet::new();

        for i in 0..res.words.len() {
            let w = res.words[i];
            if code_set.contains(&w) {
                continue;
            }
            let nc = res.nconf[i] as usize;
            if nc == 0 || nc > max_k {
                continue;
            }
            let base = i * max_k;
            if nc == 1 {
                let ci = res.cidx[base] as usize;
                if ci < base_code.len() {
                    shell_words.insert(base_code[ci]);
                }
            }
            // Keep external ghosts with nc >= 2 (or nc == 1) for co-conflict cluster sampling.
            let gid = ghost_words.len() as u32;
            ghost_words.push(w);
            ghost_nconf.push(nc as u8);
            for j in 0..max_k {
                let ci = if j < nc { res.cidx[base + j] } else { 0 };
                ghost_cidx.push(ci);
                if j < nc && (ci as usize) < base_code.len() {
                    inv_by_code[ci as usize].push(gid);
                }
            }
        }

        Self {
            base_code: base_code.to_vec(),
            max_k,
            ghost_words,
            ghost_nconf,
            ghost_cidx,
            inv_by_code,
            shell_words,
        }
    }

    /// Sample a mutually compatible cluster of external ghosts from R_{<=K}(C) and return
    /// the indices in `curr_code` corresponding to S = U F(g), topped up to `k` if needed.
    /// Prefer ghosts touching unmoved core words (shell locked out where possible).
    /// Map `base_code` indices to `curr_code` indices (`usize::MAX` if absent). Depends only on
    /// the two codes, so one map serves every hole of an A1 batch.
    pub fn cluster_map(&self, curr_code: &[u32]) -> ClusterMap {
        let mut word_to_curr = std::collections::HashMap::with_capacity(curr_code.len() * 2);
        for (i, &w) in curr_code.iter().enumerate() {
            word_to_curr.insert(w, i);
        }
        let mut base_to_curr = vec![usize::MAX; self.base_code.len()];
        let mut matched = 0usize;
        for (bi, &bw) in self.base_code.iter().enumerate() {
            if let Some(&ci) = word_to_curr.get(&bw) {
                base_to_curr[bi] = ci;
                matched += 1;
            }
        }
        ClusterMap { base_to_curr, matched }
    }

    pub fn sample_cluster_hole(
        &self,
        curr_code: &[u32],
        p: CwcParams,
        k: usize,
        core_set: &HashSet<u32>,
        rattled: &HashSet<u32>,
        rng: &mut Rng,
    ) -> Option<Vec<usize>> {
        let core_ok = core_flags(curr_code, core_set, rattled);
        let map = self.cluster_map(curr_code);
        self.sample_cluster_hole_mapped(curr_code, &map, &core_ok, p, k, rng)
    }

    /// `sample_cluster_hole` with a precomputed `cluster_map(curr_code)` and
    /// `core_flags(curr_code, ..)` (same RNG draws, same result).
    pub fn sample_cluster_hole_mapped(
        &self,
        curr_code: &[u32],
        map: &ClusterMap,
        core_ok: &[bool],
        p: CwcParams,
        k: usize,
        rng: &mut Rng,
    ) -> Option<Vec<usize>> {
        if self.ghost_words.is_empty() {
            return None;
        }
        let base_to_curr = &map.base_to_curr;
        if map.matched * 2 < curr_code.len() {
            return None;
        }

        let max_ov = p.max_overlap();
        let mk = self.max_k;
        let ng = self.ghost_words.len();

        // Pick a seed ghost whose conflicts are currently present in curr_code and touch the rigid core.
        // Prefer low-conflict ghosts (nc in 2..=4) first so banning F(g_1) guarantees feasible dips!
        let mut seed_gid = usize::MAX;
        for pass in 0..2 {
            let max_nc = if pass == 0 { 4 } else { mk };
            for _ in 0..64 {
                let gid = rng.below(ng);
                let nc = self.ghost_nconf[gid] as usize;
                if nc < 2 || nc > max_nc {
                    continue;
                }
                let off = gid * mk;
                let mut all_present = true;
                let mut core_hits = 0usize;
                for j in 0..nc {
                    let bi = self.ghost_cidx[off + j] as usize;
                    let ci = base_to_curr[bi];
                    if ci == usize::MAX {
                        all_present = false;
                        break;
                    }
                    if core_ok[ci] {
                        core_hits += 1;
                    }
                }
                if all_present && core_hits > 0 {
                    seed_gid = gid;
                    break;
                }
            }
            if seed_gid != usize::MAX {
                break;
            }
        }
        if seed_gid == usize::MAX {
            return None;
        }

        let mut cluster: Vec<u32> = vec![self.ghost_words[seed_gid]];
        let mut in_hole_base = vec![false; self.base_code.len()];
        let mut hole_base: Vec<usize> = Vec::with_capacity(k + 8);
        let mut hole_curr: Vec<usize> = Vec::with_capacity(k + 8);

        let nc0 = self.ghost_nconf[seed_gid] as usize;
        for j in 0..nc0 {
            let bi = self.ghost_cidx[seed_gid * mk + j] as usize;
            if !in_hole_base[bi] {
                in_hole_base[bi] = true;
                hole_base.push(bi);
                hole_curr.push(base_to_curr[bi]);
            }
        }

        let mut tried_ghosts: HashSet<u32, std::hash::BuildHasherDefault<MulHasher>> =
            HashSet::with_capacity_and_hasher(256, Default::default());
        tried_ghosts.insert(seed_gid as u32);

        // Greedily grow mutually compatible ghost cluster maximizing shared conflicts inside S.
        while hole_curr.len() < k {
            let mut candidates: Vec<(i32, u32)> = Vec::new();
            // Sample up to 16 codewords from current S and inspect ghosts touching them.
            let n_probe = hole_base.len().min(16);
            for _ in 0..n_probe {
                let bi = hole_base[rng.below(hole_base.len())];
                let list = &self.inv_by_code[bi];
                if list.is_empty() {
                    continue;
                }
                let take = list.len().min(24);
                for _ in 0..take {
                    let gid_u32 = list[rng.below(list.len())];
                    if !tried_ghosts.insert(gid_u32) {
                        continue;
                    }
                    let gid = gid_u32 as usize;
                    let gw = self.ghost_words[gid];
                    // Must be pairwise compatible with every ghost already in `cluster`!
                    if !cluster.iter().all(|&cg| (cg & gw).count_ones() <= max_ov) {
                        continue;
                    }
                    let nc = self.ghost_nconf[gid] as usize;
                    let off = gid * mk;
                    let mut all_present = true;
                    let mut shared = 0i32;
                    let mut added = 0i32;
                    let mut core_add = 0i32;
                    for j in 0..nc {
                        let b2 = self.ghost_cidx[off + j] as usize;
                        let ci = base_to_curr[b2];
                        if ci == usize::MAX {
                            all_present = false;
                            break;
                        }
                        if in_hole_base[b2] {
                            shared += 1;
                        } else {
                            added += 1;
                            if core_ok[ci] {
                                core_add += 1;
                            }
                        }
                    }
                    if all_present && hole_curr.len() + (added as usize) <= k + 4 {
                        // Strongly reward high shared-conflict density (many compatible ghosts per hole word!)
                        let sc = shared * 20 - added * 5 + core_add * 4;
                        candidates.push((sc, gid_u32));
                    }
                }
            }
            if candidates.is_empty() {
                break;
            }
            candidates.sort_unstable_by(|a, b| b.0.cmp(&a.0));
            let pick_range = candidates.len().min(4);
            let gid = candidates[rng.below(pick_range)].1 as usize;
            cluster.push(self.ghost_words[gid]);
            let nc = self.ghost_nconf[gid] as usize;
            let off = gid * mk;
            for j in 0..nc {
                let bi = self.ghost_cidx[off + j] as usize;
                if !in_hole_base[bi] {
                    in_hole_base[bi] = true;
                    hole_base.push(bi);
                    hole_curr.push(base_to_curr[bi]);
                }
            }
        }

        // Top up to exact target `k` using tightest core neighbors around the cluster's words.
        if hole_curr.len() < k {
            let mut in_curr = vec![false; curr_code.len()];
            for &ci in &hole_curr {
                in_curr[ci] = true;
            }
            let pivot_w = curr_code[hole_curr[0]];
            let mut scored: Vec<(u32, u32, u64, usize)> = (0..curr_code.len())
                .filter(|&i| !in_curr[i])
                .map(|i| {
                    let w = curr_code[i];
                    let is_unmoved_core = u32::from(core_ok[i]);
                    let ov = (pivot_w & w).count_ones();
                    (is_unmoved_core, ov, rng.next_u64(), i)
                })
                .collect();
            let need = k - hole_curr.len();
            top_k_by(&mut scored, need, |a, b| {
                b.0.cmp(&a.0)
                    .then_with(|| b.1.cmp(&a.1))
                    .then_with(|| a.2.cmp(&b.2))
            });
            for &(_, _, _, ci) in scored.iter() {
                hole_curr.push(ci);
            }
        }
        hole_curr.truncate(k);
        Some(hole_curr)
    }
}

/// Select `k` indices to remove from `code` according to `kind` (Phase 1 baseline + Phase 2 core-locked).
pub fn select_hole(
    code: &[u32],
    p: CwcParams,
    k: usize,
    kind: DestroyKind,
    rng: &mut Rng,
) -> Vec<usize> {
    let empty = HashSet::new();
    select_hole_guided(code, p, k, kind, &empty, &empty, None, rng)
}

pub fn select_hole_guided(
    code: &[u32],
    p: CwcParams,
    k: usize,
    kind: DestroyKind,
    core_set: &HashSet<u32>,
    rattled: &HashSet<u32>,
    res_guide: Option<&ReservoirGuide>,
    rng: &mut Rng,
) -> Vec<usize> {
    let core_ok = core_flags(code, core_set, rattled);
    select_hole_flagged(code, p, k, kind, &core_ok, None, core_set, rattled, res_guide, rng)
}

/// `core_ok[i]` = codeword `i` is in the unmoved rigid core and not rattled. Computed once per
/// island step and shared by all holes of a batch (the per-word HashSet probes dominated hole
/// selection cost).
pub fn core_flags(code: &[u32], core_set: &HashSet<u32>, rattled: &HashSet<u32>) -> Vec<bool> {
    code.iter().map(|w| core_set.contains(w) && !rattled.contains(w)).collect()
}

/// Keep the first `k` elements of `v` under `cmp`, in `cmp` order: O(m) selection + O(k log k)
/// sort instead of a full O(m log m) sort. Identical result to sort + take(k) for a strict order.
fn top_k_by<T, F: FnMut(&T, &T) -> std::cmp::Ordering>(v: &mut Vec<T>, k: usize, mut cmp: F) {
    if k == 0 {
        v.clear();
        return;
    }
    if k < v.len() {
        v.select_nth_unstable_by(k - 1, &mut cmp);
        v.truncate(k);
    }
    v.sort_unstable_by(cmp);
}

/// `select_hole_guided` with precomputed `core_flags` (same RNG draws, same result).
#[allow(clippy::too_many_arguments)]
pub fn select_hole_flagged(
    code: &[u32],
    p: CwcParams,
    k: usize,
    kind: DestroyKind,
    core_ok: &[bool],
    cluster_map: Option<&ClusterMap>,
    core_set: &HashSet<u32>,
    rattled: &HashSet<u32>,
    res_guide: Option<&ReservoirGuide>,
    rng: &mut Rng,
) -> Vec<usize> {
    let m = code.len();
    let k = k.min(m);
    let max_ov = p.max_overlap();

    match kind {
        DestroyKind::ReservoirCluster => {
            if let Some(guide) = res_guide {
                let local;
                let map = match cluster_map {
                    Some(m) => m,
                    None => {
                        local = guide.cluster_map(code);
                        &local
                    }
                };
                if let Some(h) = guide.sample_cluster_hole_mapped(code, map, core_ok, p, k, rng) {
                    return h;
                }
            }
            // Fallback to CoreCavity if reservoir doesn't match or is absent
            select_hole_flagged(code, p, k, DestroyKind::CoreCavity, core_ok, None, core_set, rattled, None, rng)
        }
        DestroyKind::CoreCavity => {
            // Pick pivot strictly inside the unmoved rigid core; lock out rattled/shell words!
            let core_indices: Vec<usize> = (0..m)
                .filter(|&i| core_ok[i])
                .collect();
            let center = if !core_indices.is_empty() {
                core_indices[rng.below(core_indices.len())]
            } else {
                rng.below(m)
            };
            let xc = code[center];
            let mut scored: Vec<(u32, u32, u64, usize)> = (0..m)
                .map(|i| {
                    let is_core = if i == center {
                        2u32
                    } else if core_ok[i] {
                        1u32
                    } else {
                        0u32
                    };
                    let ov = if i == center {
                        u32::MAX
                    } else {
                        (xc & code[i]).count_ones()
                    };
                    (is_core, ov, rng.next_u64(), i)
                })
                .collect();
            top_k_by(&mut scored, k, |a, b| {
                b.0.cmp(&a.0)
                    .then_with(|| b.1.cmp(&a.1))
                    .then_with(|| a.2.cmp(&b.2))
            });
            scored.into_iter().map(|x| x.3).collect()
        }
        DestroyKind::CoreBall2 => {
            // Two-pivot tight kissing cavity strictly inside unmoved rigid core (shell locked out).
            let core_indices: Vec<usize> = (0..m)
                .filter(|&i| core_ok[i])
                .collect();
            let c0 = if !core_indices.is_empty() {
                core_indices[rng.below(core_indices.len())]
            } else {
                rng.below(m)
            };
            let x0 = code[c0];
            let mut best_ov = 0u32;
            let mut c1 = (c0 + 1) % m;
            let cand_pool: Vec<usize> = if core_indices.len() > 1 {
                core_indices
            } else {
                (0..m).collect()
            };
            for &i in &cand_pool {
                if i == c0 {
                    continue;
                }
                let ov = (x0 & code[i]).count_ones();
                if ov > best_ov || (ov == best_ov && (rng.next_u64() & 3) == 0) {
                    best_ov = ov;
                    c1 = i;
                }
            }
            let x1 = code[c1];
            let mut scored: Vec<(u32, u32, u64, usize)> = (0..m)
                .map(|i| {
                    let is_core = if i == c0 || i == c1 {
                        2u32
                    } else if core_ok[i] {
                        1u32
                    } else {
                        0u32
                    };
                    let sc = if i == c0 || i == c1 {
                        u32::MAX
                    } else {
                        (x0 & code[i]).count_ones() + (x1 & code[i]).count_ones()
                    };
                    (is_core, sc, rng.next_u64(), i)
                })
                .collect();
            top_k_by(&mut scored, k, |a, b| {
                b.0.cmp(&a.0)
                    .then_with(|| b.1.cmp(&a.1))
                    .then_with(|| a.2.cmp(&b.2))
            });
            scored.into_iter().map(|x| x.3).collect()
        }
        DestroyKind::Ball => {
            let center = rng.below(m);
            let xc = code[center];
            let mut scored: Vec<(u32, u64, usize)> = (0..m)
                .map(|i| {
                    let ov = if i == center {
                        u32::MAX
                    } else {
                        (xc & code[i]).count_ones()
                    };
                    (ov, rng.next_u64(), i)
                })
                .collect();
            top_k_by(&mut scored, k, |a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
            scored.into_iter().map(|x| x.2).collect()
        }
        DestroyKind::Bridge => {
            let c0 = rng.below(m);
            let x0 = code[c0];
            let mut best_ov = 0u32;
            let mut best_c1 = (c0 + 1) % m;
            for i in 0..m {
                if i == c0 {
                    continue;
                }
                let ov = (x0 & code[i]).count_ones();
                if ov > best_ov || (ov == best_ov && (rng.next_u64() & 3) == 0) {
                    best_ov = ov;
                    best_c1 = i;
                }
            }
            let x1 = code[best_c1];
            let mut scored: Vec<(u32, u64, usize)> = (0..m)
                .map(|i| {
                    let sc = if i == c0 || i == best_c1 {
                        u32::MAX
                    } else {
                        (x0 & code[i]).count_ones() + (x1 & code[i]).count_ones()
                    };
                    (sc, rng.next_u64(), i)
                })
                .collect();
            top_k_by(&mut scored, k, |a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
            scored.into_iter().map(|x| x.2).collect()
        }
        DestroyKind::Tension => {
            let mut best_hub = rng.below(m);
            let mut best_deg = 0u32;
            for _ in 0..16.min(m) {
                let idx = rng.below(m);
                let xi = code[idx];
                let d_tight = code
                    .iter()
                    .enumerate()
                    .filter(|&(j, &xj)| j != idx && (xi & xj).count_ones() == max_ov)
                    .count() as u32;
                if d_tight > best_deg {
                    best_deg = d_tight;
                    best_hub = idx;
                }
            }
            let xh = code[best_hub];
            let mut scored: Vec<(u32, u64, usize)> = (0..m)
                .map(|i| {
                    let ov = if i == best_hub {
                        u32::MAX
                    } else {
                        (xh & code[i]).count_ones()
                    };
                    (ov, rng.next_u64(), i)
                })
                .collect();
            top_k_by(&mut scored, k, |a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
            scored.into_iter().map(|x| x.2).collect()
        }
        DestroyKind::Slice => {
            let mut mask = 0u32;
            for _ in 0..4 {
                mask |= 1u32 << rng.below(p.n as usize);
            }
            let mut scored: Vec<(u32, u64, usize)> = (0..m)
                .map(|i| ((code[i] & mask).count_ones(), rng.next_u64(), i))
                .collect();
            top_k_by(&mut scored, k, |a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
            scored.into_iter().map(|x| x.2).collect()
        }
    }
}

/// Phase 3: Lightweight UCB1 + EMA adaptive hole-policy allocator with a strict
/// minimum exploration floor (`min_floor >= 0.05` per policy) so GPU sweeps shift toward
/// high-yield geometries while still probing escape cavities.
pub struct AdaptivePolicyTracker {
    pub policies: Vec<DestroyKind>,
    pub tries: Vec<u64>,
    pub ema_yield: Vec<f64>,
    pub total_pulls: u64,
    pub min_floor: f64,
    pub alpha: f64,
    pub ucb_c: f64,
}

impl AdaptivePolicyTracker {
    pub fn new(policies: Vec<DestroyKind>, min_floor: f64) -> Self {
        let k = policies.len();
        Self {
            policies,
            tries: vec![0; k],
            ema_yield: vec![0.10; k],
            total_pulls: 0,
            min_floor: min_floor.clamp(0.0, 0.9 / (k.max(1) as f64)),
            alpha: 0.05,
            ucb_c: 0.20,
        }
    }

    /// Synchronize EMA yields from cumulative worker counts `(tries, hits, escape_hits)` without extra locks.
    pub fn sync_from_totals(
        &mut self,
        prev_tries: &mut [u64; 7],
        prev_hits: &mut [u64; 7],
        prev_esc: &mut [u64; 7],
        cur_tries: &[u64; 7],
        cur_hits: &[u64; 7],
        cur_esc: &[u64; 7],
    ) {
        for (i, kind) in self.policies.iter().enumerate() {
            let ki = kind.index();
            let dt = cur_tries[ki].saturating_sub(prev_tries[ki]);
            if dt > 0 {
                let dh = cur_hits[ki].saturating_sub(prev_hits[ki]);
                let de = cur_esc[ki].saturating_sub(prev_esc[ki]);
                // Reward novel hits + 2x bonus for GF(2) hull escape hits!
                let batch_reward = ((dh as f64) + 2.0 * (de as f64)) / (dt as f64);
                let step_alpha = (1.0 - (1.0 - self.alpha).powf(dt as f64)).clamp(self.alpha, 0.5);
                self.ema_yield[i] = (1.0 - step_alpha) * self.ema_yield[i] + step_alpha * batch_reward;
                prev_tries[ki] = cur_tries[ki];
                prev_hits[ki] = cur_hits[ki];
                prev_esc[ki] = cur_esc[ki];
            }
        }
    }

    pub fn update_one(&mut self, slot: usize, reward: f64) {
        self.ema_yield[slot] = (1.0 - self.alpha) * self.ema_yield[slot] + self.alpha * reward;
    }

    /// Select next hole policy respecting warmup and the strict `min_floor` exploration guarantee.
    pub fn pick(&mut self, rng: &mut Rng) -> (usize, DestroyKind) {
        let k = self.policies.len();
        // 1. Warmup: guarantee every active policy gets at least 8 probes.
        for i in 0..k {
            if self.tries[i] < 8 {
                self.tries[i] += 1;
                self.total_pulls += 1;
                return (i, self.policies[i]);
            }
        }
        // 2. Hard minimum exploration floor (e.g. >= 5% per policy).
        let tot = self.total_pulls.max(1) as f64;
        let mut worst_under: Option<(f64, usize)> = None;
        for i in 0..k {
            let share = (self.tries[i] as f64) / tot;
            if share < self.min_floor
                && worst_under.map_or(true, |(w_sh, _)| share < w_sh)
            {
                worst_under = Some((share, i));
            }
        }
        if let Some((_, idx)) = worst_under {
            self.tries[idx] += 1;
            self.total_pulls += 1;
            return (idx, self.policies[idx]);
        }

        // 3. Softmax / proportional sampling over (EMA yield + UCB1 exploration bonus).
        let ln_t = tot.ln().max(1.0);
        let mut weights = Vec::with_capacity(k);
        let mut w_sum = 0.0f64;
        for i in 0..k {
            let ucb = self.ucb_c * (ln_t / (self.tries[i] as f64)).sqrt();
            let score = (self.ema_yield[i] + ucb).max(0.01);
            // Sharpen slightly (score^1.5) so high-yield policies decisively win GPU share.
            let w = score.powf(1.5);
            weights.push(w);
            w_sum += w;
        }
        let u = ((rng.next_u64() >> 11) as f64) / ((1u64 << 53) as f64) * w_sum;
        let mut acc = 0.0;
        let mut chosen = k - 1;
        for (i, &w) in weights.iter().enumerate() {
            acc += w;
            if u <= acc {
                chosen = i;
                break;
            }
        }
        self.tries[chosen] += 1;
        self.total_pulls += 1;
        (chosen, self.policies[chosen])
    }
}

pub struct DrConfig {
    pub params: CwcParams,
    pub k_choices: Vec<usize>,
    pub islands: usize,
    pub workers: usize,
    pub seconds: f64,
    pub seed: u64,
    pub max_cands: u32,
    /// Upper bound for H4 dynamic scan_cap regrowth on overflow (default 262_144).
    pub max_scan_cap: u32,
    /// N1: Hard candidate cap for CPU BBMC (strictly separate from GPU scan_cap; default 12_000).
    pub max_bbmc_cands: usize,
    pub bbmc_node_budget: u64,
    pub bbmc_time_ms: u64,
    pub out_dir: PathBuf,
    pub records_dir: PathBuf,
    pub label: String,
    /// Enable Phase-2 surgical core-melting policies (CoreCavity + Shell Lock + R_{<=8} Clusters).
    pub surgical: bool,
    /// Phase 3: Adaptive UCB1/EMA hole-policy allocation with >= 5% exploration floor (default true in surgical mode).
    pub adaptive_policy: bool,
    /// H3: Prefer alt cliques that increase GF(2) out-of-hull count and never expel out-of-hull words.
    pub prefer_escape: bool,
    /// Optional original Brouwer seed used to define the reference GF(2) affine hull (when chained).
    pub orig_hull_seed: Option<Vec<u32>>,
    /// M7: Decay window (in global holes) for rattled shell words so lock doesn't grow monotonically.
    pub shell_decay: u64,
    /// Reservoir max_k for co-conflict ghost cluster sampling (default 8 when surgical=true).
    pub res_k: usize,
    /// Controlled Dip max temporary drop Delta in {0, 1, 2, 3}. 0 = disabled.
    pub dip_max: usize,
    /// Holes without core drift before firing a Controlled Dip on an island.
    pub dip_stall: u64,
    /// Max re-augmentation holes at M - Delta before resetting a dipped island.
    pub dip_recover_budget: u64,
    /// A1: holes generated per island step and scanned in one batched GPU launch (1..=32).
    /// 1 = the original single-hole path (unchanged code path, single-hole scan kernel).
    pub batch_holes: usize,
    /// Overlap host work (hole selection, dispatch) with the batched GPU scan of the previous
    /// batch (`--scan-pipeline on`, default). `off` = launch + wait per batch (pre-pipeline order).
    pub scan_pipeline: bool,
    /// With `prefer_escape`: percent of island steps (0..=100) on which in-hull replacements are
    /// allowed (escape filter lifted for that step); 0 = strict prefer-escape (default).
    pub escape_relax_pct: u32,
    /// Periodic heartbeat interval in seconds (default 60; 0 disables periodic lines).
    pub report_sec: u64,
    /// Optional path to write atomic self-verifying checkpoints.
    pub checkpoint_path: Option<PathBuf>,
    /// Periodic checkpoint interval in seconds (default 300; 0 disables timer saves).
    pub checkpoint_sec: u64,
    /// Optional path to resume from a previously saved atomic checkpoint.
    pub resume_path: Option<PathBuf>,
    /// Optional run directory for structured cwc-dash JSONL/JSON telemetry.
    pub run_dir: Option<PathBuf>,
    /// Structured timeseries emission interval in seconds (default 5; 0 disables periodic rows).
    pub metrics_sec: u64,
    /// Provenance metadata for meta.json.
    pub seed_path: String,
    pub seed_sha256: String,
    pub argv: Vec<String>,
}

#[derive(Default)]
pub struct DrSummary {
    pub total_holes: u64,
    pub overflow_holes: u64,
    pub too_large_holes: u64,
    pub scan_regrows: u64,
    pub overflow_skip_pct: f64,
    pub too_large_skip_pct: f64,
    pub timeout_pct: f64,
    pub valid_run: bool,
    pub bbmc_timeouts: u64,
    pub novel_k_moves: u64,
    pub escape_accepts: u64,
    pub escape_rejects_in_hull: u64,
    /// `--escape-relax`: island steps on which the prefer-escape filter was lifted.
    pub escape_relaxed_steps: u64,
    pub rejected_cycle_moves: u64,
    pub upgrades: u64,
    pub dip_entries: u64,
    pub dip_recoveries: u64,
    pub start_size: usize,
    pub best_size: usize,
    pub init_core_size: usize,
    pub max_seed_drift: usize,
    pub max_core_drift_valid: usize,
    pub max_core_drift_any: usize,
    pub max_out_of_hull_valid: usize,
    pub max_out_of_hull_any: usize,
    pub final_mean_drift: f64,
    pub final_stats: Option<CodeStructureStats>,
    pub unique_states_visited: usize,
    pub elapsed_sec: f64,
    pub gpu_ms_samples: Vec<f32>,
    pub cpu_ms_samples: Vec<f64>,
    pub cand_sizes: Vec<u32>,
    pub record_paths: Vec<PathBuf>,
    pub final_best_path: Option<PathBuf>,
}

struct IslandState {
    code: Vec<u32>,
    busy: bool,
    step: u64,
    core_stall: u64,
    dip_budget_left: u64,
    best_core_drift_seen: usize,
    /// M7: Out-of-hull count before entering a Controlled Dip (prevents silent hull regression on recovery).
    pre_dip_ooh: usize,
}

struct SharedPool {
    islands: Vec<IslandState>,
    visited: HashSet<u64>,
    seed_set: HashSet<u32>,
    core_set: HashSet<u32>,
    hull: AffineHullF2,
    /// M7: Decaying shell lock (`word -> expiry global_step`) instead of ever-growing HashSet.
    rattled_until: HashMap<u32, u64>,
    global_step: u64,
    best_size: usize,
    best_code: Vec<u32>,
    /// Best valid code at size `best_size` (prioritizes out_of_hull when prefer_escape=true).
    best_drifted_code: Vec<u32>,
    best_drifted_key: (usize, u64, usize), // (out_of_hull, non_mod4_or_0, core_drift)
    summary: DrSummary,
    stop: bool,
    /// Per-DestroyKind policy telemetry (tries, novel_hits, escape_hits).
    policy_tries: [u64; 7],
    policy_hits: [u64; 7],
    policy_escape_hits: [u64; 7],
    /// Pending milestone events drained by the producer thread into events.jsonl.
    pending_events: Vec<(String, String, String)>,
}

struct WorkItem {
    island: usize,
    kind: DestroyKind,
    rem_code: Vec<u32>,
    hole_words: Vec<u32>,
    candidates: Vec<u32>,
    gpu_ms: f32,
    is_dip_attempt: bool,
    dip_ban_words: Vec<u32>,
    /// A1 batched D&R: (shared batch context, slot of this hole). None = single-hole path.
    batch: Option<(Arc<BatchCtx>, usize)>,
}

/// One alternative k-clique of a batched hole, pre-scored by the worker outside the pool lock.
struct AltCand {
    alt_idx: usize,
    novelty: usize,
    new_ooh: usize,
    hash: u64,
}

/// BBMC outcome of one hole of an A1 batch.
struct HoleOutcome {
    kind: DestroyKind,
    rem_code: Vec<u32>,
    hole_words: Vec<u32>,
    n_cands: u32,
    res: CliqueResult,
    upgrade_ooh: usize,
    alts: Vec<AltCand>,
}

/// Shared state of one A1 batch (all holes come from the same island code). The worker that
/// completes the last hole applies the batch to the pool and releases the island.
/// An A1 batch whose GPU scan is in flight (scan pipeline).
struct InFlightBatch {
    pend: crate::gpu::PendingBatch,
    island: usize,
    code: Vec<u32>,
    holes: Vec<Vec<usize>>,
    kinds: Vec<DestroyKind>,
}

/// A batch whose scan has completed (`finish_inflight`).
struct DoneBatch {
    island: usize,
    code: Vec<u32>,
    holes: Vec<Vec<usize>>,
    kinds: Vec<DestroyKind>,
    scan: crate::gpu::BatchScanResult,
    regrew: u32,
}

/// Wait for an in-flight batch (with H4 output regrowth on overflow).
fn finish_inflight(scanner: &mut GpuScanner, f: InFlightBatch, max_scan_cap: u32) -> Result<DoneBatch, String> {
    let InFlightBatch { pend, island, code, holes, kinds } = f;
    let (scan, regrew) = scanner.scan_batch_finish_regrow(pend, &code, &holes, max_scan_cap)?;
    Ok(DoneBatch { island, code, holes, kinds, scan, regrew })
}

/// Turn a finished batched scan into BBMC work items and send them to the worker pool.
/// Returns `true` if the worker channel is closed (producer must stop).
fn dispatch_batch(
    d: DoneBatch,
    max_bbmc_cands: usize,
    shared: &(Mutex<SharedPool>, Condvar),
    tx: &std::sync::mpsc::SyncSender<WorkItem>,
) -> bool {
    let DoneBatch { island: isl_idx, code: code_snap, holes, kinds, mut scan, regrew } = d;
    let nh = holes.len();
    let per_hole_ms = scan.kernel_ms / nh as f32;
    let mut items: Vec<WorkItem> = Vec::with_capacity(nh);
    {
        let (lock, cv) = shared;
        let mut pool = lock.lock().unwrap();
        pool.summary.scan_regrows += regrew as u64;
        if scan.overflowed {
            pool.summary.overflow_holes += nh as u64;
            for _ in 0..nh {
                pool.summary.gpu_ms_samples.push(per_hole_ms);
            }
        } else {
            for (h, hole_idx) in holes.iter().enumerate() {
                let cands = std::mem::take(&mut scan.per_hole[h]);
                // N1: hard BBMC candidate cap before any O(|V|^2) allocation.
                if cands.len() > max_bbmc_cands {
                    pool.summary.too_large_holes += 1;
                    pool.summary.gpu_ms_samples.push(per_hole_ms);
                    pool.summary.cand_sizes.push(cands.len() as u32);
                    continue;
                }
                let mut is_hole = vec![false; code_snap.len()];
                for &hi in hole_idx {
                    is_hole[hi] = true;
                }
                let mut rem_code = Vec::with_capacity(code_snap.len() - hole_idx.len());
                let mut hole_words = Vec::with_capacity(hole_idx.len());
                for (i, &w) in code_snap.iter().enumerate() {
                    if is_hole[i] {
                        hole_words.push(w);
                    } else {
                        rem_code.push(w);
                    }
                }
                items.push(WorkItem {
                    island: isl_idx,
                    kind: kinds[h],
                    rem_code,
                    hole_words,
                    candidates: cands,
                    gpu_ms: per_hole_ms,
                    is_dip_attempt: false,
                    dip_ban_words: Vec::new(),
                    batch: None,
                });
            }
        }
        if items.is_empty() {
            pool.islands[isl_idx].busy = false;
            cv.notify_one();
            return false;
        }
    }
    let bctx = Arc::new(BatchCtx {
        island: isl_idx,
        gpu_ms_per_hole: per_hole_ms,
        remaining: AtomicUsize::new(items.len()),
        outcomes: Mutex::new((0..items.len()).map(|_| None).collect()),
    });
    for (slot, mut it) in items.into_iter().enumerate() {
        it.batch = Some((Arc::clone(&bctx), slot));
        if tx.send(it).is_err() {
            return true;
        }
    }
    false
}

struct BatchCtx {
    island: usize,
    gpu_ms_per_hole: f32,
    remaining: AtomicUsize,
    outcomes: Mutex<Vec<Option<HoleOutcome>>>,
}

/// Worker-side constants needed to apply D&R moves to the shared pool.
struct ApplyCtx {
    params: CwcParams,
    prefer_escape: bool,
    escape_relax_pct: u32,
    shell_decay: u64,
    records_dir: PathBuf,
    label: String,
}

/// Apply a strict size upgrade (`rem_code` + `up_clique`) to `island`, including record emission
/// and M7 post-dip escape rules. Returns false when the move is rejected by --prefer-escape.
/// Shared verbatim by the single-hole (legacy) and batched (A1) D&R paths.
fn apply_upgrade(
    pool: &mut SharedPool,
    ctx: &ApplyCtx,
    island: usize,
    rem_code: &[u32],
    up_clique: &[u32],
) -> bool {
    let params = ctx.params;
    let prefer_escape = ctx.prefer_escape;
    let records_dir = &ctx.records_dir;
    let label = &ctx.label;
    let mut new_code = rem_code.to_vec();
    new_code.extend_from_slice(up_clique);
    new_code.sort_unstable();
    if let Err(e) = verify_code(params, &new_code) {
        eprintln!("BUG: invalid upgrade code produced: {e}");
        std::process::exit(3);
    }
    let h = canonical_code_hash(&new_code);
    let drift = seed_drift(&new_code, &pool.seed_set);
    let cdrift = core_drift(&new_code, &pool.core_set);
    let ooh = pool.hull.out_of_hull_count(&new_code);
    if cdrift > pool.summary.max_core_drift_any {
        pool.summary.max_core_drift_any = cdrift;
    }
    if ooh > pool.summary.max_out_of_hull_any {
        pool.summary.max_out_of_hull_any = ooh;
    }
    let new_sz = new_code.len();
    let was_dipped = pool.islands[island].code.len() < pool.best_size;
    let pre_dip_ooh = pool.islands[island].pre_dip_ooh;
    // M7: Under --prefer-escape, reject a post-dip recovery to best_size if it
    // silently drops out_of_hull below the island's pre-dip level (never block M+1!).
    let rec_escape_ok = !prefer_escape
        || !was_dipped
        || new_sz > pool.best_size
        || (new_sz == pool.best_size && ooh >= pre_dip_ooh)
        || (new_sz < pool.best_size && ooh >= pre_dip_ooh);
    if rec_escape_ok {
        pool.visited.insert(h);
        pool.islands[island].code = new_code.clone();
        pool.islands[island].step += 1;
        if new_sz >= pool.best_size {
            if was_dipped {
                pool.summary.dip_recoveries += 1;
                pool.islands[island].dip_budget_left = 0;
                pool.islands[island].pre_dip_ooh = ooh;
            }
            if drift > pool.summary.max_seed_drift {
                pool.summary.max_seed_drift = drift;
            }
            if cdrift > pool.summary.max_core_drift_valid {
                pool.summary.max_core_drift_valid = cdrift;
            }
            if ooh > pool.summary.max_out_of_hull_valid {
                pool.summary.max_out_of_hull_valid = ooh;
                let nm4 = analyze_structure(&new_code, &pool.hull).non_mod4_pairs;
                emit_hull_escape(new_code.len(), ooh, nm4, drift);
                pool.pending_events.push((
                    "HULL_ESCAPE".into(),
                    format!("D&R upgrade valid M={} out_of_hull={ooh} non_mod4={nm4} drift={drift}", new_code.len()),
                    format!("\"m\":{},\"out_of_hull\":{ooh},\"non_mod4\":{nm4},\"drift\":{drift}", new_code.len()),
                ));
            }
            let cand_key = if prefer_escape {
                (ooh, 0u64, cdrift)
            } else {
                (0usize, 0u64, cdrift)
            };
            if new_sz == pool.best_size && cand_key > pool.best_drifted_key {
                pool.best_drifted_key = cand_key;
                pool.best_drifted_code = new_code.clone();
            }
        } else if was_dipped {
            pool.islands[island].dip_budget_left += 100;
        }

        if new_sz > pool.best_size {
            pool.summary.upgrades += 1;
            pool.best_size = new_sz;
            pool.best_code = new_code.clone();
            pool.best_drifted_code = new_code.clone();
            pool.best_drifted_key = if prefer_escape {
                (ooh, 0u64, cdrift)
            } else {
                (0usize, 0u64, cdrift)
            };
            let fname = format!("{label}_M{new_sz}_{h:016x}.hex");
            let rec_path = records_dir.join(fname);
            if let Err(e) = save_canonical_hex(&rec_path, params, &new_code) {
                eprintln!("ERROR: failed to save record {}: {e}", rec_path.display());
            } else {
                let base_m = pool.summary.start_size;
                emit_new_record(new_sz, base_m, &rec_path);
                pool.pending_events.push((
                    "NEW_RECORD".into(),
                    format!("D&R record M={new_sz} saved to {}", rec_path.display()),
                    format!("\"m\":{new_sz},\"base_m\":{base_m}"),
                ));
                pool.summary.record_paths.push(rec_path);
            }
            for isl in &mut pool.islands {
                if !isl.busy && isl.code.len() < new_sz {
                    isl.code = new_code.clone();
                    isl.dip_budget_left = 0;
                    isl.pre_dip_ooh = ooh;
                }
            }
        }
        true
    } else {
        pool.summary.escape_rejects_in_hull += 1;
        false
    }
}

/// Try to apply one k<->k macro-flip (`rem_code` + `clq`) to `island`. Returns None when the
/// resulting state was already visited (cycle), otherwise Some(core/escape progress). With
/// `credit_policy` the per-policy novel/escape hit counters are credited here (single-hole
/// path); the batched path credits every hole of the batch separately.
/// Shared verbatim by the single-hole (legacy) and batched (A1) D&R paths.
#[allow(clippy::too_many_arguments)]
fn apply_alt_move(
    pool: &mut SharedPool,
    ctx: &ApplyCtx,
    island: usize,
    rem_code: &[u32],
    hole_words: &[u32],
    clq: &[u32],
    kind: DestroyKind,
    cur_ooh: usize,
    gstep: u64,
    credit_policy: bool,
) -> Option<bool> {
    let params = ctx.params;
    let prefer_escape = ctx.prefer_escape;
    let shell_decay = ctx.shell_decay;
    let mut progress = false;
    let mut new_code = rem_code.to_vec();
    new_code.extend_from_slice(clq);
    new_code.sort_unstable();
    let h = canonical_code_hash(&new_code);
    if pool.visited.contains(&h) {
        pool.summary.rejected_cycle_moves += 1;
        return None;
    }
    if let Err(e) = verify_code(params, &new_code) {
        eprintln!("BUG: invalid k<->k macro-flip produced: {e}");
        std::process::exit(3);
    }
    pool.visited.insert(h);
    // M7: Record dropped words with decaying expiry instead of permanent lock!
    let clq_set: HashSet<u32> = clq.iter().copied().collect();
    for &hw in hole_words {
        if !clq_set.contains(&hw) {
            pool.rattled_until.insert(hw, gstep + shell_decay);
        }
    }
    if gstep % 64 == 0 {
        pool.rattled_until.retain(|_, exp| *exp > gstep);
    }
    let drift = seed_drift(&new_code, &pool.seed_set);
    let cdrift = core_drift(&new_code, &pool.core_set);
    let ooh = pool.hull.out_of_hull_count(&new_code);
    if cdrift > pool.summary.max_core_drift_any {
        pool.summary.max_core_drift_any = cdrift;
    }
    if ooh > pool.summary.max_out_of_hull_any {
        pool.summary.max_out_of_hull_any = ooh;
    }
    if ooh > cur_ooh {
        pool.summary.escape_accepts += 1;
        if credit_policy {
            pool.policy_escape_hits[kind.index()] += 1;
        }
    }
    if new_code.len() >= pool.best_size {
        if drift > pool.summary.max_seed_drift {
            pool.summary.max_seed_drift = drift;
        }
        if cdrift > pool.summary.max_core_drift_valid {
            pool.summary.max_core_drift_valid = cdrift;
        }
        if ooh > pool.summary.max_out_of_hull_valid {
            pool.summary.max_out_of_hull_valid = ooh;
            let nm4 = analyze_structure(&new_code, &pool.hull).non_mod4_pairs;
            emit_hull_escape(new_code.len(), ooh, nm4, drift);
            pool.pending_events.push((
                "HULL_ESCAPE".into(),
                format!("D&R macro-flip valid M={} out_of_hull={ooh} non_mod4={nm4} drift={drift}", new_code.len()),
                format!("\"m\":{},\"out_of_hull\":{ooh},\"non_mod4\":{nm4},\"drift\":{drift}", new_code.len()),
            ));
        }
        let cand_key = if prefer_escape {
            (ooh, 0u64, cdrift)
        } else {
            (0usize, 0u64, cdrift)
        };
        if new_code.len() == pool.best_size && cand_key > pool.best_drifted_key {
            pool.best_drifted_key = cand_key;
            pool.best_drifted_code = new_code.clone();
        }
    }
    if ooh > cur_ooh || cdrift > pool.islands[island].best_core_drift_seen {
        pool.islands[island].best_core_drift_seen =
            pool.islands[island].best_core_drift_seen.max(cdrift);
        pool.islands[island].core_stall = 0;
        progress = true;
    }
    pool.islands[island].code = new_code;
    pool.islands[island].step += 1;
    pool.summary.novel_k_moves += 1;
    if credit_policy {
        pool.policy_hits[kind.index()] += 1;
    }
    Some(progress)
}

/// A1: apply a completed batch of holes from one island.
/// - Accounting is per hole (total/too_large holes, policy tries, GPU/CPU/candidate samples,
///   BBMC timeouts, global_step), and every hole is credited its own policy hit / escape hit when
///   it produced at least one novel, escape-admissible alternative, so the adaptive-policy yields
///   and its exploration floor stay per-hole statistics.
/// - Move selection: a strict size upgrade wins (highest out-of-hull first, M7 rules applied by
///   `apply_upgrade`); otherwise the best novel replacement across the batch (prefer-escape:
///   highest out-of-hull then novelty; else novelty with the top 4 shuffled, as in the
///   single-hole path) is applied through `apply_alt_move`.
/// - Stall / dip-recovery budgets advance by the number of completed holes.
fn apply_batch(
    pool: &mut SharedPool,
    ctx: &ApplyCtx,
    island: usize,
    gpu_ms_per_hole: f32,
    outs: &[HoleOutcome],
    rng: &mut Rng,
) {
    let prefer_escape = ctx.prefer_escape;
    let cur_ooh = pool.hull.out_of_hull_count(&pool.islands[island].code);
    let mut n_done = 0u64;
    let mut live: Vec<usize> = Vec::with_capacity(outs.len());
    for (oi, o) in outs.iter().enumerate() {
        if o.res.skipped_too_large {
            pool.summary.too_large_holes += 1;
            pool.summary.gpu_ms_samples.push(gpu_ms_per_hole);
            continue;
        }
        n_done += 1;
        live.push(oi);
        pool.global_step += 1;
        pool.summary.total_holes += 1;
        pool.policy_tries[o.kind.index()] += 1;
        pool.summary.gpu_ms_samples.push(gpu_ms_per_hole);
        pool.summary.cpu_ms_samples.push(o.res.elapsed_ms);
        pool.summary.cand_sizes.push(o.n_cands);
        if o.res.timed_out {
            pool.summary.bbmc_timeouts += 1;
        }
        let mut hit = false;
        let mut esc = false;
        for a in &o.alts {
            if (prefer_escape && a.new_ooh < cur_ooh) || pool.visited.contains(&a.hash) {
                continue;
            }
            hit = true;
            if a.new_ooh > cur_ooh {
                esc = true;
                break;
            }
        }
        if hit {
            pool.policy_hits[o.kind.index()] += 1;
        }
        if esc {
            pool.policy_escape_hits[o.kind.index()] += 1;
        }
    }
    if n_done == 0 {
        return;
    }

    // 1. Strict size upgrades first.
    let mut ups: Vec<usize> = live.iter().copied().filter(|&oi| outs[oi].res.upgrade.is_some()).collect();
    ups.sort_by_key(|&oi| std::cmp::Reverse(outs[oi].upgrade_ooh));
    let mut upgraded = false;
    for &oi in &ups {
        let o = &outs[oi];
        if apply_upgrade(pool, ctx, island, &o.rem_code, o.res.upgrade.as_deref().unwrap_or(&[])) {
            upgraded = true;
            break;
        }
    }

    // 2. Otherwise the best novel k<->k replacement across the batch. `--escape-relax`: on a
    //    random share of steps the prefer-escape filter is lifted (the RNG is only drawn when the
    //    option is on, so the default path is unchanged).
    let relax = prefer_escape && ctx.escape_relax_pct > 0 && (rng.below(100) as u32) < ctx.escape_relax_pct;
    if relax {
        pool.summary.escape_relaxed_steps += 1;
    }
    let prefer_escape = prefer_escape && !relax;
    let mut progress = false;
    if !upgraded {
        let mut cands: Vec<(usize, usize, usize, usize)> = Vec::new(); // (new_ooh, novelty, outcome, alt)
        for &oi in &live {
            for a in &outs[oi].alts {
                if prefer_escape && a.new_ooh < cur_ooh {
                    pool.summary.escape_rejects_in_hull += 1;
                    continue;
                }
                cands.push((a.new_ooh, a.novelty, oi, a.alt_idx));
            }
        }
        if prefer_escape {
            cands.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| b.1.cmp(&a.1)));
        } else {
            cands.sort_by(|a, b| b.1.cmp(&a.1));
            if cands.len() > 1 {
                let top = cands.len().min(4);
                rng.shuffle(&mut cands[..top]);
            }
        }
        let gstep = pool.global_step;
        for &(_, _, oi, ai) in &cands {
            let o = &outs[oi];
            let clq = &o.res.alt_cliques[ai].1;
            if let Some(p) = apply_alt_move(
                pool, ctx, island, &o.rem_code, &o.hole_words, clq, o.kind, cur_ooh, gstep, false,
            ) {
                progress = p;
                break;
            }
        }
        if !progress {
            pool.islands[island].core_stall += n_done;
        }
    }

    // 3. Dipped-island recovery budget (counted in holes, as in the single-hole path).
    let best_sz = pool.best_size;
    if pool.islands[island].code.len() < best_sz {
        if pool.islands[island].dip_budget_left > n_done {
            pool.islands[island].dip_budget_left -= n_done;
        } else {
            let fallback = pool.best_drifted_code.clone();
            let fb_cd = core_drift(&fallback, &pool.core_set);
            let fb_ooh = pool.hull.out_of_hull_count(&fallback);
            pool.islands[island].code = fallback;
            pool.islands[island].dip_budget_left = 0;
            pool.islands[island].core_stall = 0;
            pool.islands[island].best_core_drift_seen = fb_cd;
            pool.islands[island].pre_dip_ooh = fb_ooh;
        }
    }
}

#[inline]
fn core_drift(code: &[u32], core_set: &HashSet<u32>) -> usize {
    let present = code.iter().filter(|w| core_set.contains(w)).count();
    core_set.len().saturating_sub(present)
}

pub fn percentile_f32(vals: &[f32], q: f64) -> f64 {
    if vals.is_empty() {
        return 0.0;
    }
    let mut s = vals.to_vec();
    s.sort_unstable_by(|a, b| a.total_cmp(b));
    let idx = (((s.len() - 1) as f64) * q.clamp(0.0, 1.0)).round() as usize;
    s[idx] as f64
}

pub fn percentile_f64(vals: &[f64], q: f64) -> f64 {
    if vals.is_empty() {
        return 0.0;
    }
    let mut s = vals.to_vec();
    s.sort_unstable_by(|a, b| a.total_cmp(b));
    let idx = (((s.len() - 1) as f64) * q.clamp(0.0, 1.0)).round() as usize;
    s[idx] as f64
}

pub fn percentile_u32(vals: &[u32], q: f64) -> u32 {
    if vals.is_empty() {
        return 0;
    }
    let mut s = vals.to_vec();
    s.sort_unstable();
    let idx = (((s.len() - 1) as f64) * q.clamp(0.0, 1.0)).round() as usize;
    s[idx]
}

#[cfg(not(feature = "gpu"))]
pub fn run_dr_benchmark(_start_code: &[u32], _cfg: &DrConfig) -> Result<DrSummary, String> {
    Err("cwc was built without the `gpu` feature; rebuild with default features (CUDA) for this command".to_string())
}

#[cfg(feature = "gpu")]
pub fn run_dr_benchmark(start_code: &[u32], cfg: &DrConfig) -> Result<DrSummary, String> {
    verify_code(cfg.params, start_code)?;
    std::fs::create_dir_all(&cfg.out_dir)
        .map_err(|e| format!("{}: {e}", cfg.out_dir.display()))?;
    std::fs::create_dir_all(&cfg.records_dir)
        .map_err(|e| format!("{}: {e}", cfg.records_dir.display()))?;

    let mut scanner = GpuScanner::new(cfg.params, cfg.max_cands)?;
    let hull_ref = cfg.orig_hull_seed.as_deref().unwrap_or(start_code);
    let hull = AffineHullF2::from_seed(hull_ref);
    // L-4: for odd w every codeword lies in the odd-parity coset, so a hull of dim >= n-1 makes
    // out_of_hull identically 0: escape preferences/metrics cannot discriminate anything.
    let hull_is_full = hull.dim >= (cfg.params.n as usize).saturating_sub(1);
    if hull_is_full {
        eprintln!(
            "WARNING: reference GF(2) affine hull has dim {} >= n-1 = {}; out_of_hull is identically 0, so escape metrics are vacuous{}",
            hull.dim,
            cfg.params.n - 1,
            if cfg.prefer_escape { " and --prefer-escape is disabled" } else { "" }
        );
    }
    let seed_set: HashSet<u32> = hull_ref.iter().copied().collect();
    let start_hash = canonical_code_hash(start_code);
    let orig_seed_hash = canonical_code_hash(hull_ref);

    let loaded_ckpt: Option<DrCheckpoint> = if let Some(ref rpath) = cfg.resume_path {
        let ck = DrCheckpoint::load_verified(rpath, cfg.params, start_code.len(), orig_seed_hash)?;
        for (ii, isl) in ck.islands.iter().enumerate() {
            verify_code(cfg.params, &isl.code)
                .map_err(|e| format!("corrupt island {ii} in checkpoint {}: {e}", rpath.display()))?;
        }
        verify_code(cfg.params, &ck.best_code)?;
        verify_code(cfg.params, &ck.best_drifted_code)?;
        eprintln!(
            "RESUMED D&R from {}: prev_elapsed={:.1}s holes={} best_M={} hull_out={} states={} islands={}",
            rpath.display(),
            ck.elapsed_sec,
            fmt_commas(ck.total_holes),
            ck.best_size,
            ck.max_out_of_hull_valid,
            fmt_commas(ck.visited.len() as u64),
            ck.islands.len(),
        );
        Some(ck)
    } else {
        None
    };

    // H4: Build initial R_{<=res_k}(C) reservoir with strict overflow check & regrowth!
    let res_init_code: &[u32] = loaded_ckpt
        .as_ref()
        .map_or(start_code, |c| c.best_drifted_code.as_slice());
    let mut res_guide: Option<ReservoirGuide> = None;
    // Code the current `res_guide` was built from: the guide is a pure function of this code, so a
    // periodic refresh on an unchanged best code is skipped (identical guide, no GPU rebuild).
    let mut res_guide_code: Vec<u32> = Vec::new();
    let mut init_shell: HashSet<u32> = HashSet::new();
    if cfg.surgical && cfg.res_k > 0 {
        let res = scanner.build_reservoir_checked(res_init_code, cfg.res_k, 1_500_000, 4_000_000)?;
        let guide = ReservoirGuide::from_reservoir(res_init_code, &res);
        init_shell = guide.shell_words.clone();
        eprintln!(
            "  Surgical reservoir R_<={}(C): {} external ghosts ({:.1} ms, ovf={}), initial c=1 shell={} words, GF(2) hull_dim={} (start_ooh={})",
            cfg.res_k,
            guide.ghost_words.len(),
            res.kernel_ms,
            res.overflowed,
            init_shell.len(),
            hull.dim,
            hull.out_of_hull_count(res_init_code)
        );
        res_guide = Some(guide);
        res_guide_code = res_init_code.to_vec();
    }

    let core_set_fresh: HashSet<u32> = seed_set.difference(&init_shell).copied().collect();
    let start_ooh = hull.out_of_hull_count(start_code);
    let start_cdrift = core_drift(start_code, &core_set_fresh);

    let (
        core_set,
        init_holes_since_res_refresh,
        islands,
        visited,
        rattled_until,
        global_step,
        best_size,
        best_code,
        best_drifted_code,
        best_drifted_key,
        init_summary,
        prev_elapsed_sec,
        init_gpu_total_ms,
        init_rng,
    ) = if let Some(ck) = loaded_ckpt {
        // N5: Restore the EXACT saved core_set reference and reservoir refresh counter!
        let restored_core: HashSet<u32> = ck.core_set.into_iter().collect();
        let restored_core_size = restored_core.len();
        let mut isls: Vec<IslandState> = ck
            .islands
            .into_iter()
            .map(|ic| IslandState {
                code: ic.code,
                busy: false,
                step: ic.step,
                core_stall: ic.core_stall,
                dip_budget_left: ic.dip_budget_left,
                best_core_drift_seen: ic.best_core_drift_seen,
                pre_dip_ooh: ic.pre_dip_ooh,
            })
            .collect();
        if isls.is_empty() {
            return Err("D&R checkpoint has 0 islands".into());
        }
        while isls.len() < cfg.islands {
            let clone_src = isls[isls.len() % isls.len().max(1)].code.clone();
            isls.push(IslandState {
                code: clone_src,
                busy: false,
                step: 0,
                core_stall: 0,
                dip_budget_left: 0,
                best_core_drift_seen: 0,
                pre_dip_ooh: 0,
            });
        }
        let mut vis: HashSet<u64> = ck.visited.into_iter().collect();
        vis.insert(start_hash);
        let rat: HashMap<u32, u64> = ck.rattled_until.into_iter().collect();
        let mut sm = DrSummary::default();
        sm.start_size = ck.start_size;
        sm.best_size = ck.best_size;
        sm.init_core_size = restored_core_size;
        sm.total_holes = ck.total_holes;
        sm.overflow_holes = ck.overflow_holes;
        sm.too_large_holes = ck.too_large_holes;
        sm.scan_regrows = ck.scan_regrows;
        sm.bbmc_timeouts = ck.bbmc_timeouts;
        sm.novel_k_moves = ck.novel_k_moves;
        sm.escape_accepts = ck.escape_accepts;
        sm.escape_rejects_in_hull = ck.escape_rejects_in_hull;
        sm.rejected_cycle_moves = ck.rejected_cycle_moves;
        sm.upgrades = ck.upgrades;
        sm.dip_entries = ck.dip_entries;
        sm.dip_recoveries = ck.dip_recoveries;
        sm.max_seed_drift = ck.max_seed_drift;
        sm.max_core_drift_valid = ck.max_core_drift_valid;
        sm.max_core_drift_any = ck.max_core_drift_any;
        sm.max_out_of_hull_valid = ck.max_out_of_hull_valid;
        sm.max_out_of_hull_any = ck.max_out_of_hull_any;
        (
            restored_core,
            ck.holes_since_res_refresh,
            isls,
            vis,
            rat,
            ck.global_step,
            ck.best_size,
            ck.best_code,
            ck.best_drifted_code,
            ck.best_drifted_key,
            sm,
            ck.elapsed_sec,
            ck.gpu_busy_ms,
            Rng::from_state(ck.host_rng_state),
        )
    } else {
        let init_core_size = core_set_fresh.len();
        let mut vis = HashSet::with_capacity(65_536);
        vis.insert(start_hash);
        let isls: Vec<IslandState> = (0..cfg.islands)
            .map(|_| IslandState {
                code: start_code.to_vec(),
                busy: false,
                step: 0,
                core_stall: 0,
                dip_budget_left: 0,
                best_core_drift_seen: start_cdrift,
                pre_dip_ooh: start_ooh,
            })
            .collect();
        let mut sm = DrSummary::default();
        sm.start_size = start_code.len();
        sm.best_size = start_code.len();
        sm.init_core_size = init_core_size;
        sm.max_out_of_hull_valid = start_ooh;
        sm.max_out_of_hull_any = start_ooh;
        let mut rat = HashMap::with_capacity(init_shell.len() * 2 + 64);
        let shell_decay = cfg.shell_decay.max(1);
        for w in init_shell {
            rat.insert(w, shell_decay);
        }
        let init_key = if cfg.prefer_escape {
            (start_ooh, 0u64, start_cdrift)
        } else {
            (0usize, 0u64, start_cdrift)
        };
        (
            core_set_fresh,
            0u64,
            isls,
            vis,
            rat,
            0u64,
            start_code.len(),
            start_code.to_vec(),
            start_code.to_vec(),
            init_key,
            sm,
            0.0f64,
            0.0f64,
            Rng::new(cfg.seed),
        )
    };
    let mut last_ckpt_best_size = best_size;
    let mut last_ckpt_ooh = init_summary.max_out_of_hull_valid;

    let shared = Arc::new((
        Mutex::new(SharedPool {
            islands,
            visited,
            seed_set,
            core_set,
            hull,
            rattled_until,
            global_step,
            best_size,
            best_code,
            best_drifted_code,
            best_drifted_key,
            summary: init_summary,
            stop: false,
            policy_tries: [0; 7],
            policy_hits: [0; 7],
            policy_escape_hits: [0; 7],
            pending_events: Vec::new(),
        }),
        Condvar::new(),
    ));

    // Capacity covers every hole an island can have in flight, so the producer never blocks on
    // send (SIGINT latency) even when all islands hold a full A1 batch.
    let batch_holes = cfg.batch_holes.clamp(1, 32);
    let (tx, rx) = std::sync::mpsc::sync_channel::<WorkItem>(
        cfg.workers * 2 + 4 + cfg.islands.max(1) * batch_holes,
    );
    let rx = Arc::new(Mutex::new(rx));
    // N1: Dedicated worker abort flag flipped on BOTH deadline expiry and SIGINT/SIGTERM!
    let worker_abort = Arc::new(AtomicBool::new(false));

    let t0 = Instant::now();
    let deadline = t0 + Duration::from_secs_f64(cfg.seconds);

    let mut handles = Vec::with_capacity(cfg.workers);
    for wid in 0..cfg.workers {
        let rx_c = Arc::clone(&rx);
        let shared_c = Arc::clone(&shared);
        let abort_c = Arc::clone(&worker_abort);
        let params = cfg.params;
        let max_ov = params.max_overlap();
        let max_bbmc_cands = cfg.max_bbmc_cands;
        let node_budget = cfg.bbmc_node_budget;
        let time_ms = cfg.bbmc_time_ms;
        let records_dir = cfg.records_dir.clone();
        let label = cfg.label.clone();
        let dip_max = cfg.dip_max;
        let dip_recover_budget = cfg.dip_recover_budget;
        let prefer_escape = cfg.prefer_escape && !hull_is_full;
        let escape_relax_pct = cfg.escape_relax_pct;
        let shell_decay = cfg.shell_decay.max(1);
        let hull_w = {
            let (lock, _) = &*shared;
            lock.lock().unwrap().hull.clone()
        };

        handles.push(std::thread::spawn(move || {
            let mut rng = Rng::new(0xBEEF_0001 ^ (wid as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15));
            let actx = ApplyCtx {
                params,
                prefer_escape,
                escape_relax_pct,
                shell_decay,
                records_dir: records_dir.clone(),
                label: label.clone(),
            };
            loop {
                if stop_requested() || abort_c.load(Ordering::Relaxed) {
                    break;
                }
                let item = {
                    let guard = rx_c.lock().unwrap();
                    match guard.recv() {
                        Ok(it) => it,
                        Err(_) => break,
                    }
                };
                // N1: Abort immediately on dequeue if SIGINT or session deadline fired!
                if stop_requested() || abort_c.load(Ordering::Relaxed) {
                    let (lock, cv) = &*shared_c;
                    let mut pool = lock.lock().unwrap();
                    pool.islands[item.island].busy = false;
                    cv.notify_one();
                    break;
                }

                // Controlled Dip path: ban selected rigid core words from candidates and search
                // for the largest clique in [k - dip_max ..= k + 1] that evicts those core words!
                if item.is_dip_attempt && dip_max > 0 {
                    let ban_set: HashSet<u32> = item.dip_ban_words.iter().copied().collect();
                    let filt_cands: Vec<u32> = item
                        .candidates
                        .iter()
                        .copied()
                        .filter(|w| !ban_set.contains(w))
                        .collect();
                    let k = item.hole_words.len();
                    let mut chosen_clq: Option<Vec<u32>> = None;
                    let mut tot_ms = 0.0f64;
                    let mut any_to = false;
                    let mut any_too_large = false;

                    // Try target = k (no dip needed -> instant core melt!) down to k - dip_max.
                    for delta in 0..=dip_max {
                        if stop_requested() || abort_c.load(Ordering::Relaxed) {
                            any_to = true;
                            break;
                        }
                        let need = k.saturating_sub(delta);
                        if need == 0 || filt_cands.len() < need {
                            break;
                        }
                        let dummy = vec![0u32; need];
                        let r = solve_hole_repair_budgeted(
                            &filt_cands,
                            max_ov,
                            &dummy,
                            4,
                            node_budget / 2,
                            (time_ms / 2).max(10),
                            max_bbmc_cands,
                            Some(if stop_requested() { stop_flag() } else { &abort_c }),
                        );
                        tot_ms += r.elapsed_ms;
                        if r.skipped_too_large {
                            any_too_large = true;
                            break;
                        }
                        any_to |= r.timed_out;
                        if let Some(up) = r.upgrade {
                            chosen_clq = Some(up);
                            break;
                        }
                        if let Some((_, alt)) = r.alt_cliques.into_iter().next() {
                            chosen_clq = Some(alt);
                            break;
                        }
                        if r.timed_out {
                            break;
                        }
                    }

                    let (lock, cv) = &*shared_c;
                    let mut pool = lock.lock().unwrap();
                    if any_too_large {
                        pool.summary.too_large_holes += 1;
                        pool.summary.gpu_ms_samples.push(item.gpu_ms);
                        pool.islands[item.island].busy = false;
                        cv.notify_one();
                        continue;
                    }
                    pool.global_step += 1;
                    pool.summary.total_holes += 1;
                    pool.policy_tries[item.kind.index()] += 1;
                    pool.summary.gpu_ms_samples.push(item.gpu_ms);
                    pool.summary.cpu_ms_samples.push(tot_ms);
                    pool.summary.cand_sizes.push(item.candidates.len() as u32);
                    if any_to {
                        pool.summary.bbmc_timeouts += 1;
                    }

                    if let Some(clq) = chosen_clq {
                        let mut new_code = item.rem_code.clone();
                        new_code.extend_from_slice(&clq);
                        new_code.sort_unstable();
                        if verify_code(params, &new_code).is_ok() {
                            let h = canonical_code_hash(&new_code);
                            let cdrift = core_drift(&new_code, &pool.core_set);
                            let sdrift = seed_drift(&new_code, &pool.seed_set);
                            let ooh = pool.hull.out_of_hull_count(&new_code);
                            let cur_ooh = pool.hull.out_of_hull_count(&pool.islands[item.island].code);
                            let old_cdrift = pool.islands[item.island].best_core_drift_seen;
                            if cdrift > pool.summary.max_core_drift_any {
                                pool.summary.max_core_drift_any = cdrift;
                            }
                            if ooh > pool.summary.max_out_of_hull_any {
                                pool.summary.max_out_of_hull_any = ooh;
                            }
                            if new_code.len() >= pool.best_size {
                                let escape_ok = !prefer_escape || ooh >= cur_ooh || new_code.len() > pool.best_size;
                                if escape_ok && pool.visited.insert(h) {
                                    pool.summary.novel_k_moves += 1;
                                    pool.policy_hits[item.kind.index()] += 1;
                                    if ooh > cur_ooh {
                                        pool.summary.escape_accepts += 1;
                                        pool.policy_escape_hits[item.kind.index()] += 1;
                                    }
                                    if sdrift > pool.summary.max_seed_drift {
                                        pool.summary.max_seed_drift = sdrift;
                                    }
                                    if cdrift > pool.summary.max_core_drift_valid {
                                        pool.summary.max_core_drift_valid = cdrift;
                                    }
                                    if ooh > pool.summary.max_out_of_hull_valid {
                                        pool.summary.max_out_of_hull_valid = ooh;
                                        let nm4 = analyze_structure(&new_code, &pool.hull).non_mod4_pairs;
                                        emit_hull_escape(new_code.len(), ooh, nm4, sdrift);
                                        pool.pending_events.push((
                                            "HULL_ESCAPE".into(),
                                            format!("D&R dip valid M={} out_of_hull={ooh} non_mod4={nm4} drift={sdrift}", new_code.len()),
                                            format!("\"m\":{},\"out_of_hull\":{ooh},\"non_mod4\":{nm4},\"drift\":{sdrift}", new_code.len()),
                                        ));
                                    }
                                    if new_code.len() > pool.best_size {
                                        pool.best_size = new_code.len();
                                        pool.best_code = new_code.clone();
                                        pool.summary.upgrades += 1;
                                        let rpath = records_dir.join(format!(
                                            "{label}_M{}_dipup_{h:016x}.hex",
                                            new_code.len()
                                        ));
                                        if let Err(e) = save_canonical_hex(&rpath, params, &new_code) {
                                            eprintln!("ERROR: failed to save dipup record {}: {e}", rpath.display());
                                        } else {
                                            let base_m = pool.summary.start_size;
                                            emit_new_record(new_code.len(), base_m, &rpath);
                                            pool.pending_events.push((
                                                "NEW_RECORD".into(),
                                                format!("D&R dipup record M={} saved to {}", new_code.len(), rpath.display()),
                                                format!("\"m\":{},\"base_m\":{base_m}", new_code.len()),
                                            ));
                                            pool.summary.record_paths.push(rpath);
                                        }
                                    }
                                    let cand_key = if prefer_escape {
                                        (ooh, 0u64, cdrift)
                                    } else {
                                        (0usize, 0u64, cdrift)
                                    };
                                    if new_code.len() == pool.best_size && cand_key > pool.best_drifted_key {
                                        pool.best_drifted_key = cand_key;
                                        pool.best_drifted_code = new_code.clone();
                                    }
                                    pool.islands[item.island].code = new_code;
                                    pool.islands[item.island].core_stall = 0;
                                    pool.islands[item.island].pre_dip_ooh = ooh;
                                    pool.islands[item.island].best_core_drift_seen =
                                        old_cdrift.max(cdrift);
                                }
                            } else {
                                // M7: Under --prefer-escape, NEVER enter a Controlled Dip that drops
                                // out_of_hull below the island's current out_of_hull!
                                let dip_escape_ok = !prefer_escape || ooh >= cur_ooh;
                                if dip_escape_ok
                                    && (ooh > cur_ooh || cdrift > old_cdrift)
                                    && pool.visited.insert(h)
                                {
                                    pool.summary.dip_entries += 1;
                                    pool.islands[item.island].pre_dip_ooh = cur_ooh;
                                    pool.islands[item.island].code = new_code;
                                    pool.islands[item.island].dip_budget_left = dip_recover_budget;
                                    pool.islands[item.island].core_stall = 0;
                                    pool.islands[item.island].best_core_drift_seen =
                                        old_cdrift.max(cdrift);
                                }
                            }
                        }
                    } else {
                        pool.islands[item.island].core_stall = 0;
                    }
                    pool.islands[item.island].busy = false;
                    cv.notify_one();
                    continue;
                }

                // Standard / Re-Augment Mode A BBMC repair path (N1: budgeted + interruptible)
                let res = solve_hole_repair_budgeted(
                    &item.candidates,
                    max_ov,
                    &item.hole_words,
                    16,
                    node_budget,
                    time_ms,
                    max_bbmc_cands,
                    Some(if stop_requested() { stop_flag() } else { &abort_c }),
                );

                // A1 batched path: pre-score this hole's results outside the pool lock, park them in
                // the batch context; the worker completing the last hole applies the whole batch.
                if let Some((bctx, slot)) = item.batch {
                    let score = |clq: &[u32]| -> (usize, u64) {
                        let mut nc = item.rem_code.clone();
                        nc.extend_from_slice(clq);
                        (hull_w.out_of_hull_count(&nc), canonical_code_hash(&nc))
                    };
                    let upgrade_ooh = res.upgrade.as_deref().map_or(0, |u| score(u).0);
                    let alts: Vec<AltCand> = res
                        .alt_cliques
                        .iter()
                        .enumerate()
                        .map(|(alt_idx, (novelty, clq))| {
                            let (new_ooh, hash) = score(clq);
                            AltCand { alt_idx, novelty: *novelty, new_ooh, hash }
                        })
                        .collect();
                    let outcome = HoleOutcome {
                        kind: item.kind,
                        rem_code: item.rem_code,
                        hole_words: item.hole_words,
                        n_cands: item.candidates.len() as u32,
                        res,
                        upgrade_ooh,
                        alts,
                    };
                    let last = {
                        let mut outs = bctx.outcomes.lock().unwrap();
                        outs[slot] = Some(outcome);
                        bctx.remaining.fetch_sub(1, Ordering::AcqRel) == 1
                    };
                    if last {
                        let outs: Vec<HoleOutcome> =
                            std::mem::take(&mut *bctx.outcomes.lock().unwrap()).into_iter().flatten().collect();
                        let (lock, cv) = &*shared_c;
                        let mut pool = lock.lock().unwrap();
                        apply_batch(&mut pool, &actx, bctx.island, bctx.gpu_ms_per_hole, &outs, &mut rng);
                        pool.islands[bctx.island].busy = false;
                        cv.notify_one();
                    }
                    continue;
                }

                let (lock, cv) = &*shared_c;
                let mut pool = lock.lock().unwrap();
                if res.skipped_too_large {
                    pool.summary.too_large_holes += 1;
                    pool.summary.gpu_ms_samples.push(item.gpu_ms);
                    pool.islands[item.island].busy = false;
                    cv.notify_one();
                    continue;
                }
                pool.global_step += 1;
                pool.summary.total_holes += 1;
                pool.policy_tries[item.kind.index()] += 1;
                pool.summary.gpu_ms_samples.push(item.gpu_ms);
                pool.summary.cpu_ms_samples.push(res.elapsed_ms);
                pool.summary.cand_sizes.push(item.candidates.len() as u32);
                if res.timed_out {
                    pool.summary.bbmc_timeouts += 1;
                }

                if let Some(up_clique) = res.upgrade {
                    apply_upgrade(&mut pool, &actx, item.island, &item.rem_code, &up_clique);
                } else if !res.alt_cliques.is_empty() {
                    // H3: Under --prefer-escape, rank alt cliques by descending GF(2) out-of-hull
                    // count and NEVER accept a move that expels out-of-hull words back into the hull!
                    let cur_ooh = pool.hull.out_of_hull_count(&pool.islands[item.island].code);
                    let rem_ooh = pool.hull.out_of_hull_count(&item.rem_code);
                    let relax = prefer_escape
                        && actx.escape_relax_pct > 0
                        && (rng.below(100) as u32) < actx.escape_relax_pct;
                    if relax {
                        pool.summary.escape_relaxed_steps += 1;
                    }
                    let prefer_escape = prefer_escape && !relax;
                    let mut scored_alts: Vec<(usize, usize, usize)> = res
                        .alt_cliques
                        .iter()
                        .enumerate()
                        .map(|(idx, (nov, clq))| {
                            let clq_ooh = if prefer_escape {
                                pool.hull.out_of_hull_count(clq)
                            } else {
                                0
                            };
                            (rem_ooh + clq_ooh, *nov, idx)
                        })
                        .collect();
                    if prefer_escape {
                        scored_alts.sort_unstable_by(|a, b| b.0.cmp(&a.0).then_with(|| b.1.cmp(&a.1)));
                    } else if scored_alts.len() > 1 {
                        let top = scored_alts.len().min(4);
                        rng.shuffle(&mut scored_alts[..top]);
                    }

                    let mut accepted_progress = false;
                    let gstep = pool.global_step;
                    for &(new_ooh, _, oi) in &scored_alts {
                        if prefer_escape && new_ooh < cur_ooh {
                            pool.summary.escape_rejects_in_hull += 1;
                            continue;
                        }
                        let (_, ref clq) = res.alt_cliques[oi];
                        match apply_alt_move(
                            &mut pool,
                            &actx,
                            item.island,
                            &item.rem_code,
                            &item.hole_words,
                            clq,
                            item.kind,
                            cur_ooh,
                            gstep,
                            true,
                        ) {
                            None => continue,
                            Some(progress) => {
                                accepted_progress |= progress;
                                break;
                            }
                        }
                    }
                    if !accepted_progress {
                        pool.islands[item.island].core_stall += 1;
                    }
                } else {
                    pool.islands[item.island].core_stall += 1;
                }

                // Manage dipped island recovery budget
                let best_sz = pool.best_size;
                if pool.islands[item.island].code.len() < best_sz {
                    if pool.islands[item.island].dip_budget_left > 1 {
                        pool.islands[item.island].dip_budget_left -= 1;
                    } else {
                        let fallback = pool.best_drifted_code.clone();
                        let fb_cd = core_drift(&fallback, &pool.core_set);
                        let fb_ooh = pool.hull.out_of_hull_count(&fallback);
                        pool.islands[item.island].code = fallback;
                        pool.islands[item.island].dip_budget_left = 0;
                        pool.islands[item.island].core_stall = 0;
                        pool.islands[item.island].best_core_drift_seen = fb_cd;
                        pool.islands[item.island].pre_dip_ooh = fb_ooh;
                    }
                }

                pool.islands[item.island].busy = false;
                cv.notify_one();
            }
        }));
    }

    // GPU Producer Loop
    let mut rng = init_rng;
    let kinds_p1 = [
        DestroyKind::Ball,
        DestroyKind::Bridge,
        DestroyKind::Tension,
        DestroyKind::Slice,
    ];
    let kinds_surgical = [
        DestroyKind::CoreCavity,
        DestroyKind::CoreCavity,
        DestroyKind::CoreBall2,
        DestroyKind::ReservoirCluster,
        DestroyKind::ReservoirCluster,
        DestroyKind::Ball,
    ];
    let mut adaptive = AdaptivePolicyTracker::new(
        if cfg.surgical {
            vec![
                DestroyKind::Ball,
                DestroyKind::CoreCavity,
                DestroyKind::CoreBall2,
                DestroyKind::ReservoirCluster,
            ]
        } else {
            kinds_p1.to_vec()
        },
        0.05, // >= 5% exploration floor per policy
    );
    let mut prev_pol_tries = [0u64; 7];
    let mut prev_pol_hits = [0u64; 7];
    let mut prev_pol_esc = [0u64; 7];
    let mut cursor = 0usize;
    let mut hb = HeartbeatTimer::new(cfg.report_sec);
    let mut ckpt_timer = HeartbeatTimer::new(cfg.checkpoint_sec);
    let mut holes_since_res_refresh = init_holes_since_res_refresh;
    let mut gpu_total_ms = init_gpu_total_ms;

    // Optional structured cwc-dash telemetry writer (zero overhead when --run-dir is not set).
    let seed_hull_stats = {
        let (lock, _) = &*shared;
        let pool = lock.lock().unwrap();
        analyze_structure(hull_ref, &pool.hull)
    };
    let seed_dist_json = dist_hist_json(&seed_hull_stats.dist_hist);
    let mut tel = if let Some(ref rdir) = cfg.run_dir {
        let meta = RunMeta {
            run_id: String::new(),
            label: cfg.label.clone(),
            mode: "dr".into(),
            n: cfg.params.n,
            d: cfg.params.d,
            w: cfg.params.w,
            base_record_m: start_code.len(),
            target_m: start_code.len() + 1,
            islands: cfg.islands,
            budget_sec: cfg.seconds,
            seed_path: cfg.seed_path.clone(),
            seed_sha256: cfg.seed_sha256.clone(),
            seed_hash: orig_seed_hash,
            seed_hull_dim: seed_hull_stats.hull_dim,
            seed_linear_rank: seed_hull_stats.linear_rank,
            argv: cfg.argv.clone(),
            started_utc: String::new(),
            resumed_count: 0,
        };
        let mut tw = RunTelemetryWriter::open(rdir, meta, cfg.metrics_sec, cfg.resume_path.is_some())?;
        let (ts, epoch) = utc_now_iso_and_epoch();
        let init_spec = format!(
            "{{\"ts\":\"{ts}\",\"ts_epoch\":{epoch},\"n\":{},\"d\":{},\"w\":{},\"seed_m\":{},\"best_m\":{},\"seed_non_mod4_pairs\":{},\"best_non_mod4_pairs\":{},\"seed_dist_hist\":{seed_dist_json},\"best_dist_hist\":{seed_dist_json},\"islands\":[]}}",
            cfg.params.n,
            cfg.params.d,
            cfg.params.w,
            hull_ref.len(),
            start_code.len(),
            seed_hull_stats.non_mod4_pairs,
            seed_hull_stats.non_mod4_pairs,
        );
        tw.write_spectrum_atomic(&init_spec);
        Some(tw)
    } else {
        None
    };
    let mut prev_tel_wall = t0;
    let mut prev_tel_gpu_ms = gpu_total_ms;
    let mut prev_tel_attempts = 0u64;
    let mut warned_ovf = false;
    let mut warned_to = false;

    let mut inflight: Option<InFlightBatch> = None;
    while Instant::now() < deadline && !stop_requested() {
        let (isl_idx, code_snap, fire_dip, core_snap, rattled_snap) = {
            let (lock, cv) = &*shared;
            let mut pool = lock.lock().unwrap();
            loop {
                if Instant::now() >= deadline || stop_requested() {
                    pool.stop = true;
                    break (usize::MAX, Vec::new(), false, HashSet::new(), HashSet::new());
                }
                let mut found = None;
                for off in 0..pool.islands.len() {
                    let idx = (cursor + off) % pool.islands.len();
                    if !pool.islands[idx].busy {
                        found = Some(idx);
                        break;
                    }
                }
                if let Some(idx) = found {
                    pool.islands[idx].busy = true;
                    cursor = (idx + 1) % pool.islands.len();
                    let can_dip = cfg.dip_max > 0
                        && pool.islands[idx].code.len() >= pool.best_size
                        && pool.islands[idx].core_stall >= cfg.dip_stall;
                    let cs = if cfg.surgical {
                        pool.core_set.clone()
                    } else {
                        HashSet::new()
                    };
                    let rs = if cfg.surgical {
                        let gs = pool.global_step;
                        pool.rattled_until
                            .iter()
                            .filter(|&(_, &exp)| exp > gs)
                            .map(|(&w, _)| w)
                            .collect()
                    } else {
                        HashSet::new()
                    };
                    break (idx, pool.islands[idx].code.clone(), can_dip, cs, rs);
                }
                let (g, _) = cv.wait_timeout(pool, Duration::from_millis(5)).unwrap();
                pool = g;
            }
        };
        if isl_idx == usize::MAX {
            break;
        }

        // H4: Periodically refresh reservoir with strict overflow checking (NO silent swallowing!).
        holes_since_res_refresh += 1;
        if cfg.surgical && cfg.res_k > 0 && holes_since_res_refresh >= 2500 {
            holes_since_res_refresh = 0;
            let best_for_res = {
                let (lock, _) = &*shared;
                let pool = lock.lock().unwrap();
                pool.best_drifted_code.clone()
            };
            if best_for_res != res_guide_code {
                // The reservoir build shares the scanner: complete any in-flight batch first.
                if let Some(f) = inflight.take() {
                    let d = finish_inflight(&mut scanner, f, cfg.max_scan_cap)?;
                    gpu_total_ms += d.scan.kernel_ms as f64;
                    if dispatch_batch(d, cfg.max_bbmc_cands, &shared, &tx) {
                        break;
                    }
                }
                let res =
                    scanner.build_reservoir_checked(&best_for_res, cfg.res_k, 1_500_000, 4_000_000)?;
                res_guide = Some(ReservoirGuide::from_reservoir(&best_for_res, &res));
                res_guide_code = best_for_res;
            }
        }

        if batch_holes >= 2 && !fire_dip {
            // A1 batched D&R step: up to `batch_holes` distinct holes of this island's code, one
            // batched GPU scan, per-hole BBMC on the worker pool, batch-level move selection.
            if cfg.adaptive_policy {
                let (ct, ch, ce) = {
                    let (lock, _) = &*shared;
                    let pool = lock.lock().unwrap();
                    (pool.policy_tries, pool.policy_hits, pool.policy_escape_hits)
                };
                adaptive.sync_from_totals(
                    &mut prev_pol_tries,
                    &mut prev_pol_hits,
                    &mut prev_pol_esc,
                    &ct,
                    &ch,
                    &ce,
                );
            }
            let mut holes: Vec<Vec<usize>> = Vec::with_capacity(batch_holes);
            let mut kinds: Vec<DestroyKind> = Vec::with_capacity(batch_holes);
            let mut seen: HashSet<Vec<usize>> = HashSet::with_capacity(batch_holes * 2);
            let core_ok = core_flags(&code_snap, &core_snap, &rattled_snap);
            let cmap = res_guide.as_ref().map(|g| g.cluster_map(&code_snap));
            for _ in 0..batch_holes {
                let k = cfg.k_choices[rng.below(cfg.k_choices.len())];
                let kind = if cfg.adaptive_policy {
                    adaptive.pick(&mut rng).1
                } else if cfg.surgical {
                    kinds_surgical[rng.below(kinds_surgical.len())]
                } else {
                    kinds_p1[rng.below(kinds_p1.len())]
                };
                // Deduplicate identical hole sets (bounded retries per slot).
                for _attempt in 0..4 {
                    let mut hole_idx = select_hole_flagged(
                        &code_snap,
                        cfg.params,
                        k,
                        kind,
                        &core_ok,
                        cmap.as_ref(),
                        &core_snap,
                        &rattled_snap,
                        res_guide.as_ref(),
                        &mut rng,
                    );
                    hole_idx.sort_unstable();
                    hole_idx.dedup();
                    if !hole_idx.is_empty() && seen.insert(hole_idx.clone()) {
                        holes.push(hole_idx);
                        kinds.push(kind);
                        break;
                    }
                }
            }
            holes_since_res_refresh += (holes.len() as u64).saturating_sub(1);
            if holes.is_empty() {
                let (lock, cv) = &*shared;
                let mut pool = lock.lock().unwrap();
                pool.islands[isl_idx].busy = false;
                cv.notify_one();
                continue;
            }
            // Scan pipeline: finish the previous in-flight batch, launch this one, then dispatch the
            // previous batch to the workers while the GPU scans this one.
            let prev = match inflight.take() {
                Some(f) => Some(finish_inflight(&mut scanner, f, cfg.max_scan_cap)?),
                None => None,
            };
            let pend = scanner.scan_batch_launch(&code_snap, &holes)?;
            inflight = Some(InFlightBatch { pend, island: isl_idx, code: code_snap, holes, kinds });
            if !cfg.scan_pipeline {
                // Pre-pipeline order: wait for this batch right away.
                if let Some(f) = inflight.take() {
                    let d = finish_inflight(&mut scanner, f, cfg.max_scan_cap)?;
                    gpu_total_ms += d.scan.kernel_ms as f64;
                    if dispatch_batch(d, cfg.max_bbmc_cands, &shared, &tx) {
                        break;
                    }
                }
            }
            if let Some(d) = prev {
                gpu_total_ms += d.scan.kernel_ms as f64;
                if dispatch_batch(d, cfg.max_bbmc_cands, &shared, &tx) {
                    break;
                }
            }
        } else {
            // The single-hole scan shares the scanner: complete any in-flight batch first.
            if let Some(f) = inflight.take() {
                let d = finish_inflight(&mut scanner, f, cfg.max_scan_cap)?;
                gpu_total_ms += d.scan.kernel_ms as f64;
                if dispatch_batch(d, cfg.max_bbmc_cands, &shared, &tx) {
                    break;
                }
            }
            let k = cfg.k_choices[rng.below(cfg.k_choices.len())];
            let kind = if fire_dip {
                if rng.below(2) == 0 {
                    DestroyKind::CoreCavity
                } else {
                    DestroyKind::ReservoirCluster
                }
            } else if cfg.adaptive_policy {
                if holes_since_res_refresh % 16 == 0 {
                    let (ct, ch, ce) = {
                        let (lock, _) = &*shared;
                        let pool = lock.lock().unwrap();
                        (pool.policy_tries, pool.policy_hits, pool.policy_escape_hits)
                    };
                    adaptive.sync_from_totals(
                        &mut prev_pol_tries,
                        &mut prev_pol_hits,
                        &mut prev_pol_esc,
                        &ct,
                        &ch,
                        &ce,
                    );
                }
                adaptive.pick(&mut rng).1
            } else if cfg.surgical {
                kinds_surgical[rng.below(kinds_surgical.len())]
            } else {
                kinds_p1[rng.below(kinds_p1.len())]
            };

            let hole_idx = select_hole_guided(
                &code_snap,
                cfg.params,
                k,
                kind,
                &core_snap,
                &rattled_snap,
                res_guide.as_ref(),
                &mut rng,
            );
            let mut is_hole = vec![false; code_snap.len()];
            for &hi in &hole_idx {
                is_hole[hi] = true;
            }
            let mut rem_code = Vec::with_capacity(code_snap.len() - hole_idx.len());
            let mut hole_words = Vec::with_capacity(hole_idx.len());
            for (i, &w) in code_snap.iter().enumerate() {
                if is_hole[i] {
                    hole_words.push(w);
                } else {
                    rem_code.push(w);
                }
            }

            // For Controlled Dip, ban 2..(dip_max + 1) leading core words of the cavity/ghost cluster
            // (for ReservoirCluster, hole_idx[0..nc0] is exact F(g_1) of an external ghost g_1, so
            // banning F(g_1) with |F(g_1)| <= dip_max + 1 mathematically guarantees a feasible dip!).
            let dip_ban_words = if fire_dip {
                let max_ban = (cfg.dip_max + 1).min(hole_idx.len()).max(1);
                let min_ban = 2usize.min(max_ban);
                let ban_n = min_ban + rng.below(max_ban - min_ban + 1);
                hole_idx
                    .iter()
                    .take(ban_n)
                    .map(|&hi| code_snap[hi])
                    .collect()
            } else {
                Vec::new()
            };

            // H4: Dynamic scan_cap regrowth on overflow up to cfg.max_scan_cap!
            let (scan, regrew) = scanner.scan_full_regrow(&rem_code, cfg.max_scan_cap)?;
            gpu_total_ms += scan.kernel_ms as f64;
            if regrew > 0 {
                let (lock, _) = &*shared;
                let mut pool = lock.lock().unwrap();
                pool.summary.scan_regrows += regrew as u64;
            }
            if scan.overflowed {
                let (lock, cv) = &*shared;
                let mut pool = lock.lock().unwrap();
                pool.summary.overflow_holes += 1;
                pool.summary.gpu_ms_samples.push(scan.kernel_ms);
                pool.islands[isl_idx].busy = false;
                cv.notify_one();
                continue;
            }
            // N1: Hard BBMC candidate cap strictly separate from GPU scan_cap (no O(|V|^2) alloc!).
            if scan.words.len() > cfg.max_bbmc_cands {
                let (lock, cv) = &*shared;
                let mut pool = lock.lock().unwrap();
                pool.summary.too_large_holes += 1;
                pool.summary.gpu_ms_samples.push(scan.kernel_ms);
                pool.summary.cand_sizes.push(scan.words.len() as u32);
                pool.islands[isl_idx].busy = false;
                cv.notify_one();
                continue;
            }

            if tx
                .send(WorkItem {
                    island: isl_idx,
                    kind,
                    rem_code,
                    hole_words,
                    candidates: scan.words,
                    gpu_ms: scan.kernel_ms,
                    is_dip_attempt: fire_dip,
                    dip_ban_words,
                    batch: None,
                })
                .is_err()
            {
                break;
            }
        }

        // Structured cwc-dash telemetry (strictly host-timer gated on producer thread).
        if let Some(ref mut tw) = tel {
            let drained_events: Vec<(String, String, String)> = {
                let (lock, _) = &*shared;
                let mut pool = lock.lock().unwrap();
                if pool.pending_events.is_empty() {
                    Vec::new()
                } else {
                    std::mem::take(&mut pool.pending_events)
                }
            };
            for (ev, msg, extra) in drained_events {
                tw.emit_event(&ev, &msg, &extra);
            }
            if tw.metrics_due() {
                let (lock, _) = &*shared;
                let pool = lock.lock().unwrap();
                let now_i = Instant::now();
                let dt_ms = now_i.duration_since(prev_tel_wall).as_secs_f64() * 1e3;
                let d_gpu = (gpu_total_ms - prev_tel_gpu_ms).max(0.0);
                let host_gap = (dt_ms - d_gpu).max(0.0);
                let tot_att = pool.summary.total_holes
                    + pool.summary.overflow_holes
                    + pool.summary.too_large_holes;
                let d_att = tot_att.saturating_sub(prev_tel_attempts);
                prev_tel_wall = now_i;
                prev_tel_gpu_ms = gpu_total_ms;
                prev_tel_attempts = tot_att;

                let el = t0.elapsed().as_secs_f64();
                let cum_el = prev_elapsed_sec + el;
                let ovf_pct = if tot_att > 0 {
                    100.0 * pool.summary.overflow_holes as f64 / tot_att as f64
                } else {
                    0.0
                };
                let to_pct = if pool.summary.total_holes > 0 {
                    100.0 * pool.summary.bbmc_timeouts as f64 / pool.summary.total_holes as f64
                } else {
                    0.0
                };
                if ovf_pct > 5.0 && !warned_ovf {
                    warned_ovf = true;
                    tw.emit_event("WARNING", &format!("D&R overflow rate {ovf_pct:.1}% exceeds 5% threshold"), "");
                }
                if to_pct > 20.0 && !warned_to {
                    warned_to = true;
                    tw.emit_event("WARNING", &format!("D&R BBMC timeout rate {to_pct:.1}% exceeds 20% threshold"), "");
                }
                let line = format_dr_timeseries(
                    cfg.params,
                    cum_el,
                    el,
                    cfg.seconds,
                    d_att as f64 / (dt_ms / 60_000.0).max(1e-6),
                    (100.0 * (d_gpu / dt_ms.max(1e-6))).clamp(0.0, 100.0),
                    d_gpu,
                    host_gap,
                    batch_holes,
                    if d_att > 0 { d_gpu / d_att as f64 } else { 0.0 },
                    &pool,
                );
                tw.append_timeseries(&line);
            }
            if tw.spectrum_due() {
                let (lock, _) = &*shared;
                let pool = lock.lock().unwrap();
                let spec = format_dr_spectrum(
                    cfg.params,
                    hull_ref.len(),
                    &seed_dist_json,
                    seed_hull_stats.non_mod4_pairs,
                    &pool,
                );
                tw.write_spectrum_atomic(&spec);
            }
        }

        if hb.due() {
            let (lock, _) = &*shared;
            let pool = lock.lock().unwrap();
            let s = &pool.summary;
            let el = t0.elapsed().as_secs_f64();
            let cum_el = prev_elapsed_sec + el;
            let tot_att = s.total_holes + s.overflow_holes + s.too_large_holes;
            let sw_s = tot_att as f64 / cum_el.max(1e-6);
            let gpu_pct = 100.0 * (gpu_total_ms / 1e3) / cum_el.max(1e-6);
            let ovf_pct = if tot_att > 0 {
                100.0 * s.overflow_holes as f64 / tot_att as f64
            } else {
                0.0
            };
            let tl_pct = if tot_att > 0 {
                100.0 * s.too_large_holes as f64 / tot_att as f64
            } else {
                0.0
            };
            let to_pct = if s.total_holes > 0 {
                100.0 * s.bbmc_timeouts as f64 / s.total_holes as f64
            } else {
                0.0
            };
            let delta_m = pool.best_size as isize - s.start_size as isize;
            let best_nm4 = analyze_structure(&pool.best_drifted_code, &pool.hull).non_mod4_pairs;
            emit_stderr_line(&format!(
                "{} {:.1} sw/s | gpu={:.0}% | ovf={:.1}% tl={:.1}% to={:.1}% | holes={} states={} isl={} | best: M={}({delta_m:+}) dips={}/{} | escape: hull_out={} non_mod4={} drift={}",
                fmt_budget(el, cfg.seconds),
                sw_s,
                gpu_pct.min(100.0),
                ovf_pct,
                tl_pct,
                to_pct,
                fmt_commas(s.total_holes),
                fmt_commas(pool.visited.len() as u64),
                cfg.islands,
                pool.best_size,
                s.dip_entries,
                s.dip_recoveries,
                s.max_out_of_hull_valid,
                best_nm4,
                s.max_seed_drift,
            ));
        }

        if let Some(ref cpath) = cfg.checkpoint_path {
            let timer_due = ckpt_timer.due();
            let maybe_ck = {
                let (lock, _) = &*shared;
                let pool = lock.lock().unwrap();
                let breakthrough = pool.best_size > last_ckpt_best_size
                    || pool.summary.max_out_of_hull_valid > last_ckpt_ooh;
                if breakthrough || timer_due {
                    last_ckpt_best_size = pool.best_size;
                    last_ckpt_ooh = pool.summary.max_out_of_hull_valid;
                    let s = &pool.summary;
                    Some(DrCheckpoint {
                        start_size: s.start_size,
                        core_set: pool.core_set.iter().copied().collect(),
                        holes_since_res_refresh,
                        islands: pool
                            .islands
                            .iter()
                            .map(|isl| DrIslandCheckpoint {
                                code: isl.code.clone(),
                                step: isl.step,
                                core_stall: isl.core_stall,
                                dip_budget_left: isl.dip_budget_left,
                                best_core_drift_seen: isl.best_core_drift_seen,
                                pre_dip_ooh: isl.pre_dip_ooh,
                            })
                            .collect(),
                        visited: pool.visited.iter().copied().collect(),
                        rattled_until: pool.rattled_until.iter().map(|(&k, &v)| (k, v)).collect(),
                        global_step: pool.global_step,
                        host_rng_state: rng.state(),
                        best_size: pool.best_size,
                        best_code: pool.best_code.clone(),
                        best_drifted_code: pool.best_drifted_code.clone(),
                        best_drifted_key: pool.best_drifted_key,
                        elapsed_sec: prev_elapsed_sec + t0.elapsed().as_secs_f64(),
                        total_holes: s.total_holes,
                        overflow_holes: s.overflow_holes,
                        too_large_holes: s.too_large_holes,
                        scan_regrows: s.scan_regrows,
                        bbmc_timeouts: s.bbmc_timeouts,
                        novel_k_moves: s.novel_k_moves,
                        escape_accepts: s.escape_accepts,
                        escape_rejects_in_hull: s.escape_rejects_in_hull,
                        rejected_cycle_moves: s.rejected_cycle_moves,
                        upgrades: s.upgrades,
                        dip_entries: s.dip_entries,
                        dip_recoveries: s.dip_recoveries,
                        max_seed_drift: s.max_seed_drift,
                        max_core_drift_valid: s.max_core_drift_valid,
                        max_core_drift_any: s.max_core_drift_any,
                        max_out_of_hull_valid: s.max_out_of_hull_valid,
                        max_out_of_hull_any: s.max_out_of_hull_any,
                        gpu_busy_ms: gpu_total_ms,
                    })
                } else {
                    None
                }
            };
            if let Some(ck) = maybe_ck {
                ck.save_atomic(cpath, cfg.params, orig_seed_hash)?;
                if let Some(ref mut tw) = tel {
                    tw.emit_event(
                        "CHECKPOINT_SAVED",
                        &format!("D&R checkpoint saved to {}", cpath.display()),
                        &format!("\"best_m\":{last_ckpt_best_size},\"out_of_hull\":{last_ckpt_ooh}"),
                    );
                }
            }
        }
    }

    // N1: Signal workers to abort in-flight preprocessing/BBMC immediately on deadline OR SIGINT!
    if let Some(f) = inflight.take() {
        // Stopped with a batch in flight: complete the GPU work and release its island unapplied.
        let d = finish_inflight(&mut scanner, f, cfg.max_scan_cap)?;
        gpu_total_ms += d.scan.kernel_ms as f64;
        let (lock, cv) = &*shared;
        let mut pool = lock.lock().unwrap();
        pool.islands[d.island].busy = false;
        cv.notify_all();
    }
    worker_abort.store(true, Ordering::Relaxed);
    drop(tx);
    for h in handles {
        h.join().unwrap();
    }

    let (lock, _) = &*shared;
    let mut pool = lock.lock().unwrap();
    let el = prev_elapsed_sec + t0.elapsed().as_secs_f64();

    // Final atomic checkpoint on exit or graceful SIGINT/SIGTERM after draining all workers!
    let saved_ckpt_str = if let Some(ref cpath) = cfg.checkpoint_path {
        let s = &pool.summary;
        let ck = DrCheckpoint {
            start_size: s.start_size,
            core_set: pool.core_set.iter().copied().collect(),
            holes_since_res_refresh,
            islands: pool
                .islands
                .iter()
                .map(|isl| DrIslandCheckpoint {
                    code: isl.code.clone(),
                    step: isl.step,
                    core_stall: isl.core_stall,
                    dip_budget_left: isl.dip_budget_left,
                    best_core_drift_seen: isl.best_core_drift_seen,
                    pre_dip_ooh: isl.pre_dip_ooh,
                })
                .collect(),
            visited: pool.visited.iter().copied().collect(),
            rattled_until: pool.rattled_until.iter().map(|(&k, &v)| (k, v)).collect(),
            global_step: pool.global_step,
            host_rng_state: rng.state(),
            best_size: pool.best_size,
            best_code: pool.best_code.clone(),
            best_drifted_code: pool.best_drifted_code.clone(),
            best_drifted_key: pool.best_drifted_key,
            elapsed_sec: el,
            total_holes: s.total_holes,
            overflow_holes: s.overflow_holes,
            too_large_holes: s.too_large_holes,
            scan_regrows: s.scan_regrows,
            bbmc_timeouts: s.bbmc_timeouts,
            novel_k_moves: s.novel_k_moves,
            escape_accepts: s.escape_accepts,
            escape_rejects_in_hull: s.escape_rejects_in_hull,
            rejected_cycle_moves: s.rejected_cycle_moves,
            upgrades: s.upgrades,
            dip_entries: s.dip_entries,
            dip_recoveries: s.dip_recoveries,
            max_seed_drift: s.max_seed_drift,
            max_core_drift_valid: s.max_core_drift_valid,
            max_core_drift_any: s.max_core_drift_any,
            max_out_of_hull_valid: s.max_out_of_hull_valid,
            max_out_of_hull_any: s.max_out_of_hull_any,
            gpu_busy_ms: gpu_total_ms,
        };
        ck.save_atomic(cpath, cfg.params, orig_seed_hash)?;
        Some(cpath.display().to_string())
    } else {
        None
    };

    let best_island_code = if pool.best_drifted_code.len() >= pool.best_size {
        pool.best_drifted_code.clone()
    } else {
        pool.best_code.clone()
    };
    let final_stats = analyze_structure(&best_island_code, &pool.hull);
    if let Some(ref mut tw) = tel {
        for (ev, msg, extra) in std::mem::take(&mut pool.pending_events) {
            tw.emit_event(&ev, &msg, &extra);
        }
        let now_i = Instant::now();
        let dt_ms = now_i.duration_since(prev_tel_wall).as_secs_f64() * 1e3;
        let d_gpu = (gpu_total_ms - prev_tel_gpu_ms).max(0.0);
        let host_gap = (dt_ms - d_gpu).max(0.0);
        let tot_att = pool.summary.total_holes
            + pool.summary.overflow_holes
            + pool.summary.too_large_holes;
        let d_att = tot_att.saturating_sub(prev_tel_attempts);
        let sw_min = if dt_ms > 50.0 {
            d_att as f64 / (dt_ms / 60_000.0)
        } else {
            tot_att as f64 / (el / 60.0).max(1e-6)
        };
        let gpu_pct = (100.0 * (gpu_total_ms / 1e3) / el.max(1e-6)).min(100.0);
        let line = format_dr_timeseries(
            cfg.params,
            el,
            t0.elapsed().as_secs_f64(),
            cfg.seconds,
            sw_min,
            gpu_pct,
            d_gpu,
            host_gap,
            batch_holes,
            if tot_att > 0 { gpu_total_ms / tot_att as f64 } else { 0.0 },
            &pool,
        );
        tw.append_timeseries(&line);
        let spec = format_dr_spectrum(
            cfg.params,
            hull_ref.len(),
            &seed_dist_json,
            seed_hull_stats.non_mod4_pairs,
            &pool,
        );
        tw.write_spectrum_atomic(&spec);
        tw.finish(
            stop_requested(),
            &format!(
                "D&R finished: best M={} hull_out={} holes={} gpu_busy={gpu_pct:.1}%",
                pool.best_size,
                final_stats.out_of_hull,
                pool.summary.total_holes,
            ),
        );
    }
    let final_path = cfg.out_dir.join(format!(
        "{}_final_M{}_ooh{}_cdrift{}.hex",
        cfg.label,
        best_island_code.len(),
        final_stats.out_of_hull,
        core_drift(&best_island_code, &pool.core_set)
    ));
    save_canonical_hex(&final_path, cfg.params, &best_island_code)?;

    let mean_drift = pool
        .islands
        .iter()
        .map(|isl| seed_drift(&isl.code, &pool.seed_set) as f64)
        .sum::<f64>()
        / pool.islands.len().max(1) as f64;

    let mut summary = std::mem::take(&mut pool.summary);
    let total_attempted = summary.total_holes + summary.overflow_holes + summary.too_large_holes;
    summary.overflow_skip_pct = if total_attempted > 0 {
        100.0 * summary.overflow_holes as f64 / total_attempted as f64
    } else {
        0.0
    };
    summary.too_large_skip_pct = if total_attempted > 0 {
        100.0 * summary.too_large_holes as f64 / total_attempted as f64
    } else {
        0.0
    };
    let to_pct = if summary.total_holes > 0 {
        100.0 * summary.bbmc_timeouts as f64 / summary.total_holes as f64
    } else {
        0.0
    };
    summary.timeout_pct = to_pct;
    // N1: Gate run validity on overflow %, too-large skip %, AND BBMC timeout %!
    summary.valid_run =
        summary.overflow_skip_pct <= 5.0 && summary.too_large_skip_pct <= 20.0 && to_pct <= 20.0;
    let space_sz = comb_u64(cfg.params.n, cfg.params.w);
    let mut saved_paths: Vec<String> = summary
        .record_paths
        .iter()
        .map(|p| p.display().to_string())
        .collect();
    saved_paths.push(final_path.display().to_string());
    emit_end_summary(&RunEndSummary {
        mode: "dr-bench",
        label: &cfg.label,
        n: cfg.params.n,
        d: cfg.params.d,
        w: cfg.params.w,
        elapsed_sec: el,
        interrupted: stop_requested(),
        work_desc: format!(
            "{} full C({},{})={} sweeps ({:.1} sw/s) | {} unique states | dips={}/{} | regrows={} too_large={} ({:.1}%)",
            fmt_commas(total_attempted),
            cfg.params.n,
            cfg.params.w,
            fmt_commas(space_sz),
            total_attempted as f64 / el.max(1e-6),
            fmt_commas(pool.visited.len() as u64),
            summary.dip_entries,
            summary.dip_recoveries,
            summary.scan_regrows,
            summary.too_large_holes,
            summary.too_large_skip_pct,
        ),
        gpu_busy_pct: (100.0 * (gpu_total_ms / 1e3) / el.max(1e-6)).min(100.0),
        ovf_pct: summary.overflow_skip_pct,
        timeout_pct: to_pct,
        valid_run: summary.valid_run,
        base_m: summary.start_size,
        best_m: pool.best_size,
        max_out_of_hull: final_stats.out_of_hull,
        non_mod4_pairs: final_stats.non_mod4_pairs,
        drift: seed_drift(&best_island_code, &pool.seed_set),
        saved_paths,
        checkpoint_path: saved_ckpt_str,
    });
    summary.best_size = pool.best_size;
    summary.final_mean_drift = mean_drift;
    summary.final_stats = Some(final_stats);
    summary.unique_states_visited = pool.visited.len();
    summary.elapsed_sec = el;
    summary.final_best_path = Some(final_path);
    Ok(summary)
}

#[allow(clippy::too_many_arguments)]
fn format_dr_timeseries(
    p: CwcParams,
    elapsed_sec: f64,
    session_elapsed_sec: f64,
    budget_sec: f64,
    sweeps_per_min: f64,
    gpu_busy_pct: f64,
    scan_ms: f64,
    host_gap_ms: f64,
    batch_holes: usize,
    gpu_ms_per_hole: f64,
    pool: &SharedPool,
) -> String {
    let (ts, ts_epoch) = utc_now_iso_and_epoch();
    let s = &pool.summary;
    let tot_att = s.total_holes + s.overflow_holes + s.too_large_holes;
    let ovf_pct = if tot_att > 0 { 100.0 * s.overflow_holes as f64 / tot_att as f64 } else { 0.0 };
    let tl_pct = if tot_att > 0 { 100.0 * s.too_large_holes as f64 / tot_att as f64 } else { 0.0 };
    let to_pct = if s.total_holes > 0 { 100.0 * s.bbmc_timeouts as f64 / s.total_holes as f64 } else { 0.0 };

    // Use bounded tail slice (last 512 samples) so percentile cost stays O(1) over multi-hour runs!
    let cpu_tail = if s.cpu_ms_samples.len() > 512 {
        &s.cpu_ms_samples[s.cpu_ms_samples.len() - 512..]
    } else {
        &s.cpu_ms_samples
    };
    let cand_tail = if s.cand_sizes.len() > 512 {
        &s.cand_sizes[s.cand_sizes.len() - 512..]
    } else {
        &s.cand_sizes
    };
    let bbmc_p50 = percentile_f64(cpu_tail, 0.50);
    let bbmc_p95 = percentile_f64(cpu_tail, 0.95);
    let cand_p50 = percentile_u32(cand_tail, 0.50);
    let cand_p95 = percentile_u32(cand_tail, 0.95);

    let best_code = if pool.best_drifted_code.len() >= pool.best_size {
        &pool.best_drifted_code
    } else {
        &pool.best_code
    };
    let best_nm4 = analyze_structure(best_code, &pool.hull).non_mod4_pairs;

    let mut stalls: Vec<u32> = Vec::with_capacity(pool.islands.len());
    let mut drifts: Vec<u32> = Vec::with_capacity(pool.islands.len());
    let mut dipped = 0usize;
    for isl in &pool.islands {
        stalls.push(isl.core_stall.min(u32::MAX as u64) as u32);
        drifts.push(seed_drift(&isl.code, &pool.seed_set) as u32);
        if isl.code.len() < pool.best_size {
            dipped += 1;
        }
    }
    let stall_p50 = percentile_u32(&stalls, 0.50);
    let stall_p90 = percentile_u32(&stalls, 0.90);
    let dip_pct = if !pool.islands.is_empty() { 100.0 * dipped as f64 / pool.islands.len() as f64 } else { 0.0 };

    let tot_pol_tries: u64 = pool.policy_tries.iter().sum();
    let mut policies = String::from("{");
    let mut first = true;
    for kind in DestroyKind::ALL {
        let idx = kind.index();
        let tr = pool.policy_tries[idx];
        if tr == 0 && tot_pol_tries > 0 {
            continue;
        }
        if !first {
            policies.push(',');
        }
        first = false;
        let share = if tot_pol_tries > 0 { 100.0 * tr as f64 / tot_pol_tries as f64 } else { 0.0 };
        let hits = pool.policy_hits[idx];
        let esc = pool.policy_escape_hits[idx];
        let yld = if tr > 0 { 100.0 * hits as f64 / tr as f64 } else { 0.0 };
        use std::fmt::Write as _;
        let _ = write!(
            &mut policies,
            "\"{}\":{{\"share_pct\":{share:.2},\"tries\":{tr},\"hits\":{hits},\"escape_hits\":{esc},\"yield_pct\":{yld:.2},\"mean_e\":0.0}}",
            kind.name(),
        );
    }
    policies.push('}');

    format!(
        "{{\"ts\":\"{ts}\",\"ts_epoch\":{ts_epoch},\"mode\":\"dr\",\"target\":\"A({},{},{})\",\"elapsed_sec\":{elapsed_sec:.2},\"session_elapsed_sec\":{session_elapsed_sec:.2},\"budget_sec\":{budget_sec:.1},\"moves_per_sec\":0.0,\"cand_swaps_per_sec\":0.0,\"sweeps_per_min\":{sweeps_per_min:.2},\"total_moves\":0,\"total_sweeps\":{tot_att},\"gpu_busy_pct\":{gpu_busy_pct:.2},\"modeb_ms\":0.0,\"scan_ms\":{scan_ms:.2},\"host_gap_ms\":{host_gap_ms:.2},\"coh_m\":null,\"coh_e_p1\":null,\"coh_e_p2\":null,\"coh_cw\":0,\"coh_vc\":0,\"coh_ooh\":0,\"coh_non_mod4\":0,\"best_m\":{},\"base_m\":{},\"valid_ooh\":{},\"valid_non_mod4\":{best_nm4},\"core_drift\":{},\"drift\":{},\"unique_states\":{},\"duplicates_seen\":0,\"ovf_pct\":{ovf_pct:.3},\"too_large_pct\":{tl_pct:.3},\"timeout_pct\":{to_pct:.3},\"bbmc_p50_ms\":{bbmc_p50:.3},\"bbmc_p95_ms\":{bbmc_p95:.3},\"cand_p50\":{cand_p50},\"cand_p95\":{cand_p95},\"scan_regrows\":{},\"funnel_submitted\":{tot_att},\"funnel_completed\":{},\"funnel_novel_hits\":{},\"funnel_escape_hits\":{},\"funnel_injected\":{},\"funnel_surviving\":{},\"funnel_records\":{},\"dip_entries\":{},\"dip_recoveries\":{},\"isl_e_min\":{},\"isl_e_p10\":{},\"isl_e_p50\":{},\"isl_e_p90\":{},\"isl_e_max\":{},\"isl_stall_p50\":{stall_p50},\"isl_stall_p90\":{stall_p90},\"isl_reheat_pct\":{dip_pct:.2},\"isl_injected_alive\":{dipped},\"batch_holes\":{batch_holes},\"gpu_ms_per_hole\":{gpu_ms_per_hole:.4},\"policies\":{policies}}}",
        p.n,
        p.d,
        p.w,
        pool.best_size,
        s.start_size,
        s.max_out_of_hull_valid,
        s.max_core_drift_valid,
        s.max_seed_drift,
        pool.visited.len(),
        s.scan_regrows,
        s.total_holes,
        s.novel_k_moves,
        s.escape_accepts,
        s.dip_entries,
        s.dip_recoveries,
        s.upgrades,
        s.dip_entries,
        s.dip_recoveries,
        drifts.iter().copied().min().unwrap_or(0),
        percentile_u32(&drifts, 0.10),
        percentile_u32(&drifts, 0.50),
        percentile_u32(&drifts, 0.90),
        drifts.iter().copied().max().unwrap_or(0),
    )
}

fn format_dr_spectrum(
    p: CwcParams,
    seed_m: usize,
    seed_dist_json: &str,
    seed_nm4: u64,
    pool: &SharedPool,
) -> String {
    let (ts, ts_epoch) = utc_now_iso_and_epoch();
    let best_code = if pool.best_drifted_code.len() >= pool.best_size {
        &pool.best_drifted_code
    } else {
        &pool.best_code
    };
    let best_st = analyze_structure(best_code, &pool.hull);
    let best_dist_json = dist_hist_json(&best_st.dist_hist);
    let mut isls = String::from("[");
    for (idx, isl) in pool.islands.iter().enumerate() {
        if idx > 0 {
            isls.push(',');
        }
        let drift = seed_drift(&isl.code, &pool.seed_set);
        let ooh = pool.hull.out_of_hull_count(&isl.code);
        let dipped = isl.code.len() < pool.best_size;
        use std::fmt::Write as _;
        let _ = write!(
            &mut isls,
            "{{\"id\":{idx},\"regime\":\"dr\",\"pow\":0,\"cur_e\":{drift},\"best_e\":{},\"cw\":0,\"stall\":{},\"reheat\":{dipped},\"injected\":{dipped},\"size\":{},\"ooh\":{ooh},\"drift\":{drift}}}",
            isl.best_core_drift_seen,
            isl.core_stall,
            isl.code.len(),
        );
    }
    isls.push(']');
    format!(
        "{{\"ts\":\"{ts}\",\"ts_epoch\":{ts_epoch},\"n\":{},\"d\":{},\"w\":{},\"seed_m\":{seed_m},\"best_m\":{},\"seed_non_mod4_pairs\":{seed_nm4},\"best_non_mod4_pairs\":{},\"seed_dist_hist\":{seed_dist_json},\"best_dist_hist\":{best_dist_json},\"islands\":{isls}}}",
        p.n,
        p.d,
        p.w,
        best_code.len(),
        best_st.non_mod4_pairs,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[allow(clippy::needless_range_loop)]
    fn ref_sample_cluster_hole(
        this: &ReservoirGuide,
        curr_code: &[u32],
        p: CwcParams,
        k: usize,
        core_set: &HashSet<u32>,
        rattled: &HashSet<u32>,
        rng: &mut Rng,
    ) -> Option<Vec<usize>> {
        if this.ghost_words.is_empty() {
            return None;
        }
        // Map base_code index -> curr_code index (if still present).
        let mut word_to_curr = std::collections::HashMap::with_capacity(curr_code.len() * 2);
        for (i, &w) in curr_code.iter().enumerate() {
            word_to_curr.insert(w, i);
        }
        let mut base_to_curr = vec![usize::MAX; this.base_code.len()];
        let mut matched = 0usize;
        for (bi, &bw) in this.base_code.iter().enumerate() {
            if let Some(&ci) = word_to_curr.get(&bw) {
                base_to_curr[bi] = ci;
                matched += 1;
            }
        }
        if matched * 2 < curr_code.len() {
            return None;
        }

        let max_ov = p.max_overlap();
        let mk = this.max_k;
        let ng = this.ghost_words.len();

        // Pick a seed ghost whose conflicts are currently present in curr_code and touch the rigid core.
        // Prefer low-conflict ghosts (nc in 2..=4) first so banning F(g_1) guarantees feasible dips!
        let mut seed_gid = usize::MAX;
        for pass in 0..2 {
            let max_nc = if pass == 0 { 4 } else { mk };
            for _ in 0..64 {
                let gid = rng.below(ng);
                let nc = this.ghost_nconf[gid] as usize;
                if nc < 2 || nc > max_nc {
                    continue;
                }
                let off = gid * mk;
                let mut all_present = true;
                let mut core_hits = 0usize;
                for j in 0..nc {
                    let bi = this.ghost_cidx[off + j] as usize;
                    let ci = base_to_curr[bi];
                    if ci == usize::MAX {
                        all_present = false;
                        break;
                    }
                    let cw = curr_code[ci];
                    if core_set.contains(&cw) && !rattled.contains(&cw) {
                        core_hits += 1;
                    }
                }
                if all_present && core_hits > 0 {
                    seed_gid = gid;
                    break;
                }
            }
            if seed_gid != usize::MAX {
                break;
            }
        }
        if seed_gid == usize::MAX {
            return None;
        }

        let mut cluster: Vec<u32> = vec![this.ghost_words[seed_gid]];
        let mut in_hole_base = vec![false; this.base_code.len()];
        let mut hole_base: Vec<usize> = Vec::with_capacity(k + 8);
        let mut hole_curr: Vec<usize> = Vec::with_capacity(k + 8);

        let nc0 = this.ghost_nconf[seed_gid] as usize;
        for j in 0..nc0 {
            let bi = this.ghost_cidx[seed_gid * mk + j] as usize;
            if !in_hole_base[bi] {
                in_hole_base[bi] = true;
                hole_base.push(bi);
                hole_curr.push(base_to_curr[bi]);
            }
        }

        let mut tried_ghosts: HashSet<u32> = HashSet::with_capacity(256);
        tried_ghosts.insert(seed_gid as u32);

        // Greedily grow mutually compatible ghost cluster maximizing shared conflicts inside S.
        while hole_curr.len() < k {
            let mut candidates: Vec<(i32, u32)> = Vec::new();
            // Sample up to 16 codewords from current S and inspect ghosts touching them.
            let n_probe = hole_base.len().min(16);
            for _ in 0..n_probe {
                let bi = hole_base[rng.below(hole_base.len())];
                let list = &this.inv_by_code[bi];
                if list.is_empty() {
                    continue;
                }
                let take = list.len().min(24);
                for _ in 0..take {
                    let gid_u32 = list[rng.below(list.len())];
                    if !tried_ghosts.insert(gid_u32) {
                        continue;
                    }
                    let gid = gid_u32 as usize;
                    let gw = this.ghost_words[gid];
                    // Must be pairwise compatible with every ghost already in `cluster`!
                    if !cluster.iter().all(|&cg| (cg & gw).count_ones() <= max_ov) {
                        continue;
                    }
                    let nc = this.ghost_nconf[gid] as usize;
                    let off = gid * mk;
                    let mut all_present = true;
                    let mut shared = 0i32;
                    let mut added = 0i32;
                    let mut core_add = 0i32;
                    for j in 0..nc {
                        let b2 = this.ghost_cidx[off + j] as usize;
                        let ci = base_to_curr[b2];
                        if ci == usize::MAX {
                            all_present = false;
                            break;
                        }
                        if in_hole_base[b2] {
                            shared += 1;
                        } else {
                            added += 1;
                            let cw = curr_code[ci];
                            if core_set.contains(&cw) && !rattled.contains(&cw) {
                                core_add += 1;
                            }
                        }
                    }
                    if all_present && hole_curr.len() + (added as usize) <= k + 4 {
                        // Strongly reward high shared-conflict density (many compatible ghosts per hole word!)
                        let sc = shared * 20 - added * 5 + core_add * 4;
                        candidates.push((sc, gid_u32));
                    }
                }
            }
            if candidates.is_empty() {
                break;
            }
            candidates.sort_unstable_by(|a, b| b.0.cmp(&a.0));
            let pick_range = candidates.len().min(4);
            let gid = candidates[rng.below(pick_range)].1 as usize;
            cluster.push(this.ghost_words[gid]);
            let nc = this.ghost_nconf[gid] as usize;
            let off = gid * mk;
            for j in 0..nc {
                let bi = this.ghost_cidx[off + j] as usize;
                if !in_hole_base[bi] {
                    in_hole_base[bi] = true;
                    hole_base.push(bi);
                    hole_curr.push(base_to_curr[bi]);
                }
            }
        }

        // Top up to exact target `k` using tightest core neighbors around the cluster's words.
        if hole_curr.len() < k {
            let mut in_curr = vec![false; curr_code.len()];
            for &ci in &hole_curr {
                in_curr[ci] = true;
            }
            let pivot_w = curr_code[hole_curr[0]];
            let mut scored: Vec<(u32, u32, u64, usize)> = (0..curr_code.len())
                .filter(|&i| !in_curr[i])
                .map(|i| {
                    let w = curr_code[i];
                    let is_unmoved_core = if core_set.contains(&w) && !rattled.contains(&w) {
                        1u32
                    } else {
                        0u32
                    };
                    let ov = (pivot_w & w).count_ones();
                    (is_unmoved_core, ov, rng.next_u64(), i)
                })
                .collect();
            scored.sort_unstable_by(|a, b| {
                b.0.cmp(&a.0)
                    .then_with(|| b.1.cmp(&a.1))
                    .then_with(|| a.2.cmp(&b.2))
            });
            for &(_, _, _, ci) in scored.iter().take(k - hole_curr.len()) {
                hole_curr.push(ci);
            }
        }
        hole_curr.truncate(k);
        Some(hole_curr)
    }

    #[test]
    fn cluster_hole_fast_path_matches_reference() {
        // Verbatim pre-optimization implementation above vs the batched fast path
        // (precomputed cluster map + core flags, MulHasher, top-k top-up).
        let p = CwcParams::new(32, 12, 13).unwrap();
        let max_ov = p.max_overlap();
        let mut g = Rng::new(11);
        let mut code: Vec<u32> = Vec::new();
        while code.len() < 60 {
            let x = crate::mode_b::random_cw_word(p, &mut g);
            if !code.contains(&x) {
                code.push(x);
            }
        }
        let max_k = 8usize;
        let (mut words, mut nconf, mut cidx) = (Vec::new(), Vec::new(), Vec::new());
        while words.len() < 3000 {
            let x = crate::mode_b::random_cw_word(p, &mut g);
            if code.contains(&x) || words.contains(&x) {
                continue;
            }
            let conf: Vec<u16> = (0..code.len())
                .filter(|&i| (code[i] & x).count_ones() > max_ov)
                .map(|i| i as u16)
                .collect();
            if conf.is_empty() || conf.len() > max_k {
                continue;
            }
            words.push(x);
            nconf.push(conf.len() as u8);
            for j in 0..max_k {
                cidx.push(conf.get(j).copied().unwrap_or(0));
            }
        }
        let total = words.len() as u32;
        let res = crate::gpu::Reservoir {
            max_k,
            code_len: code.len(),
            words,
            nconf,
            cidx,
            total_found: total,
            overflowed: false,
            kernel_ms: 0.0,
        };
        let guide = ReservoirGuide::from_reservoir(&code, &res);
        assert!(guide.ghost_words.len() > 100);
        // Current code: base code with a few words swapped out and shuffled order.
        let mut curr = code.clone();
        curr.swap(0, 17);
        curr.swap(5, 40);
        curr[3] = crate::mode_b::random_cw_word(p, &mut g);
        let core: HashSet<u32> = curr.iter().copied().step_by(2).collect();
        let rattled: HashSet<u32> = curr.iter().copied().step_by(9).collect();
        let ok = core_flags(&curr, &core, &rattled);
        let map = guide.cluster_map(&curr);
        let mut some = 0;
        for seed in 0..400u64 {
            for &k in &[6usize, 10, 14, 20] {
                let r = ref_sample_cluster_hole(&guide, &curr, p, k, &core, &rattled, &mut Rng::new(seed));
                let a = guide.sample_cluster_hole_mapped(&curr, &map, &ok, p, k, &mut Rng::new(seed));
                assert_eq!(r, a, "seed={seed} k={k}");
                let b = guide.sample_cluster_hole(&curr, p, k, &core, &rattled, &mut Rng::new(seed));
                assert_eq!(r, b);
                let h1 = select_hole_guided(
                    &curr, p, k, DestroyKind::ReservoirCluster, &core, &rattled, Some(&guide), &mut Rng::new(seed),
                );
                let h2 = select_hole_flagged(
                    &curr, p, k, DestroyKind::ReservoirCluster, &ok, Some(&map), &core, &rattled, Some(&guide),
                    &mut Rng::new(seed),
                );
                assert_eq!(h1, h2);
                some += r.is_some() as usize;
            }
        }
        assert!(some > 100, "cluster path exercised only {some} times");
    }

    #[test]
    fn top_k_hole_selection_matches_full_sort() {
        // Partial top-k selection must return exactly the first k of the fully sorted order
        // (k = m forces the full sort); RNG draws do not depend on k.
        let p = CwcParams::new(32, 12, 13).unwrap();
        let mut g = Rng::new(7);
        let mut code: Vec<u32> = Vec::new();
        while code.len() < 200 {
            let x = crate::mode_b::random_cw_word(p, &mut g);
            if !code.contains(&x) {
                code.push(x);
            }
        }
        let core: HashSet<u32> = code.iter().copied().step_by(2).collect();
        let rattled: HashSet<u32> = code.iter().copied().step_by(7).collect();
        let ok = core_flags(&code, &core, &rattled);
        for kind in [
            DestroyKind::Ball,
            DestroyKind::Bridge,
            DestroyKind::Tension,
            DestroyKind::Slice,
            DestroyKind::CoreCavity,
            DestroyKind::CoreBall2,
        ] {
            for seed in 0..20u64 {
                for &k in &[1usize, 8, 16, 33] {
                    let a = select_hole_flagged(&code, p, k, kind, &ok, None, &core, &rattled, None, &mut Rng::new(seed));
                    let full = select_hole_flagged(
                        &code, p, code.len(), kind, &ok, None, &core, &rattled, None, &mut Rng::new(seed),
                    );
                    assert_eq!(a, full[..k].to_vec(), "{kind:?} seed={seed} k={k}");
                    let b = select_hole_guided(&code, p, k, kind, &core, &rattled, None, &mut Rng::new(seed));
                    assert_eq!(a, b);
                }
            }
        }
    }

    #[test]
    fn adaptive_policy_shifts_to_high_yield_while_preserving_floor() {
        let mut tracker = AdaptivePolicyTracker::new(
            vec![
                DestroyKind::Ball,
                DestroyKind::CoreCavity,
                DestroyKind::CoreBall2,
                DestroyKind::ReservoirCluster,
            ],
            0.05,
        );
        let mut rng = Rng::new(2026);
        let true_yields = [0.25f64, 0.02, 0.02, 0.08];
        for _ in 0..4000 {
            let (slot, _) = tracker.pick(&mut rng);
            let u = ((rng.next_u64() >> 11) as f64) / ((1u64 << 53) as f64);
            let reward = if u < true_yields[slot] { 1.0 } else { 0.0 };
            tracker.update_one(slot, reward);
        }
        let tot = tracker.total_pulls as f64;
        // Every low-yield policy MUST obey the >= 5% exploration floor!
        for (i, &cnt) in tracker.tries.iter().enumerate() {
            let share = (cnt as f64) / tot;
            assert!(share >= 0.05, "policy {i} share {share:.4} fell below 5% floor");
        }
        // High-yield policy (Ball, 25%) MUST win the largest share!
        assert!(
            tracker.tries[0] > tracker.tries[1] * 2 && tracker.tries[0] > tracker.tries[2] * 2,
            "expected Ball ({}) to dominate low-yield policies ({}, {})",
            tracker.tries[0],
            tracker.tries[1],
            tracker.tries[2]
        );
    }
}
