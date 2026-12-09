//! CLI for the Phase-1 GPU + pure-Rust CWC Destroy & Repair prototype.
//!
//! Subcommands:
//!   cwc parity [--seed-32 FILE]
//!       Zero-trust CUDA parity tests:
//!         (1) Full exhaustive scan & reservoir parity on n=20 (d=8, w=9) and n=22 (d=8, w=10)
//!         (2) Random-tile sampled scan & reservoir parity on real A(32, 12, 15) seed
//!         (3) A1 batched multi-hole scan == B sequential single-hole scans (B in 1/4/16/32)
//!   cwc bench-gpu --n N --d D --w W --seed-file FILE [--k-list 8,12,16,20,24] [--reps 20]
//!       Raw RTX 4090 16+16 hypergeometric kill_score sweep benchmarks
//!   cwc bench-reservoir --n N --d D --w W --seed-file FILE [--k-list 6,8,10,12] [--screen-holes 1000]
//!       Low-conflict reservoir R_{<=K}(C) build timing, size, and microsecond CPU hole screening
//!   cwc dr-bench --n N --d D --w W --seed-file FILE --k-list 12,16,20 --seconds S [options]
//!       Pipelined GPU + Rust BBMC Destroy & Repair benchmark with anti-cycling & drift metrics
//!       (`--batch-holes B`, default 16: B holes per island step in one batched GPU scan;
//!       `--batch-holes 1` runs the original single-hole path)
//!       (`--scan-pipeline on|off`, default on: overlap hole selection and BBMC dispatch with the
//!       batched GPU scan of the previous batch; `off` waits for each batch scan)
//!   cwc mode-b ... [--block-threads auto|128|256] [--pt-ladder scale|pinned]
//!       Mode B islands; `auto` uses the 128-thread kernel for M <= 200, else 256 threads;
//!       `--pt-ladder pinned` keeps the coldest PT rung at the design T_min (opt-in)

use cwc::cavity::{CavitySearchConfig, run_cavity_search};
use cwc::code::{
    AffineHullF2, CwcParams, Rng, dist_hist_json, greedy_code, load_seed, load_words_unchecked,
    save_canonical_hex, save_raw_hex, verify_code,
};
use cwc::dr::{
    DestroyKind, DrConfig, percentile_f32, percentile_f64, percentile_u32, run_dr_benchmark,
    select_hole,
};
use cwc::gpu::{GpuScanner, cpu_bruteforce_cavities_tiles, cpu_bruteforce_reservoir_tiles, cpu_bruteforce_tiles};
use cwc::lift::{LiftConfig, run_lift_seed};
use cwc::maxclique::solve_hole_repair;
use cwc::mode_b::{ModeBCampaignConfig, run_mode_b_campaign, run_mode_b_parity};
use cwc::neighbor::run_seed_neighbor;
use cwc::orbit::{GroupSpec, OrbitSearchConfig, default_auto_groups, run_orbit_search};
use cwc::telemetry::{
    RunEndSummary, emit_end_summary, emit_finite_scan_done, emit_new_record,
    exit_code_if_interrupted, install_signal_handlers, resolve_run_dir, sha256_file,
};
use cwc::triage::{run_normalize_seed, run_prepare_submission, run_triage};
use std::collections::{BTreeMap, HashSet};
use std::path::PathBuf;
use std::time::Instant;

fn die(msg: impl std::fmt::Display) -> ! {
    eprintln!("ERROR: {msg}");
    std::process::exit(1);
}

fn parse_usize_list(s: &str) -> Vec<usize> {
    s.split(',')
        .filter(|t| !t.trim().is_empty())
        .map(|t| t.trim().parse::<usize>().unwrap_or_else(|e| die(format!("bad int `{t}`: {e}"))))
        .collect()
}

fn comb_u64(n: u32, k: u32) -> u64 {
    if k > n {
        return 0;
    }
    let k = k.min(n - k);
    let mut num = 1u128;
    let mut den = 1u128;
    for i in 1..=(k as u128) {
        num *= (n as u128 - k as u128) + i;
        den *= i;
    }
    (num / den) as u64
}

/// Completely independent 2^n brute-force scanner sharing ZERO tile/lo-table code with GpuScanner (M1).
fn independent_2n_bruteforce(p: CwcParams, code: &[u32]) -> Vec<u32> {
    let max_ov = p.max_overlap();
    let limit = 1u64 << p.n;
    let mut out = Vec::new();
    for x64 in 0..limit {
        let x = x64 as u32;
        if x.count_ones() == p.w && code.iter().all(|&c| (x & c).count_ones() <= max_ov) {
            out.push(x);
        }
    }
    out.sort_unstable();
    out
}

/// A1 parity: `scan_batch` must return, for every hole, exactly the sorted candidate set of a
/// sequential single-hole `scan_full` on that hole's remaining code. Covers B in {1, 4, 16, 32},
/// k in {4, 12, 16}, overlapping/duplicate-free random holes, and the overflow + regrow path.
fn parity_scan_batch() {
    let cases = [
        (31u32, 14u32, 15u32, "seeds/a31_14_15_72.hex"),
        (32, 12, 13, "seeds/a32_12_13_441.hex"),
        (28, 12, 13, "seeds/a28_12_13_112.hex"),
    ];
    for (n, d, w, path) in cases {
        let pth = PathBuf::from(path);
        if !pth.is_file() {
            eprintln!("WARN: {path} not found, skipped batched-scan parity for A({n},{d},{w})");
            continue;
        }
        let p = CwcParams::new(n, d, w).unwrap();
        let code = load_seed(&pth, p).unwrap_or_else(|e| die(e));
        let scanner = GpuScanner::new(p, 262_144).unwrap_or_else(|e| die(e));
        let mut rng = Rng::new(0xA1BA_7C40 ^ ((n as u64) << 8) ^ w as u64);
        let (mut seq_ms, mut bat_ms) = (0f64, 0f64);
        for &b in &[1usize, 4, 16, 32] {
            for &k in &[4usize, 12, 16] {
                let holes: Vec<Vec<usize>> = (0..b)
                    .map(|_| {
                        let mut idx: Vec<usize> = (0..code.len()).collect();
                        rng.shuffle(&mut idx);
                        idx.truncate(k);
                        idx
                    })
                    .collect();
                let bat = scanner.scan_batch(&code, &holes).unwrap_or_else(|e| die(e));
                assert!(!bat.overflowed, "batched parity scan overflowed A({n},{d},{w}) B={b} k={k}");
                bat_ms += bat.kernel_ms as f64;
                for (h, hole) in holes.iter().enumerate() {
                    let rem: Vec<u32> = code
                        .iter()
                        .enumerate()
                        .filter(|(j, _)| !hole.contains(j))
                        .map(|(_, &x)| x)
                        .collect();
                    let r = scanner.scan_full(&rem).unwrap_or_else(|e| die(e));
                    assert!(!r.overflowed);
                    seq_ms += r.kernel_ms as f64;
                    let mut want = r.words;
                    want.sort_unstable();
                    assert_eq!(
                        bat.per_hole[h], want,
                        "BATCHED SCAN PARITY MISMATCH A({n},{d},{w}) B={b} k={k} hole={h}: batch={} seq={}",
                        bat.per_hole[h].len(),
                        want.len()
                    );
                }
            }
        }
        // Barrier-breaker shape: nested drop sets {0, 4, 8, 12} of one base (incl. the empty hole).
        {
            let mut idx: Vec<usize> = (0..code.len()).collect();
            rng.shuffle(&mut idx);
            let holes: Vec<Vec<usize>> = [0usize, 4, 8, 12].iter().map(|&k| idx[..k].to_vec()).collect();
            let bat = scanner.scan_batch(&code, &holes).unwrap_or_else(|e| die(e));
            assert!(!bat.overflowed);
            for (h, hole) in holes.iter().enumerate() {
                let rem: Vec<u32> = code
                    .iter()
                    .enumerate()
                    .filter(|(j, _)| !hole.contains(j))
                    .map(|(_, &x)| x)
                    .collect();
                let mut want = scanner.scan_full(&rem).unwrap_or_else(|e| die(e)).words;
                want.sort_unstable();
                assert_eq!(bat.per_hole[h], want, "NESTED-HOLE BATCH PARITY MISMATCH A({n},{d},{w}) hole={h}");
            }
        }
        // Overflow must be reported (never truncated), and one regrow must restore exact results.
        let holes: Vec<Vec<usize>> = (0..8).map(|h| vec![h, h + 8, h + 16, h + 24]).collect();
        let truth = scanner.scan_batch(&code, &holes).unwrap_or_else(|e| die(e));
        assert!(!truth.overflowed);
        let pairs = truth.total_pairs;
        if pairs > 2 {
            let mut small = GpuScanner::new(p, pairs / 2).unwrap_or_else(|e| die(e));
            let ovf = small.scan_batch(&code, &holes).unwrap_or_else(|e| die(e));
            assert!(ovf.overflowed, "batched overflow not reported");
            assert_eq!(ovf.total_pairs, pairs, "batched overflow total mismatch");
            assert!(ovf.per_hole.iter().all(|v| v.is_empty()), "overflowed batch returned partial lists");
            let (reg, n_reg) = small.scan_batch_regrow(&code, &holes, 262_144).unwrap_or_else(|e| die(e));
            assert_eq!(n_reg, 1);
            assert!(!reg.overflowed);
            assert_eq!(reg.per_hole, truth.per_hole, "regrown batched scan mismatch");
        }
        println!(
            "PASS batched multi-hole scan parity A({n},{d},{w}) M={}: B in {{1,4,16,32}} x k in {{4,12,16}} + nested {{0,4,8,12}} == sequential single-hole scans, overflow+regrow exact (batch {bat_ms:.1} ms vs sequential {seq_ms:.1} ms)",
            code.len()
        );
    }
}

fn cmd_parity(args: &[String]) {
    let mut seed32 = PathBuf::from("seeds/a32_12_15_646.hex");
    let mut sample_tiles = 64usize;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--seed-32" => {
                seed32 = PathBuf::from(&args[i + 1]);
                i += 2;
            }
            "--sample-tiles" => {
                sample_tiles = args[i + 1].parse().unwrap_or_else(|e| die(e));
                i += 2;
            }
            other => die(format!("unknown parity arg: {other}")),
        }
    }

    // 0. Exact full-space Mode A coverage counts via closed-form combinatorics (M1 / AUDIT 6.1):
    //    Empty code -> C(n, w); One-word code -> sum_{t <= max_ov} C(w, t) * C(n - w, w - t).
    let coverage_cases = [
        (16u32, 4u32, 8u32),
        (17, 2, 1),
        (28, 12, 13),
        (30, 12, 15),
        (31, 14, 15),
        (32, 12, 13),
        (32, 12, 15),
        (32, 8, 16),
    ];
    for &(n, d, w) in &coverage_cases {
        let p = CwcParams::new(n, d, w).unwrap();
        let scanner = GpuScanner::new(p, 512).unwrap_or_else(|e| die(e));
        let expect_empty = comb_u64(n, w);
        let empty_res = scanner.scan_full(&[]).unwrap_or_else(|e| die(e));
        assert_eq!(
            empty_res.total_found as u64, expect_empty,
            "EMPTY-CODE FULL-SPACE COUNT MISMATCH A({n},{d},{w}): gpu={} vs C({n},{w})={expect_empty}",
            empty_res.total_found
        );
        let one_word = (1u32 << w) - 1;
        let max_ov = p.max_overlap();
        let expect_one: u64 = (0..=max_ov)
            .map(|t| comb_u64(w, t) * comb_u64(n - w, w - t))
            .sum();
        let one_res = scanner.scan_full(&[one_word]).unwrap_or_else(|e| die(e));
        assert_eq!(
            one_res.total_found as u64, expect_one,
            "ONE-WORD FULL-SPACE COUNT MISMATCH A({n},{d},{w}): gpu={} vs expect={expect_one}",
            one_res.total_found
        );
        // Verify truncated output words are distinct and valid!
        let mut uniq = HashSet::new();
        for &xw in &one_res.words {
            assert_eq!(xw & !p.word_mask(), 0);
            assert_eq!(xw.count_ones(), w);
            assert!((xw & one_word).count_ones() <= max_ov);
            assert!(uniq.insert(xw), "duplicate word in truncated output");
        }
        println!(
            "PASS full-space closed-form counts A({n},{d},{w}): empty={expect_empty} one_word={expect_one} ({:.2} ms)",
            one_res.kernel_ms
        );
    }

    // 1. Independent 2^n brute-force parity (ZERO shared tile/lo-table code!) + overflow-subset test
    for (n, d, w, target_m, hole_k, res_k) in [(20, 8, 9, 60, 12, 4), (22, 8, 10, 90, 16, 4)] {
        let p = CwcParams::new(n, d, w).unwrap();
        let full_code = greedy_code(p, 0x1234_5678 ^ n as u64, target_m);
        verify_code(p, &full_code).unwrap();
        let mut rng = Rng::new(0xABCD ^ n as u64);
        let hole_idx = select_hole(&full_code, p, hole_k, DestroyKind::Ball, &mut rng);
        let mut is_hole = vec![false; full_code.len()];
        for &hi in &hole_idx {
            is_hole[hi] = true;
        }
        let rem_code: Vec<u32> = full_code
            .iter()
            .enumerate()
            .filter(|&(idx, _)| !is_hole[idx])
            .map(|(_, &x)| x)
            .collect();

        let mut scanner = GpuScanner::new(p, 200_000).unwrap_or_else(|e| die(e));
        let gpu_res = scanner.scan_full(&rem_code).unwrap_or_else(|e| die(e));
        assert!(!gpu_res.overflowed, "parity scan overflowed");
        let mut gpu_words = gpu_res.words;
        gpu_words.sort_unstable();

        let cpu_words = independent_2n_bruteforce(p, &rem_code);
        assert_eq!(
            gpu_words, cpu_words,
            "INDEPENDENT 2^n FULL SCAN PARITY MISMATCH on A({n},{d},{w}): gpu={} vs cpu={}",
            gpu_words.len(),
            cpu_words.len()
        );

        // Overflow-subset semantics & dynamic regrowth test (M1 / H4)
        if cpu_words.len() > 200 {
            let small_cap = 200u32;
            let mut small_scanner = GpuScanner::new(p, small_cap).unwrap_or_else(|e| die(e));
            let ovf_res = small_scanner.scan_full(&rem_code).unwrap_or_else(|e| die(e));
            assert!(ovf_res.overflowed);
            assert_eq!(ovf_res.words.len(), small_cap as usize);
            assert_eq!(ovf_res.total_found as usize, cpu_words.len());
            let truth: HashSet<u32> = cpu_words.iter().copied().collect();
            let mut seen = HashSet::new();
            for &xw in &ovf_res.words {
                assert!(truth.contains(&xw), "overflow word {xw:#x} not in brute-force truth");
                assert!(seen.insert(xw), "duplicate word in overflow output");
            }
            let (regrown, n_regrow) = small_scanner
                .scan_full_regrow(&rem_code, 262_144)
                .unwrap_or_else(|e| die(e));
            assert_eq!(n_regrow, 1);
            assert!(!regrown.overflowed);
            let mut reg_words = regrown.words;
            reg_words.sort_unstable();
            assert_eq!(reg_words, cpu_words, "regrown scan mismatch");
            let _ = &mut scanner;
        }
        println!(
            "PASS independent 2^n scan + overflow/regrow parity A({n},{d},{w}): M_rem={} survivors={} ({:.3} ms)",
            rem_code.len(),
            gpu_words.len(),
            gpu_res.kernel_ms
        );

        // Reservoir parity on full code
        let res = scanner
            .build_reservoir(&full_code, res_k, 500_000, None)
            .unwrap_or_else(|e| die(e));
        assert!(!res.overflowed, "parity reservoir overflowed");
        let mut gpu_entries: Vec<(u32, Vec<u16>)> = (0..res.words.len())
            .map(|idx| {
                let nc = res.nconf[idx] as usize;
                let mut c = res.cidx[idx * res_k..idx * res_k + nc].to_vec();
                c.sort_unstable();
                (res.words[idx], c)
            })
            .collect();
        gpu_entries.sort_unstable_by_key(|e| e.0);

        let cpu_entries = cpu_bruteforce_reservoir_tiles(
            p,
            &full_code,
            res_k,
            &scanner.tiles,
            &scanner.lo_words,
            &scanner.lo_offsets,
        );
        assert_eq!(
            gpu_entries, cpu_entries,
            "FULL RESERVOIR PARITY MISMATCH on A({n},{d},{w}) K={res_k}"
        );

        // Also verify reservoir CPU hole screening matches exact single-hole scan for k <= res_k!
        let small_hole = select_hole(&full_code, p, res_k, DestroyKind::Ball, &mut rng);
        let mut small_mask = vec![false; full_code.len()];
        for &hi in &small_hole {
            small_mask[hi] = true;
        }
        let small_rem: Vec<u32> = full_code
            .iter()
            .enumerate()
            .filter(|&(idx, _)| !small_mask[idx])
            .map(|(_, &x)| x)
            .collect();
        let mut scan_small = scanner.scan_full(&small_rem).unwrap().words;
        scan_small.sort_unstable();
        let mut res_screen = res.screen_hole(&small_mask);
        res_screen.sort_unstable();
        assert_eq!(scan_small, res_screen, "RESERVOIR SCREENING MISMATCH on A({n},{d},{w})");

        println!(
            "PASS full-reservoir+screen parity A({n},{d},{w}) K={res_k}: entries={} ({:.3} ms)",
            gpu_entries.len(),
            res.kernel_ms
        );

        // Cavity scan parity on full code (exact E(x, C) <= max_e)
        let cav_max_e = 6u32;
        let gpu_cav = scanner
            .scan_cavities(&full_code, cav_max_e, 1_000_000, None)
            .unwrap_or_else(|e| die(e));
        assert!(!gpu_cav.overflowed, "parity cavity scan overflowed");
        let cpu_cav = cpu_bruteforce_cavities_tiles(
            p,
            &full_code,
            cav_max_e,
            &scanner.tiles,
            &scanner.lo_words,
            &scanner.lo_offsets,
        );
        assert_eq!(
            gpu_cav.words, cpu_cav,
            "FULL CAVITY SCAN PARITY MISMATCH on A({n},{d},{w}) max_e={cav_max_e}: gpu={} vs cpu={}",
            gpu_cav.words.len(),
            cpu_cav.len()
        );
        println!(
            "PASS full-cavity-scan parity A({n},{d},{w}) max_e={cav_max_e}: entries={} ({:.3} ms)",
            gpu_cav.words.len(),
            gpu_cav.kernel_ms
        );
    }

    // 2. Random tile sample parity on real A(32, 12, 15) seed!
    if seed32.is_file() {
        let p = CwcParams::new(32, 12, 15).unwrap();
        let full_code = load_seed(&seed32, p).unwrap_or_else(|e| die(e));
        let mut rng = Rng::new(0x3212_1564);
        let hole_idx = select_hole(&full_code, p, 24, DestroyKind::Ball, &mut rng);
        let mut is_hole = vec![false; full_code.len()];
        for &hi in &hole_idx {
            is_hole[hi] = true;
        }
        let rem_code: Vec<u32> = full_code
            .iter()
            .enumerate()
            .filter(|&(idx, _)| !is_hole[idx])
            .map(|(_, &x)| x)
            .collect();

        let scanner = GpuScanner::new(p, 500_000).unwrap_or_else(|e| die(e));
        // Sample `sample_tiles` tiles spanning both heavy mid-weight tiles (where survivors live)
        // and arbitrary random tiles across all 65,535 tiles.
        let mut tiles_sample = Vec::with_capacity(sample_tiles);
        for _ in 0..(sample_tiles / 2) {
            tiles_sample.push(scanner.tiles[rng.below(scanner.tiles.len().min(20_000))]);
        }
        for _ in 0..(sample_tiles - sample_tiles / 2) {
            tiles_sample.push(scanner.tiles[rng.below(scanner.tiles.len())]);
        }
        tiles_sample.sort_unstable();
        tiles_sample.dedup();

        // Also include upper-16-bit tiles of the actual removed hole words so we guarantee
        // non-empty survivors in the sampled parity test!
        for &hi in &hole_idx {
            let t = (full_code[hi] >> 16) as u16;
            if !tiles_sample.contains(&t) {
                tiles_sample.push(t);
            }
        }

        let gpu_res = scanner
            .scan_tiles(&rem_code, Some(&tiles_sample))
            .unwrap_or_else(|e| die(e));
        assert!(!gpu_res.overflowed, "A(32,12,15) tile-sample scan overflowed");
        let mut gpu_words = gpu_res.words;
        gpu_words.sort_unstable();

        let cpu_words = cpu_bruteforce_tiles(
            p,
            &rem_code,
            &tiles_sample,
            &scanner.lo_words,
            &scanner.lo_offsets,
        );
        assert_eq!(
            gpu_words, cpu_words,
            "A(32,12,15) TILE-SAMPLE SCAN PARITY MISMATCH: gpu={} vs cpu={}",
            gpu_words.len(),
            cpu_words.len()
        );
        println!(
            "PASS A(32,12,15) tile-sample scan parity: tiles={} survivors={} ({:.3} ms)",
            tiles_sample.len(),
            gpu_words.len(),
            gpu_res.kernel_ms
        );

        // Sampled tile reservoir parity on real A(32, 12, 15) for K = 10
        let res_k = 10usize;
        let res = scanner
            .build_reservoir(&full_code, res_k, 500_000, Some(&tiles_sample))
            .unwrap_or_else(|e| die(e));
        assert!(!res.overflowed, "A(32,12,15) tile-sample reservoir overflowed");
        let mut gpu_entries: Vec<(u32, Vec<u16>)> = (0..res.words.len())
            .map(|idx| {
                let nc = res.nconf[idx] as usize;
                let mut c = res.cidx[idx * res_k..idx * res_k + nc].to_vec();
                c.sort_unstable();
                (res.words[idx], c)
            })
            .collect();
        gpu_entries.sort_unstable_by_key(|e| e.0);

        let cpu_entries = cpu_bruteforce_reservoir_tiles(
            p,
            &full_code,
            res_k,
            &tiles_sample,
            &scanner.lo_words,
            &scanner.lo_offsets,
        );
        assert_eq!(
            gpu_entries, cpu_entries,
            "A(32,12,15) TILE-SAMPLE RESERVOIR PARITY MISMATCH"
        );
        println!(
            "PASS A(32,12,15) tile-sample reservoir parity (K={res_k}): tiles={} entries={} ({:.3} ms)",
            tiles_sample.len(),
            gpu_entries.len(),
            res.kernel_ms
        );
    } else {
        eprintln!("WARN: {} not found, skipped A(32,12,15) tile-sample parity", seed32.display());
    }

    // A1: batched multi-hole scan vs B sequential single-hole scans (sorted per-hole sets).
    parity_scan_batch();
    println!("ALL ZERO-TRUST PARITY TESTS PASSED (100% BIT-EXACT).");
}

fn cmd_bench_gpu(args: &[String]) {
    let (mut n, mut d, mut w) = (32u32, 12u32, 15u32);
    let mut seed_file = PathBuf::from("seeds/a32_12_15_646.hex");
    let mut k_list = vec![8usize, 12, 16, 20, 24];
    let mut reps = 20usize;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--n" => { n = args[i + 1].parse().unwrap(); i += 2; }
            "--d" => { d = args[i + 1].parse().unwrap(); i += 2; }
            "--w" => { w = args[i + 1].parse().unwrap(); i += 2; }
            "--seed-file" => { seed_file = PathBuf::from(&args[i + 1]); i += 2; }
            "--k-list" => { k_list = parse_usize_list(&args[i + 1]); i += 2; }
            "--reps" => { reps = args[i + 1].parse().unwrap(); i += 2; }
            other => die(format!("unknown bench-gpu arg: {other}")),
        }
    }
    let p = CwcParams::new(n, d, w).unwrap_or_else(|e| die(e));
    let full_code = load_seed(&seed_file, p).unwrap_or_else(|e| die(e));
    let scanner = GpuScanner::new(p, 65_536).unwrap_or_else(|e| die(e));

    // Warmup 3 sweeps
    for _ in 0..3 {
        let _ = scanner.scan_full(&full_code).unwrap_or_else(|e| die(e));
    }

    println!(
        "=== GPU 16+16 Hypergeometric kill_score Sweep Benchmark: A({n},{d},{w}) M={} tiles={} ===",
        full_code.len(),
        scanner.n_tiles
    );
    let mut rng = Rng::new(0x51EE_0001);
    for &k in &k_list {
        for kind in [DestroyKind::Ball, DestroyKind::Bridge] {
            let mut ms_v = Vec::with_capacity(reps);
            let mut cands_v = Vec::with_capacity(reps);
            let mut ovf = 0usize;
            for _ in 0..reps {
                let hole_idx = select_hole(&full_code, p, k, kind, &mut rng);
                let mut is_hole = vec![false; full_code.len()];
                for &hi in &hole_idx {
                    is_hole[hi] = true;
                }
                let rem: Vec<u32> = full_code
                    .iter()
                    .enumerate()
                    .filter(|&(idx, _)| !is_hole[idx])
                    .map(|(_, &x)| x)
                    .collect();
                let res = scanner.scan_full(&rem).unwrap_or_else(|e| die(e));
                ms_v.push(res.kernel_ms);
                cands_v.push(res.total_found);
                if res.overflowed {
                    ovf += 1;
                }
            }
            let p50 = percentile_f32(&ms_v, 0.50);
            let p95 = percentile_f32(&ms_v, 0.95);
            let mean = ms_v.iter().map(|&x| x as f64).sum::<f64>() / reps as f64;
            let c_p50 = percentile_u32(&cands_v, 0.50);
            let c_p95 = percentile_u32(&cands_v, 0.95);
            let c_max = *cands_v.iter().max().unwrap_or(&0);
            let sweeps_per_min = 60_000.0 / p50;
            let kname = kind.name();
            emit_finite_scan_done(
                &format!("bench-gpu k={k} {kname}"),
                n,
                d,
                w,
                scanner.n_tiles,
                scanner.n_tiles,
                c_p50 as u64,
                p50 as f64,
                ovf > 0,
            );
            println!(
                "  k={k:2} {kname:6}: p50={p50:6.3}ms mean={mean:6.3}ms p95={p95:6.3}ms ({sweeps_per_min:7.0} sweeps/min) |V| p50={c_p50:5} p95={c_p95:5} max={c_max:5} ovf={ovf}"
            );
        }
    }
}

fn cmd_bench_reservoir(args: &[String]) {
    let (mut n, mut d, mut w) = (32u32, 12u32, 15u32);
    let mut seed_file = PathBuf::from("seeds/a32_12_15_646.hex");
    let mut k_list = vec![6usize, 8, 10, 12];
    let mut screen_holes = 1000usize;
    let mut res_cap = 2_500_000u32;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--n" => { n = args[i + 1].parse().unwrap(); i += 2; }
            "--d" => { d = args[i + 1].parse().unwrap(); i += 2; }
            "--w" => { w = args[i + 1].parse().unwrap(); i += 2; }
            "--seed-file" => { seed_file = PathBuf::from(&args[i + 1]); i += 2; }
            "--k-list" => { k_list = parse_usize_list(&args[i + 1]); i += 2; }
            "--screen-holes" => { screen_holes = args[i + 1].parse().unwrap(); i += 2; }
            "--res-cap" => { res_cap = args[i + 1].parse().unwrap(); i += 2; }
            other => die(format!("unknown bench-reservoir arg: {other}")),
        }
    }
    let p = CwcParams::new(n, d, w).unwrap_or_else(|e| die(e));
    let full_code = load_seed(&seed_file, p).unwrap_or_else(|e| die(e));
    let scanner = GpuScanner::new(p, 65_536).unwrap_or_else(|e| die(e));
    let _ = scanner.scan_full(&full_code).unwrap_or_else(|e| die(e));

    println!(
        "=== Low-Conflict Reservoir R_{{<=K}}(C) Benchmark: A({n},{d},{w}) M={} ===",
        full_code.len()
    );
    let mut rng = Rng::new(0x7E5E_0001);
    for &k in &k_list {
        let t0 = Instant::now();
        let res = scanner
            .build_reservoir(&full_code, k, res_cap, None)
            .unwrap_or_else(|e| die(e));
        let host_build_ms = t0.elapsed().as_secs_f64() * 1e3;

        let t_idx = Instant::now();
        let inv = res.build_inverted_index();
        let zero_words: Vec<u32> = res
            .words
            .iter()
            .zip(res.nconf.iter())
            .filter(|&(_, &nc)| nc == 0)
            .map(|(&w, _)| w)
            .collect();
        let idx_ms = t_idx.elapsed().as_secs_f64() * 1e3;

        let mut seen_stamp = vec![0u32; res.words.len()];
        let mut stamp = 0u32;
        let mut tot_cands = 0usize;
        let t_scr = Instant::now();
        for _ in 0..screen_holes {
            let hole_idx = select_hole(&full_code, p, k, DestroyKind::Ball, &mut rng);
            let mut mask = vec![false; full_code.len()];
            for &hi in &hole_idx {
                mask[hi] = true;
            }
            stamp += 1;
            let cands = res.screen_hole_indexed(
                &hole_idx,
                &mask,
                &inv,
                &zero_words,
                &mut seen_stamp,
                stamp,
            );
            tot_cands += cands.len();
        }
        let scr_us = t_scr.elapsed().as_secs_f64() * 1e6 / screen_holes as f64;
        emit_finite_scan_done(
            &format!("R_<={k}"),
            n,
            d,
            w,
            scanner.n_tiles,
            scanner.n_tiles,
            res.total_found as u64,
            res.kernel_ms as f64,
            res.overflowed,
        );
        println!(
            "  K={k:2}: entries={:9} (ovf={}) gpu={:6.2}ms total_build={:6.2}ms inv_idx={:5.2}ms | screen({screen_holes} k={k} holes)={:6.1} us/hole mean_|V|={:.1}",
            res.total_found,
            res.overflowed,
            res.kernel_ms,
            host_build_ms,
            idx_ms,
            scr_us,
            tot_cands as f64 / screen_holes as f64
        );
    }
}

fn cmd_dr_bench(args: &[String]) {
    let (mut n, mut d, mut w) = (32u32, 12u32, 15u32);
    let mut seed_file = PathBuf::from("seeds/a32_12_15_646.hex");
    let mut k_choices = vec![14usize, 16, 18, 20];
    let mut islands = 16usize;
    let mut workers = 8usize;
    let mut seconds = 60.0f64;
    let mut seed = 42u64;
    let mut max_cands = 16_384u32;
    let mut max_scan_cap = 262_144u32;
    let mut max_bbmc_cands = cwc::maxclique::DEFAULT_MAX_BBMC_CANDS;
    let mut bbmc_node_budget = 250_000u64;
    let mut bbmc_time_ms = 50u64;
    let mut out_dir = PathBuf::from("work/phase2");
    let mut records_dir = PathBuf::from("work/records");
    let mut label = String::new();
    let mut surgical = false;
    let mut adaptive_policy_override: Option<bool> = None;
    let mut prefer_escape = false;
    let mut orig_seed_file: Option<PathBuf> = None;
    let mut shell_decay = 250u64;
    let mut res_k = 8usize;
    let mut dip_max = 0usize;
    let mut dip_stall = 40u64;
    let mut dip_recover_budget = 250u64;
    let mut batch_holes = 16usize;
    let mut escape_relax_pct = 0u32;
    let mut scan_pipeline = true;
    let mut report_sec = 60u64;
    let mut checkpoint_path: Option<PathBuf> = None;
    let mut checkpoint_sec = 300u64;
    let mut resume_path: Option<PathBuf> = None;
    let mut run_dir: Option<PathBuf> = None;
    let mut metrics_sec = 5u64;

    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--n" => { n = args[i + 1].parse().unwrap(); i += 2; }
            "--d" => { d = args[i + 1].parse().unwrap(); i += 2; }
            "--w" => { w = args[i + 1].parse().unwrap(); i += 2; }
            "--seed-file" => { seed_file = PathBuf::from(&args[i + 1]); i += 2; }
            "--orig-seed-file" => { orig_seed_file = Some(PathBuf::from(&args[i + 1])); i += 2; }
            "--k-list" => { k_choices = parse_usize_list(&args[i + 1]); i += 2; }
            "--islands" => { islands = args[i + 1].parse().unwrap(); i += 2; }
            "--workers" => { workers = args[i + 1].parse().unwrap(); i += 2; }
            "--seconds" => { seconds = args[i + 1].parse().unwrap(); i += 2; }
            "--seed" => { seed = args[i + 1].parse().unwrap(); i += 2; }
            "--max-cands" => { max_cands = args[i + 1].parse().unwrap(); i += 2; }
            "--max-scan-cap" => { max_scan_cap = args[i + 1].parse().unwrap(); i += 2; }
            "--max-bbmc-cands" => { max_bbmc_cands = args[i + 1].parse().unwrap(); i += 2; }
            "--node-budget" => { bbmc_node_budget = args[i + 1].parse().unwrap(); i += 2; }
            "--bbmc-ms" => { bbmc_time_ms = args[i + 1].parse().unwrap(); i += 2; }
            "--out-dir" => { out_dir = PathBuf::from(&args[i + 1]); i += 2; }
            "--records-dir" => { records_dir = PathBuf::from(&args[i + 1]); i += 2; }
            "--label" => { label = args[i + 1].clone(); i += 2; }
            "--surgical" => { surgical = true; i += 1; }
            "--adaptive-policy" => { adaptive_policy_override = Some(true); i += 1; }
            "--no-adaptive-policy" => { adaptive_policy_override = Some(false); i += 1; }
            "--prefer-escape" => { prefer_escape = true; i += 1; }
            "--shell-decay" => { shell_decay = args[i + 1].parse().unwrap(); i += 2; }
            "--res-k" => { res_k = args[i + 1].parse().unwrap(); i += 2; }
            "--dip-max" => { dip_max = args[i + 1].parse().unwrap(); i += 2; }
            "--dip-stall" => { dip_stall = args[i + 1].parse().unwrap(); i += 2; }
            "--dip-recover" => { dip_recover_budget = args[i + 1].parse().unwrap(); i += 2; }
            "--batch-holes" => { batch_holes = args[i + 1].parse().unwrap_or_else(|e| die(e)); i += 2; }
            "--escape-relax" => { escape_relax_pct = args[i + 1].parse().unwrap_or_else(|e| die(e)); i += 2; }
            "--scan-pipeline" => {
                scan_pipeline = match args[i + 1].as_str() {
                    "on" => true,
                    "off" => false,
                    v => die(format!("--scan-pipeline {v}: expected on|off")),
                };
                i += 2;
            }
            "--report-sec" => { report_sec = args[i + 1].parse().unwrap(); i += 2; }
            "--checkpoint" => { checkpoint_path = Some(PathBuf::from(&args[i + 1])); i += 2; }
            "--checkpoint-sec" => { checkpoint_sec = args[i + 1].parse().unwrap(); i += 2; }
            "--resume" => { resume_path = Some(PathBuf::from(&args[i + 1])); i += 2; }
            "--run-dir" => { run_dir = Some(PathBuf::from(&args[i + 1])); i += 2; }
            "--metrics-sec" => { metrics_sec = args[i + 1].parse().unwrap(); i += 2; }
            other => die(format!("unknown dr-bench arg: {other}")),
        }
    }
    if label.is_empty() {
        label = format!("a{n}_{d}_{w}");
    }
    if escape_relax_pct > 100 {
        die(format!("--escape-relax {escape_relax_pct} out of range 0..=100 (percent of island steps)"));
    }
    if !(1..=32).contains(&batch_holes) {
        die(format!("--batch-holes {batch_holes} out of range 1..=32"));
    }
    let p = CwcParams::new(n, d, w).unwrap_or_else(|e| die(e));
    let start_code = load_seed(&seed_file, p).unwrap_or_else(|e| die(e));
    let orig_hull_seed = orig_seed_file.map(|fp| load_seed(&fp, p).unwrap_or_else(|e| die(e)));
    let seed_sha256 = sha256_file(&seed_file).unwrap_or_default();
    let cfg = DrConfig {
        params: p,
        k_choices: k_choices.clone(),
        islands,
        workers,
        seconds,
        seed,
        max_cands,
        max_scan_cap,
        max_bbmc_cands,
        bbmc_node_budget,
        bbmc_time_ms,
        out_dir,
        records_dir,
        label: label.clone(),
        surgical,
        adaptive_policy: adaptive_policy_override.unwrap_or(surgical),
        prefer_escape,
        orig_hull_seed,
        shell_decay,
        res_k,
        dip_max,
        dip_stall,
        dip_recover_budget,
        batch_holes,
        scan_pipeline,
        escape_relax_pct,
        report_sec,
        checkpoint_path,
        checkpoint_sec,
        resume_path,
        run_dir: resolve_run_dir(run_dir, "dr", &label),
        metrics_sec,
        seed_path: seed_file.display().to_string(),
        seed_sha256,
        argv: std::env::args().collect(),
    };
    eprintln!(
        "Starting dr-bench {label}: A({n},{d},{w}) start_M={} k={:?} surgical={surgical} prefer_escape={prefer_escape} dip_max={dip_max} batch_holes={batch_holes} max_scan_cap={max_scan_cap} max_bbmc_cands={max_bbmc_cands} islands={islands} workers={workers} seconds={seconds:.1}",
        start_code.len(),
        k_choices
    );
    let s = run_dr_benchmark(&start_code, &cfg).unwrap_or_else(|e| die(e));
    let gpu_p50 = percentile_f32(&s.gpu_ms_samples, 0.50);
    let gpu_p95 = percentile_f32(&s.gpu_ms_samples, 0.95);
    let cpu_p50 = percentile_f64(&s.cpu_ms_samples, 0.50);
    let cpu_p95 = percentile_f64(&s.cpu_ms_samples, 0.95);
    let cand_p50 = percentile_u32(&s.cand_sizes, 0.50);
    let cand_p95 = percentile_u32(&s.cand_sizes, 0.95);
    let novel_rate = if s.total_holes > 0 {
        100.0 * s.novel_k_moves as f64 / s.total_holes as f64
    } else {
        0.0
    };
    let holes_per_min = s.total_holes as f64 / (s.elapsed_sec / 60.0).max(1e-6);
    let st = s.final_stats.as_ref().unwrap();
    let dhist_s = dist_hist_json(&st.dist_hist);

    println!(
        "{{\"label\":\"{}\",\"n\":{n},\"d\":{d},\"w\":{w},\"start_size\":{},\"best_size\":{},\"upgrades\":{},\"elapsed_sec\":{:.2},\"batch_holes\":{batch_holes},\"total_holes\":{},\"holes_per_min\":{:.1},\"overflow_holes\":{},\"too_large_holes\":{},\"scan_regrows\":{},\"overflow_skip_pct\":{:.3},\"too_large_skip_pct\":{:.3},\"timeout_pct\":{:.3},\"valid_run\":{},\"bbmc_timeouts\":{},\"novel_k_moves\":{},\"novel_k_rate_pct\":{:.2},\"escape_accepts\":{},\"escape_rejects_in_hull\":{},\"escape_relaxed_steps\":{},\"rejected_cycle_moves\":{},\"dip_entries\":{},\"dip_recoveries\":{},\"unique_states_visited\":{},\"init_core_size\":{},\"max_seed_drift\":{},\"max_core_drift_valid\":{},\"max_core_drift_any\":{},\"max_out_of_hull_valid\":{},\"max_out_of_hull_any\":{},\"final_out_of_hull\":{},\"hull_dim\":{},\"linear_rank\":{},\"final_non_mod4_pairs\":{},\"final_dist_hist\":{},\"final_mean_drift\":{:.2},\"gpu_p50_ms\":{:.3},\"gpu_p95_ms\":{:.3},\"cpu_p50_ms\":{:.3},\"cpu_p95_ms\":{:.3},\"cand_p50\":{},\"cand_p95\":{},\"final_best_path\":{},\"record_paths\":{:?}}}",
        label,
        s.start_size,
        s.best_size,
        s.upgrades,
        s.elapsed_sec,
        s.total_holes,
        holes_per_min,
        s.overflow_holes,
        s.too_large_holes,
        s.scan_regrows,
        s.overflow_skip_pct,
        s.too_large_skip_pct,
        s.timeout_pct,
        s.valid_run,
        s.bbmc_timeouts,
        s.novel_k_moves,
        novel_rate,
        s.escape_accepts,
        s.escape_rejects_in_hull,
        s.escape_relaxed_steps,
        s.rejected_cycle_moves,
        s.dip_entries,
        s.dip_recoveries,
        s.unique_states_visited,
        s.init_core_size,
        s.max_seed_drift,
        s.max_core_drift_valid,
        s.max_core_drift_any,
        s.max_out_of_hull_valid,
        s.max_out_of_hull_any,
        st.out_of_hull,
        st.hull_dim,
        st.linear_rank,
        st.non_mod4_pairs,
        dhist_s,
        s.final_mean_drift,
        gpu_p50,
        gpu_p95,
        cpu_p50,
        cpu_p95,
        cand_p50,
        cand_p95,
        s.final_best_path
            .as_ref()
            .map(|p| format!("\"{}\"", p.display()))
            .unwrap_or_else(|| "null".into()),
        s.record_paths
            .iter()
            .map(|p| p.display().to_string())
            .collect::<Vec<_>>(),
    );
}

fn cmd_inspect(args: &[String]) {
    let (mut n, mut d, mut w) = (32u32, 12u32, 15u32);
    let mut seed_file = PathBuf::from("seeds/a32_12_15_646.hex");
    let mut res_k = 6usize;
    let mut res_cap = 2_000_000u32;
    let mut hole_samples = 0usize;
    let mut hole_k = 100usize;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--n" => { n = args[i + 1].parse().unwrap(); i += 2; }
            "--d" => { d = args[i + 1].parse().unwrap(); i += 2; }
            "--w" => { w = args[i + 1].parse().unwrap(); i += 2; }
            "--seed-file" => { seed_file = PathBuf::from(&args[i + 1]); i += 2; }
            "--res-k" => { res_k = args[i + 1].parse().unwrap(); i += 2; }
            "--res-cap" => { res_cap = args[i + 1].parse().unwrap(); i += 2; }
            "--hole-samples" => { hole_samples = args[i + 1].parse().unwrap(); i += 2; }
            "--hole-k" => { hole_k = args[i + 1].parse().unwrap(); i += 2; }
            other => die(format!("unknown inspect arg: {other}")),
        }
    }
    let p = CwcParams::new(n, d, w).unwrap_or_else(|e| die(e));
    let code = load_seed(&seed_file, p).unwrap_or_else(|e| die(e));
    let m = code.len();
    let max_ov = p.max_overlap();

    // 1. Pairwise Hamming distance histogram & kissing-degree stats
    let mut dist_hist: BTreeMap<u32, u64> = BTreeMap::new();
    let mut kiss_deg = vec![0u32; m];
    let mut mod4_nonzero = 0u64;
    for a in 0..m {
        let xa = code[a];
        for b in (a + 1)..m {
            let ov = (xa & code[b]).count_ones();
            let dist = 2 * w - 2 * ov;
            *dist_hist.entry(dist).or_insert(0) += 1;
            if dist % 4 != 0 {
                mod4_nonzero += 1;
            }
            if ov == max_ov {
                kiss_deg[a] += 1;
                kiss_deg[b] += 1;
            }
        }
    }
    let total_pairs = (m as u64) * (m as u64 - 1) / 2;
    let k_min = *kiss_deg.iter().min().unwrap_or(&0);
    let k_max = *kiss_deg.iter().max().unwrap_or(&0);
    let k_avg = kiss_deg.iter().map(|&x| x as f64).sum::<f64>() / m.max(1) as f64;
    let mut kiss_hist: BTreeMap<u32, usize> = BTreeMap::new();
    for &kd in &kiss_deg {
        *kiss_hist.entry(kd).or_insert(0) += 1;
    }

    // Check coordinate weights (1-bit frequency per column)
    let mut col_w = vec![0usize; n as usize];
    for &x in &code {
        for bit in 0..(n as usize) {
            if (x >> bit) & 1 != 0 {
                col_w[bit] += 1;
            }
        }
    }
    let col_min = *col_w.iter().min().unwrap_or(&0);
    let col_max = *col_w.iter().max().unwrap_or(&0);

    let hull = AffineHullF2::from_seed(&code);
    println!("==================================================================");
    println!(
        "INSPECT {}: A({n},{d},{w}) M={m} max_ov={max_ov} pairs={total_pairs} GF2(hull_dim={}, lin_rank={})",
        seed_file.display(),
        hull.dim,
        hull.linear_rank
    );
    println!("  Doubly-even check (all d_H == 0 mod 4): {} (non-mod4 pairs = {mod4_nonzero})", mod4_nonzero == 0);
    print!("  Distance histogram:");
    for (dist, cnt) in &dist_hist {
        print!(" d={dist}:{cnt}");
    }
    println!();
    println!(
        "  Kissing degree (d_H == {d}): min={k_min} avg={k_avg:.2} max={k_max} (distinct degrees={})",
        kiss_hist.len()
    );
    println!("  Column bit-counts: min={col_min} max={col_max} (mean={:.2})", (m as f64 * w as f64) / n as f64);

    // 2. Reservoir R_{<=res_k}(C) exact conflict-count histogram
    let scanner = GpuScanner::new(p, 65_536).unwrap_or_else(|e| die(e));
    let res = scanner
        .build_reservoir(&code, res_k, res_cap, None)
        .unwrap_or_else(|e| die(e));
    let code_set: HashSet<u32> = code.iter().copied().collect();
    let mut tot_hist = vec![0u64; res_k + 1];
    let mut ext_hist = vec![0u64; res_k + 1];
    let mut ext_c1_words = Vec::new();
    let mut ext_c1_dist_hist: BTreeMap<u32, u64> = BTreeMap::new();
    let mut conf_word_touches = vec![0u32; m]; // how many external c=1 ghosts conflict with each codeword
    for idx in 0..res.words.len() {
        let nc = res.nconf[idx] as usize;
        if nc <= res_k {
            tot_hist[nc] += 1;
            if !code_set.contains(&res.words[idx]) {
                ext_hist[nc] += 1;
                if nc == 1 {
                    let ci = res.cidx[idx * res_k] as usize;
                    conf_word_touches[ci] += 1;
                    let dist = (res.words[idx] ^ code[ci]).count_ones();
                    *ext_c1_dist_hist.entry(dist).or_insert(0) += 1;
                    ext_c1_words.push(res.words[idx]);
                }
            }
        }
    }
    println!(
        "  Reservoir R_<={res_k}(C): total={} (ovf={}, {:.2} ms)",
        res.total_found, res.overflowed, res.kernel_ms
    );
    print!("    Total    c=0..{res_k}:");
    for c in 0..=res_k {
        print!(" c={c}:{}", tot_hist[c]);
    }
    println!();
    print!("    External c=0..{res_k}:");
    for c in 0..=res_k {
        print!(" c={c}:{}", ext_hist[c]);
    }
    println!();
    let words_with_c1_swap = conf_word_touches.iter().filter(|&&t| t > 0).count();
    print!("    External c=1 ghosts (1<->1 swaps): count={} touching {words_with_c1_swap}/{m} codewords | dist to replaced word:", ext_c1_words.len());
    for (dist, cnt) in &ext_c1_dist_hist {
        print!(" d={dist}:{cnt}");
    }
    println!();

    // 3. Optional hole sample universal-vertex audit
    if hole_samples > 0 {
        let mut rng = Rng::new(0x1234_ABCD);
        let kinds = [
            DestroyKind::Ball,
            DestroyKind::Bridge,
            DestroyKind::Tension,
            DestroyKind::Slice,
        ];
        // Identify "core" vs "shell" words using c=1 ghost touch count (0 touches = rigid core candidate)
        let mut tot_removed = 0usize;
        let mut tot_init_univ_hole = 0usize;
        let mut tot_forced_hole = 0usize;
        let mut tot_forced_total = 0usize;
        let mut tot_core_removed = 0usize;
        let mut tot_core_init_univ = 0usize;
        let mut tot_core_forced = 0usize;
        let mut tot_cands = 0usize;
        let mut ovf = 0usize;
        let mut alt_hits = 0usize;

        for s in 0..hole_samples {
            let kind = kinds[s % kinds.len()];
            let hole_idx = select_hole(&code, p, hole_k, kind, &mut rng);
            let mut is_hole = vec![false; m];
            for &hi in &hole_idx {
                is_hole[hi] = true;
            }
            let mut rem = Vec::with_capacity(m - hole_idx.len());
            let mut hole_words = Vec::with_capacity(hole_idx.len());
            let mut core_hole_set: HashSet<u32> = HashSet::new();
            for (idx, &xw) in code.iter().enumerate() {
                if is_hole[idx] {
                    hole_words.push(xw);
                    if conf_word_touches[idx] == 0 {
                        core_hole_set.insert(xw);
                    }
                } else {
                    rem.push(xw);
                }
            }
            let scan = scanner.scan_full(&rem).unwrap_or_else(|e| die(e));
            if scan.overflowed {
                ovf += 1;
                continue;
            }
            let cands = &scan.words;
            tot_cands += cands.len();
            tot_removed += hole_words.len();
            tot_core_removed += core_hole_set.len();

            // Check directly which removed core words have deg == |V|-1 in initial G_cand
            for &cw in &core_hole_set {
                let mut univ = true;
                for &v in cands {
                    if v != cw && (cw & v).count_ones() > max_ov {
                        univ = false;
                        break;
                    }
                }
                if univ {
                    tot_core_init_univ += 1;
                }
            }

            let res_clq = solve_hole_repair(cands, max_ov, &hole_words, 8, 250_000, 50);
            tot_init_univ_hole += res_clq.initial_universal_hole;
            tot_forced_hole += res_clq.forced_hole;
            tot_forced_total += res_clq.forced_total;
            if !res_clq.alt_cliques.is_empty() || res_clq.upgrade.is_some() {
                alt_hits += 1;
            }
            // Count how many core hole words survived as forced (upper bounded by forced_hole; compute exact by checking if any non-core failed)
            // More directly, if a core word is universal initially it is forced; let's also count how many core words appear in ALL alt cliques.
            if let Some((_, clq)) = res_clq.alt_cliques.first() {
                let clq_set: HashSet<u32> = clq.iter().copied().collect();
                tot_core_forced += core_hole_set.iter().filter(|w| clq_set.contains(w)).count();
            } else {
                tot_core_forced += core_hole_set.len();
            }
        }
        let valid_samples = hole_samples - ovf;
        println!(
            "  Hole sample ({valid_samples}/{hole_samples} non-ovf, k={hole_k}, mixed Ball/Bridge/Tension/Slice):"
        );
        println!(
            "    mean |V| = {:.1}, holes with alt/upgrade = {alt_hits}/{valid_samples}",
            tot_cands as f64 / valid_samples.max(1) as f64
        );
        println!(
            "    ALL removed hole words: initial deg==|V|-1 = {tot_init_univ_hole}/{tot_removed} ({:.2}%), peeled universal = {tot_forced_hole}/{tot_removed} ({:.2}%), total peeled = {tot_forced_total}",
            100.0 * tot_init_univ_hole as f64 / tot_removed.max(1) as f64,
            100.0 * tot_forced_hole as f64 / tot_removed.max(1) as f64
        );
        println!(
            "    CORE removed words (no c=1 ghost, {}/{} of code): initial deg==|V|-1 = {tot_core_init_univ}/{tot_core_removed} ({:.2}%), retained in best alt = {tot_core_forced}/{tot_core_removed} ({:.2}%)",
            m - words_with_c1_swap,
            m,
            100.0 * tot_core_init_univ as f64 / tot_core_removed.max(1) as f64,
            100.0 * tot_core_forced as f64 / tot_core_removed.max(1) as f64
        );
    }
}

fn cmd_lift_seed(args: &[String]) {
    let (mut n, mut d, mut w) = (28u32, 12u32, 13u32);
    let mut base_file = PathBuf::from("seeds/a28_12_12_119.hex");
    let mut target_m = 113usize;
    let mut threads = 8usize;
    let mut restarts = 64usize;
    let mut phase_a_steps = 8_000usize;
    let mut phase_b_steps = 40_000usize;
    let mut seed = 2026u64;
    let mut out_dir = PathBuf::from("work/lifted");
    let mut label = String::new();
    let mut report_sec = 60u64;
    let mut run_dir: Option<PathBuf> = None;
    let mut metrics_sec = 5u64;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--n" => { n = args[i + 1].parse().unwrap(); i += 2; }
            "--d" => { d = args[i + 1].parse().unwrap(); i += 2; }
            "--w" => { w = args[i + 1].parse().unwrap(); i += 2; }
            "--base-file" => { base_file = PathBuf::from(&args[i + 1]); i += 2; }
            "--target-m" => { target_m = args[i + 1].parse().unwrap(); i += 2; }
            "--threads" => { threads = args[i + 1].parse().unwrap(); i += 2; }
            "--restarts" => { restarts = args[i + 1].parse().unwrap(); i += 2; }
            "--phase-a-steps" => { phase_a_steps = args[i + 1].parse().unwrap(); i += 2; }
            "--phase-b-steps" => { phase_b_steps = args[i + 1].parse().unwrap(); i += 2; }
            "--seed" => { seed = args[i + 1].parse().unwrap(); i += 2; }
            "--out-dir" => { out_dir = PathBuf::from(&args[i + 1]); i += 2; }
            "--label" => { label = args[i + 1].clone(); i += 2; }
            "--report-sec" => { report_sec = args[i + 1].parse().unwrap(); i += 2; }
            "--run-dir" => { run_dir = Some(PathBuf::from(&args[i + 1])); i += 2; }
            "--metrics-sec" => { metrics_sec = args[i + 1].parse().unwrap(); i += 2; }
            other => die(format!("unknown lift-seed arg: {other}")),
        }
    }
    if label.is_empty() {
        label = format!("lift_a{n}_{d}_{w}");
    }
    let p_target = CwcParams::new(n, d, w).unwrap_or_else(|e| die(e));
    let p_base = CwcParams::new(n, d, w - 1).unwrap_or_else(|e| die(e));
    let base_words = load_seed(&base_file, p_base).unwrap_or_else(|e| die(e));
    let seed_sha256 = sha256_file(&base_file).unwrap_or_default();

    let cfg = LiftConfig {
        params_target: p_target,
        target_m,
        threads,
        restarts_per_thread: restarts,
        phase_a_steps,
        phase_b_steps,
        seed,
        report_sec,
        label: label.clone(),
        run_dir: resolve_run_dir(run_dir, "lift-seed", &label),
        metrics_sec,
        seed_path: base_file.display().to_string(),
        seed_sha256,
        argv: std::env::args().collect(),
    };
    let out = run_lift_seed(&base_words, &cfg).unwrap_or_else(|e| die(e));

    let valid_path = out_dir.join(format!("{label}_valid_M{}.hex", out.best_valid.len()));
    save_canonical_hex(&valid_path, p_target, &out.best_valid).unwrap_or_else(|e| die(e));

    let target_path = out_dir.join(format!(
        "{label}_target_M{}_E{}.hex",
        out.best_target_words.len(),
        out.best_target_conflicts
    ));
    let mut saved_paths = vec![valid_path.display().to_string(), target_path.display().to_string()];
    if out.best_target_conflicts == 0 {
        save_canonical_hex(&target_path, p_target, &out.best_target_words).unwrap_or_else(|e| die(e));
        let rec_path = PathBuf::from("work/records")
            .join(format!("a{n}_{d}_{w}_M{}_lift.hex", out.best_target_words.len()));
        save_canonical_hex(&rec_path, p_target, &out.best_target_words).unwrap_or_else(|e| die(e));
        emit_new_record(out.best_target_words.len(), target_m.saturating_sub(1), &rec_path);
        saved_paths.push(rec_path.display().to_string());
    } else {
        save_raw_hex(&target_path, p_target, &out.best_target_words).unwrap_or_else(|e| die(e));
    }
    emit_end_summary(&RunEndSummary {
        mode: "lift-seed",
        label: &label,
        n,
        d,
        w,
        elapsed_sec: out.elapsed_sec,
        interrupted: out.interrupted,
        work_desc: format!(
            "restarts={}/{} (threads={threads}) | target_M={} min_E={} (cw={}) | full_M0 min_E={}",
            out.restarts_done,
            out.restarts_total,
            out.target_m,
            out.best_target_conflicts,
            out.best_target_conf_words,
            out.min_full_conflicts
        ),
        gpu_busy_pct: 0.0,
        ovf_pct: 0.0,
        timeout_pct: 0.0,
        valid_run: !out.interrupted,
        base_m: target_m.saturating_sub(1),
        best_m: if out.best_target_conflicts == 0 {
            out.best_target_words.len()
        } else {
            out.best_valid.len()
        },
        max_out_of_hull: 0,
        non_mod4_pairs: 0,
        drift: 0,
        saved_paths,
        checkpoint_path: None,
    });

    println!(
        "LIFT {label}: A({n},{d},{}) M0={} (tight_edges={}) -> A({n},{d},{w}) target_M={} | best_valid_M={} | target_min_E={} (conf_words={}) | full_M0_min_E={} | {:.2}s | valid={} target={}",
        w - 1,
        out.base_m,
        out.tight_edges,
        out.target_m,
        out.best_valid.len(),
        out.best_target_conflicts,
        out.best_target_conf_words,
        out.min_full_conflicts,
        out.elapsed_sec,
        valid_path.display(),
        target_path.display(),
    );
}

/// H5: Deterministic exact enumeration of minimum-energy `seed + 1` external states via R_{<=K}(C).
fn cmd_seed_plus1(args: &[String]) {
    let (mut n, mut d, mut w) = (32u32, 12u32, 15u32);
    let mut seed_file = PathBuf::from("seeds/a32_12_15_646.hex");
    let mut max_k = 6usize;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--n" => { n = args[i + 1].parse().unwrap(); i += 2; }
            "--d" => { d = args[i + 1].parse().unwrap(); i += 2; }
            "--w" => { w = args[i + 1].parse().unwrap(); i += 2; }
            "--seed-file" => { seed_file = PathBuf::from(&args[i + 1]); i += 2; }
            "--max-k" => { max_k = args[i + 1].parse().unwrap(); i += 2; }
            other => die(format!("unknown seed-plus1 arg: {other}")),
        }
    }
    let p = CwcParams::new(n, d, w).unwrap_or_else(|e| die(e));
    let code = load_seed(&seed_file, p).unwrap_or_else(|e| die(e));
    let code_set: HashSet<u32> = code.iter().copied().collect();
    let hull = AffineHullF2::from_seed(&code);
    let max_ov = p.max_overlap();
    let scanner = GpuScanner::new(p, 16_384).unwrap_or_else(|e| die(e));
    let res = scanner
        .build_reservoir_checked(&code, max_k, 1_500_000, 4_000_000)
        .unwrap_or_else(|e| die(e));
    emit_finite_scan_done(
        &format!("seed-plus1 R_<={max_k}"),
        n,
        d,
        w,
        scanner.n_tiles,
        scanner.n_tiles,
        res.total_found as u64,
        res.kernel_ms as f64,
        res.overflowed,
    );

    let mut min_e1 = u32::MAX;
    let mut min_e2 = u32::MAX;
    let mut min_e1_cnt = 0u64;
    let mut min_e1_ooh = 0u64;
    let mut min_e1_min_c = u32::MAX;
    let mut min_e2_cnt = 0u64;
    let mut min_e2_ooh = 0u64;
    let mut min_e2_min_c = u32::MAX;
    let mut e1_hist: BTreeMap<u32, u64> = BTreeMap::new();
    let mut ext_total = 0u64;

    for idx in 0..res.words.len() {
        let x = res.words[idx];
        if code_set.contains(&x) {
            continue;
        }
        ext_total += 1;
        let nc = res.nconf[idx] as usize;
        let base = idx * max_k;
        let mut e1 = 0u32;
        let mut e2 = 0u32;
        for j in 0..nc {
            let cj = code[res.cidx[base + j] as usize];
            let ex = (x & cj).count_ones() - max_ov;
            e1 += ex;
            e2 += ex * ex;
        }
        *e1_hist.entry(e1).or_insert(0) += 1;
        let ooh = !hull.contains(x);
        if e1 < min_e1 {
            min_e1 = e1;
            min_e1_cnt = 1;
            min_e1_ooh = u64::from(ooh);
            min_e1_min_c = nc as u32;
        } else if e1 == min_e1 {
            min_e1_cnt += 1;
            min_e1_ooh += u64::from(ooh);
            min_e1_min_c = min_e1_min_c.min(nc as u32);
        }
        if e2 < min_e2 {
            min_e2 = e2;
            min_e2_cnt = 1;
            min_e2_ooh = u64::from(ooh);
            min_e2_min_c = nc as u32;
        } else if e2 == min_e2 {
            min_e2_cnt += 1;
            min_e2_ooh += u64::from(ooh);
            min_e2_min_c = min_e2_min_c.min(nc as u32);
        }
    }
    let e1_low: Vec<String> = e1_hist
        .iter()
        .take(6)
        .map(|(e, cnt)| format!("\"{e}\":{cnt}"))
        .collect();
    println!(
        "{{\"cmd\":\"seed-plus1\",\"n\":{n},\"d\":{d},\"w\":{w},\"seed_m\":{},\"max_k\":{max_k},\"hull_dim\":{},\"ext_enumerated\":{ext_total},\"kernel_ms\":{:.2},\"min_e_p1\":{min_e1},\"min_e_p1_count\":{min_e1_cnt},\"min_e_p1_out_of_hull\":{min_e1_ooh},\"min_e_p1_min_c\":{min_e1_min_c},\"min_e_p2\":{min_e2},\"min_e_p2_count\":{min_e2_cnt},\"min_e_p2_out_of_hull\":{min_e2_ooh},\"min_e_p2_min_c\":{min_e2_min_c},\"e_p1_lowest_hist\":{{{}}}}}",
        code.len(),
        hull.dim,
        res.kernel_ms,
        e1_low.join(",")
    );
}

fn cmd_parity_mode_b(args: &[String]) {
    // L-6: default = the four built-in cases; `--n --d --w --seed <hex>` runs one custom case.
    let mut cases: Vec<(u32, u32, u32, String)> = vec![
        (28, 12, 13, "seeds/a28_12_13_112.hex".into()),
        (31, 14, 15, "seeds/a31_14_15_72.hex".into()),
        (32, 12, 13, "seeds/a32_12_13_441.hex".into()),
        (32, 12, 15, "seeds/a32_12_15_646.hex".into()),
    ];
    let (mut n, mut d, mut w, mut seed_path) = (None, None, None, None);
    let mut i = 0;
    while i < args.len() {
        let val = |i: usize| -> &String {
            args.get(i + 1).unwrap_or_else(|| die(format!("parity-mode-b: {} needs a value", args[i])))
        };
        match args[i].as_str() {
            "--n" => n = Some(val(i).parse::<u32>().unwrap_or_else(|e| die(e))),
            "--d" => d = Some(val(i).parse::<u32>().unwrap_or_else(|e| die(e))),
            "--w" => w = Some(val(i).parse::<u32>().unwrap_or_else(|e| die(e))),
            "--seed" => seed_path = Some(val(i).clone()),
            other => die(format!("parity-mode-b: unknown argument {other} (accepted: --n --d --w --seed)")),
        }
        i += 2;
    }
    match (n, d, w, seed_path) {
        (Some(n), Some(d), Some(w), Some(sp)) => cases = vec![(n, d, w, sp)],
        (None, None, None, None) => {}
        _ => die("parity-mode-b: give all of --n --d --w --seed, or none"),
    }
    for (n, d, w, path) in cases {
        let p = CwcParams::new(n, d, w).unwrap_or_else(|e| die(e));
        let seed = load_seed(&PathBuf::from(&path), p).unwrap_or_else(|e| die(e));
        run_mode_b_parity(p, &seed).unwrap_or_else(|e| die(e));
    }
    println!("ALL MODE B STEP-B & STEP-C PARITY TESTS PASSED (100% BIT-EXACT, 0 DUPLICATES).");
}

fn cmd_mode_b(args: &[String]) {
    let (mut n, mut d, mut w) = (32u32, 12u32, 15u32);
    let mut seed_file = PathBuf::from("seeds/a32_12_15_646.hex");
    let mut alt_target_file: Option<PathBuf> = None;
    let mut extra_seed_files: Vec<PathBuf> = Vec::new();
    let mut pt_every = 4usize;
    let mut pt_rungs = 8usize;
    let mut pt_pinned = false;
    let mut target_m: Option<usize> = None;
    let mut islands = 768usize;
    let mut steps_per_round = 2000usize;
    let mut seconds = 20.0f64;
    let mut snap_k_max = 20usize;
    let mut snap_extra_k = 0usize;
    let mut snap_per_round = 4usize;
    let mut snap_workers = 4usize;
    let mut max_scan_cap = 262_144u32;
    let mut max_bbmc_cands = cwc::maxclique::DEFAULT_MAX_BBMC_CANDS;
    let mut bbmc_node_budget = 250_000u64;
    let mut bbmc_time_ms = 50u64;
    let mut seed = 42u64;
    let mut force_pow = 0u32;
    let mut block_threads = 0u32;
    let mut init_mode = String::from("mixed");
    let mut out_dir = PathBuf::from("work/phase2");
    let mut records_dir = PathBuf::from("work/records");
    let mut label = String::new();
    let mut report_sec = 60u64;
    let mut checkpoint_path: Option<PathBuf> = None;
    let mut checkpoint_sec = 300u64;
    let mut resume_path: Option<PathBuf> = None;
    let mut run_dir: Option<PathBuf> = None;
    let mut metrics_sec = 5u64;

    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--n" => { n = args[i + 1].parse().unwrap(); i += 2; }
            "--d" => { d = args[i + 1].parse().unwrap(); i += 2; }
            "--w" => { w = args[i + 1].parse().unwrap(); i += 2; }
            "--seed-file" => { seed_file = PathBuf::from(&args[i + 1]); i += 2; }
            "--alt-target-file" => { alt_target_file = Some(PathBuf::from(&args[i + 1])); i += 2; }
            "--extra-seeds" => {
                for tok in args[i + 1].split(',') {
                    let s = tok.trim();
                    if !s.is_empty() {
                        extra_seed_files.push(PathBuf::from(s));
                    }
                }
                i += 2;
            }
            "--pt-every" => { pt_every = args[i + 1].parse().unwrap(); i += 2; }
            "--pt-rungs" => { pt_rungs = args[i + 1].parse().unwrap(); i += 2; }
            "--pt-ladder" => {
                pt_pinned = match args[i + 1].as_str() {
                    "scale" => false,
                    "pinned" => true,
                    other => die(format!("--pt-ladder {other}: expected scale or pinned")),
                };
                i += 2;
            }
            "--target-m" => { target_m = Some(args[i + 1].parse().unwrap()); i += 2; }
            "--islands" => { islands = args[i + 1].parse().unwrap(); i += 2; }
            "--steps-per-round" => { steps_per_round = args[i + 1].parse().unwrap(); i += 2; }
            "--seconds" => { seconds = args[i + 1].parse().unwrap(); i += 2; }
            "--snap-k-max" => { snap_k_max = args[i + 1].parse().unwrap(); i += 2; }
            "--snap-extra-k" => { snap_extra_k = args[i + 1].parse().unwrap(); i += 2; }
            "--snap-per-round" => { snap_per_round = args[i + 1].parse().unwrap(); i += 2; }
            "--snap-workers" => { snap_workers = args[i + 1].parse().unwrap(); i += 2; }
            "--max-scan-cap" => { max_scan_cap = args[i + 1].parse().unwrap(); i += 2; }
            "--max-bbmc-cands" => { max_bbmc_cands = args[i + 1].parse().unwrap(); i += 2; }
            "--node-budget" => { bbmc_node_budget = args[i + 1].parse().unwrap(); i += 2; }
            "--bbmc-ms" => { bbmc_time_ms = args[i + 1].parse().unwrap(); i += 2; }
            "--seed" => { seed = args[i + 1].parse().unwrap(); i += 2; }
            "--force-pow" => { force_pow = args[i + 1].parse().unwrap(); i += 2; }
            "--block-threads" => {
                block_threads = match args[i + 1].as_str() {
                    "auto" => 0,
                    "128" => 128,
                    "256" => 256,
                    other => die(format!("--block-threads {other}: expected auto, 128 or 256")),
                };
                i += 2;
            }
            "--init-mode" => { init_mode = args[i + 1].clone(); i += 2; }
            "--out-dir" => { out_dir = PathBuf::from(&args[i + 1]); i += 2; }
            "--records-dir" => { records_dir = PathBuf::from(&args[i + 1]); i += 2; }
            "--label" => { label = args[i + 1].clone(); i += 2; }
            "--report-sec" => { report_sec = args[i + 1].parse().unwrap(); i += 2; }
            "--checkpoint" => { checkpoint_path = Some(PathBuf::from(&args[i + 1])); i += 2; }
            "--checkpoint-sec" => { checkpoint_sec = args[i + 1].parse().unwrap(); i += 2; }
            "--resume" => { resume_path = Some(PathBuf::from(&args[i + 1])); i += 2; }
            "--run-dir" => { run_dir = Some(PathBuf::from(&args[i + 1])); i += 2; }
            "--metrics-sec" => { metrics_sec = args[i + 1].parse().unwrap(); i += 2; }
            other => die(format!("unknown mode-b arg: {other}")),
        }
    }
    let p = CwcParams::new(n, d, w).unwrap_or_else(|e| die(e));
    let ref_seed = load_seed(&seed_file, p).unwrap_or_else(|e| die(e));
    let seed_sha256 = sha256_file(&seed_file).unwrap_or_default();
    let tgt_m = target_m.unwrap_or(ref_seed.len() + 1);
    if label.is_empty() {
        label = format!("modeb_a{n}_{d}_{w}_M{tgt_m}");
    }
    let alt_target_seed = alt_target_file.map(|fp| {
        let wds = load_words_unchecked(&fp, p).unwrap_or_else(|e| die(e));
        if wds.len() != tgt_m {
            die(format!(
                "alt-target-file {} has {} words, expected target_m={tgt_m}",
                fp.display(),
                wds.len()
            ));
        }
        wds
    });
    let mut extra_seeds: Vec<Vec<u32>> = Vec::with_capacity(extra_seed_files.len());
    let mut extra_seed_names: Vec<String> = Vec::with_capacity(extra_seed_files.len());
    for fp in &extra_seed_files {
        let wds = load_words_unchecked(fp, p).unwrap_or_else(|e| die(e));
        let stem = fp
            .file_stem()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_else(|| format!("extra{}", extra_seeds.len()));
        extra_seeds.push(wds);
        extra_seed_names.push(stem);
    }
    let cfg = ModeBCampaignConfig {
        params: p,
        target_m: tgt_m,
        islands,
        steps_per_round,
        seconds,
        snap_k_max,
        snap_extra_k,
        snap_per_round,
        snap_workers,
        max_scan_cap,
        max_bbmc_cands,
        bbmc_node_budget,
        bbmc_time_ms,
        seed,
        out_dir,
        records_dir,
        label: label.clone(),
        alt_target_seed,
        extra_seeds,
        extra_seed_names,
        pt_every,
        pt_rungs,
        pt_pinned,
        init_mode,
        force_pow,
        block_threads,
        report_sec,
        checkpoint_path,
        checkpoint_sec,
        resume_path,
        run_dir: resolve_run_dir(run_dir, "mode-b", &label),
        metrics_sec,
        seed_path: seed_file.display().to_string(),
        seed_sha256,
        argv: std::env::args().collect(),
    };
    eprintln!(
        "Starting Mode B {label}: A({n},{d},{w}) ref_M={} -> target_M={tgt_m} islands={islands} steps/rnd={steps_per_round} snap_k_max={snap_k_max} (+{snap_extra_k}, workers={snap_workers}, cap={max_scan_cap}) seconds={seconds:.1}",
        ref_seed.len()
    );
    let s = run_mode_b_campaign(&ref_seed, &cfg).unwrap_or_else(|e| die(e));
    let snap_json = |cs: &cwc::mode_b::CoherentSnapshot| -> String {
        if !cs.present {
            "null".into()
        } else {
            format!(
                "{{\"strict_pow\":{},\"E\":{},\"cw\":{},\"vc\":{},\"drift\":{},\"out_of_hull\":{},\"non_mod4_pairs\":{},\"duplicates\":{}}}",
                cs.strict_pow, cs.strict_e, cs.conf_words, cs.vc_size, cs.drift_vs_seed, cs.out_of_hull, cs.non_mod4_pairs, cs.duplicates
            )
        }
    };
    let dhist_s = dist_hist_json(&s.best_valid_stats.dist_hist);
    let pt_pct = if s.pt_attempts > 0 {
        100.0 * s.pt_accepts as f64 / s.pt_attempts as f64
    } else {
        0.0
    };
    println!(
        "{{\"label\":\"{}\",\"n\":{n},\"d\":{d},\"w\":{w},\"base_record_m\":{},\"target_m\":{},\"islands\":{},\"elapsed_sec\":{:.2},\"total_moves\":{},\"moves_per_sec\":{:.0},\"cand_swaps_per_sec\":{:.0},\"gpu_modeb_ms\":{:.1},\"gpu_busy_pct\":{:.2},\"pt_accept_pct\":{pt_pct:.2},\"pt_attempts\":{},\"pt_accepts\":{},\"pt_rung_accept_pct\":{:?},\"barrier_breaker_sweeps\":{},\"gpu_scan_ms\":{:.1},\"best_snap_p1\":{},\"best_snap_p2\":{},\"snap_submitted\":{},\"snap_completed\":{},\"snap_overflows\":{},\"snap_too_large\":{},\"snap_regrows\":{},\"snap_timeouts\":{},\"snap_novel_hits\":{},\"snap_escape_hits\":{},\"snap_record_hits\":{},\"feedback_injections\":{},\"zero_e_record_hits\":{},\"total_duplicates_seen\":{},\"max_valid_drift\":{},\"max_valid_out_of_hull\":{},\"max_melted_base_drift\":{},\"best_valid_size\":{},\"best_valid_out_of_hull\":{},\"best_valid_non_mod4_pairs\":{},\"hull_dim\":{},\"linear_rank\":{},\"best_valid_dist_hist\":{},\"valid_run\":{},\"best_valid_path\":{},\"record_paths\":{:?}}}",
        s.label,
        s.base_record_m,
        s.target_m,
        s.islands,
        s.elapsed_sec,
        s.total_moves,
        s.moves_per_sec,
        s.cand_swaps_per_sec,
        s.gpu_modeb_ms,
        s.gpu_busy_pct,
        s.pt_attempts,
        s.pt_accepts,
        s.pt_rung_accept_pct,
        s.barrier_breaker_sweeps,
        s.gpu_scan_ms,
        snap_json(&s.best_snap_p1),
        snap_json(&s.best_snap_p2),
        s.snap_submitted,
        s.snap_completed,
        s.snap_overflows,
        s.snap_too_large,
        s.snap_regrows,
        s.snap_timeouts,
        s.snap_novel_hits,
        s.snap_escape_hits,
        s.snap_record_hits,
        s.feedback_injections,
        s.zero_e_record_hits,
        s.total_duplicates_seen,
        s.max_valid_drift,
        s.max_valid_out_of_hull,
        s.max_melted_base_drift,
        s.best_valid_size,
        s.best_valid_stats.out_of_hull,
        s.best_valid_stats.non_mod4_pairs,
        s.best_valid_stats.hull_dim,
        s.best_valid_stats.linear_rank,
        dhist_s,
        s.valid_run,
        s.best_valid_path
            .as_ref()
            .map(|p| format!("\"{}\"", p.display()))
            .unwrap_or_else(|| "null".into()),
        s.record_paths
            .iter()
            .map(|p| p.display().to_string())
            .collect::<Vec<_>>(),
    );
}

fn cmd_triage(args: &[String]) {
    let mut cache_html = PathBuf::from("work/triage/Andw.html");
    let mut html_override: Option<PathBuf> = None;
    let mut out_json = PathBuf::from("work/triage/targets.json");
    let mut top = 20usize;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--html" => { html_override = Some(PathBuf::from(&args[i + 1])); i += 2; }
            "--cache" => { cache_html = PathBuf::from(&args[i + 1]); i += 2; }
            "--out" => { out_json = PathBuf::from(&args[i + 1]); i += 2; }
            "--top" => { top = args[i + 1].parse().unwrap_or_else(|e| die(e)); i += 2; }
            other => die(format!("unknown triage arg: {other}")),
        }
    }
    let _ = run_triage(&cache_html, html_override.as_deref(), &out_json, top)
        .unwrap_or_else(|e| die(e));
}

fn cmd_prepare_submission(args: &[String]) {
    let mut code_path: Option<PathBuf> = None;
    let (mut n, mut d, mut w) = (32u32, 12u32, 13u32);
    let mut cache_html = PathBuf::from("work/triage/Andw.html");
    let mut html_override: Option<PathBuf> = None;
    let mut out_dir = PathBuf::from("work/submissions");
    let mut dry_run = false;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--code" => { code_path = Some(PathBuf::from(&args[i + 1])); i += 2; }
            "--n" => { n = args[i + 1].parse().unwrap(); i += 2; }
            "--d" => { d = args[i + 1].parse().unwrap(); i += 2; }
            "--w" => { w = args[i + 1].parse().unwrap(); i += 2; }
            "--html" => { html_override = Some(PathBuf::from(&args[i + 1])); i += 2; }
            "--cache" => { cache_html = PathBuf::from(&args[i + 1]); i += 2; }
            "--out-dir" => { out_dir = PathBuf::from(&args[i + 1]); i += 2; }
            "--dry-run" => { dry_run = true; i += 1; }
            other => die(format!("unknown prepare-submission arg: {other}")),
        }
    }
    let cp = code_path.unwrap_or_else(|| die("prepare-submission requires --code <path.hex>"));
    let p = CwcParams::new(n, d, w).unwrap_or_else(|e| die(e));
    run_prepare_submission(
        &cp,
        p,
        &cache_html,
        html_override.as_deref(),
        &out_dir,
        dry_run,
    )
    .unwrap_or_else(|e| die(e));
}

fn cmd_seed_neighbor(args: &[String]) {
    let (mut n, mut d, mut w) = (32u32, 12u32, 13u32);
    let mut target_m: Option<usize> = None;
    let mut from_path: Option<PathBuf> = None;
    let (mut from_n, mut from_d, mut from_w) = (31u32, 12u32, 13u32);
    let mut ref_seed_path: Option<PathBuf> = None;
    let mut top = 4usize;
    let mut out_dir = PathBuf::from("work/neighbor_seeds");
    let mut augment = true;
    let mut seed = 42u64;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--n" => { n = args[i + 1].parse().unwrap(); i += 2; }
            "--d" => { d = args[i + 1].parse().unwrap(); i += 2; }
            "--w" => { w = args[i + 1].parse().unwrap(); i += 2; }
            "--target-m" => { target_m = Some(args[i + 1].parse().unwrap()); i += 2; }
            "--from" => { from_path = Some(PathBuf::from(&args[i + 1])); i += 2; }
            "--from-n" => { from_n = args[i + 1].parse().unwrap(); i += 2; }
            "--from-d" => { from_d = args[i + 1].parse().unwrap(); i += 2; }
            "--from-w" => { from_w = args[i + 1].parse().unwrap(); i += 2; }
            "--ref-seed" => { ref_seed_path = Some(PathBuf::from(&args[i + 1])); i += 2; }
            "--top" => { top = args[i + 1].parse().unwrap(); i += 2; }
            "--out-dir" => { out_dir = PathBuf::from(&args[i + 1]); i += 2; }
            "--no-augment" => { augment = false; i += 1; }
            "--augment" => { augment = true; i += 1; }
            "--seed" => { seed = args[i + 1].parse().unwrap(); i += 2; }
            other => die(format!("unknown seed-neighbor arg: {other}")),
        }
    }
    let fp = from_path.unwrap_or_else(|| die("seed-neighbor requires --from <path.hex>"));
    let target_p = CwcParams::new(n, d, w).unwrap_or_else(|e| die(e));
    let from_p = CwcParams::new(from_n, from_d, from_w).unwrap_or_else(|e| die(e));
    // M-2: never fall back to a hard-coded target size. Default = |ref seed| + 1.
    let target_m = match (target_m, ref_seed_path.as_deref()) {
        (Some(m), _) => m,
        (None, Some(rp)) => load_seed(rp, target_p).unwrap_or_else(|e| die(e)).len() + 1,
        (None, None) if augment => die("seed-neighbor: augmentation (on by default) needs --target-m <M> or --ref-seed <record.hex>; use --no-augment to only write valid slices"),
        (None, None) => 0,
    };
    if augment {
        let jb = cwc::code::johnson_upper_bound(n, d, w);
        if target_m as u64 > jb {
            die(format!("--target-m {target_m} exceeds the Johnson bound {jb} for A({n},{d},{w})"));
        }
    }
    run_seed_neighbor(
        target_p,
        target_m,
        &fp,
        from_p,
        ref_seed_path.as_deref(),
        top,
        &out_dir,
        augment,
        seed,
    )
    .unwrap_or_else(|e| die(e));
}

fn cmd_orbit_search(args: &[String]) {
    let (mut n, mut d, mut w) = (28u32, 12u32, 13u32);
    let mut group_specs: Vec<String> = Vec::new();
    let mut seconds = 30.0f64;
    let mut threads = std::thread::available_parallelism()
        .map(|v| v.get())
        .unwrap_or(8)
        .min(16);
    let mut max_orbits = 12_000usize;
    let mut bbmc_exact_cap = 1_500usize;
    let mut out_dir = PathBuf::from("work/orbits");
    let mut label = String::new();
    let mut seed = 42u64;
    let mut report_sec = 60u64;
    let mut run_dir: Option<PathBuf> = None;
    let mut metrics_sec = 5u64;
    let mut base_record_m = 0usize;

    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--n" => { n = args[i + 1].parse().unwrap(); i += 2; }
            "--d" => { d = args[i + 1].parse().unwrap(); i += 2; }
            "--w" => { w = args[i + 1].parse().unwrap(); i += 2; }
            "--group" => {
                for tok in args[i + 1].split(',') {
                    let s = tok.trim();
                    if !s.is_empty() {
                        group_specs.push(s.to_string());
                    }
                }
                i += 2;
            }
            "--seconds" => { seconds = args[i + 1].parse().unwrap(); i += 2; }
            "--threads" => { threads = args[i + 1].parse().unwrap(); i += 2; }
            "--max-orbits" => { max_orbits = args[i + 1].parse().unwrap(); i += 2; }
            "--bbmc-cap" => { bbmc_exact_cap = args[i + 1].parse().unwrap(); i += 2; }
            "--out-dir" => { out_dir = PathBuf::from(&args[i + 1]); i += 2; }
            "--label" => { label = args[i + 1].clone(); i += 2; }
            "--seed" => { seed = args[i + 1].parse().unwrap(); i += 2; }
            "--report-sec" => { report_sec = args[i + 1].parse().unwrap(); i += 2; }
            "--run-dir" => { run_dir = Some(PathBuf::from(&args[i + 1])); i += 2; }
            "--metrics-sec" => { metrics_sec = args[i + 1].parse().unwrap(); i += 2; }
            "--base-m" => { base_record_m = args[i + 1].parse().unwrap(); i += 2; }
            other => die(format!("unknown orbit-search arg: {other}")),
        }
    }
    let p = CwcParams::new(n, d, w).unwrap_or_else(|e| die(e));
    let groups: Vec<GroupSpec> = if group_specs.is_empty() || group_specs.iter().any(|s| s == "auto") {
        default_auto_groups(n)
    } else {
        group_specs
            .iter()
            .map(|s| GroupSpec::parse(s, n).unwrap_or_else(|e| die(e)))
            .collect()
    };
    if label.is_empty() {
        label = format!("orbit_a{n}_{d}_{w}");
    }
    let cfg = OrbitSearchConfig {
        params: p,
        groups,
        seconds,
        threads,
        max_orbits,
        bbmc_exact_cap,
        out_dir,
        label: label.clone(),
        seed,
        report_sec,
        run_dir: resolve_run_dir(run_dir, "orbit-search", &label),
        metrics_sec,
        base_record_m,
        argv: std::env::args().collect(),
    };
    let s = run_orbit_search(&cfg).unwrap_or_else(|e| die(e));
    println!(
        "{{\"label\":\"{label}\",\"n\":{n},\"d\":{d},\"w\":{w},\"best_size\":{},\"best_group\":\"{}\",\"groups_tested\":{},\"elapsed_sec\":{:.2},\"best_path\":{}}}",
        s.best_size,
        s.best_group,
        s.groups_tested,
        s.elapsed_sec,
        s.best_path
            .as_ref()
            .map(|p| format!("\"{}\"", p.display()))
            .unwrap_or_else(|| "null".into()),
    );
}

fn cmd_normalize_seed(args: &[String]) {
    let mut in_path = PathBuf::new();
    let mut out_path: Option<PathBuf> = None;
    let mut n = 0u32;
    let mut d = 0u32;
    let mut w = 0u32;
    let mut url: Option<String> = None;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--in" => { in_path = PathBuf::from(&args[i + 1]); i += 2; }
            "--out" => { out_path = Some(PathBuf::from(&args[i + 1])); i += 2; }
            "--n" => { n = args[i + 1].parse().unwrap(); i += 2; }
            "--d" => { d = args[i + 1].parse().unwrap(); i += 2; }
            "--w" => { w = args[i + 1].parse().unwrap(); i += 2; }
            "--url" => { url = Some(args[i + 1].clone()); i += 2; }
            other => die(format!("unknown normalize-seed arg: {other}")),
        }
    }
    if in_path.as_os_str().is_empty() {
        die("normalize-seed requires --in <path>");
    }
    let p = CwcParams::new(n, d, w).unwrap_or_else(|e| die(e));
    if let Err(e) = run_normalize_seed(&in_path, out_path.as_deref(), p, url.as_deref()) {
        die(e);
    }
}

fn cmd_cavity(args: &[String]) {
    let (mut n, mut d, mut w) = (31u32, 14u32, 15u32);
    let mut seed_file = PathBuf::from("seeds/a31_14_15_72.hex");
    let mut seconds = 120.0f64;
    let mut e_slack = 2u32;
    let mut extra_r_list = vec![0usize, 2, 4, 6, 8, 10, 12];
    let mut pair_attack = true;
    let mut max_cavities_per_basin = 256usize;
    let mut max_frontier = 128usize;
    let mut max_saved_basins = 64usize;
    let mut max_scan_cap = 262_144u32;
    let mut max_bbmc_cands = cwc::maxclique::DEFAULT_MAX_BBMC_CANDS;
    let mut bbmc_node_budget = 500_000u64;
    let mut bbmc_time_ms = 100u64;
    let mut workers = 4usize;
    let mut seed = 42u64;
    let mut out_dir = PathBuf::from("work/cavity");
    let mut records_dir = PathBuf::from("work/records");
    let mut label = String::new();
    let mut report_sec = 30u64;
    let mut run_dir: Option<PathBuf> = None;
    let mut metrics_sec = 5u64;

    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--n" => { n = args[i + 1].parse().unwrap(); i += 2; }
            "--d" => { d = args[i + 1].parse().unwrap(); i += 2; }
            "--w" => { w = args[i + 1].parse().unwrap(); i += 2; }
            "--seed-file" => { seed_file = PathBuf::from(&args[i + 1]); i += 2; }
            "--seconds" => { seconds = args[i + 1].parse().unwrap(); i += 2; }
            "--e-slack" => { e_slack = args[i + 1].parse().unwrap(); i += 2; }
            "--r-list" => { extra_r_list = parse_usize_list(&args[i + 1]); i += 2; }
            "--no-pairs" => { pair_attack = false; i += 1; }
            "--max-cavities" => { max_cavities_per_basin = args[i + 1].parse().unwrap(); i += 2; }
            "--max-frontier" => { max_frontier = args[i + 1].parse().unwrap(); i += 2; }
            "--max-saved-basins" => { max_saved_basins = args[i + 1].parse().unwrap(); i += 2; }
            "--max-scan-cap" => { max_scan_cap = args[i + 1].parse().unwrap(); i += 2; }
            "--max-bbmc-cands" => { max_bbmc_cands = args[i + 1].parse().unwrap(); i += 2; }
            "--node-budget" => { bbmc_node_budget = args[i + 1].parse().unwrap(); i += 2; }
            "--bbmc-ms" => { bbmc_time_ms = args[i + 1].parse().unwrap(); i += 2; }
            "--workers" => { workers = args[i + 1].parse().unwrap(); i += 2; }
            "--seed" => { seed = args[i + 1].parse().unwrap(); i += 2; }
            "--out-dir" => { out_dir = PathBuf::from(&args[i + 1]); i += 2; }
            "--records-dir" => { records_dir = PathBuf::from(&args[i + 1]); i += 2; }
            "--label" => { label = args[i + 1].clone(); i += 2; }
            "--report-sec" => { report_sec = args[i + 1].parse().unwrap(); i += 2; }
            "--run-dir" => { run_dir = Some(PathBuf::from(&args[i + 1])); i += 2; }
            "--metrics-sec" => { metrics_sec = args[i + 1].parse().unwrap(); i += 2; }
            other => die(format!("unknown cavity arg: {other}")),
        }
    }
    let p = CwcParams::new(n, d, w).unwrap_or_else(|e| die(e));
    let ref_seed = load_seed(&seed_file, p).unwrap_or_else(|e| die(e));
    let seed_sha256 = sha256_file(&seed_file).unwrap_or_default();
    if label.is_empty() {
        label = format!("cavity_a{n}_{d}_{w}_M{}", ref_seed.len());
    }
    let cfg = CavitySearchConfig {
        params: p,
        seconds,
        e_slack,
        extra_r_list,
        pair_attack,
        max_cavities_per_basin,
        max_frontier,
        max_saved_basins,
        max_scan_cap,
        max_bbmc_cands,
        bbmc_node_budget,
        bbmc_time_ms,
        workers,
        seed,
        out_dir,
        records_dir,
        label: label.clone(),
        report_sec,
        run_dir: resolve_run_dir(run_dir, "cavity", &label),
        metrics_sec,
        seed_path: seed_file.display().to_string(),
        seed_sha256,
        argv: std::env::args().collect(),
    };
    let s = run_cavity_search(&ref_seed, &cfg).unwrap_or_else(|e| die(e));
    println!(
        "{{\"label\":\"{}\",\"n\":{n},\"d\":{d},\"w\":{w},\"base_record_m\":{},\"best_valid_size\":{},\"seed_e_min\":{},\"seed_e_min_count\":{},\"best_e_min\":{},\"elapsed_sec\":{:.2},\"scans_run\":{},\"bbmc_submitted\":{},\"bbmc_completed\":{},\"bbmc_timeouts\":{},\"bbmc_too_large\":{},\"distinct_m_codes\":{},\"distinct_dist_hists\":{},\"max_valid_drift\":{},\"max_valid_ooh\":{},\"record_paths\":{:?}}}",
        s.label,
        s.base_record_m,
        s.best_valid_size,
        s.seed_e_min,
        s.seed_e_min_count,
        s.best_e_min,
        s.elapsed_sec,
        s.scans_run,
        s.bbmc_submitted,
        s.bbmc_completed,
        s.bbmc_timeouts,
        s.bbmc_too_large,
        s.distinct_m_codes,
        s.distinct_dist_hists,
        s.max_valid_drift,
        s.max_valid_ooh,
        s.record_paths
            .iter()
            .map(|p| p.display().to_string())
            .collect::<Vec<_>>(),
    );
}

fn main() {
    install_signal_handlers();
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 2 {
        die("usage: cwc triage|prepare-submission|normalize-seed|seed-neighbor|orbit-search|cavity|parity|parity-mode-b|inspect|seed-plus1|lift-seed|mode-b|bench-gpu|bench-reservoir|dr [options]");
    }
    match args[1].as_str() {
        "triage" => cmd_triage(&args[2..]),
        "prepare-submission" => cmd_prepare_submission(&args[2..]),
        "normalize-seed" => cmd_normalize_seed(&args[2..]),
        "seed-neighbor" => cmd_seed_neighbor(&args[2..]),
        "orbit-search" => cmd_orbit_search(&args[2..]),
        "cavity" => cmd_cavity(&args[2..]),
        "parity" => cmd_parity(&args[2..]),
        "parity-mode-b" => cmd_parity_mode_b(&args[2..]),
        "inspect" => cmd_inspect(&args[2..]),
        "seed-plus1" => cmd_seed_plus1(&args[2..]),
        "lift-seed" => cmd_lift_seed(&args[2..]),
        "mode-b" => cmd_mode_b(&args[2..]),
        "bench-gpu" => cmd_bench_gpu(&args[2..]),
        "bench-reservoir" => cmd_bench_reservoir(&args[2..]),
        "dr" | "dr-bench" => cmd_dr_bench(&args[2..]),
        other => die(format!("unknown command: {other}")),
    }
    let code = exit_code_if_interrupted();
    if code != 0 {
        std::process::exit(code);
    }
}
