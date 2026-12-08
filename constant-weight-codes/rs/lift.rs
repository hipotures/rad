//! 1-Bit Lift synthetic seeder for odd-weight anomalies: (n, d, w-1) -> (n, d, w).
//!
//! Mathematical structure:
//! Given a valid (n, d, w-1) code C_0 with max overlap t_0 = (w - 1) - d/2,
//! lifting each codeword x_a by setting one 0-bit i_a -> 1 produces x'_a of weight w.
//! A pair (x'_a, x'_b) violates popc(x'_a & x'_b) <= t_0 + 1 if and only if:
//!   1. popc(x_a & x_b) == t_0  (tight kissing pair in C_0), AND
//!   2. bit i_a is 1 in x_b, AND
//!   3. bit i_b is 1 in x_a.
//!
//! We run multi-threaded multi-start tabu search in two phases:
//!   Phase A (Full-set lift): optimize i_a for all M_0 words to minimize total conflict edges,
//!     then extract a large valid subset via minimum-conflict-vertex-cover stripping.
//!   Phase B (Target-size joint subset + bit lift): maintain exactly `target_m` active words
//!     (e.g., M_record + 1) and jointly optimize both lifted bits i_a and active-word swaps
//!     (swapping a conflicting active word with an inactive word at its best lifted bit).
//!     Hitting E == 0 immediately produces a verified valid code of size `target_m`!

use crate::code::{AffineHullF2, CwcParams, Rng, analyze_structure, canonical_code_hash, dist_hist_json, verify_code};
use crate::telemetry::{
    HeartbeatTimer, RunMeta, RunTelemetryWriter, emit_new_best_e, emit_stderr_line, fmt_commas,
    fmt_eta, fmt_hms, stop_requested, utc_now_iso_and_epoch,
};
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Instant;

#[derive(Clone, Debug)]
pub struct LiftConfig {
    pub params_target: CwcParams, // (n, d, w)
    pub target_m: usize,          // e.g. M_record + 1
    pub threads: usize,
    pub restarts_per_thread: usize,
    pub phase_a_steps: usize,
    pub phase_b_steps: usize,
    pub seed: u64,
    pub report_sec: u64,
    pub label: String,
    pub run_dir: Option<PathBuf>,
    pub metrics_sec: u64,
    pub seed_path: String,
    pub seed_sha256: String,
    pub argv: Vec<String>,
}

#[derive(Clone, Debug)]
pub struct LiftOutcome {
    pub base_m: usize,
    pub target_m: usize,
    pub tight_edges: usize,
    /// Best conflict-free valid code found (size may be <, ==, or > target_m).
    pub best_valid: Vec<u32>,
    /// Lowest-conflict code of exact size `target_m` (for Mode B seeding or immediate record if min_target_conflicts == 0).
    pub best_target_words: Vec<u32>,
    pub best_target_conflicts: usize,
    pub best_target_conf_words: usize,
    pub min_full_conflicts: usize,
    pub restarts_done: usize,
    pub restarts_total: usize,
    pub interrupted: bool,
    pub elapsed_sec: f64,
}

struct LiftGraph {
    n: u32,
    m0: usize,
    base_words: Vec<u32>,
    zero_bits: Vec<Vec<u8>>, // available 0-bits for each word a
    tight_adj: Vec<Vec<usize>>,
    tight_edges: usize,
}

impl LiftGraph {
    fn new(p_target: CwcParams, base_words: &[u32]) -> Result<Self, String> {
        let p_base = CwcParams::new(p_target.n, p_target.d, p_target.w - 1)?;
        verify_code(p_base, base_words)?;
        let t0 = p_base.max_overlap();
        let m0 = base_words.len();
        let mut zero_bits = Vec::with_capacity(m0);
        for &x in base_words {
            let mut zb = Vec::with_capacity((p_target.n - p_base.w) as usize);
            for bit in 0..p_target.n {
                if ((x >> bit) & 1) == 0 {
                    zb.push(bit as u8);
                }
            }
            zero_bits.push(zb);
        }
        let mut tight_adj = vec![Vec::new(); m0];
        let mut tight_edges = 0usize;
        for a in 0..m0 {
            let xa = base_words[a];
            for b in (a + 1)..m0 {
                if (xa & base_words[b]).count_ones() == t0 {
                    tight_adj[a].push(b);
                    tight_adj[b].push(a);
                    tight_edges += 1;
                }
            }
        }
        Ok(Self {
            n: p_target.n,
            m0,
            base_words: base_words.to_vec(),
            zero_bits,
            tight_adj,
            tight_edges,
        })
    }

    #[inline]
    fn conflicts(&self, a: usize, bit_a: u8, b: usize, bit_b: u8) -> bool {
        (((self.base_words[b] >> bit_a) & 1) & ((self.base_words[a] >> bit_b) & 1)) != 0
    }
}

/// Extract a large conflict-free subset from a lifted word set by iteratively removing
/// the highest-conflict word (breaking ties randomly).
fn greedy_strip_valid(g: &LiftGraph, active: &[bool], bit: &[u8], rng: &mut Rng) -> Vec<usize> {
    let mut keep = active.to_vec();
    let mut deg = vec![0u32; g.m0];
    for a in 0..g.m0 {
        if !keep[a] {
            continue;
        }
        let ba = bit[a];
        for &b in &g.tight_adj[a] {
            if b > a && keep[b] && g.conflicts(a, ba, b, bit[b]) {
                deg[a] += 1;
                deg[b] += 1;
            }
        }
    }
    loop {
        let mut worst_deg = 0u32;
        let mut worst_idx = usize::MAX;
        let mut ties = 0u32;
        for a in 0..g.m0 {
            if keep[a] && deg[a] > 0 {
                if deg[a] > worst_deg {
                    worst_deg = deg[a];
                    worst_idx = a;
                    ties = 1;
                } else if deg[a] == worst_deg {
                    ties += 1;
                    if rng.below(ties as usize) == 0 {
                        worst_idx = a;
                    }
                }
            }
        }
        if worst_idx == usize::MAX {
            break;
        }
        keep[worst_idx] = false;
        let bw = bit[worst_idx];
        deg[worst_idx] = 0;
        for &b in &g.tight_adj[worst_idx] {
            if keep[b] && g.conflicts(worst_idx, bw, b, bit[b]) {
                deg[b] -= 1;
            }
        }
    }
    (0..g.m0).filter(|&a| keep[a]).collect()
}

/// Exact verification of active conflict energy and per-word conflict counts.
fn recompute_active_conflicts(g: &LiftGraph, active: &[bool], bit: &[u8]) -> (usize, Vec<u32>) {
    let mut cdeg = vec![0u32; g.m0];
    let mut edges = 0usize;
    for a in 0..g.m0 {
        if !active[a] {
            continue;
        }
        let ba = bit[a];
        for &b in &g.tight_adj[a] {
            if b > a && active[b] && g.conflicts(a, ba, b, bit[b]) {
                cdeg[a] += 1;
                cdeg[b] += 1;
                edges += 1;
            }
        }
    }
    (edges, cdeg)
}

/// Evaluate how many active tight neighbors of `a` would conflict with `a` if `a` uses `cand_bit`.
#[inline]
fn eval_word_bit_conflicts(g: &LiftGraph, active: &[bool], bit: &[u8], a: usize, cand_bit: u8) -> u32 {
    let xa = g.base_words[a];
    let mut c = 0u32;
    for &b in &g.tight_adj[a] {
        if active[b] && (((xa >> bit[b]) & 1) != 0) && (((g.base_words[b] >> cand_bit) & 1) != 0) {
            c += 1;
        }
    }
    c
}

/// Evaluate all available 0-bits for word `a` in one pass over `tight_adj[a]`.
/// Returns `(best_bit, min_conf)` ignoring tabu unless `tabu_until` is provided.
fn eval_all_bits_for_word(
    g: &LiftGraph,
    active: &[bool],
    bit: &[u8],
    a: usize,
    scores: &mut [u32; 32],
) {
    for &zb in &g.zero_bits[a] {
        scores[zb as usize] = 0;
    }
    let xa = g.base_words[a];
    // Bitmask of zero bits of a is (!xa) & word_mask; only neighbors b with bit[b] in x_a contribute!
    for &b in &g.tight_adj[a] {
        if active[b] && ((xa >> bit[b]) & 1) != 0 {
            let mut m = g.base_words[b] & !xa;
            while m != 0 {
                let tz = m.trailing_zeros() as usize;
                scores[tz] += 1;
                m &= m - 1;
            }
        }
    }
}

fn run_single_restart(g: &LiftGraph, cfg: &LiftConfig, rng: &mut Rng) -> (Vec<u32>, Vec<u32>, usize, usize, usize) {
    let m0 = g.m0;
    let target_m = cfg.target_m.min(m0);

    // Initialize random bit choices for all M_0 words.
    let mut bit = vec![0u8; m0];
    for a in 0..m0 {
        let z = &g.zero_bits[a];
        bit[a] = z[rng.below(z.len())];
    }

    // ---------------- Phase A: Full-set M_0 Tabu Search ----------------
    let active_all = vec![true; m0];
    let (mut cur_e, mut cdeg) = recompute_active_conflicts(g, &active_all, &bit);
    let mut best_full_e = cur_e;
    let mut best_full_bit = bit.clone();
    let mut tabu = vec![0usize; m0 * 32];
    let mut scores = [0u32; 32];
    let mut conf_list: Vec<usize> = Vec::with_capacity(m0);

    for step in 1..=cfg.phase_a_steps {
        if cur_e == 0 || ((step & 1023) == 0 && stop_requested()) {
            break;
        }
        conf_list.clear();
        for a in 0..m0 {
            if cdeg[a] > 0 {
                conf_list.push(a);
            }
        }
        if conf_list.is_empty() {
            break;
        }

        // Sample up to 32 conflicting words (or all if <= 32) and pick best non-tabu bit move.
        let mut best_delta = i32::MAX;
        let mut best_a = usize::MAX;
        let mut best_b = 0u8;
        let mut ties = 0usize;

        let n_sample = conf_list.len().min(32);
        for s in 0..n_sample {
            let a = if n_sample == conf_list.len() {
                conf_list[s]
            } else {
                conf_list[rng.below(conf_list.len())]
            };
            let old_bit = bit[a];
            let old_c = cdeg[a] as i32;
            eval_all_bits_for_word(g, &active_all, &bit, a, &mut scores);
            for &zb in &g.zero_bits[a] {
                if zb == old_bit {
                    continue;
                }
                let new_c = scores[zb as usize] as i32;
                let delta = new_c - old_c;
                let is_tabu = tabu[a * 32 + zb as usize] > step;
                let aspir = (cur_e as i32 + delta) < (best_full_e as i32);
                if is_tabu && !aspir {
                    continue;
                }
                if delta < best_delta {
                    best_delta = delta;
                    best_a = a;
                    best_b = zb;
                    ties = 1;
                } else if delta == best_delta {
                    ties += 1;
                    if rng.below(ties) == 0 {
                        best_a = a;
                        best_b = zb;
                    }
                }
            }
        }

        if best_a == usize::MAX {
            // Fallback random perturbation on a conflicting word
            best_a = conf_list[rng.below(conf_list.len())];
            let z = &g.zero_bits[best_a];
            best_b = z[rng.below(z.len())];
            if best_b == bit[best_a] {
                continue;
            }
        }

        let old_bit = bit[best_a];
        let tenure = 6 + rng.below(12);
        tabu[best_a * 32 + old_bit as usize] = step + tenure;

        // Incremental update of cdeg and cur_e
        let xa = g.base_words[best_a];
        let mut delta_e: i32 = 0;
        for &nb in &g.tight_adj[best_a] {
            if ((xa >> bit[nb]) & 1) != 0 {
                let was = ((g.base_words[nb] >> old_bit) & 1) as i32;
                let now = ((g.base_words[nb] >> best_b) & 1) as i32;
                let d = now - was;
                if d != 0 {
                    cdeg[nb] = (cdeg[nb] as i32 + d) as u32;
                    delta_e += d;
                }
            }
        }
        cdeg[best_a] = (cdeg[best_a] as i32 + delta_e) as u32;
        cur_e = (cur_e as i32 + delta_e) as usize;
        bit[best_a] = best_b;

        if cur_e < best_full_e {
            best_full_e = cur_e;
            best_full_bit.copy_from_slice(&bit);
        }
    }

    // Extract best valid subset from Phase A solution (try 8 greedy strips)
    let mut best_valid_idx = greedy_strip_valid(g, &active_all, &best_full_bit, rng);
    for _ in 0..7 {
        let cand = greedy_strip_valid(g, &active_all, &best_full_bit, rng);
        if cand.len() > best_valid_idx.len() {
            best_valid_idx = cand;
        }
    }

    // ---------------- Phase B: Joint Subset (exact size target_m) + Bit Tabu Search ----------------
    bit.copy_from_slice(&best_full_bit);
    let mut active = vec![true; m0];
    // Trim from m0 down to target_m by iteratively dropping the highest-conflict word.
    let (mut e_b, mut cdeg_b) = recompute_active_conflicts(g, &active, &bit);
    let mut active_cnt = m0;
    while active_cnt > target_m {
        let mut worst_deg = 0u32;
        let mut worst_a = usize::MAX;
        let mut ties = 0usize;
        for a in 0..m0 {
            if active[a] {
                if worst_a == usize::MAX || cdeg_b[a] > worst_deg {
                    worst_deg = cdeg_b[a];
                    worst_a = a;
                    ties = 1;
                } else if cdeg_b[a] == worst_deg {
                    ties += 1;
                    if rng.below(ties) == 0 {
                        worst_a = a;
                    }
                }
            }
        }
        active[worst_a] = false;
        active_cnt -= 1;
        let bw = bit[worst_a];
        e_b -= cdeg_b[worst_a] as usize;
        cdeg_b[worst_a] = 0;
        for &nb in &g.tight_adj[worst_a] {
            if active[nb] && g.conflicts(worst_a, bw, nb, bit[nb]) {
                cdeg_b[nb] -= 1;
            }
        }
    }

    let mut best_b_e = e_b;
    let mut best_b_active = active.clone();
    let mut best_b_bit = bit.clone();
    let mut tabu_bit = vec![0usize; m0 * 32];
    let mut tabu_swap = vec![0usize; m0];

    let mut inactive_list: Vec<usize> = Vec::with_capacity(m0);

    for step in 1..=cfg.phase_b_steps {
        if e_b == 0 || ((step & 1023) == 0 && stop_requested()) {
            break;
        }
        conf_list.clear();
        inactive_list.clear();
        for a in 0..m0 {
            if active[a] {
                if cdeg_b[a] > 0 {
                    conf_list.push(a);
                }
            } else {
                inactive_list.push(a);
            }
        }
        if conf_list.is_empty() {
            break;
        }

        // Candidate Move Type 1: change lifted bit of an active conflicting word
        let mut best_move_kind = 0u8; // 1 = bit change, 2 = word swap
        let mut best_delta = i32::MAX;
        let mut best_a = usize::MAX;
        let mut best_new_bit = 0u8;
        let mut best_in = usize::MAX;
        let mut best_in_bit = 0u8;
        let mut ties = 0usize;

        let n_sample_a = conf_list.len().min(32);
        for s in 0..n_sample_a {
            let a = if n_sample_a == conf_list.len() {
                conf_list[s]
            } else {
                conf_list[rng.below(conf_list.len())]
            };
            let old_bit = bit[a];
            let old_c = cdeg_b[a] as i32;
            eval_all_bits_for_word(g, &active, &bit, a, &mut scores);
            for &zb in &g.zero_bits[a] {
                if zb == old_bit {
                    continue;
                }
                let delta = scores[zb as usize] as i32 - old_c;
                let is_tabu = tabu_bit[a * 32 + zb as usize] > step;
                let aspir = (e_b as i32 + delta) < (best_b_e as i32);
                if is_tabu && !aspir {
                    continue;
                }
                if delta < best_delta {
                    best_delta = delta;
                    best_move_kind = 1;
                    best_a = a;
                    best_new_bit = zb;
                    ties = 1;
                } else if delta == best_delta {
                    ties += 1;
                    if rng.below(ties) == 0 {
                        best_move_kind = 1;
                        best_a = a;
                        best_new_bit = zb;
                    }
                }
            }
        }

        // Candidate Move Type 2: swap a conflicting active word `a_out` with an inactive word `b_in`
        // at `b_in`'s optimal lifted bit!
        if !inactive_list.is_empty() {
            // Pick highest-conflict active word (or random conflicting word) as `a_out`
            let n_out = conf_list.len().min(6);
            let n_in = inactive_list.len().min(12);
            for _ in 0..n_out {
                let a_out = conf_list[rng.below(conf_list.len())];
                let old_c = cdeg_b[a_out] as i32;
                let out_bit = bit[a_out];
                // Temporarily deactivate a_out conceptually when scoring b_in
                active[a_out] = false;
                for _ in 0..n_in {
                    let b_in = inactive_list[rng.below(inactive_list.len())];
                    eval_all_bits_for_word(g, &active, &bit, b_in, &mut scores);
                    let mut min_in_c = u32::MAX;
                    let mut min_in_zb = g.zero_bits[b_in][0];
                    for &zb in &g.zero_bits[b_in] {
                        let sc = scores[zb as usize];
                        if sc < min_in_c {
                            min_in_c = sc;
                            min_in_zb = zb;
                        }
                    }
                    let delta = min_in_c as i32 - old_c;
                    let is_tabu = tabu_swap[b_in] > step || tabu_swap[a_out] > step;
                    let aspir = (e_b as i32 + delta) < (best_b_e as i32);
                    if is_tabu && !aspir {
                        continue;
                    }
                    if delta < best_delta {
                        best_delta = delta;
                        best_move_kind = 2;
                        best_a = a_out;
                        best_in = b_in;
                        best_in_bit = min_in_zb;
                        ties = 1;
                    } else if delta == best_delta {
                        ties += 1;
                        if rng.below(ties) == 0 {
                            best_move_kind = 2;
                            best_a = a_out;
                            best_in = b_in;
                            best_in_bit = min_in_zb;
                        }
                    }
                }
                active[a_out] = true;
                let _ = out_bit;
            }
        }

        if best_move_kind == 1 {
            let old_bit = bit[best_a];
            tabu_bit[best_a * 32 + old_bit as usize] = step + 7 + rng.below(14);
            let xa = g.base_words[best_a];
            let mut delta_e: i32 = 0;
            for &nb in &g.tight_adj[best_a] {
                if active[nb] && ((xa >> bit[nb]) & 1) != 0 {
                    let was = ((g.base_words[nb] >> old_bit) & 1) as i32;
                    let now = ((g.base_words[nb] >> best_new_bit) & 1) as i32;
                    let d = now - was;
                    if d != 0 {
                        cdeg_b[nb] = (cdeg_b[nb] as i32 + d) as u32;
                        delta_e += d;
                    }
                }
            }
            cdeg_b[best_a] = (cdeg_b[best_a] as i32 + delta_e) as u32;
            e_b = (e_b as i32 + delta_e) as usize;
            bit[best_a] = best_new_bit;
        } else if best_move_kind == 2 {
            // Remove best_a
            let old_bit = bit[best_a];
            active[best_a] = false;
            e_b -= cdeg_b[best_a] as usize;
            cdeg_b[best_a] = 0;
            for &nb in &g.tight_adj[best_a] {
                if active[nb] && g.conflicts(best_a, old_bit, nb, bit[nb]) {
                    cdeg_b[nb] -= 1;
                }
            }
            // Insert best_in with best_in_bit
            active[best_in] = true;
            bit[best_in] = best_in_bit;
            let mut new_c = 0u32;
            for &nb in &g.tight_adj[best_in] {
                if active[nb] && g.conflicts(best_in, best_in_bit, nb, bit[nb]) {
                    cdeg_b[nb] += 1;
                    new_c += 1;
                }
            }
            cdeg_b[best_in] = new_c;
            e_b += new_c as usize;
            let tenure = 8 + rng.below(16);
            tabu_swap[best_a] = step + tenure;
            tabu_swap[best_in] = step + tenure;
        } else {
            // Fallback: random bit flip on a conflicting word
            let a = conf_list[rng.below(conf_list.len())];
            let z = &g.zero_bits[a];
            let nb_bit = z[rng.below(z.len())];
            if nb_bit != bit[a] {
                let old_bit = bit[a];
                let xa = g.base_words[a];
                let mut delta_e: i32 = 0;
                for &nb in &g.tight_adj[a] {
                    if active[nb] && ((xa >> bit[nb]) & 1) != 0 {
                        let was = ((g.base_words[nb] >> old_bit) & 1) as i32;
                        let now = ((g.base_words[nb] >> nb_bit) & 1) as i32;
                        let d = now - was;
                        if d != 0 {
                            cdeg_b[nb] = (cdeg_b[nb] as i32 + d) as u32;
                            delta_e += d;
                        }
                    }
                }
                cdeg_b[a] = (cdeg_b[a] as i32 + delta_e) as u32;
                e_b = (e_b as i32 + delta_e) as usize;
                bit[a] = nb_bit;
            }
        }

        if e_b < best_b_e {
            best_b_e = e_b;
            best_b_active.copy_from_slice(&active);
            best_b_bit.copy_from_slice(&bit);
        }
    }

    // Zero-trust recompute check on Phase B result!
    let (check_e, check_deg) = recompute_active_conflicts(g, &best_b_active, &best_b_bit);
    assert_eq!(
        check_e, best_b_e,
        "1-Bit Lift incremental energy mismatch: {best_b_e} vs {check_e}"
    );
    let conf_words = check_deg.iter().filter(|&&d| d > 0).count();

    // Check if Phase B's stripped valid subset beats Phase A's
    let valid_b_idx = greedy_strip_valid(g, &best_b_active, &best_b_bit, rng);
    let best_valid_words: Vec<u32> = if valid_b_idx.len() > best_valid_idx.len() {
        valid_b_idx
            .iter()
            .map(|&a| g.base_words[a] | (1u32 << best_b_bit[a]))
            .collect()
    } else {
        best_valid_idx
            .iter()
            .map(|&a| g.base_words[a] | (1u32 << best_full_bit[a]))
            .collect()
    };

    let best_target_words: Vec<u32> = (0..m0)
        .filter(|&a| best_b_active[a])
        .map(|a| g.base_words[a] | (1u32 << best_b_bit[a]))
        .collect();

    (best_valid_words, best_target_words, best_b_e, conf_words, best_full_e)
}

pub fn run_lift_seed(base_words: &[u32], cfg: &LiftConfig) -> Result<LiftOutcome, String> {
    let t0 = Instant::now();
    let graph = Arc::new(LiftGraph::new(cfg.params_target, base_words)?);
    let restarts_total = cfg.threads * cfg.restarts_per_thread;
    let restarts_done = Arc::new(AtomicUsize::new(0));
    let hull_base = AffineHullF2::from_seed(base_words);
    let seed_hash = canonical_code_hash(base_words);
    let tel_opt = if let Some(ref rdir) = cfg.run_dir {
        let meta = RunMeta {
            run_id: String::new(),
            label: cfg.label.clone(),
            mode: "lift-seed".into(),
            n: cfg.params_target.n,
            d: cfg.params_target.d,
            w: cfg.params_target.w,
            base_record_m: cfg.target_m.saturating_sub(1),
            target_m: cfg.target_m.min(graph.m0),
            islands: cfg.threads,
            budget_sec: 0.0,
            seed_path: cfg.seed_path.clone(),
            seed_sha256: cfg.seed_sha256.clone(),
            seed_hash,
            seed_hull_dim: hull_base.dim,
            seed_linear_rank: hull_base.linear_rank,
            argv: cfg.argv.clone(),
            started_utc: String::new(),
            resumed_count: 0,
        };
        Some(RunTelemetryWriter::open(rdir, meta, cfg.metrics_sec, false)?)
    } else {
        None
    };
    let best_state: Arc<
        Mutex<(
            Option<(Vec<u32>, Vec<u32>, usize, usize, usize)>,
            HeartbeatTimer,
            Option<RunTelemetryWriter>,
        )>,
    > = Arc::new(Mutex::new((None, HeartbeatTimer::new(cfg.report_sec), tel_opt)));

    let mut handles = Vec::with_capacity(cfg.threads);
    for tid in 0..cfg.threads {
        let g = Arc::clone(&graph);
        let st = Arc::clone(&best_state);
        let done_ctr = Arc::clone(&restarts_done);
        let cfg_c = cfg.clone();
        handles.push(std::thread::spawn(move || {
            let mut rng = Rng::new(
                cfg_c.seed ^ (tid as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15),
            );
            for _ in 0..cfg_c.restarts_per_thread {
                if stop_requested() {
                    break;
                }
                let (val_w, tgt_w, tgt_e, tgt_cw, full_e) = run_single_restart(&g, &cfg_c, &mut rng);
                let done = done_ctr.fetch_add(1, Ordering::Relaxed) + 1;
                let mut guard = st.lock().unwrap();
                let mut improved_e = false;
                match &mut guard.0 {
                    None => {
                        guard.0 = Some((val_w, tgt_w, tgt_e, tgt_cw, full_e));
                        improved_e = true;
                    }
                    Some(cur) => {
                        if val_w.len() > cur.0.len() {
                            cur.0 = val_w;
                        }
                        if (tgt_e, tgt_cw) < (cur.2, cur.3) {
                            cur.1 = tgt_w;
                            cur.2 = tgt_e;
                            cur.3 = tgt_cw;
                            improved_e = true;
                        }
                        if full_e < cur.4 {
                            cur.4 = full_e;
                        }
                    }
                }
                if improved_e {
                    if let Some((e_v, cw_v)) = guard.0.as_ref().map(|c| (c.2, c.3)) {
                        let tm = cfg_c.target_m.min(g.m0);
                        emit_new_best_e(tm, 1, e_v as u32, cw_v as u32, cw_v, 0);
                        if let Some(ref mut tw) = guard.2 {
                            tw.emit_event(
                                "NEW_BEST_E",
                                &format!("Lift target M={tm} E={e_v} (cw={cw_v})"),
                                &format!("\"e\":{e_v},\"cw\":{cw_v}"),
                            );
                        }
                    }
                }
                if let Some((bm, e_v, cw_v, full_e)) =
                    guard.0.as_ref().map(|c| (c.0.len(), c.2, c.3, c.4))
                    && let Some(ref mut tw) = guard.2
                    && tw.metrics_due()
                {
                    let (ts, ts_epoch) = utc_now_iso_and_epoch();
                    let el = t0.elapsed().as_secs_f64();
                    let tm = cfg_c.target_m.min(g.m0);
                    let line = format!(
                        "{{\"ts\":\"{ts}\",\"ts_epoch\":{ts_epoch},\"mode\":\"lift-seed\",\"target\":\"A({},{},{})\",\"elapsed_sec\":{el:.2},\"session_elapsed_sec\":{el:.2},\"budget_sec\":0.0,\"moves_per_sec\":0.0,\"cand_swaps_per_sec\":0.0,\"sweeps_per_min\":{:.2},\"total_moves\":{done},\"total_sweeps\":{done},\"gpu_busy_pct\":0.0,\"modeb_ms\":0.0,\"scan_ms\":0.0,\"host_gap_ms\":0.0,\"coh_m\":{tm},\"coh_e_p1\":{e_v},\"coh_e_p2\":null,\"coh_cw\":{cw_v},\"coh_vc\":{cw_v},\"coh_ooh\":0,\"coh_non_mod4\":0,\"best_m\":{bm},\"base_m\":{},\"valid_ooh\":0,\"valid_non_mod4\":0,\"core_drift\":0,\"drift\":0,\"unique_states\":{done},\"duplicates_seen\":0,\"ovf_pct\":0.0,\"too_large_pct\":0.0,\"timeout_pct\":0.0,\"bbmc_p50_ms\":0.0,\"bbmc_p95_ms\":0.0,\"cand_p50\":0,\"cand_p95\":0,\"scan_regrows\":0,\"funnel_submitted\":{restarts_total},\"funnel_completed\":{done},\"funnel_novel_hits\":0,\"funnel_escape_hits\":0,\"funnel_injected\":0,\"funnel_surviving\":0,\"funnel_records\":{},\"dip_entries\":0,\"dip_recoveries\":0,\"isl_e_min\":{e_v},\"isl_e_p10\":{e_v},\"isl_e_p50\":{full_e},\"isl_e_p90\":{full_e},\"isl_e_max\":{full_e},\"isl_stall_p50\":0,\"isl_stall_p90\":0,\"isl_reheat_pct\":0.0,\"isl_injected_alive\":0,\"policies\":{{\"lift_tabu\":{{\"share_pct\":100.0,\"tries\":{done},\"hits\":0,\"escape_hits\":0,\"yield_pct\":0.0,\"mean_e\":{e_v}}}}}}}",
                        cfg_c.params_target.n,
                        cfg_c.params_target.d,
                        cfg_c.params_target.w,
                        done as f64 / (el / 60.0).max(1e-6),
                        cfg_c.target_m.saturating_sub(1),
                        u64::from(e_v == 0),
                    );
                    tw.append_timeseries(&line);
                }
                if guard.1.due() {
                    if let Some(cur) = &guard.0 {
                        let el = t0.elapsed().as_secs_f64();
                        let pct = 100.0 * done as f64 / restarts_total.max(1) as f64;
                        let rate = done as f64 / el.max(1e-6);
                        let eta = (restarts_total.saturating_sub(done)) as f64 / rate.max(1e-6);
                        emit_stderr_line(&format!(
                            "[{} {:3.0}% ETA {}] lift={}/{} ({:.1} rest/s) | best_valid M={} | target M={}: E={} (cw={}) | full_M0 E={}",
                            fmt_hms(el),
                            pct,
                            fmt_eta(eta),
                            fmt_commas(done as u64),
                            fmt_commas(restarts_total as u64),
                            rate,
                            cur.0.len(),
                            cfg_c.target_m.min(g.m0),
                            cur.2,
                            cur.3,
                            cur.4,
                        ));
                    }
                }
            }
        }));
    }
    for h in handles {
        h.join().unwrap();
    }

    let interrupted = stop_requested();
    let done_final = restarts_done.load(Ordering::Relaxed);
    let mut guard = best_state.lock().unwrap();
    let (mut best_valid, mut best_target_words, best_target_conflicts, best_target_conf_words, min_full_conflicts) =
        guard
            .0
            .take()
            .ok_or_else(|| "lift-seed interrupted before completing any restart".to_string())?;
    best_valid.sort_unstable();
    best_target_words.sort_unstable();
    verify_code(cfg.params_target, &best_valid)?;
    if best_target_conflicts == 0 {
        verify_code(cfg.params_target, &best_target_words)?;
    }
    if let Some(ref mut tw) = guard.2 {
        let (ts, ts_epoch) = utc_now_iso_and_epoch();
        let el = t0.elapsed().as_secs_f64();
        let tm = cfg.target_m.min(graph.m0);
        let bm = if best_target_conflicts == 0 { best_target_words.len() } else { best_valid.len() };
        let line = format!(
            "{{\"ts\":\"{ts}\",\"ts_epoch\":{ts_epoch},\"mode\":\"lift-seed\",\"target\":\"A({},{},{})\",\"elapsed_sec\":{el:.2},\"session_elapsed_sec\":{el:.2},\"budget_sec\":0.0,\"moves_per_sec\":0.0,\"cand_swaps_per_sec\":0.0,\"sweeps_per_min\":{:.2},\"total_moves\":{done_final},\"total_sweeps\":{done_final},\"gpu_busy_pct\":0.0,\"modeb_ms\":0.0,\"scan_ms\":0.0,\"host_gap_ms\":0.0,\"coh_m\":{tm},\"coh_e_p1\":{best_target_conflicts},\"coh_e_p2\":null,\"coh_cw\":{best_target_conf_words},\"coh_vc\":{best_target_conf_words},\"coh_ooh\":0,\"coh_non_mod4\":0,\"best_m\":{bm},\"base_m\":{},\"valid_ooh\":0,\"valid_non_mod4\":0,\"core_drift\":0,\"drift\":0,\"unique_states\":{done_final},\"duplicates_seen\":0,\"ovf_pct\":0.0,\"too_large_pct\":0.0,\"timeout_pct\":0.0,\"bbmc_p50_ms\":0.0,\"bbmc_p95_ms\":0.0,\"cand_p50\":0,\"cand_p95\":0,\"scan_regrows\":0,\"funnel_submitted\":{restarts_total},\"funnel_completed\":{done_final},\"funnel_novel_hits\":0,\"funnel_escape_hits\":0,\"funnel_injected\":0,\"funnel_surviving\":0,\"funnel_records\":{},\"dip_entries\":0,\"dip_recoveries\":0,\"isl_e_min\":{best_target_conflicts},\"isl_e_p10\":{best_target_conflicts},\"isl_e_p50\":{min_full_conflicts},\"isl_e_p90\":{min_full_conflicts},\"isl_e_max\":{min_full_conflicts},\"isl_stall_p50\":0,\"isl_stall_p90\":0,\"isl_reheat_pct\":0.0,\"isl_injected_alive\":0,\"policies\":{{\"lift_tabu\":{{\"share_pct\":100.0,\"tries\":{done_final},\"hits\":0,\"escape_hits\":0,\"yield_pct\":0.0,\"mean_e\":{best_target_conflicts}}}}}}}",
            cfg.params_target.n,
            cfg.params_target.d,
            cfg.params_target.w,
            done_final as f64 / (el / 60.0).max(1e-6),
            cfg.target_m.saturating_sub(1),
            u64::from(best_target_conflicts == 0),
        );
        tw.append_timeseries(&line);
        let best_ref = if best_target_conflicts == 0 { &best_target_words } else { &best_valid };
        let best_hull = AffineHullF2::from_seed(best_ref);
        let bst = analyze_structure(best_ref, &best_hull);
        let bdist = dist_hist_json(&bst.dist_hist);
        let spec = format!(
            "{{\"ts\":\"{ts}\",\"ts_epoch\":{ts_epoch},\"n\":{},\"d\":{},\"w\":{},\"seed_m\":{},\"best_m\":{},\"seed_non_mod4_pairs\":0,\"best_non_mod4_pairs\":{},\"seed_dist_hist\":{{}},\"best_dist_hist\":{bdist},\"islands\":[]}}",
            cfg.params_target.n,
            cfg.params_target.d,
            cfg.params_target.w,
            graph.m0,
            best_ref.len(),
            bst.non_mod4_pairs,
        );
        tw.write_spectrum_atomic(&spec);
        tw.finish(
            interrupted,
            &format!("Lift finished: restarts={done_final}/{restarts_total} best_valid_M={} target_E={best_target_conflicts}", best_valid.len()),
        );
    }
    drop(guard);
    let _ = eval_word_bit_conflicts; // keep helper available
    let _ = graph.n;

    Ok(LiftOutcome {
        base_m: graph.m0,
        target_m: cfg.target_m.min(graph.m0),
        tight_edges: graph.tight_edges,
        best_valid,
        best_target_words,
        best_target_conflicts,
        best_target_conf_words,
        min_full_conflicts,
        restarts_done: done_final,
        restarts_total,
        interrupted,
        elapsed_sec: t0.elapsed().as_secs_f64(),
    })
}
