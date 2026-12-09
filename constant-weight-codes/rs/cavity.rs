//! Exact Low-Energy Cavity Destroy & Repair + Iterated Basin-Hopping Solver (`cwc cavity`).
//!
//! Exploits the GPU Mode-A3 exact cavity scanner (`scan_min_e_cavities`) to find every word
//! `x` in `C(n, w) \ C` achieving minimum single-word insertion energy `E_min(C)` (plus optional
//! slack), then attacks those cavities directly:
//!   1. Single-cavity forced insertion: locks `x` into `C_base = (C \ (N(x) U R)) U {x}` so the
//!      original code `C` is strictly forbidden, then runs exact Mode-A + BBMC to find either an
//!      immediate `M+1` record or genuinely novel valid `M`-word codes containing `x`.
//!   2. Compatible cavity-pair forced insertion: finds compatible pairs `(x1, x2)` whose conflict
//!      sets `N(x1)` and `N(x2)` overlap maximally, locks both into `C_base`, and runs Mode-A + BBMC.
//!   3. Iterated basin hopping: every novel valid `M`-word code `C'` is immediately scanned on GPU
//!      for its exact `E_min(C')` and distance-histogram signature (`dist_hist`); codes with lower
//!      `E_min`, non-isomorphic `dist_hist`, or higher drift enter the priority frontier.

use crate::code::{
    AffineHullF2, CwcParams, Rng, analyze_structure, canonical_code_hash, dist_hist_json,
    save_canonical_hex, seed_drift, verify_code,
};
use crate::dr::{percentile_f64, percentile_u32};
use crate::gpu::GpuScanner;
use crate::maxclique::solve_snap_back_budgeted;
use crate::telemetry::{
    HeartbeatTimer, RunEndSummary, RunMeta, RunTelemetryWriter, emit_end_summary,
    emit_hull_escape, emit_new_record, emit_stderr_line, fmt_budget, fmt_commas, stop_flag,
    stop_requested, utc_now_iso_and_epoch,
};
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, mpsc};
use std::time::{Duration, Instant};

pub struct CavitySearchConfig {
    pub params: CwcParams,
    pub seconds: f64,
    pub e_slack: u32,
    pub extra_r_list: Vec<usize>,
    pub pair_attack: bool,
    pub max_cavities_per_basin: usize,
    pub max_frontier: usize,
    pub max_saved_basins: usize,
    pub max_scan_cap: u32,
    pub max_bbmc_cands: usize,
    pub bbmc_node_budget: u64,
    pub bbmc_time_ms: u64,
    pub workers: usize,
    pub seed: u64,
    pub out_dir: PathBuf,
    pub records_dir: PathBuf,
    pub label: String,
    pub report_sec: u64,
    pub run_dir: Option<PathBuf>,
    pub metrics_sec: u64,
    pub seed_path: String,
    pub seed_sha256: String,
    pub argv: Vec<String>,
}

#[derive(Debug)]
pub struct CavitySearchSummary {
    pub label: String,
    pub base_record_m: usize,
    pub best_valid_size: usize,
    pub seed_e_min: u32,
    pub seed_e_min_count: usize,
    pub best_e_min: u32,
    pub elapsed_sec: f64,
    pub scans_run: u64,
    pub bbmc_submitted: u64,
    pub bbmc_completed: u64,
    pub bbmc_timeouts: u64,
    pub bbmc_too_large: u64,
    pub scan_overflows: u64,
    pub scan_regrows: u64,
    pub distinct_m_codes: usize,
    pub distinct_dist_hists: usize,
    pub max_valid_drift: usize,
    pub max_valid_ooh: usize,
    pub record_paths: Vec<PathBuf>,
}

#[derive(Clone)]
struct BasinState {
    code: Vec<u32>,
    hash: u64,
    is_novel_sig: bool,
    drift: usize,
    e_min: u32,
    cavities: Vec<(u32, u16)>,
    visits: usize,
}

struct CavityJob {
    base_hash: u64,
    valid_base: Vec<u32>,
    candidates: Vec<u32>,
    /// Target clique size needed for an `M + 1` upgrade (`target_m - valid_base.len()`).
    /// `solve_snap_back_budgeted(..., k_for_upgrade, ...)` returns `upgrade` of size `>= k_for_upgrade`
    /// (`valid_base.len() + k_for_upgrade = M + 1`) and `alt_cliques` of size `k_for_upgrade - 1`
    /// (`valid_base.len() + k_for_upgrade - 1 = M`).
    k_for_upgrade: usize,
}

struct CavityOutcome {
    base_hash: u64,
    bbmc_ms: f64,
    cand_len: u32,
    timed_out: bool,
    skipped_too_large: bool,
    upgrade_code: Option<Vec<u32>>,
    alt_codes: Vec<Vec<u32>>,
}

/// Indices of codewords in `code` conflicting with `x` (`popc(x & c) > max_ov`).
fn conflict_indices(code: &[u32], x: u32, max_ov: u32) -> Vec<usize> {
    code.iter()
        .enumerate()
        .filter(|&(_, &c)| (x & c).count_ones() > max_ov)
        .map(|(i, _)| i)
        .collect()
}

/// Rank all codewords outside `excluded` by proximity to `anchors` (descending sum of overlaps
/// + max overlap tie-break), for radial shell expansion around a cavity's conflict neighborhood.
fn rank_shell_neighbors(code: &[u32], excluded: &[bool], anchors: &[u32]) -> Vec<usize> {
    let mut scored: Vec<(u32, u32, usize)> = Vec::with_capacity(code.len());
    for (i, &w) in code.iter().enumerate() {
        if excluded[i] {
            continue;
        }
        let mut sum_ov = 0u32;
        let mut max_ov_a = 0u32;
        for &a in anchors {
            let ov = (w & a).count_ones();
            sum_ov += ov;
            if ov > max_ov_a {
                max_ov_a = ov;
            }
        }
        scored.push((sum_ov, max_ov_a, i));
    }
    scored.sort_unstable_by(|a, b| b.0.cmp(&a.0).then_with(|| b.1.cmp(&a.1)).then_with(|| a.2.cmp(&b.2)));
    scored.into_iter().map(|(_, _, idx)| idx).collect()
}

/// Choose `r` additional shell words from `ranked`: on pass 0 take exact top-`r` deterministic
/// radial shell; on pass >= 1 sample without replacement from top `min(ranked.len(), max(2*r+4, 12))`.
fn select_extra_shell(ranked: &[usize], r: usize, pass: usize, rng: &mut Rng) -> Vec<usize> {
    if r == 0 || ranked.is_empty() {
        return Vec::new();
    }
    let take_r = r.min(ranked.len());
    if pass == 0 {
        return ranked[..take_r].to_vec();
    }
    let pool_len = (r * 2 + 6 + pass * 2).min(ranked.len()).max(take_r);
    let mut pool = ranked[..pool_len].to_vec();
    rng.shuffle(&mut pool);
    pool.truncate(take_r);
    pool
}

/// Shuffle `(word, energy)` entries uniformly within each equal-energy group (preserving ascending E order)
/// so truncating to `max_cavities_per_basin` or slicing pass 0 never biases toward low bitmask values.
fn shuffle_within_energy_groups(cavs: &mut [(u32, u16)], rng: &mut Rng) {
    let mut i = 0;
    while i < cavs.len() {
        let mut j = i + 1;
        while j < cavs.len() && cavs[j].1 == cavs[i].1 {
            j += 1;
        }
        if j - i > 1 {
            rng.shuffle(&mut cavs[i..j]);
        }
        i = j;
    }
}

#[cfg(not(feature = "gpu"))]
pub fn run_cavity_search(
    _ref_seed_code: &[u32],
    _cfg: &CavitySearchConfig,
) -> Result<CavitySearchSummary, String> {
    Err("cwc was built without the `gpu` feature; rebuild with default features (CUDA) for this command".to_string())
}

#[cfg(feature = "gpu")]
pub fn run_cavity_search(
    ref_seed_code: &[u32],
    cfg: &CavitySearchConfig,
) -> Result<CavitySearchSummary, String> {
    let p = cfg.params;
    verify_code(p, ref_seed_code)?;
    std::fs::create_dir_all(&cfg.out_dir)
        .map_err(|e| format!("{}: {e}", cfg.out_dir.display()))?;
    std::fs::create_dir_all(&cfg.records_dir)
        .map_err(|e| format!("{}: {e}", cfg.records_dir.display()))?;

    let base_m = ref_seed_code.len();
    let target_m = base_m + 1;
    let max_ov = p.max_overlap();
    let seed_hash = canonical_code_hash(ref_seed_code);
    let seed_set: HashSet<u32> = ref_seed_code.iter().copied().collect();
    let hull = AffineHullF2::from_seed(ref_seed_code);
    let seed_stats = analyze_structure(ref_seed_code, &hull);
    let seed_dist_sig = dist_hist_json(&seed_stats.dist_hist);
    let mut rng = Rng::new(cfg.seed);

    let mut scanner = GpuScanner::new(p, 32_768.min(cfg.max_scan_cap))?;
    let (seed_e_min, seed_cav) = scanner.scan_min_e_cavities(ref_seed_code, cfg.e_slack, 65_536)?;
    let seed_e_min_count = seed_cav
        .words
        .iter()
        .filter(|&&(_, e)| e as u32 == seed_e_min)
        .count();

    emit_stderr_line(&format!(
        "Cavity scan {}: A({},{},{}) M={} | exact E_min={} ({} words at E={}, {} total <= E={}{}) in {:.2} ms | hull_dim={}/{}",
        cfg.label,
        p.n,
        p.d,
        p.w,
        base_m,
        seed_e_min,
        seed_e_min_count,
        seed_e_min,
        seed_cav.words.len(),
        seed_cav.max_e,
        if seed_cav.overflowed { ", truncated" } else { "" },
        seed_cav.kernel_ms,
        hull.dim,
        p.n - 1,
    ));

    let mut tel = if let Some(ref rdir) = cfg.run_dir {
        let meta = RunMeta {
            run_id: String::new(),
            label: cfg.label.clone(),
            mode: "cavity".into(),
            n: p.n,
            d: p.d,
            w: p.w,
            base_record_m: base_m,
            target_m,
            islands: 0,
            budget_sec: cfg.seconds,
            seed_path: cfg.seed_path.clone(),
            seed_sha256: cfg.seed_sha256.clone(),
            seed_hash,
            seed_hull_dim: hull.dim,
            seed_linear_rank: hull.linear_rank,
            argv: cfg.argv.clone(),
            started_utc: String::new(),
            resumed_count: 0,
        };
        Some(RunTelemetryWriter::open(rdir, meta, cfg.metrics_sec, false)?)
    } else {
        None
    };

    let mut record_paths: Vec<PathBuf> = Vec::new();
    let mut saved_record_hashes: HashSet<u64> = HashSet::new();
    const MAX_SAVED_SAME_M_RECORDS: usize = 64;
    let mut saved_at_best_m: usize = 0;
    let mut best_valid_size = base_m;
    let mut best_valid_code = ref_seed_code.to_vec();
    let mut max_valid_drift = 0usize;
    let mut max_valid_ooh = 0usize;
    let mut best_e_min = seed_e_min;

    // Immediate E_min == 0 check (if seed wasn't maximal!).
    if seed_e_min == 0 {
        for &(xw, e) in &seed_cav.words {
            if e == 0 {
                let mut rec = ref_seed_code.to_vec();
                rec.push(xw);
                rec.sort_unstable();
                verify_code(p, &rec)?;
                let h = canonical_code_hash(&rec);
                if saved_record_hashes.insert(h) {
                    best_valid_size = rec.len();
                    best_valid_code = rec.clone();
                    let rpath = cfg
                        .records_dir
                        .join(format!("{}_M{}_cavity_direct_{h:016x}.hex", cfg.label, rec.len()));
                    save_canonical_hex(&rpath, p, &rec)?;
                    emit_new_record(rec.len(), base_m, &rpath);
                    record_paths.push(rpath);
                }
            }
        }
    }

    let mut seen_code_hashes: HashSet<u64> = HashSet::with_capacity(4096);
    seen_code_hashes.insert(seed_hash);
    let mut seen_dist_sigs: HashSet<String> = HashSet::new();
    seen_dist_sigs.insert(seed_dist_sig.clone());
    let mut seen_base_hashes: HashSet<u64> = HashSet::with_capacity(65_536);

    let mut seed_cav_words = seed_cav.words;
    shuffle_within_energy_groups(&mut seed_cav_words, &mut rng);
    seed_cav_words.truncate(cfg.max_cavities_per_basin);
    let mut frontier: Vec<BasinState> = vec![BasinState {
        code: ref_seed_code.to_vec(),
        hash: seed_hash,
        is_novel_sig: false,
        drift: 0,
        e_min: seed_e_min,
        cavities: seed_cav_words,
        visits: 0,
    }];

    // Background CPU BBMC worker pool overlapped with RTX 4090 Mode-A scans.
    let n_workers = cfg.workers.max(1);
    let (job_tx, job_rx) = mpsc::sync_channel::<CavityJob>(n_workers * 3 + 4);
    let (res_tx, res_rx) = mpsc::channel::<CavityOutcome>();
    let job_rx = Arc::new(std::sync::Mutex::new(job_rx));
    let worker_abort = Arc::new(AtomicBool::new(false));
    let mut worker_handles = Vec::with_capacity(n_workers);
    for _ in 0..n_workers {
        let rx_c = Arc::clone(&job_rx);
        let tx_c = res_tx.clone();
        let abort_c = Arc::clone(&worker_abort);
        let max_bbmc_cands = cfg.max_bbmc_cands;
        let node_budget = cfg.bbmc_node_budget;
        let time_ms = cfg.bbmc_time_ms;
        worker_handles.push(std::thread::spawn(move || {
            loop {
                if stop_requested() || abort_c.load(Ordering::Relaxed) {
                    break;
                }
                let job = {
                    let g = rx_c.lock().unwrap();
                    match g.recv() {
                        Ok(j) => j,
                        Err(_) => break,
                    }
                };
                if stop_requested() || abort_c.load(Ordering::Relaxed) {
                    let _ = tx_c.send(CavityOutcome {
                        base_hash: job.base_hash,
                        bbmc_ms: 0.0,
                        cand_len: job.candidates.len() as u32,
                        timed_out: true,
                        skipped_too_large: false,
                        upgrade_code: None,
                        alt_codes: Vec::new(),
                    });
                    break;
                }
                let cand_len = job.candidates.len() as u32;
                let clq = solve_snap_back_budgeted(
                    &job.candidates,
                    max_ov,
                    job.k_for_upgrade,
                    8,
                    node_budget,
                    time_ms,
                    max_bbmc_cands,
                    Some(if stop_requested() { stop_flag() } else { &abort_c }),
                );
                let upgrade_code = clq.upgrade.map(|up| {
                    let mut full = job.valid_base.clone();
                    full.extend_from_slice(&up);
                    full.sort_unstable();
                    full
                });
                let alt_codes: Vec<Vec<u32>> = clq
                    .alt_cliques
                    .into_iter()
                    .map(|(_, alt)| {
                        let mut full = job.valid_base.clone();
                        full.extend_from_slice(&alt);
                        full.sort_unstable();
                        full
                    })
                    .collect();
                let _ = tx_c.send(CavityOutcome {
                    base_hash: job.base_hash,
                    bbmc_ms: clq.elapsed_ms,
                    cand_len,
                    timed_out: clq.timed_out,
                    skipped_too_large: clq.skipped_too_large,
                    upgrade_code,
                    alt_codes,
                });
            }
        }));
    }
    drop(res_tx);

    let t0 = Instant::now();
    let deadline = t0 + Duration::from_secs_f64(cfg.seconds);
    let mut hb = HeartbeatTimer::new(cfg.report_sec);

    let mut scans_run = 1u64;
    let mut bbmc_submitted = 0u64;
    let mut bbmc_completed = 0u64;
    let mut bbmc_timeouts = 0u64;
    let mut bbmc_too_large = 0u64;
    let mut scan_overflows = 0u64;
    let mut scan_regrows = 0u64;
    let mut saved_basins = 0usize;
    let mut gpu_scan_ms = seed_cav.kernel_ms as f64;
    let mut recent_bbmc_ms: Vec<f64> = Vec::with_capacity(512);
    let mut recent_cand_len: Vec<u32> = Vec::with_capacity(512);
    let mut prev_tel_wall = t0;
    let mut prev_tel_scans = scans_run;
    let mut prev_tel_scan_ms = gpu_scan_ms;

    if let Some(ref mut tw) = tel {
        let (ts, epoch) = utc_now_iso_and_epoch();
        let spec = format!(
            "{{\"ts\":\"{ts}\",\"ts_epoch\":{epoch},\"n\":{},\"d\":{},\"w\":{},\"seed_m\":{base_m},\"best_m\":{best_valid_size},\"seed_non_mod4_pairs\":{},\"best_non_mod4_pairs\":{},\"seed_dist_hist\":{seed_dist_sig},\"best_dist_hist\":{seed_dist_sig},\"islands\":[]}}",
            p.n,
            p.d,
            p.w,
            seed_stats.non_mod4_pairs,
            seed_stats.non_mod4_pairs,
        );
        tw.write_spectrum_atomic(&spec);
    }

    let emit_tel_if_due = |tel: &mut Option<RunTelemetryWriter>,
                           prev_tel_wall: &mut Instant,
                           prev_tel_scans: &mut u64,
                           prev_tel_scan_ms: &mut f64,
                           scans_run: u64,
                           gpu_scan_ms: f64,
                           bbmc_submitted: u64,
                           bbmc_completed: u64,
                           bbmc_timeouts: u64,
                           bbmc_too_large: u64,
                           scan_overflows: u64,
                           best_valid_size: usize,
                           best_valid_code: &[u32],
                           best_e_min: u32,
                           max_valid_drift: usize,
                           max_valid_ooh: usize,
                           distinct_m_codes: usize,
                           distinct_dist_hists: usize,
                           recent_bbmc_ms: &[f64],
                           recent_cand_len: &[u32]| {
        if let Some(tw) = tel {
            if tw.metrics_due() {
                let now_i = Instant::now();
                let dt_ms = now_i.duration_since(*prev_tel_wall).as_secs_f64() * 1e3;
                let d_scans = scans_run.saturating_sub(*prev_tel_scans);
                let d_scan_ms = (gpu_scan_ms - *prev_tel_scan_ms).max(0.0);
                let host_gap = (dt_ms - d_scan_ms).max(0.0);
                *prev_tel_wall = now_i;
                *prev_tel_scans = scans_run;
                *prev_tel_scan_ms = gpu_scan_ms;

                let (ts, epoch) = utc_now_iso_and_epoch();
                let el = t0.elapsed().as_secs_f64();
                let sweeps_per_min = (d_scans as f64) * 60_000.0 / dt_ms.max(1e-3);
                let gpu_pct = (100.0 * d_scan_ms / dt_ms.max(1e-3)).clamp(0.0, 100.0);
                let ovf_pct = if scans_run > 0 { 100.0 * scan_overflows as f64 / scans_run as f64 } else { 0.0 };
                let tl_pct = if scans_run > 0 { 100.0 * bbmc_too_large as f64 / scans_run as f64 } else { 0.0 };
                let to_pct = if bbmc_completed > 0 { 100.0 * bbmc_timeouts as f64 / bbmc_completed as f64 } else { 0.0 };
                let b_p50 = percentile_f64(recent_bbmc_ms, 0.50);
                let b_p95 = percentile_f64(recent_bbmc_ms, 0.95);
                let c_p50 = percentile_u32(recent_cand_len, 0.50);
                let c_p95 = percentile_u32(recent_cand_len, 0.95);
                let best_nm4 = analyze_structure(best_valid_code, &hull).non_mod4_pairs;
                let line = format!(
                    "{{\"ts\":\"{ts}\",\"ts_epoch\":{epoch},\"elapsed_sec\":{el:.2},\"budget_sec\":{:.2},\"pct\":{:.2},\"mode\":\"cavity\",\"target\":\"A({},{},{})\",\"sweeps_per_min\":{sweeps_per_min:.1},\"gpu_busy_pct\":{gpu_pct:.2},\"modeb_ms\":0.0,\"scan_ms\":{d_scan_ms:.2},\"host_gap_ms\":{host_gap:.2},\"best_m\":{best_valid_size},\"coh_e_p1\":{best_e_min},\"valid_ooh\":{max_valid_ooh},\"valid_non_mod4\":{best_nm4},\"core_drift\":{max_valid_drift},\"drift\":{max_valid_drift},\"unique_states\":{distinct_m_codes},\"ovf_pct\":{ovf_pct:.2},\"too_large_pct\":{tl_pct:.2},\"timeout_pct\":{to_pct:.2},\"bbmc_p50_ms\":{b_p50:.3},\"bbmc_p95_ms\":{b_p95:.3},\"cand_p50\":{c_p50},\"cand_p95\":{c_p95},\"duplicates_seen\":0,\"scans\":{scans_run},\"bbmc_submitted\":{bbmc_submitted},\"bbmc_completed\":{bbmc_completed},\"distinct_dist_hists\":{distinct_dist_hists}}}",
                    cfg.seconds,
                    (100.0 * el / cfg.seconds.max(1.0)).clamp(0.0, 100.0),
                    p.n,
                    p.d,
                    p.w,
                );
                tw.append_timeseries(&line);
            }
            if tw.spectrum_due() {
                let (ts, epoch) = utc_now_iso_and_epoch();
                let best_st = analyze_structure(best_valid_code, &hull);
                let spec = format!(
                    "{{\"ts\":\"{ts}\",\"ts_epoch\":{epoch},\"n\":{},\"d\":{},\"w\":{},\"seed_m\":{base_m},\"best_m\":{},\"seed_non_mod4_pairs\":{},\"best_non_mod4_pairs\":{},\"seed_dist_hist\":{seed_dist_sig},\"best_dist_hist\":{},\"islands\":[]}}",
                    p.n,
                    p.d,
                    p.w,
                    best_valid_code.len(),
                    seed_stats.non_mod4_pairs,
                    best_st.non_mod4_pairs,
                    dist_hist_json(&best_st.dist_hist),
                );
                tw.write_spectrum_atomic(&spec);
            }
        }
    };

    let drain_outcomes = |scanner: &mut GpuScanner,
                              frontier: &mut Vec<BasinState>,
                              seen_code_hashes: &mut HashSet<u64>,
                              seen_dist_sigs: &mut HashSet<String>,
                              saved_record_hashes: &mut HashSet<u64>,
                              saved_at_best_m: &mut usize,
                              record_paths: &mut Vec<PathBuf>,
                              best_valid_size: &mut usize,
                              best_valid_code: &mut Vec<u32>,
                              max_valid_drift: &mut usize,
                              max_valid_ooh: &mut usize,
                              best_e_min: &mut u32,
                              bbmc_completed: &mut u64,
                              bbmc_timeouts: &mut u64,
                              bbmc_too_large: &mut u64,
                              scans_run: &mut u64,
                              saved_basins: &mut usize,
                              gpu_scan_ms: &mut f64,
                              recent_bbmc_ms: &mut Vec<f64>,
                              recent_cand_len: &mut Vec<u32>,
                              tel: &mut Option<RunTelemetryWriter>|
     -> Result<(), String> {
        while let Ok(out) = res_rx.try_recv() {
            let _ = out.base_hash;
            *bbmc_completed += 1;
            if out.bbmc_ms > 0.0 {
                if recent_bbmc_ms.len() >= 512 {
                    recent_bbmc_ms.remove(0);
                }
                recent_bbmc_ms.push(out.bbmc_ms);
            }
            if out.cand_len > 0 {
                if recent_cand_len.len() >= 512 {
                    recent_cand_len.remove(0);
                }
                recent_cand_len.push(out.cand_len);
            }
            if out.skipped_too_large {
                *bbmc_too_large += 1;
                continue;
            }
            if out.timed_out {
                *bbmc_timeouts += 1;
            }
            if let Some(full) = out.upgrade_code {
                if full.len() <= base_m {
                    return Err(format!(
                        "INTERNAL INVARIANT VIOLATION: cavity upgrade has size {} <= base_m {base_m}",
                        full.len()
                    ));
                }
                verify_code(p, &full)?;
                let h = canonical_code_hash(&full);
                if saved_record_hashes.insert(h) {
                    let drift = seed_drift(&full, &seed_set);
                    let ooh = hull.out_of_hull_count(&full);
                    *max_valid_drift = (*max_valid_drift).max(drift);
                    *max_valid_ooh = (*max_valid_ooh).max(ooh);
                    let strictly_larger = full.len() > *best_valid_size;
                    if strictly_larger {
                        *best_valid_size = full.len();
                        *best_valid_code = full.clone();
                        *saved_at_best_m = 0;
                    }
                    if strictly_larger || *saved_at_best_m < MAX_SAVED_SAME_M_RECORDS {
                        *saved_at_best_m += 1;
                        let rpath = cfg
                            .records_dir
                            .join(format!("{}_M{}_cavity_{h:016x}.hex", cfg.label, full.len()));
                        save_canonical_hex(&rpath, p, &full)?;
                        emit_new_record(full.len(), base_m, &rpath);
                        if let Some(tw) = tel {
                            tw.emit_event(
                                "NEW_RECORD",
                                &format!(
                                    "Cavity D&R record M={} (+{}) saved to {}",
                                    full.len(),
                                    full.len().saturating_sub(base_m),
                                    rpath.display()
                                ),
                                &format!("\"m\":{},\"base_m\":{base_m}", full.len()),
                            );
                        }
                        record_paths.push(rpath);
                    }
                }
            }
            for full in out.alt_codes {
                if full.len() != base_m || verify_code(p, &full).is_err() {
                    continue;
                }
                let h = canonical_code_hash(&full);
                if !seen_code_hashes.insert(h) {
                    continue;
                }
                let drift = seed_drift(&full, &seed_set);
                let st = analyze_structure(&full, &hull);
                let ooh = st.out_of_hull;
                let dsig = dist_hist_json(&st.dist_hist);
                let is_novel_sig = seen_dist_sigs.insert(dsig.clone());
                *max_valid_drift = (*max_valid_drift).max(drift);
                if ooh > *max_valid_ooh {
                    *max_valid_ooh = ooh;
                    emit_hull_escape(full.len(), ooh, st.non_mod4_pairs, drift);
                }
                // Immediately run exact GPU cavity scan on this newly discovered M-word code!
                let (e_min_new, cav_new) = scanner.scan_min_e_cavities(&full, cfg.e_slack, 16_384)?;
                *scans_run += 1;
                *gpu_scan_ms += cav_new.kernel_ms as f64;
                let e_min_cnt = cav_new
                    .words
                    .iter()
                    .filter(|&&(_, e)| e as u32 == e_min_new)
                    .count();

                // Instant M+1 if new basin has a free word!
                if e_min_new == 0 {
                    for &(xw, e) in &cav_new.words {
                        if e == 0 {
                            let mut rec = full.clone();
                            rec.push(xw);
                            rec.sort_unstable();
                            verify_code(p, &rec)?;
                            let rh = canonical_code_hash(&rec);
                            if saved_record_hashes.insert(rh) {
                                *best_valid_size = (*best_valid_size).max(rec.len());
                                *best_valid_code = rec.clone();
                                let rpath = cfg.records_dir.join(format!(
                                    "{}_M{}_cavity_hop_{rh:016x}.hex",
                                    cfg.label,
                                    rec.len()
                                ));
                                save_canonical_hex(&rpath, p, &rec)?;
                                emit_new_record(rec.len(), base_m, &rpath);
                                if let Some(tw) = tel {
                                    tw.emit_event(
                                        "NEW_RECORD",
                                        &format!("Cavity hop E_min=0 record M={} saved to {}", rec.len(), rpath.display()),
                                        &format!("\"m\":{},\"base_m\":{base_m}", rec.len()),
                                    );
                                }
                                record_paths.push(rpath);
                            }
                        }
                    }
                }

                let dropped_e = e_min_new < *best_e_min;
                if dropped_e {
                    *best_e_min = e_min_new;
                }
                if dropped_e || (is_novel_sig && *saved_basins < cfg.max_saved_basins) {
                    let bpath = cfg.out_dir.join(format!(
                        "{}_basin_M{}_E{}_drift{}_{h:016x}.hex",
                        cfg.label,
                        full.len(),
                        e_min_new,
                        drift
                    ));
                    let _ = save_canonical_hex(&bpath, p, &full);
                    *saved_basins += 1;
                    emit_stderr_line(&format!(
                        ">>> [NEW BASIN] M={} E_min={} ({} words) drift={} ooh={} non_mod4={} novel_dist={} saved={}",
                        full.len(),
                        e_min_new,
                        e_min_cnt,
                        drift,
                        ooh,
                        st.non_mod4_pairs,
                        is_novel_sig,
                        bpath.display(),
                    ));
                    if let Some(tw) = tel {
                        tw.emit_event(
                            if dropped_e { "NEW_BEST_E" } else { "NEW_BASIN" },
                            &format!(
                                "New valid M={} basin: E_min={} ({} words) drift={} novel_dist={}",
                                full.len(),
                                e_min_new,
                                e_min_cnt,
                                drift,
                                is_novel_sig
                            ),
                            &format!(
                                "\"e_min\":{e_min_new},\"drift\":{drift},\"ooh\":{ooh},\"novel_dist\":{is_novel_sig}"
                            ),
                        );
                    }
                }

                let mut cav_new_words = cav_new.words;
                let mut basin_rng = Rng::new(h ^ cfg.seed);
                shuffle_within_energy_groups(&mut cav_new_words, &mut basin_rng);
                cav_new_words.truncate(cfg.max_cavities_per_basin);
                frontier.push(BasinState {
                    code: full,
                    hash: h,
                    is_novel_sig,
                    drift,
                    e_min: e_min_new,
                    cavities: cav_new_words,
                    visits: 0,
                });
                // Keep frontier bounded and prioritized by (e_min asc, !is_novel_sig, visits asc, drift desc).
                if frontier.len() > cfg.max_frontier {
                    frontier.sort_by(|a, b| {
                        a.e_min
                            .cmp(&b.e_min)
                            .then_with(|| b.is_novel_sig.cmp(&a.is_novel_sig))
                            .then_with(|| a.visits.cmp(&b.visits))
                            .then_with(|| b.drift.cmp(&a.drift))
                    });
                    frontier.truncate(cfg.max_frontier);
                }
            }
        }
        Ok(())
    };

    let mut pass_per_basin: HashMap<u64, usize> = HashMap::new();

    while Instant::now() < deadline && !stop_requested() {
        // Select next highest-priority basin from frontier.
        frontier.sort_by(|a, b| {
            a.e_min
                .cmp(&b.e_min)
                .then_with(|| a.visits.cmp(&b.visits))
                .then_with(|| b.is_novel_sig.cmp(&a.is_novel_sig))
                .then_with(|| b.drift.cmp(&a.drift))
        });
        let basin_snapshot = {
            let b = &mut frontier[0];
            b.visits += 1;
            b.clone()
        };
        let pass = {
            let e = pass_per_basin.entry(basin_snapshot.hash).or_insert(0);
            let cur = *e;
            *e += 1;
            cur
        };

        // 1. Single-cavity forced insertion sweep over this basin's lowest-E cavity words.
        //    Pass 0 tests all E_min words first, then up to max_cavities_per_basin; subsequent
        //    passes cycle with randomized radial shells around N(x) U {x}.
        let mut cav_list = basin_snapshot.cavities.clone();
        if cav_list.len() > 1 {
            // Always shuffle within equal-E groups (including pass 0) so we never bias toward
            // low-valued bitmasks when |E_min| > max_cav_this_pass.
            shuffle_within_energy_groups(&mut cav_list, &mut rng);
        }

        let max_cav_this_pass = if pass == 0 {
            cav_list.len().min(64)
        } else {
            cav_list.len().min(32)
        };

        for &(xw, _xe) in cav_list.iter().take(max_cav_this_pass) {
            if Instant::now() >= deadline || stop_requested() {
                break;
            }
            let conf_idx = conflict_indices(&basin_snapshot.code, xw, max_ov);
            if conf_idx.is_empty() {
                continue;
            }
            let mut excl = vec![false; base_m];
            let mut anchors = Vec::with_capacity(conf_idx.len() + 1);
            anchors.push(xw);
            for &ci in &conf_idx {
                excl[ci] = true;
                anchors.push(basin_snapshot.code[ci]);
            }
            let ranked = rank_shell_neighbors(&basin_snapshot.code, &excl, &anchors);

            for &r in &cfg.extra_r_list {
                if Instant::now() >= deadline || stop_requested() {
                    break;
                }
                drain_outcomes(
                    &mut scanner,
                    &mut frontier,
                    &mut seen_code_hashes,
                    &mut seen_dist_sigs,
                    &mut saved_record_hashes,
                    &mut saved_at_best_m,
                    &mut record_paths,
                    &mut best_valid_size,
                    &mut best_valid_code,
                    &mut max_valid_drift,
                    &mut max_valid_ooh,
                    &mut best_e_min,
                    &mut bbmc_completed,
                    &mut bbmc_timeouts,
                    &mut bbmc_too_large,
                    &mut scans_run,
                    &mut saved_basins,
                    &mut gpu_scan_ms,
                    &mut recent_bbmc_ms,
                    &mut recent_cand_len,
                    &mut tel,
                )?;

                let extra = select_extra_shell(&ranked, r, pass, &mut rng);
                let mut drop_mask = excl.clone();
                for &ei in &extra {
                    drop_mask[ei] = true;
                }
                let mut valid_base: Vec<u32> = Vec::with_capacity(base_m - conf_idx.len() - extra.len() + 1);
                for (idx, &cw) in basin_snapshot.code.iter().enumerate() {
                    if !drop_mask[idx] {
                        valid_base.push(cw);
                    }
                }
                valid_base.push(xw);
                valid_base.sort_unstable();

                let base_hash = canonical_code_hash(&valid_base);
                if !seen_base_hashes.insert(base_hash) {
                    continue;
                }
                let k_for_m = base_m.saturating_sub(valid_base.len());
                let k_for_upgrade = target_m.saturating_sub(valid_base.len());
                if k_for_upgrade == 0 {
                    // Direct M+1 code without extra completion!
                    verify_code(p, &valid_base)?;
                    if saved_record_hashes.insert(base_hash) {
                        best_valid_size = best_valid_size.max(valid_base.len());
                        best_valid_code = valid_base.clone();
                        let rpath = cfg.records_dir.join(format!(
                            "{}_M{}_cavity_direct_{base_hash:016x}.hex",
                            cfg.label,
                            valid_base.len()
                        ));
                        save_canonical_hex(&rpath, p, &valid_base)?;
                        emit_new_record(valid_base.len(), base_m, &rpath);
                        record_paths.push(rpath);
                    }
                    continue;
                }

                let (scan, regrew) = scanner.scan_full_regrow(&valid_base, cfg.max_scan_cap)?;
                scans_run += 1;
                gpu_scan_ms += scan.kernel_ms as f64;
                scan_regrows += regrew as u64;
                if scan.overflowed {
                    scan_overflows += 1;
                    continue;
                }
                let min_cands = k_for_m.max(1);
                if scan.words.len() < min_cands {
                    continue;
                }
                if scan.words.len() > cfg.max_bbmc_cands {
                    bbmc_too_large += 1;
                    continue;
                }

                let mut job = CavityJob {
                    base_hash,
                    valid_base,
                    candidates: scan.words,
                    k_for_upgrade,
                };
                loop {
                    if Instant::now() >= deadline || stop_requested() {
                        break;
                    }
                    match job_tx.try_send(job) {
                        Ok(()) => {
                            bbmc_submitted += 1;
                            break;
                        }
                        Err(mpsc::TrySendError::Full(j)) => {
                            job = j;
                            drain_outcomes(
                                &mut scanner,
                                &mut frontier,
                                &mut seen_code_hashes,
                                &mut seen_dist_sigs,
                                &mut saved_record_hashes,
                                &mut saved_at_best_m,
                                &mut record_paths,
                                &mut best_valid_size,
                                &mut best_valid_code,
                                &mut max_valid_drift,
                                &mut max_valid_ooh,
                                &mut best_e_min,
                                &mut bbmc_completed,
                                &mut bbmc_timeouts,
                                &mut bbmc_too_large,
                                &mut scans_run,
                                &mut saved_basins,
                                &mut gpu_scan_ms,
                                &mut recent_bbmc_ms,
                                &mut recent_cand_len,
                                &mut tel,
                            )?;
                            std::thread::sleep(Duration::from_millis(1));
                        }
                        Err(mpsc::TrySendError::Disconnected(_)) => break,
                    }
                }
                if hb.due() {
                    let el = t0.elapsed().as_secs_f64();
                    let sps = scans_run as f64 / el.max(1e-6);
                    let to_pct = if bbmc_completed > 0 {
                        100.0 * bbmc_timeouts as f64 / bbmc_completed as f64
                    } else {
                        0.0
                    };
                    let delta_m = best_valid_size as isize - base_m as isize;
                    emit_stderr_line(&format!(
                        "{} {:.1} scans/s | scans={} bbmc={}/{} (to={:.1}% tl={}) | basins={} (dist_sigs={}) | best: M={}({delta_m:+}) E_min={} drift={} ooh={}",
                        fmt_budget(el, cfg.seconds),
                        sps,
                        fmt_commas(scans_run),
                        fmt_commas(bbmc_completed),
                        fmt_commas(bbmc_submitted),
                        to_pct,
                        bbmc_too_large,
                        seen_code_hashes.len(),
                        seen_dist_sigs.len(),
                        best_valid_size,
                        best_e_min,
                        max_valid_drift,
                        max_valid_ooh,
                    ));
                }
                emit_tel_if_due(
                    &mut tel,
                    &mut prev_tel_wall,
                    &mut prev_tel_scans,
                    &mut prev_tel_scan_ms,
                    scans_run,
                    gpu_scan_ms,
                    bbmc_submitted,
                    bbmc_completed,
                    bbmc_timeouts,
                    bbmc_too_large,
                    scan_overflows,
                    best_valid_size,
                    &best_valid_code,
                    best_e_min,
                    max_valid_drift,
                    max_valid_ooh,
                    seen_code_hashes.len(),
                    seen_dist_sigs.len(),
                    &recent_bbmc_ms,
                    &recent_cand_len,
                );
            }
        }

        // 2. Compatible cavity-pair simultaneous attack: insert TWO compatible low-E cavity words
        //    (x1, x2) whose conflict sets overlap maximally so |N(x1) U N(x2)| is minimal!
        if cfg.pair_attack && Instant::now() < deadline && !stop_requested() {
            let pair_pool_n = cav_list.len().min(192);
            let pool = &cav_list[..pair_pool_n];
            let pool_confs: Vec<Vec<usize>> = pool
                .iter()
                .map(|&(w, _)| conflict_indices(&basin_snapshot.code, w, max_ov))
                .collect();
            let mut pairs: Vec<(usize, usize, usize)> = Vec::new();
            for i in 0..pool.len() {
                for j in (i + 1)..pool.len() {
                    if (pool[i].0 & pool[j].0).count_ones() <= max_ov {
                        // Compute exact |N(x_i) U N(x_j)|
                        let mut union_sz = pool_confs[i].len();
                        for &c in &pool_confs[j] {
                            if !pool_confs[i].contains(&c) {
                                union_sz += 1;
                            }
                        }
                        pairs.push((union_sz, i, j));
                    }
                }
            }
            pairs.sort_unstable_by_key(|&(u, i, j)| (u, pool[i].1 + pool[j].1, i, j));
            let pair_r_list: Vec<usize> = if cfg.extra_r_list.iter().any(|&r| r <= 12) {
                cfg.extra_r_list.iter().copied().filter(|&r| r <= 12).collect()
            } else {
                vec![0, 4, 8]
            };
            for &(_union_sz, i, j) in pairs.iter().take(48) {
                if Instant::now() >= deadline || stop_requested() {
                    break;
                }
                let x1 = pool[i].0;
                let x2 = pool[j].0;
                let mut excl = vec![false; base_m];
                let mut anchors = vec![x1, x2];
                for &ci in pool_confs[i].iter().chain(pool_confs[j].iter()) {
                    if !excl[ci] {
                        excl[ci] = true;
                        anchors.push(basin_snapshot.code[ci]);
                    }
                }
                let ranked = rank_shell_neighbors(&basin_snapshot.code, &excl, &anchors);
                for &r in &pair_r_list {
                    if Instant::now() >= deadline || stop_requested() {
                        break;
                    }
                    let extra = select_extra_shell(&ranked, r, pass, &mut rng);
                    let mut drop_mask = excl.clone();
                    for &ei in &extra {
                        drop_mask[ei] = true;
                    }
                    let mut valid_base: Vec<u32> = Vec::with_capacity(base_m);
                    for (idx, &cw) in basin_snapshot.code.iter().enumerate() {
                        if !drop_mask[idx] {
                            valid_base.push(cw);
                        }
                    }
                    valid_base.push(x1);
                    valid_base.push(x2);
                    valid_base.sort_unstable();
                    let base_hash = canonical_code_hash(&valid_base);
                    if !seen_base_hashes.insert(base_hash) {
                        continue;
                    }
                    let k_for_m = base_m.saturating_sub(valid_base.len());
                    let k_for_upgrade = target_m.saturating_sub(valid_base.len());
                    if k_for_upgrade == 0 {
                        verify_code(p, &valid_base)?;
                        if saved_record_hashes.insert(base_hash) {
                            best_valid_size = best_valid_size.max(valid_base.len());
                            best_valid_code = valid_base.clone();
                            let rpath = cfg.records_dir.join(format!(
                                "{}_M{}_cavity_pair_{base_hash:016x}.hex",
                                cfg.label,
                                valid_base.len()
                            ));
                            save_canonical_hex(&rpath, p, &valid_base)?;
                            emit_new_record(valid_base.len(), base_m, &rpath);
                            record_paths.push(rpath);
                        }
                        continue;
                    }
                    let (scan, regrew) = scanner.scan_full_regrow(&valid_base, cfg.max_scan_cap)?;
                    scans_run += 1;
                    gpu_scan_ms += scan.kernel_ms as f64;
                    scan_regrows += regrew as u64;
                    if scan.overflowed {
                        scan_overflows += 1;
                        continue;
                    }
                    let min_cands = k_for_m.max(1);
                    if scan.words.len() < min_cands || scan.words.len() > cfg.max_bbmc_cands {
                        if scan.words.len() > cfg.max_bbmc_cands {
                            bbmc_too_large += 1;
                        }
                        continue;
                    }
                    let mut job = CavityJob {
                        base_hash,
                        valid_base,
                        candidates: scan.words,
                        k_for_upgrade,
                    };
                    loop {
                        if Instant::now() >= deadline || stop_requested() {
                            break;
                        }
                        match job_tx.try_send(job) {
                            Ok(()) => {
                                bbmc_submitted += 1;
                                break;
                            }
                            Err(mpsc::TrySendError::Full(j)) => {
                                job = j;
                                drain_outcomes(
                                    &mut scanner,
                                    &mut frontier,
                                    &mut seen_code_hashes,
                                    &mut seen_dist_sigs,
                                    &mut saved_record_hashes,
                                    &mut saved_at_best_m,
                                    &mut record_paths,
                                    &mut best_valid_size,
                                    &mut best_valid_code,
                                    &mut max_valid_drift,
                                    &mut max_valid_ooh,
                                    &mut best_e_min,
                                    &mut bbmc_completed,
                                    &mut bbmc_timeouts,
                                    &mut bbmc_too_large,
                                    &mut scans_run,
                                    &mut saved_basins,
                                    &mut gpu_scan_ms,
                                    &mut recent_bbmc_ms,
                                    &mut recent_cand_len,
                                    &mut tel,
                                )?;
                                std::thread::sleep(Duration::from_millis(1));
                            }
                            Err(mpsc::TrySendError::Disconnected(_)) => break,
                        }
                    }
                    drain_outcomes(
                        &mut scanner,
                        &mut frontier,
                        &mut seen_code_hashes,
                        &mut seen_dist_sigs,
                        &mut saved_record_hashes,
                        &mut saved_at_best_m,
                        &mut record_paths,
                        &mut best_valid_size,
                        &mut best_valid_code,
                        &mut max_valid_drift,
                        &mut max_valid_ooh,
                        &mut best_e_min,
                        &mut bbmc_completed,
                        &mut bbmc_timeouts,
                        &mut bbmc_too_large,
                        &mut scans_run,
                        &mut saved_basins,
                        &mut gpu_scan_ms,
                        &mut recent_bbmc_ms,
                        &mut recent_cand_len,
                        &mut tel,
                    )?;
                }
            }
        }

        // Periodic heartbeat + structured telemetry
        if hb.due() {
            let el = t0.elapsed().as_secs_f64();
            let sps = scans_run as f64 / el.max(1e-6);
            let to_pct = if bbmc_completed > 0 {
                100.0 * bbmc_timeouts as f64 / bbmc_completed as f64
            } else {
                0.0
            };
            let delta_m = best_valid_size as isize - base_m as isize;
            emit_stderr_line(&format!(
                "{} {:.1} scans/s | scans={} bbmc={}/{} (to={:.1}% tl={}) | basins={} (dist_sigs={}) | best: M={}({delta_m:+}) E_min={} drift={} ooh={}",
                fmt_budget(el, cfg.seconds),
                sps,
                fmt_commas(scans_run),
                fmt_commas(bbmc_completed),
                fmt_commas(bbmc_submitted),
                to_pct,
                bbmc_too_large,
                seen_code_hashes.len(),
                seen_dist_sigs.len(),
                best_valid_size,
                best_e_min,
                max_valid_drift,
                max_valid_ooh,
            ));
        }
        emit_tel_if_due(
            &mut tel,
            &mut prev_tel_wall,
            &mut prev_tel_scans,
            &mut prev_tel_scan_ms,
            scans_run,
            gpu_scan_ms,
            bbmc_submitted,
            bbmc_completed,
            bbmc_timeouts,
            bbmc_too_large,
            scan_overflows,
            best_valid_size,
            &best_valid_code,
            best_e_min,
            max_valid_drift,
            max_valid_ooh,
            seen_code_hashes.len(),
            seen_dist_sigs.len(),
            &recent_bbmc_ms,
            &recent_cand_len,
        );
    }

    worker_abort.store(true, Ordering::Relaxed);
    drop(job_tx);
    for h in worker_handles {
        let _ = h.join();
    }
    drain_outcomes(
        &mut scanner,
        &mut frontier,
        &mut seen_code_hashes,
        &mut seen_dist_sigs,
        &mut saved_record_hashes,
        &mut saved_at_best_m,
        &mut record_paths,
        &mut best_valid_size,
        &mut best_valid_code,
        &mut max_valid_drift,
        &mut max_valid_ooh,
        &mut best_e_min,
        &mut bbmc_completed,
        &mut bbmc_timeouts,
        &mut bbmc_too_large,
        &mut scans_run,
        &mut saved_basins,
        &mut gpu_scan_ms,
        &mut recent_bbmc_ms,
        &mut recent_cand_len,
        &mut tel,
    )?;

    let elapsed_sec = t0.elapsed().as_secs_f64();
    let best_stats = analyze_structure(&best_valid_code, &hull);
    let summary = CavitySearchSummary {
        label: cfg.label.clone(),
        base_record_m: base_m,
        best_valid_size,
        seed_e_min,
        seed_e_min_count,
        best_e_min,
        elapsed_sec,
        scans_run,
        bbmc_submitted,
        bbmc_completed,
        bbmc_timeouts,
        bbmc_too_large,
        scan_overflows,
        scan_regrows,
        distinct_m_codes: seen_code_hashes.len(),
        distinct_dist_hists: seen_dist_sigs.len(),
        max_valid_drift,
        max_valid_ooh,
        record_paths: record_paths.clone(),
    };

    let interrupted = stop_requested();
    let gpu_busy_pct = (100.0 * (gpu_scan_ms / 1e3) / elapsed_sec.max(1e-6)).clamp(0.0, 100.0);
    let ovf_pct = if scans_run > 0 {
        100.0 * scan_overflows as f64 / scans_run as f64
    } else {
        0.0
    };
    let timeout_pct = if bbmc_completed > 0 {
        100.0 * bbmc_timeouts as f64 / bbmc_completed as f64
    } else {
        0.0
    };
    let end_sum = RunEndSummary {
        mode: "cavity",
        label: &cfg.label,
        n: p.n,
        d: p.d,
        w: p.w,
        elapsed_sec,
        interrupted,
        work_desc: format!(
            "{} Mode-A scans ({:.1}/s) | {} BBMC solves | {} distinct M-codes ({} dist_hists) | E_min {} -> {}",
            fmt_commas(scans_run),
            scans_run as f64 / elapsed_sec.max(1e-6),
            fmt_commas(bbmc_completed),
            seen_code_hashes.len(),
            seen_dist_sigs.len(),
            seed_e_min,
            best_e_min,
        ),
        gpu_busy_pct,
        ovf_pct,
        timeout_pct,
        valid_run: true,
        base_m,
        best_m: best_valid_size,
        max_out_of_hull: max_valid_ooh,
        non_mod4_pairs: best_stats.non_mod4_pairs,
        drift: max_valid_drift,
        saved_paths: record_paths.iter().map(|p| p.display().to_string()).collect(),
        checkpoint_path: None,
    };
    emit_end_summary(&end_sum);

    if let Some(ref mut tw) = tel {
        let sum_msg = format!(
            "cavity {} finished: best_M={} E_min={}->{} basins={} dist_sigs={} scans={}",
            cfg.label,
            best_valid_size,
            seed_e_min,
            best_e_min,
            seen_code_hashes.len(),
            seen_dist_sigs.len(),
            scans_run
        );
        tw.finish(interrupted, &sum_msg);
    }

    Ok(summary)
}
