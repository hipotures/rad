//! Pure-Rust Tomita/BBMC bitset Maximum Clique solver for CWC Destroy & Repair.
//!
//! Uses flat u64 bitset adjacency matrices (L2/L3-resident on Ryzen 9 7950X3D) with
//! bitset-parallel sequential greedy coloring upper bounds (`COLOR-SORT`).
//!
//! Dual objective for a k-word hole H:
//!   1. Immediately halt if any clique of size >= k + 1 is found (new record!).
//!   2. Otherwise collect up to `max_alt` distinct cliques of size k that differ from H,
//!      prioritizing non-hole vertices first to encourage high-novelty k <-> k tunneling.

use std::collections::HashSet;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

/// Default hard BBMC candidate cap (strictly separate from GPU scan_cap) to bound O(|V|^2)
/// adjacency allocation and prevent multi-second preprocessing stalls (N1).
pub const DEFAULT_MAX_BBMC_CANDS: usize = 12_000;

#[inline]
fn should_abort(deadline: Instant, stop: Option<&AtomicBool>) -> bool {
    Instant::now() >= deadline || stop.is_some_and(|s| s.load(Ordering::Relaxed))
}

#[derive(Debug, Clone)]
pub struct CliqueResult {
    /// If Some(c), `c.len() >= target_k + 1` — immediate code size upgrade!
    pub upgrade: Option<Vec<u32>>,
    /// Distinct alternative cliques of size `target_k` (excluding the exact original hole `H`),
    /// each paired with its novelty count (`|clique \ H|`).
    pub alt_cliques: Vec<(usize, Vec<u32>)>,
    /// Number of vertices peeled as universal (`deg == |V|-1`) during kernelization.
    pub forced_total: usize,
    /// Number of removed hole words peeled as universal (`deg == |V|-1`) during kernelization.
    pub forced_hole: usize,
    /// Number of removed hole words already universal in the initial candidate graph before any pruning.
    pub initial_universal_hole: usize,
    pub nodes: u64,
    pub timed_out: bool,
    /// N1: True if `candidates.len() > max_bbmc_cands` and solver returned immediately without O(|V|^2) work.
    pub skipped_too_large: bool,
    pub elapsed_ms: f64,
}

impl CliqueResult {
    fn empty(t0: Instant, timed_out: bool, skipped_too_large: bool) -> Self {
        Self {
            upgrade: None,
            alt_cliques: Vec::new(),
            forced_total: 0,
            forced_hole: 0,
            initial_universal_hole: 0,
            nodes: 0,
            timed_out,
            skipped_too_large,
            elapsed_ms: t0.elapsed().as_secs_f64() * 1e3,
        }
    }
}

struct Solver<'a> {
    n: usize,
    words: usize,
    adj: &'a [u64],          // flat [n * words]
    orig_word: &'a [u32],    // vertex id -> codeword
    in_hole: &'a [bool],     // vertex id -> belongs to original removed hole H
    target_k: usize,
    forced_novelty: usize,
    max_alt: usize,
    node_budget: u64,
    deadline: Instant,
    stop: Option<&'a AtomicBool>,
    nodes: u64,
    timed_out: bool,
    upgrade: Option<Vec<u32>>,
    alt_cliques: Vec<(usize, Vec<u32>)>,
    seen_alt_hashes: HashSet<u64>,
    hole_hash: u64,
    cur: Vec<usize>,
}

#[inline]
fn bitset_hash(words: &[u32]) -> u64 {
    let mut sorted = words.to_vec();
    sorted.sort_unstable();
    let mut h = 0xcbf2_9ce4_8422_2325u64;
    for &w in &sorted {
        h ^= (w as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15);
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
    }
    h
}

impl<'a> Solver<'a> {
    #[inline]
    fn min_needed(&self) -> usize {
        if self.alt_cliques.len() >= self.max_alt {
            self.target_k + 1
        } else {
            self.target_k
        }
    }

    /// Bitset-parallel greedy sequential coloring (San Segundo BBMC `COLOR-SORT`).
    /// Emits `(vertex, color)` into `out_order` / `out_color` in ascending color order.
    fn color_sort(&self, p: &[u64], out_order: &mut Vec<usize>, out_color: &mut Vec<usize>) {
        out_order.clear();
        out_color.clear();
        let w = self.words;
        let mut uncolored = p.to_vec();
        let mut q = vec![0u64; w];
        let mut color = 0usize;

        loop {
            // Copy remaining uncolored vertices into candidate set q for this color class.
            let mut any = 0u64;
            for i in 0..w {
                let u = uncolored[i];
                q[i] = u;
                any |= u;
            }
            if any == 0 {
                break;
            }
            color += 1;
            for word_idx in 0..w {
                while q[word_idx] != 0 {
                    let tz = q[word_idx].trailing_zeros() as usize;
                    let v = (word_idx << 6) + tz;
                    let bit = 1u64 << tz;
                    uncolored[word_idx] &= !bit;
                    q[word_idx] &= !bit;
                    out_order.push(v);
                    out_color.push(color);
                    // Remove neighbors of v from current color class q (only from word_idx onward).
                    let row = v * w;
                    for j in word_idx..w {
                        q[j] &= !self.adj[row + j];
                    }
                }
            }
        }
    }

    fn expand(&mut self, p: &[u64]) {
        if self.upgrade.is_some() || self.timed_out {
            return;
        }
        self.nodes += 1;
        if self.nodes >= self.node_budget
            || ((self.nodes & 63) == 0 && should_abort(self.deadline, self.stop))
        {
            self.timed_out = true;
            return;
        }

        let mut order = Vec::new();
        let mut color = Vec::new();
        self.color_sort(p, &mut order, &mut color);

        let w = self.words;
        let mut p_rem = p.to_vec();
        let mut p_next = vec![0u64; w];

        for idx in (0..order.len()).rev() {
            if self.upgrade.is_some() || self.timed_out {
                return;
            }
            let min_need = self.min_needed();
            if self.cur.len() + color[idx] < min_need {
                return;
            }

            let v = order[idx];
            let v_word = v >> 6;
            let v_bit = 1u64 << (v & 63);
            p_rem[v_word] &= !v_bit;

            self.cur.push(v);

            // p_next = p_rem & adj[v]
            let row = v * w;
            let mut next_any = 0u64;
            for j in 0..w {
                let x = p_rem[j] & self.adj[row + j];
                p_next[j] = x;
                next_any |= x;
            }

            let cur_len = self.cur.len();
            if cur_len > self.target_k {
                let clique: Vec<u32> = self.cur.iter().map(|&u| self.orig_word[u]).collect();
                self.upgrade = Some(clique);
                self.cur.pop();
                return;
            }

            if next_any == 0 {
                if cur_len == self.target_k && self.alt_cliques.len() < self.max_alt {
                    let novelty =
                        self.forced_novelty + self.cur.iter().filter(|&&u| !self.in_hole[u]).count();
                    if novelty > 0 {
                        let clique: Vec<u32> = self.cur.iter().map(|&u| self.orig_word[u]).collect();
                        let h = bitset_hash(&clique);
                        if (self.forced_novelty > 0 || h != self.hole_hash)
                            && self.seen_alt_hashes.insert(h)
                        {
                            self.alt_cliques.push((novelty, clique));
                        }
                    }
                }
            } else {
                // Record a size-k clique even if it can still be extended (in case extension fails),
                // and still recurse to check for k+1 upgrades!
                if cur_len == self.target_k && self.alt_cliques.len() < self.max_alt {
                    let novelty =
                        self.forced_novelty + self.cur.iter().filter(|&&u| !self.in_hole[u]).count();
                    if novelty > 0 {
                        let clique: Vec<u32> = self.cur.iter().map(|&u| self.orig_word[u]).collect();
                        let h = bitset_hash(&clique);
                        if (self.forced_novelty > 0 || h != self.hole_hash)
                            && self.seen_alt_hashes.insert(h)
                        {
                            self.alt_cliques.push((novelty, clique));
                        }
                    }
                }
                self.expand(&p_next);
            }

            self.cur.pop();
        }
    }
}

/// Solve exact hole repair on candidate set `candidates` (compatibility: `popc(x & y) <= max_ov`).
///
/// Enforces hard candidate cap (`max_bbmc_cands`), wall-clock deadline, and optional `stop`
/// flag across ALL phases (degree pass, kernelization, adjacency construction, and BBMC expand) (N1).
pub fn solve_hole_repair_budgeted(
    candidates: &[u32],
    max_ov: u32,
    hole_words: &[u32],
    max_alt: usize,
    node_budget: u64,
    time_budget_ms: u64,
    max_bbmc_cands: usize,
    stop: Option<&AtomicBool>,
) -> CliqueResult {
    let t0 = Instant::now();
    let deadline = t0 + Duration::from_millis(time_budget_ms.max(1));
    let target_k = hole_words.len();
    let n = candidates.len();
    if n < target_k {
        return CliqueResult::empty(t0, false, false);
    }
    if n > max_bbmc_cands {
        return CliqueResult::empty(t0, false, true);
    }
    if should_abort(deadline, stop) {
        return CliqueResult::empty(t0, true, false);
    }

    let hole_set: HashSet<u32> = hole_words.iter().copied().collect();
    let hole_hash = bitset_hash(hole_words);

    // Degree pass with N1 deadline/SIGINT polling every 64 rows.
    let mut deg = vec![0u32; n];
    for i in 0..n {
        if (i & 63) == 0 && should_abort(deadline, stop) {
            return CliqueResult::empty(t0, true, false);
        }
        let xi = candidates[i];
        let mut di = 0u32;
        for j in (i + 1)..n {
            if (xi & candidates[j]).count_ones() <= max_ov {
                di += 1;
                deg[j] += 1;
            }
        }
        deg[i] += di;
    }

    // Exact iterated kernelization with N1 deadline/SIGINT polling.
    let mut alive = vec![true; n];
    let mut alive_cnt = n;
    let mut forced: Vec<u32> = Vec::new();
    let mut k_eff = target_k;
    let initial_universal_hole = (0..n)
        .filter(|&i| (deg[i] as usize) + 1 == n && hole_set.contains(&candidates[i]))
        .count();

    loop {
        if should_abort(deadline, stop) {
            return CliqueResult::empty(t0, true, false);
        }
        let mut changed = false;
        // Pass A: peel universal vertices (adjacent to all other alive vertices).
        if alive_cnt > 0 {
            let mut to_force = Vec::new();
            for i in 0..n {
                if alive[i] && (deg[i] as usize) + 1 == alive_cnt {
                    to_force.push(i);
                }
            }
            if !to_force.is_empty() {
                changed = true;
                for (step_u, &u) in to_force.iter().enumerate() {
                    if (step_u & 63) == 0 && should_abort(deadline, stop) {
                        return CliqueResult::empty(t0, true, false);
                    }
                    alive[u] = false;
                    alive_cnt -= 1;
                    forced.push(candidates[u]);
                    let xu = candidates[u];
                    for j in 0..n {
                        if alive[j] && (xu & candidates[j]).count_ones() <= max_ov {
                            deg[j] -= 1;
                        }
                    }
                }
                k_eff = target_k.saturating_sub(forced.len());
            }
        }
        if forced.len() > target_k {
            let forced_total = forced.len();
            let forced_hole = forced.iter().filter(|w| hole_set.contains(w)).count();
            return CliqueResult {
                upgrade: Some(forced),
                alt_cliques: Vec::new(),
                forced_total,
                forced_hole,
                initial_universal_hole,
                nodes: 0,
                timed_out: false,
                skipped_too_large: false,
                elapsed_ms: t0.elapsed().as_secs_f64() * 1e3,
            };
        }
        // Pass B: prune vertices with deg + 1 < k_eff.
        if k_eff > 1 && alive_cnt > 0 {
            let mut to_drop = Vec::new();
            for i in 0..n {
                if alive[i] && (deg[i] as usize) + 1 < k_eff {
                    to_drop.push(i);
                }
            }
            if !to_drop.is_empty() {
                changed = true;
                for (step_u, &u) in to_drop.iter().enumerate() {
                    if (step_u & 63) == 0 && should_abort(deadline, stop) {
                        return CliqueResult::empty(t0, true, false);
                    }
                    alive[u] = false;
                    alive_cnt -= 1;
                    let xu = candidates[u];
                    for j in 0..n {
                        if alive[j] && (xu & candidates[j]).count_ones() <= max_ov {
                            deg[j] -= 1;
                        }
                    }
                }
            }
        }
        if !changed {
            break;
        }
    }

    let forced_total = forced.len();
    let forced_hole = forced.iter().filter(|w| hole_set.contains(w)).count();

    if k_eff == 0 {
        if let Some(i) = (0..n).find(|&i| alive[i]) {
            forced.push(candidates[i]);
            return CliqueResult {
                upgrade: Some(forced),
                alt_cliques: Vec::new(),
                forced_total,
                forced_hole,
                initial_universal_hole,
                nodes: 0,
                timed_out: false,
                skipped_too_large: false,
                elapsed_ms: t0.elapsed().as_secs_f64() * 1e3,
            };
        }
        let novelty = forced.iter().filter(|w| !hole_set.contains(w)).count();
        let alt = if novelty > 0 && bitset_hash(&forced) != hole_hash {
            vec![(novelty, forced)]
        } else {
            Vec::new()
        };
        return CliqueResult {
            upgrade: None,
            alt_cliques: alt,
            forced_total,
            forced_hole,
            initial_universal_hole,
            nodes: 0,
            timed_out: false,
            skipped_too_large: false,
            elapsed_ms: t0.elapsed().as_secs_f64() * 1e3,
        };
    }

    let mut perm: Vec<usize> = (0..n).filter(|&i| alive[i]).collect();
    perm.sort_unstable_by(|&a, &b| {
        deg[b]
            .cmp(&deg[a])
            .then_with(|| hole_set.contains(&candidates[a]).cmp(&hole_set.contains(&candidates[b])))
            .then_with(|| candidates[a].cmp(&candidates[b]))
    });

    let m = perm.len();
    if m < k_eff {
        return CliqueResult {
            upgrade: None,
            alt_cliques: Vec::new(),
            forced_total,
            forced_hole,
            initial_universal_hole,
            nodes: 0,
            timed_out: false,
            skipped_too_large: false,
            elapsed_ms: t0.elapsed().as_secs_f64() * 1e3,
        };
    }
    if m > max_bbmc_cands {
        return CliqueResult::empty(t0, false, true);
    }
    if should_abort(deadline, stop) {
        return CliqueResult::empty(t0, true, false);
    }

    let orig_word: Vec<u32> = perm.iter().map(|&i| candidates[i]).collect();
    let in_hole: Vec<bool> = orig_word.iter().map(|w| hole_set.contains(w)).collect();
    let words = m.div_ceil(64);
    let mut adj = vec![0u64; m * words];
    for i in 0..m {
        if (i & 63) == 0 && should_abort(deadline, stop) {
            return CliqueResult {
                upgrade: None,
                alt_cliques: Vec::new(),
                forced_total,
                forced_hole,
                initial_universal_hole,
                nodes: 0,
                timed_out: true,
                skipped_too_large: false,
                elapsed_ms: t0.elapsed().as_secs_f64() * 1e3,
            };
        }
        let xi = orig_word[i];
        let row_i = i * words;
        for j in (i + 1)..m {
            if (xi & orig_word[j]).count_ones() <= max_ov {
                adj[row_i + (j >> 6)] |= 1u64 << (j & 63);
                adj[j * words + (i >> 6)] |= 1u64 << (i & 63);
            }
        }
    }

    let mut p_init = vec![u64::MAX; words];
    let rem_bits = m & 63;
    if rem_bits != 0 {
        p_init[words - 1] = (1u64 << rem_bits) - 1;
    }

    let forced_novelty = forced.iter().filter(|w| !hole_set.contains(w)).count();
    let mut solver = Solver {
        n: m,
        words,
        adj: &adj,
        orig_word: &orig_word,
        in_hole: &in_hole,
        target_k: k_eff,
        forced_novelty,
        max_alt,
        node_budget,
        deadline,
        stop,
        nodes: 0,
        timed_out: false,
        upgrade: None,
        alt_cliques: Vec::with_capacity(max_alt),
        seen_alt_hashes: HashSet::with_capacity(max_alt * 2),
        hole_hash: if forced.is_empty() { hole_hash } else { 0 },
        cur: Vec::with_capacity(k_eff + 4),
    };
    let _ = solver.n;
    solver.expand(&p_init);

    if let Some(mut up) = solver.upgrade {
        up.extend_from_slice(&forced);
        return CliqueResult {
            upgrade: Some(up),
            alt_cliques: Vec::new(),
            forced_total,
            forced_hole,
            initial_universal_hole,
            nodes: solver.nodes,
            timed_out: solver.timed_out,
            skipped_too_large: false,
            elapsed_ms: t0.elapsed().as_secs_f64() * 1e3,
        };
    }

    let mut alt_cliques: Vec<(usize, Vec<u32>)> = solver
        .alt_cliques
        .into_iter()
        .filter_map(|(tot_nov, mut clq)| {
            clq.extend_from_slice(&forced);
            if tot_nov > 0 && bitset_hash(&clq) != hole_hash {
                Some((tot_nov, clq))
            } else {
                None
            }
        })
        .collect();
    alt_cliques.sort_unstable_by(|a, b| b.0.cmp(&a.0));

    CliqueResult {
        upgrade: None,
        alt_cliques,
        forced_total,
        forced_hole,
        initial_universal_hole,
        nodes: solver.nodes,
        timed_out: solver.timed_out,
        skipped_too_large: false,
        elapsed_ms: t0.elapsed().as_secs_f64() * 1e3,
    }
}

/// Convenience wrapper using default hard candidate cap and no external stop flag.
pub fn solve_hole_repair(
    candidates: &[u32],
    max_ov: u32,
    hole_words: &[u32],
    max_alt: usize,
    node_budget: u64,
    time_budget_ms: u64,
) -> CliqueResult {
    solve_hole_repair_budgeted(
        candidates,
        max_ov,
        hole_words,
        max_alt,
        node_budget,
        time_budget_ms,
        DEFAULT_MAX_BBMC_CANDS,
        None,
    )
}

/// Budgeted & interruptible Snap-Back solver on `candidates` from scanning a valid melted base code.
pub fn solve_snap_back_budgeted(
    candidates: &[u32],
    max_ov: u32,
    k_hole: usize,
    max_alt: usize,
    node_budget: u64,
    time_budget_ms: u64,
    max_bbmc_cands: usize,
    stop: Option<&AtomicBool>,
) -> CliqueResult {
    if k_hole <= 1 {
        let t0 = Instant::now();
        if let Some(&first) = candidates.first() {
            return CliqueResult {
                upgrade: Some(vec![first]),
                alt_cliques: Vec::new(),
                forced_total: 0,
                forced_hole: 0,
                initial_universal_hole: 0,
                nodes: 0,
                timed_out: false,
                skipped_too_large: false,
                elapsed_ms: t0.elapsed().as_secs_f64() * 1e3,
            };
        }
        return CliqueResult::empty(t0, false, false);
    }
    let dummy_hole = vec![0u32; k_hole - 1];
    solve_hole_repair_budgeted(
        candidates,
        max_ov,
        &dummy_hole,
        max_alt,
        node_budget,
        time_budget_ms,
        max_bbmc_cands,
        stop,
    )
}

/// Convenience wrapper using default hard candidate cap and no external stop flag.
pub fn solve_snap_back(
    candidates: &[u32],
    max_ov: u32,
    k_hole: usize,
    max_alt: usize,
    node_budget: u64,
    time_budget_ms: u64,
) -> CliqueResult {
    solve_snap_back_budgeted(
        candidates,
        max_ov,
        k_hole,
        max_alt,
        node_budget,
        time_budget_ms,
        DEFAULT_MAX_BBMC_CANDS,
        None,
    )
}

/// Exact maximum clique size on an arbitrary adjacency matrix (for unit testing BBMC vs brute force).
#[cfg(test)]
pub fn exact_max_clique_from_adj(n: usize, adj_bool: &[Vec<bool>]) -> usize {
    let words = n.div_ceil(64);
    let mut adj = vec![0u64; n * words];
    for i in 0..n {
        for j in 0..n {
            if i != j && adj_bool[i][j] {
                adj[i * words + (j >> 6)] |= 1u64 << (j & 63);
            }
        }
    }
    let orig_word: Vec<u32> = (0..n as u32).collect();
    let in_hole = vec![false; n];
    let mut p_init = vec![u64::MAX; words];
    let rem = n & 63;
    if rem != 0 {
        p_init[words - 1] = (1u64 << rem) - 1;
    }

    let mut best = 0usize;
    for target_k in 0..n {
        let mut s = Solver {
            n,
            words,
            adj: &adj,
            orig_word: &orig_word,
            in_hole: &in_hole,
            target_k,
            forced_novelty: 0,
            max_alt: 0,
            node_budget: u64::MAX,
            deadline: Instant::now() + Duration::from_secs(10),
            stop: None,
            nodes: 0,
            timed_out: false,
            upgrade: None,
            alt_cliques: Vec::new(),
            seen_alt_hashes: HashSet::new(),
            hole_hash: 0,
            cur: Vec::with_capacity(n),
        };
        s.expand(&p_init);
        if s.upgrade.is_some() {
            best = target_k + 1;
        } else {
            break;
        }
    }
    best
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::code::Rng;

    fn brute_max_clique(n: usize, adj: &[Vec<bool>]) -> usize {
        let mut best = 0usize;
        for mask in 1usize..(1usize << n) {
            let sz = mask.count_ones() as usize;
            if sz <= best {
                continue;
            }
            let mut ok = true;
            let mut verts: Vec<usize> = Vec::with_capacity(sz);
            for i in 0..n {
                if (mask >> i) & 1 != 0 {
                    for &u in &verts {
                        if !adj[u][i] {
                            ok = false;
                            break;
                        }
                    }
                    if !ok {
                        break;
                    }
                    verts.push(i);
                }
            }
            if ok {
                best = sz;
            }
        }
        best
    }

    #[test]
    fn bbmc_matches_bruteforce_on_random_graphs() {
        let mut rng = Rng::new(0xC0DE_2026);
        for trial in 0..40 {
            let n = 12 + (trial % 7); // 12..18
            let density_pct = 25 + (trial % 5) * 15; // 25%..85%
            let mut adj = vec![vec![false; n]; n];
            for i in 0..n {
                for j in (i + 1)..n {
                    if rng.below(100) < density_pct {
                        adj[i][j] = true;
                        adj[j][i] = true;
                    }
                }
            }
            let expect = brute_max_clique(n, &adj);
            let got = exact_max_clique_from_adj(n, &adj);
            assert_eq!(got, expect, "trial {trial} n={n} density={density_pct}%");
        }
    }

    /// M3 regression test: when kernelization peels a forced NON-HOLE universal vertex,
    /// a residual clique consisting entirely of hole words still forms a valid novel k-clique
    /// and must NOT be discarded!
    #[test]
    fn bbmc_m3_forced_non_hole_universal_vertex_counts_as_novelty() {
        // n=16, w=4, max_ov=1:
        // u_new = 0x000F (bits 0..3) is disjoint from everything else -> universal non-hole vertex!
        // hole_words = {h0, h1, h2} where h0=0x00F0, h1=0x0F00, h2=0xF000 (pairwise disjoint),
        // and we add x_conflict = 0xCC00 that conflicts with h1 & h2 so h1/h2 are NOT universal,
        // while u_new IS universal! Wait: we want k = 3, omega = 3 (no 4-clique!).
        // Set candidates = {u_new, h0, h1, h2} where:
        //   u_new = 0x000F (compat with h0, h1, h2 -> UNIVERSAL!)
        //   h0 = 0x00F0 (compat with h1, h2)
        //   h1 = 0x0F00 (compat with h0, conflicts with h2!)
        //   h2 = 0x0C30? Wait: let's construct exact overlaps <= 1:
        //   u_new = 0b0000_0000_0000_1111 (bits 0,1,2,3) -> ov=0 with bits 4..15!
        //   h0    = 0b0000_0000_1111_0000 (bits 4,5,6,7)
        //   h1    = 0b0000_1111_0000_0000 (bits 8,9,10,11)
        //   h2    = 0b0011_1100_0000_0000 (bits 10,11,12,13) -> ov(h1,h2)=2 > 1 (conflict!)
        //   hole_words = [h0, h1, h2] (k=3, though h1 & h2 conflict, or set h_old=0xF000 not in cands!)
        //   Set hole_words = [h0, h1, 0xF000]: then {u_new, h0, h1} has size 3 = k,
        //   u_new is peeled as forced (forced_novelty=1), residual is {h0, h1, h2},
        //   h0 is peeled as universal (forced_hole=1), residual is {h1, h2} (both in hole? make h2 in hole too!).
        let u_new = 0x000Fu32;
        let h0 = 0x00F0u32;
        let h1 = 0x0F00u32;
        let h2 = 0x3C00u32; // ov(h1,h2)=2 > 1, ov(h0,h2)=0, ov(u_new,h2)=0
        // candidates = [u_new, h0, h1, h2]; max_ov = 1 -> omega = 3 ({u_new, h0, h1} and {u_new, h0, h2}).
        // hole_words = [h0, h1, h2] (k=3). u_new is non-hole and universal -> forced_novelty=1!
        // Residual after peeling u_new & h0 is {h1, h2}, BOTH of which are in `hole_words`!
        let cands = [u_new, h0, h1, h2];
        let hole = [h0, h1, h2];
        let res = solve_hole_repair(&cands, 1, &hole, 8, 100_000, 1000);
        assert!(res.upgrade.is_none(), "omega is 3 == k, no upgrade possible");
        assert!(
            !res.alt_cliques.is_empty(),
            "M3 regression: valid alt cliques {{u_new, h0, h1}} / {{u_new, h0, h2}} were dropped!"
        );
        for (nov, clq) in &res.alt_cliques {
            assert_eq!(clq.len(), 3);
            assert_eq!(*nov, 1);
            assert!(clq.contains(&u_new));
        }
    }

    /// M1 randomized BBMC + kernelization + solve_snap_back exactness test against
    /// independent exhaustive brute force on CW graphs (AUDIT Section 6.5).
    #[test]
    fn bbmc_and_snap_back_match_exhaustive_on_cw_graphs() {
        let mut rng = Rng::new(0x5A17_2026);
        let mut checked = 0usize;
        for trial in 0..250 {
            let n_bits = 16 + (trial % 4) as u32; // 16..19
            let w = 3 + (trial % 3) as u32;       // 3..5
            let max_ov = (trial % 3) as u32;      // 0..2
            let nv = 10 + (trial % 9);            // 10..18 (fast exhaustive 2^18)
            let mut cands = Vec::with_capacity(nv);
            let mut seen = HashSet::new();
            while cands.len() < nv {
                let mut bits: Vec<u32> = (0..n_bits).collect();
                rng.shuffle(&mut bits);
                let mut x = 0u32;
                for &b in bits.iter().take(w as usize) {
                    x |= 1u32 << b;
                }
                if seen.insert(x) {
                    cands.push(x);
                }
            }
            let mut adj = vec![vec![false; nv]; nv];
            for i in 0..nv {
                for j in (i + 1)..nv {
                    if (cands[i] & cands[j]).count_ones() <= max_ov {
                        adj[i][j] = true;
                        adj[j][i] = true;
                    }
                }
            }
            let omega = brute_max_clique(nv, &adj);
            if omega == 0 {
                continue;
            }
            for k in 1..=(omega + 1).min(nv) {
                let hole: Vec<u32> = cands.iter().copied().take(k).collect();
                let res = solve_hole_repair(&cands, max_ov, &hole, 4, 500_000, 1000);
                assert!(!res.timed_out);
                assert_eq!(
                    res.upgrade.is_some(),
                    omega >= k + 1,
                    "upgrade mismatch trial={trial} k={k} omega={omega}"
                );
                if let Some(ref up) = res.upgrade {
                    assert!(up.len() >= k + 1);
                    for a in 0..up.len() {
                        for b in (a + 1)..up.len() {
                            assert!((up[a] & up[b]).count_ones() <= max_ov);
                        }
                    }
                }
                for (_, alt) in &res.alt_cliques {
                    assert_eq!(alt.len(), k);
                    for a in 0..alt.len() {
                        for b in (a + 1)..alt.len() {
                            assert!((alt[a] & alt[b]).count_ones() <= max_ov);
                        }
                    }
                }
                // Also verify solve_snap_back(k_hole = k + 1) finds upgrade iff omega >= k + 1
                let sb = solve_snap_back(&cands, max_ov, k + 1, 2, 500_000, 1000);
                assert_eq!(sb.upgrade.is_some(), omega >= k + 1);
                checked += 1;
            }
        }
        assert!(checked >= 500);
    }
}
