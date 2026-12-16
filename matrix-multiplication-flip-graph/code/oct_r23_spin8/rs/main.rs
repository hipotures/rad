//! Rust + CUDA driver for the Spin(8) \ G_2 & mode-triality Octonion Rank-23
//! sweep, calibration (M_89 / M_77), anti-swamp norm-capped continuation, and
//! Branch-B Rank-24 stratum scan.

mod border;
mod border_joint;
mod census;
#[cfg(feature = "gpu")]
mod final_campaign;
#[cfg(feature = "gpu")]
mod final_cpu;
#[cfg(feature = "gpu")]
mod final_hits;
#[cfg(feature = "gpu")]
mod final_report;
mod m76;
mod m76_all;
mod mp;
mod nonmonomial;
mod oct;
mod subgroups;

use std::env;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::time::Instant;

use oct::{Ansatz, CudaEqEntry, OctTables, build_oct_tables, full_jacobian_rank};
use subgroups::{build_candidate_groups, enumerate_partitions_for_rank, write_manifest_json};

#[cfg(feature = "gpu")]
unsafe extern "C" {
    fn oct_gpu_lm_batch(
        rank: i32,
        n_vars: i32,
        n_eqs: i32,
        total_nnz: i32,
        h_eqs: *const CudaEqEntry,
        h_row_ptr: *const i32,
        h_col_var: *const i32,
        h_col_coef: *const f32,
        n_starts: i32,
        s1_iters: i32,
        s2_topk: i32,
        s2_iters: i32,
        box_bound: f64,
        reg_l2: f64,
        init_scale: f64,
        seed_base: u64,
        out_x: *mut f64,
        out_res_l2: *mut f64,
        out_max_tn: *mut f64,
        out_time_s: *mut f64,
    ) -> i32;
}

struct GpuRunResult {
    best_x: Vec<f64>,
    best_res_l2: f64,
    best_res_linf: f64,
    best_max_tn: f64,
    hits_bounded_1e9: usize,
    gpu_time_s: f64,
}

#[cfg(feature = "gpu")]
fn run_gpu_batch(
    ans: &Ansatz,
    oct: &OctTables,
    n_starts: usize,
    s1_iters: usize,
    s2_topk: usize,
    s2_iters: usize,
    box_bound: f64,
    reg_l2: f64,
    init_scale: f64,
    seed_base: u64,
) -> GpuRunResult {
    let csr = ans.to_csr();
    let k = n_starts.min(s2_topk.max(1));
    let mut out_x = vec![0.0f64; k * ans.n_vars];
    let mut out_res = vec![0.0f64; k];
    let mut out_tn = vec![0.0f64; k];
    let mut gpu_time_s = 0.0f64;

    let rc = unsafe {
        oct_gpu_lm_batch(
            ans.rank as i32,
            ans.n_vars as i32,
            ans.active_eqs.len() as i32,
            csr.col_var.len() as i32,
            csr.eqs.as_ptr(),
            csr.row_ptr.as_ptr(),
            csr.col_var.as_ptr(),
            csr.col_coef.as_ptr(),
            n_starts as i32,
            s1_iters as i32,
            k as i32,
            s2_iters as i32,
            box_bound,
            reg_l2,
            init_scale,
            seed_base,
            out_x.as_mut_ptr(),
            out_res.as_mut_ptr(),
            out_tn.as_mut_ptr(),
            &mut gpu_time_s as *mut f64,
        )
    };
    assert_eq!(rc, 0, "CUDA oct_gpu_lm_batch failed on {}", ans.name);

    // Independently evaluate full-512 metrics in Rust for all top-K candidates
    let mut best_idx = 0usize;
    let mut best_l2 = f64::INFINITY;
    let mut best_linf = f64::INFINITY;
    let mut best_tn = f64::INFINITY;
    let mut hits = 0usize;
    for i in 0..k {
        let xi = &out_x[i * ans.n_vars..(i + 1) * ans.n_vars];
        if xi.iter().any(|v| !v.is_finite()) {
            continue;
        }
        let (l2, linf, tn) = ans.full_512_metrics(xi, oct);
        if linf < 1e-9 && tn < 25.0 {
            hits += 1;
        }
        if l2 < best_l2 {
            best_idx = i;
            best_l2 = l2;
            best_linf = linf;
            best_tn = tn;
        }
    }
    let best_x = out_x[best_idx * ans.n_vars..(best_idx + 1) * ans.n_vars].to_vec();
    GpuRunResult {
        best_x,
        best_res_l2: best_l2,
        best_res_linf: best_linf,
        best_max_tn: best_tn,
        hits_bounded_1e9: hits,
        gpu_time_s,
    }
}

fn build_all_catalog(oct: &OctTables) -> (Vec<subgroups::GroupInfo>, Vec<Ansatz>, Vec<Ansatz>, Vec<Ansatz>) {
    let groups = build_candidate_groups(oct);
    let mut r23 = Vec::new();
    let mut cal_r24 = Vec::new();
    let mut branch_b_r24 = Vec::new();

    for g in &groups {
        // Up to 4 top distinct ansatze per group for R=23 (keeps sweep focused & thorough)
        let mut a23 = enumerate_partitions_for_rank(g, 23, 4);
        r23.append(&mut a23);

        if g.name == "C2_M1" || g.name == "V4_M1_S123" {
            let a24 = enumerate_partitions_for_rank(g, 24, 4);
            if let Some(pure) = a24.into_iter().find(|a| !a.partition_str.contains('+')) {
                cal_r24.push(pure);
            }
        } else if g.order >= 3 && g.order <= 12 {
            let mut a24 = enumerate_partitions_for_rank(g, 24, 2);
            if !a24.is_empty() {
                branch_b_r24.push(a24.remove(0));
            }
        }
    }

    r23.sort_by(|a, b| {
        let fa = if a.expected_dim >= -10 { 0 } else { 1 };
        let fb = if b.expected_dim >= -10 { 0 } else { 1 };
        fa.cmp(&fb)
            .then(a.active_eqs.len().cmp(&b.active_eqs.len()))
            .then(b.expected_dim.cmp(&a.expected_dim))
            .then(a.name.cmp(&b.name))
    });

    (groups, cal_r24, r23, branch_b_r24)
}

fn cmd_enumerate(oct: &OctTables) {
    let t0 = Instant::now();
    let (groups, cal_r24, r23, branch_b_r24) = build_all_catalog(oct);
    let manifest_path = "runs/20261216-octonion-r23-spin8-sweep/ansatz_manifest.json";
    write_manifest_json(manifest_path, &groups, &cal_r24, &r23, &branch_b_r24);

    println!("=== Phase 1: Exact Rust Spin(8)\\G_2 & Mode-Triality Enumeration ({:.2}s) ===", t0.elapsed().as_secs_f64());
    println!("Groups enumerated: {} | Calibration R=24: {} | Feasible R=23: {} | Branch-B R=24: {}",
             groups.len(), cal_r24.len(), r23.len(), branch_b_r24.len());
    println!("Manifest written: {}", manifest_path);
    println!("\nTop 20 R=23 ansatze (sorted by feasibility, lowest n_active_eqs):");
    println!("{:<46} | {:>3} | {:>3} | {:>4} | {:>4} | {:>4}", "Name", "|G|", "Eqs", "Vars", "Gaug", "Dim");
    println!("{}", "-".repeat(78));
    for a in r23.iter().take(20) {
        let short: String = a.name.chars().take(46).collect();
        println!(
            "{:<46} | {:>3} | {:>3} | {:>4} | {:>4} | {:>+4}",
            short,
            a.group_order,
            a.active_eqs.len(),
            a.n_vars,
            a.n_gauge_dofs,
            a.expected_dim
        );
    }
}

#[cfg(feature = "gpu")]
fn cmd_calibrate(oct: &OctTables) {
    let (_groups, cal_r24, _r23, _b24) = build_all_catalog(oct);
    println!("=== Phase 2.1: Mandatory RTX 4090 Calibration (M_89 & M_77 at R=24) ===");
    let mut all_pass = true;
    for (idx, ans) in cal_r24.iter().rev().enumerate() {
        let seed = 300_000u64 + (idx as u64) * 10_000;
        let (starts, s1, s2) = if ans.n_vars <= 160 {
            (2048, 350, 600)
        } else {
            (1024, 240, 260)
        };
        let res = run_gpu_batch(ans, oct, starts, s1, 128, s2, 12.0, 1e-5, 0.7, seed);
        let (j_rk, kern, moduli) = full_jacobian_rank(ans, &res.best_x);
        let pass = res.best_res_linf < 1e-12 && res.best_max_tn < 15.0;
        if !pass {
            all_pass = false;
        }
        println!(
            "[{}] {:<28} starts={:4} res_l2={:.3e} res_linf={:.3e} max_tn={:.3} hits={:3} J_rk={}/512 kern={} mod={:+} gpu={:.2}s",
            if pass { "PASS" } else { "FAIL" },
            ans.name,
            starts,
            res.best_res_l2,
            res.best_res_linf,
            res.best_max_tn,
            res.hits_bounded_1e9,
            j_rk,
            kern,
            moduli,
            res.gpu_time_s
        );
    }
    if !all_pass {
        eprintln!("CALIBRATION FAILED! Do not proceed to R=23.");
        std::process::exit(1);
    }
    println!("CALIBRATION PASSED (both M_89 and M_77 hit res_linf < 1e-12, max_tn < 15)!");
}

#[cfg(feature = "gpu")]
fn run_anti_swamp_continuation(
    ans: &Ansatz,
    oct: &OctTables,
    seed_base: u64,
) -> (String, f64, Vec<(f64, f64, f64)>) {
    // Norm-capped continuation B in {4, 8, 16, 32}
    let caps = [4.0f64, 8.0, 16.0, 32.0];
    let mut pts = Vec::new();
    for (ci, &b) in caps.iter().enumerate() {
        let r = run_gpu_batch(
            ans,
            oct,
            512,
            200,
            64,
            180,
            b,
            1e-5,
            0.65,
            seed_base + 50_000 + (ci as u64) * 1000,
        );
        pts.push((b, r.best_res_l2, r.best_max_tn));
    }
    // Fit empirical exponent alpha in log(res) ~ c - alpha * log(B)
    let xs: Vec<f64> = pts.iter().map(|(b, _, _)| b.ln()).collect();
    let ys: Vec<f64> = pts.iter().map(|(_, res, _)| res.max(1e-16).ln()).collect();
    let mx: f64 = xs.iter().sum::<f64>() / xs.len() as f64;
    let my: f64 = ys.iter().sum::<f64>() / ys.len() as f64;
    let num: f64 = xs.iter().zip(&ys).map(|(x, y)| (x - mx) * (y - my)).sum();
    let den: f64 = xs.iter().map(|x| (x - mx) * (x - mx)).sum();
    let alpha = if den > 1e-12 { -(num / den) } else { 0.0 };

    // Classify:
    // If res_l2 drops significantly with B (alpha > 0.35) and max_tn grows with B -> BORDER_RANK_SWAMP
    // Else if res_l2 stays bounded above 1e-4 -> POSITIVE_FLOOR
    let r_b4 = pts[0].1;
    let r_b32 = pts[3].1;
    let tn_b32 = pts[3].2;
    let verdict = if r_b32 < 1e-9 && tn_b32 < 25.0 {
        "CANDIDATE_HIT"
    } else if (alpha > 0.35 && r_b32 < 0.5 * r_b4 && tn_b32 > 1.5 * pts[0].2) || (tn_b32 > 40.0 && r_b32 > 1e-6) {
        "BORDER_RANK_SWAMP"
    } else {
        "POSITIVE_FLOOR"
    };
    (verdict.to_string(), alpha, pts)
}

#[cfg(feature = "gpu")]
fn cmd_sweep_r23(oct: &OctTables, n_starts: usize, batch_filter: &str) {
    let (_groups, _cal_r24, r23, _b24) = build_all_catalog(oct);
    fs::create_dir_all("work/oct-4090").unwrap();
    let log_path = "work/oct-4090/sweep_r23_results.jsonl";
    let mut log_file = OpenOptions::new()
        .create(true)
        .append(true)
        .open(log_path)
        .unwrap();

    let match_order = |ord: usize| -> bool {
        match batch_filter {
            "all" => true,
            "o2" => ord == 2,
            "o4" => ord == 4,
            "o36" => ord == 3 || ord == 6,
            "o8" => ord >= 8,
            "ctrl" => false,
            _ => true,
        }
    };

    let selected: Vec<(usize, &Ansatz)> = r23
        .iter()
        .enumerate()
        .filter(|(_, a)| match_order(a.group_order))
        .collect();

    println!(
        "=== Phase 2.2: Batched RTX 4090 R=23 Sweep [batch={}] ({} ansatze, {} starts each) ===",
        batch_filter,
        selected.len(),
        n_starts
    );
    let t_all = Instant::now();
    let mut total_gpu_s = 0.0;
    let mut n_swamp = 0usize;
    let mut n_floor = 0usize;
    let mut n_hits = 0usize;

    for (idx, ans) in selected {
        let seed = 310_000u64 + (idx as u64) * 100_000;
        let (s1, s2) = if ans.n_vars <= 150 { (300, 350) } else { (220, 260) };
        let res = run_gpu_batch(ans, oct, n_starts, s1, 128, s2, 8.0, 1e-4, 0.7, seed);
        total_gpu_s += res.gpu_time_s;

        let (verdict, alpha, cont_pts) = if res.best_res_linf < 1e-9 && res.best_max_tn < 25.0 {
            n_hits += 1;
            let hit_path = format!("work/oct-4090/HIT_R23_{}.json", idx);
            let vec_str = res.best_x.iter().map(|v| format!("{:.17e}", v)).collect::<Vec<_>>().join(",");
            fs::write(&hit_path, format!("{{\"name\":\"{}\",\"res_linf\":{:.6e},\"max_tn\":{:.4},\"x\":[{}]}}\n",
                                         ans.name, res.best_res_linf, res.best_max_tn, vec_str)).unwrap();
            ("PROMOTED_HIT".to_string(), 0.0, Vec::new())
        } else if res.best_res_l2 < 1e-2 {
            let (v, a, pts) = run_anti_swamp_continuation(ans, oct, seed);
            if v == "BORDER_RANK_SWAMP" {
                n_swamp += 1;
            } else if v == "CANDIDATE_HIT" {
                n_hits += 1;
            } else {
                n_floor += 1;
            }
            (v, a, pts)
        } else {
            n_floor += 1;
            ("POSITIVE_FLOOR".to_string(), 0.0, Vec::new())
        };

        let short: String = ans.name.chars().take(38).collect();
        println!(
            "[{:2}/{}] {:<38} eq={:3} v={:3} d={:+3} | l2={:.2e} linf={:.2e} tn={:5.2} | alpha={:5.2} {:<17} ({:.2}s)",
            idx + 1,
            r23.len(),
            short,
            ans.active_eqs.len(),
            ans.n_vars,
            ans.expected_dim,
            res.best_res_l2,
            res.best_res_linf,
            res.best_max_tn,
            alpha,
            verdict,
            res.gpu_time_s
        );

        let cont_json = cont_pts
            .iter()
            .map(|(b, r, tn)| format!("[{:.0},{:.4e},{:.3}]", b, r, tn))
            .collect::<Vec<_>>()
            .join(",");
        writeln!(
            log_file,
            "{{\"idx\":{},\"name\":\"{}\",\"group\":\"{}\",\"order\":{},\"eqs\":{},\"vars\":{},\"dim\":{},\"starts\":{},\"res_l2\":{:.6e},\"res_linf\":{:.6e},\"max_tn\":{:.4},\"res_tn3\":{:.4e},\"alpha\":{:.4},\"verdict\":\"{}\",\"gpu_s\":{:.3},\"cont\":[{}]}}",
            idx,
            ans.name,
            ans.group_name,
            ans.group_order,
            ans.active_eqs.len(),
            ans.n_vars,
            ans.expected_dim,
            n_starts,
            res.best_res_l2,
            res.best_res_linf,
            res.best_max_tn,
            res.best_res_l2 * res.best_max_tn.powi(3),
            alpha,
            verdict,
            res.gpu_time_s,
            cont_json
        )
        .unwrap();
    }

    if batch_filter == "all" || batch_filter == "ctrl" {
        println!("\n=== Phase 2.3: Unconstrained Bounded-Norm Control at R=23 (4,096 starts, box=10) ===");
        let uncon = Ansatz::build_unconstrained(23, oct);
        let ures = run_gpu_batch(&uncon, oct, 4096, 180, 64, 180, 10.0, 1e-4, 0.55, 900_000);
        total_gpu_s += ures.gpu_time_s;
        let uverdict = if ures.best_res_linf < 1e-9 && ures.best_max_tn < 25.0 {
            n_hits += 1;
            "PROMOTED_HIT"
        } else if ures.best_res_l2 < 1e-2 && ures.best_max_tn > 20.0 {
            "BORDER_RANK_SWAMP"
        } else {
            "POSITIVE_FLOOR"
        };
        println!(
            "[CTRL] UNCONSTRAINED_R23 eq=512 v=552 d=-6 | l2={:.3e} linf={:.3e} tn={:.2} | {} ({:.2}s)",
            ures.best_res_l2, ures.best_res_linf, ures.best_max_tn, uverdict, ures.gpu_time_s
        );
        writeln!(
            log_file,
            "{{\"idx\":999,\"name\":\"UNCONSTRAINED_R23\",\"group\":\"TRIVIAL\",\"order\":1,\"eqs\":512,\"vars\":552,\"dim\":-6,\"starts\":4096,\"res_l2\":{:.6e},\"res_linf\":{:.6e},\"max_tn\":{:.4},\"res_tn3\":{:.4e},\"alpha\":0.0,\"verdict\":\"{}\",\"gpu_s\":{:.3},\"cont\":[]}}",
            ures.best_res_l2,
            ures.best_res_linf,
            ures.best_max_tn,
            ures.best_res_l2 * ures.best_max_tn.powi(3),
            uverdict,
            ures.gpu_time_s
        )
        .unwrap();
    }

    println!(
        "\n=== R=23 Batch [{}] Complete in {:.1}s wall ({:.1}s GPU): hits={}, swamp={}, floor={} ===",
        batch_filter,
        t_all.elapsed().as_secs_f64(),
        total_gpu_s,
        n_hits,
        n_swamp,
        n_floor
    );
}

#[cfg(feature = "gpu")]
fn cmd_scan_r24(oct: &OctTables, n_starts: usize) {
    let (_groups, _cal_r24, _r23, b24) = build_all_catalog(oct);
    fs::create_dir_all("work/oct-4090").unwrap();
    let log_path = "work/oct-4090/scan_r24_strata.jsonl";
    let mut log_file = OpenOptions::new()
        .create(true)
        .write(true)
        .truncate(true)
        .open(log_path)
        .unwrap();

    println!("=== Phase 3 (Branch B): Secondary Spin(8) Rank-24 Stratum Scan ({} groups, {} starts each) ===", b24.len(), n_starts);
    let t_all = Instant::now();
    let mut n_exact = 0usize;

    for (idx, ans) in b24.iter().enumerate() {
        let seed = 700_000u64 + (idx as u64) * 100_000;
        let res = run_gpu_batch(ans, oct, n_starts, 300, 128, 600, 12.0, 1e-5, 0.7, seed);
        let (j_rk, kern, moduli) = if res.best_res_linf < 1e-9 && res.best_max_tn < 25.0 {
            n_exact += 1;
            fs::create_dir_all("runs/20261216-octonion-r23-spin8-sweep/results").unwrap();
            let hit_path = format!("runs/20261216-octonion-r23-spin8-sweep/results/{}_hit.json", ans.name);
            let vec_str = res.best_x.iter().map(|v| format!("{:.17e}", v)).collect::<Vec<_>>().join(",");
            let (j_rk, kern, moduli) = full_jacobian_rank(ans, &res.best_x);
            fs::write(
                &hit_path,
                format!(
                    "{{\"name\":\"{}\",\"group\":\"{}\",\"order\":{},\"rank\":24,\"res_l2\":{:.6e},\"res_linf\":{:.6e},\"max_tn\":{:.6},\"j_rk\":{},\"kern\":{},\"moduli\":{},\"x\":[{}]}}\n",
                    ans.name, ans.group_name, ans.group_order, res.best_res_l2, res.best_res_linf, res.best_max_tn, j_rk, kern, moduli, vec_str
                ),
            )
            .unwrap();
            (j_rk, kern, moduli)
        } else {
            (0, 0, 0)
        };
        let status = if res.best_res_linf < 1e-11 && res.best_max_tn < 25.0 {
            "EXACT_R24"
        } else if res.best_res_l2 < 1e-2 {
            "LOW_RES"
        } else {
            "NO_HIT"
        };
        let short: String = ans.name.chars().take(38).collect();
        println!(
            "[{:2}/{}] {:<38} |G|={:2} eq={:3} v={:3} d={:+3} | linf={:.2e} tn={:5.2} hits={:3} | J_rk={:3} kern={:3} mod={:+3} {:<9} ({:.2}s)",
            idx + 1,
            b24.len(),
            short,
            ans.group_order,
            ans.active_eqs.len(),
            ans.n_vars,
            ans.expected_dim,
            res.best_res_linf,
            res.best_max_tn,
            res.hits_bounded_1e9,
            j_rk,
            kern,
            moduli,
            status,
            res.gpu_time_s
        );
        writeln!(
            log_file,
            "{{\"idx\":{},\"name\":\"{}\",\"group\":\"{}\",\"order\":{},\"eqs\":{},\"vars\":{},\"dim\":{},\"starts\":{},\"res_l2\":{:.6e},\"res_linf\":{:.6e},\"max_tn\":{:.4},\"hits\":{},\"j_rk\":{},\"kern\":{},\"moduli\":{},\"status\":\"{}\",\"gpu_s\":{:.3}}}",
            idx,
            ans.name,
            ans.group_name,
            ans.group_order,
            ans.active_eqs.len(),
            ans.n_vars,
            ans.expected_dim,
            n_starts,
            res.best_res_l2,
            res.best_res_linf,
            res.best_max_tn,
            res.hits_bounded_1e9,
            j_rk,
            kern,
            moduli,
            status,
            res.gpu_time_s
        )
        .unwrap();
    }
    println!(
        "\n=== Branch-B R=24 Scan Complete in {:.1}s wall: {}/{} groups hit exact bounded R=24 ===",
        t_all.elapsed().as_secs_f64(),
        n_exact,
        b24.len()
    );
}

#[cfg(feature = "gpu")]
fn run_gpu_batch_survivors(
    ans: &Ansatz,
    n_starts: usize,
    s1_iters: usize,
    s2_topk: usize,
    s2_iters: usize,
    box_bound: f64,
    reg_l2: f64,
    init_scale: f64,
    seed_base: u64,
) -> (Vec<Vec<f64>>, f64) {
    let csr = ans.to_csr();
    let k = n_starts.min(s2_topk.max(1));
    let mut out_x = vec![0.0f64; k * ans.n_vars];
    let mut out_res = vec![0.0f64; k];
    let mut out_tn = vec![0.0f64; k];
    let mut gpu_time_s = 0.0f64;

    let rc = unsafe {
        oct_gpu_lm_batch(
            ans.rank as i32,
            ans.n_vars as i32,
            ans.active_eqs.len() as i32,
            csr.col_var.len() as i32,
            csr.eqs.as_ptr(),
            csr.row_ptr.as_ptr(),
            csr.col_var.as_ptr(),
            csr.col_coef.as_ptr(),
            n_starts as i32,
            s1_iters as i32,
            k as i32,
            s2_iters as i32,
            box_bound,
            reg_l2,
            init_scale,
            seed_base,
            out_x.as_mut_ptr(),
            out_res.as_mut_ptr(),
            out_tn.as_mut_ptr(),
            &mut gpu_time_s as *mut f64,
        )
    };
    assert_eq!(rc, 0, "CUDA oct_gpu_lm_batch failed on {}", ans.name);
    let mut surv = Vec::with_capacity(k);
    for i in 0..k {
        surv.push(out_x[i * ans.n_vars..(i + 1) * ans.n_vars].to_vec());
    }
    (surv, gpu_time_s)
}

#[cfg(feature = "gpu")]
fn cmd_census_r24(
    oct: &OctTables,
    mode: &str,
    starts_arg: usize,
    seed_base: u64,
    wave_name: &str,
    box_bound: f64,
) {
    let t_wave = Instant::now();
    let (groups, _cal, _r23, b24) = build_all_catalog(oct);

    // Build known rigid reference fingerprints (M_76a and M_76b)
    let mut known_rigid: Vec<(&str, census::F64Fingerprint)> = Vec::new();
    if let Some(a1) = b24.iter().find(|a| a.name == "V4_N1_S123_R24_6xfree_o4") {
        let x1 = m76::load_hit_x_from_json(
            "runs/20261216-octonion-r23-spin8-sweep/results/V4_N1_S123_R24_6xfree_o4_hit.json",
        );
        known_rigid.push(("M_76a", census::compute_fingerprint_f64(&a1.eval_factors(&x1))));
    }
    if let Some(a2) = b24.iter().find(|a| a.name == "V4_N1_P2_R24_6xfree_o4") {
        let x2 = m76::load_hit_x_from_json(
            "runs/20261216-octonion-r23-spin8-sweep/results/V4_N1_P2_R24_6xfree_o4_hit.json",
        );
        known_rigid.push(("M_76b", census::compute_fingerprint_f64(&a2.eval_factors(&x2))));
    }

    // Select ansatze for this wave
    let mut targets: Vec<Ansatz> = Vec::new();
    let mut custom_plan: Vec<(usize, usize, usize, usize, usize, f64)> = Vec::new();
    if mode == "weak" {
        for g in &groups {
            if g.order == 2 || g.order == 3 || g.order == 4 {
                let mut a24 = enumerate_partitions_for_rank(g, 24, 2);
                if let Some(pure) = a24.iter().position(|a| !a.partition_str.contains('+')) {
                    targets.push(a24.remove(pure));
                } else if !a24.is_empty() {
                    targets.push(a24.remove(0));
                }
            }
        }
    } else if mode == "deep" {
        // High-depth R=24 rigid/low-moduli & near-miss resolution census (~270k starts)
        let (_nmg, _nm23, nm24) = nonmonomial::build_nonmonomial_catalog(oct);
        let push_mono = |targets: &mut Vec<Ansatz>, plan: &mut Vec<(usize, usize, usize, usize, usize, f64)>, gname: &str, cs: usize, nc: usize, s1: usize, topk: usize, s2: usize, bx: f64| {
            let g = groups.iter().find(|g| g.name == gname).expect("missing group");
            let mut a24 = enumerate_partitions_for_rank(g, 24, 2);
            let a = if let Some(p) = a24.iter().position(|x| !x.partition_str.contains('+')) {
                a24.remove(p)
            } else {
                a24.remove(0)
            };
            targets.push(a);
            plan.push((cs, nc, s1, topk, s2, bx));
        };
        push_mono(&mut targets, &mut custom_plan, "V4_N1_S123", 4096, 16, 320, 384, 700, 15.0);
        push_mono(&mut targets, &mut custom_plan, "V4_N1_P2",   4096, 16, 320, 384, 700, 15.0);
        push_mono(&mut targets, &mut custom_plan, "V4_M1_S123", 4096,  8, 320, 384, 700, 15.0);
        push_mono(&mut targets, &mut custom_plan, "C4_M1_P2",   4096,  8, 360, 384, 1000, 15.0);
        if let Some(ha) = nm24.into_iter().find(|a| a.name == "HURW_V4_NV_S123_R24_3xfree_o8") {
            targets.push(ha);
            custom_plan.push((4096, 8, 360, 384, 1000, 15.0));
        }
        push_mono(&mut targets, &mut custom_plan, "C2_M1",      2048,  8, 260, 256, 450, 15.0);
        push_mono(&mut targets, &mut custom_plan, "C2_N1",      2048,  8, 260, 256, 450, 15.0);
        push_mono(&mut targets, &mut custom_plan, "C2_RHO",     2048,  2, 240, 256, 350, 12.0);
        push_mono(&mut targets, &mut custom_plan, "C2_RM1",     2048,  2, 240, 256, 350, 12.0);
    } else if mode == "unconstrained" {
        targets.push(Ansatz::build_unconstrained(24, oct));
    } else {
        eprintln!("Unknown census mode: {} (use weak, deep, or unconstrained)", mode);
        std::process::exit(2);
    }

    println!(
        "=== Track 2A R=24 Component Census [wave={}, mode={}, targets={}, starts_arg={}, box={:.1}, seed={}] ===",
        wave_name,
        mode,
        targets.len(),
        starts_arg,
        box_bound,
        seed_base
    );

    let mut all_hits = Vec::new();
    let mut total_starts = 0usize;
    let mut total_gpu_s = 0.0f64;
    let mut total_cpu_wall_s = 0.0f64;
    let mut total_cpu_work_s = 0.0f64;

    for (ti, ans) in targets.iter().enumerate() {
        let (chunk_sz, n_chunks, s1, topk, s2, eff_box) = if !custom_plan.is_empty() {
            custom_plan[ti]
        } else if mode == "unconstrained" {
            let cs = 2048usize;
            let nc = (starts_arg + cs - 1) / cs;
            (cs, nc, 260, 256, 300, box_bound)
        } else if ans.group_order == 2 {
            let cs = 2048usize;
            let nc = (starts_arg + cs - 1) / cs;
            (cs, nc, 240, 256, 320, box_bound)
        } else {
            // order 3 or 4: very fast on RTX 4090!
            let cs = 4096usize;
            let nc = ((starts_arg * 2) + cs - 1) / cs;
            (cs, nc, 300, 384, 500, box_bound)
        };

        let mut ans_hits = 0usize;
        let mut ans_gpu_s = 0.0f64;
        for ch in 0..n_chunks {
            let seed = seed_base + (ti as u64) * 1_000_000 + (ch as u64) * 10_000;
            let init_scale = if ch % 2 == 0 { 0.7 } else { 1.05 };
            let (surv, gs) = run_gpu_batch_survivors(
                ans,
                chunk_sz,
                s1,
                topk,
                s2,
                eff_box,
                1e-5,
                init_scale,
                seed,
            );
            total_starts += chunk_sz;
            total_gpu_s += gs;
            ans_gpu_s += gs;

            let (mut hits, cw, cwork) = census::analyze_candidates_parallel(ans, oct, &surv);
            total_cpu_wall_s += cw;
            total_cpu_work_s += cwork;
            ans_hits += hits.len();
            all_hits.append(&mut hits);
        }
        println!(
            "  [{:2}/{}] {:<32} starts={:5} hits={:4} gpu={:6.1}s",
            ti + 1,
            targets.len(),
            ans.name,
            chunk_sz * n_chunks,
            ans_hits,
            ans_gpu_s
        );
    }

    let mut clusters = census::cluster_hits(&all_hits, &known_rigid);
    let mut ans_map = std::collections::BTreeMap::new();
    for a in &targets {
        ans_map.insert(a.name.clone(), a);
    }
    census::gold_mine_rigid_clusters(&mut clusters, &ans_map, oct);

    let wall_s = t_wave.elapsed().as_secs_f64();
    census::save_census_wave_outputs(
        wave_name,
        mode,
        total_starts,
        all_hits.len(),
        total_gpu_s,
        total_cpu_wall_s,
        total_cpu_work_s,
        wall_s,
        &clusters,
        &all_hits,
    );

    println!(
        "\n=== Census Wave {} Complete: {} starts, {} exact bounded hits, {} distinct components | gpu={:.1}s cpu_par={:.2}x wall={:.1}s ===",
        wave_name,
        total_starts,
        all_hits.len(),
        clusters.len(),
        total_gpu_s,
        if total_cpu_wall_s > 1e-6 { total_cpu_work_s / total_cpu_wall_s } else { 1.0 },
        wall_s
    );
    println!(
        "{:<16} | {:>4} | {:>4} | {:>4} | {:>5} | {:>10} | {:>7} | {:<28}",
        "Component", "J_rk", "Kern", "Mod", "Hits", "Best Linf", "Min TN", "Sample Ansatz"
    );
    println!("{}", "-".repeat(95));
    for c in &clusters {
        println!(
            "{:<16} | {:>4} | {:>4} | {:>+4} | {:>5} | {:>10.2e} | {:>7.3} | {:<28}",
            c.id, c.j_rk, c.kern, c.moduli, c.count, c.best_linf, c.min_max_tn, c.sample_ansatz
        );
    }
}

#[cfg(feature = "gpu")]
fn cmd_nonmonomial_sweep(oct: &OctTables, starts: usize, seed_base: u64, wave_name: &str) {
    let t_wave = Instant::now();
    let (groups, r23_ans, r24_ans) = nonmonomial::build_nonmonomial_catalog(oct);
    println!(
        "=== Track 2B: Non-Monomial Spin(8) Sweep [wave={}, groups={}, R23={}, R24={}, starts={}] ===",
        wave_name,
        groups.len(),
        r23_ans.len(),
        r24_ans.len(),
        starts
    );
    for g in &groups {
        println!(
            "  Group {:<20} |G|={:2} eqs={:3} | {}",
            g.name,
            g.order,
            g.active_eqs.len(),
            g.desc
        );
    }

    // --- Part 1: R = 23 Non-Monomial Sweep (with anti-swamp continuation) ---
    let mut r23_log = fs::File::create(format!(
        "runs/20261216-octonion-m76-census-border/results/nonmonomial_r23_{}.jsonl",
        wave_name
    ))
    .unwrap();
    let mut total_starts = 0usize;
    let mut total_gpu_s = 0.0f64;

    println!("\n--- Part 1: Non-Monomial R=23 Sweep ({} ansatze) ---", r23_ans.len());
    for (idx, ans) in r23_ans.iter().enumerate() {
        let seed = seed_base + (idx as u64) * 50_000;
        let res = run_gpu_batch(ans, oct, starts, 240, 128, 300, 12.0, 1e-5, 0.7, seed);
        total_starts += starts;
        total_gpu_s += res.gpu_time_s;

        let (verdict, alpha, _pts) = if res.best_res_linf < 1e-9 && res.best_max_tn < 25.0 {
            ("EXACT_BOUNDED_HIT".to_string(), 0.0, Vec::new())
        } else if res.best_res_l2 < 1e-2 {
            run_anti_swamp_continuation(ans, oct, seed + 25_000)
        } else {
            ("POSITIVE_FLOOR".to_string(), 0.0, Vec::new())
        };
        println!(
            "  [{:2}/{}] {:<34} eqs={:3} vars={:3} dim={:+4} l2={:.3e} linf={:.3e} tn={:6.2} alpha={:.2} -> {} ({:.1}s)",
            idx + 1,
            r23_ans.len(),
            ans.name,
            ans.active_eqs.len(),
            ans.n_vars,
            ans.expected_dim,
            res.best_res_l2,
            res.best_res_linf,
            res.best_max_tn,
            alpha,
            verdict,
            res.gpu_time_s
        );
        writeln!(
            r23_log,
            "{{\"name\":\"{}\",\"group\":\"{}\",\"order\":{},\"eqs\":{},\"vars\":{},\"dim\":{},\"starts\":{},\"res_l2\":{:.6e},\"res_linf\":{:.6e},\"max_tn\":{:.4},\"alpha\":{:.3},\"verdict\":\"{}\",\"gpu_s\":{:.2}}}",
            ans.name,
            ans.group_name,
            ans.group_order,
            ans.active_eqs.len(),
            ans.n_vars,
            ans.expected_dim,
            starts,
            res.best_res_l2,
            res.best_res_linf,
            res.best_max_tn,
            alpha,
            verdict,
            res.gpu_time_s
        )
        .unwrap();
    }

    // --- Part 2: R = 24 Non-Monomial Stratum Scan (feeding census + gold-mining!) ---
    println!("\n--- Part 2: Non-Monomial R=24 Stratum Scan ({} ansatze) ---", r24_ans.len());
    let mut all_hits = Vec::new();
    let mut total_cpu_wall_s = 0.0f64;
    let mut total_cpu_work_s = 0.0f64;
    let mut r24_log = fs::File::create(format!(
        "runs/20261216-octonion-m76-census-border/results/nonmonomial_r24_{}.jsonl",
        wave_name
    ))
    .unwrap();

    for (idx, ans) in r24_ans.iter().enumerate() {
        let (chunk_sz, n_chunks, s1, topk, s2) = if ans.group_order <= 2 {
            (2048usize, (starts / 2048).max(1), 240, 256, 320)
        } else {
            (4096usize, ((starts * 2) / 4096).max(1), 320, 384, 520)
        };
        let mut ans_hits = Vec::new();
        let mut ans_gpu_s = 0.0f64;
        let mut best_l2 = f64::INFINITY;
        let mut best_linf = f64::INFINITY;
        let mut best_tn = f64::INFINITY;
        for ch in 0..n_chunks {
            let seed = seed_base + 500_000 + (idx as u64) * 50_000 + (ch as u64) * 10_000;
            let init_scale = if ch % 2 == 0 { 0.7 } else { 1.05 };
            let (surv, gs) = run_gpu_batch_survivors(
                ans, chunk_sz, s1, topk, s2, 12.0, 1e-5, init_scale, seed,
            );
            total_starts += chunk_sz;
            total_gpu_s += gs;
            ans_gpu_s += gs;
            for xi in &surv {
                if xi.iter().all(|v| v.is_finite()) {
                    let (l2, linf, tn) = ans.full_512_metrics(xi, oct);
                    if l2 < best_l2 {
                        best_l2 = l2;
                        best_linf = linf;
                        best_tn = tn;
                    }
                }
            }
            let (mut hits, cw, cwork) = census::analyze_candidates_parallel(ans, oct, &surv);
            total_cpu_wall_s += cw;
            total_cpu_work_s += cwork;
            ans_hits.append(&mut hits);
        }
        let n_h = ans_hits.len();
        let best_kern = ans_hits.iter().map(|h| h.kern).min().unwrap_or(0);
        println!(
            "  [{:2}/{}] {:<34} |G|={:2} eqs={:3} vars={:3} dim={:+4} starts={:5} hits={:4} best_linf={:.2e} tn={:5.2} min_kern={:3} ({:.1}s)",
            idx + 1,
            r24_ans.len(),
            ans.name,
            ans.group_order,
            ans.active_eqs.len(),
            ans.n_vars,
            ans.expected_dim,
            chunk_sz * n_chunks,
            n_h,
            best_linf,
            best_tn,
            best_kern,
            ans_gpu_s
        );
        writeln!(
            r24_log,
            "{{\"name\":\"{}\",\"group\":\"{}\",\"order\":{},\"eqs\":{},\"vars\":{},\"dim\":{},\"starts\":{},\"hits\":{},\"best_l2\":{:.6e},\"best_linf\":{:.6e},\"best_tn\":{:.4},\"min_kern\":{},\"gpu_s\":{:.2}}}",
            ans.name,
            ans.group_name,
            ans.group_order,
            ans.active_eqs.len(),
            ans.n_vars,
            ans.expected_dim,
            chunk_sz * n_chunks,
            n_h,
            best_l2,
            best_linf,
            best_tn,
            best_kern,
            ans_gpu_s
        )
        .unwrap();
        all_hits.append(&mut ans_hits);
    }

    // Cluster R=24 non-monomial hits against known M_76a / M_76b
    let (_g0, _c0, _r0, b24) = build_all_catalog(oct);
    let mut known_rigid: Vec<(&str, census::F64Fingerprint)> = Vec::new();
    if let Some(a1) = b24.iter().find(|a| a.name == "V4_N1_S123_R24_6xfree_o4") {
        let x1 = m76::load_hit_x_from_json(
            "runs/20261216-octonion-r23-spin8-sweep/results/V4_N1_S123_R24_6xfree_o4_hit.json",
        );
        known_rigid.push(("M_76a", census::compute_fingerprint_f64(&a1.eval_factors(&x1))));
    }
    if let Some(a2) = b24.iter().find(|a| a.name == "V4_N1_P2_R24_6xfree_o4") {
        let x2 = m76::load_hit_x_from_json(
            "runs/20261216-octonion-r23-spin8-sweep/results/V4_N1_P2_R24_6xfree_o4_hit.json",
        );
        known_rigid.push(("M_76b", census::compute_fingerprint_f64(&a2.eval_factors(&x2))));
    }
    let clusters = census::cluster_hits(&all_hits, &known_rigid);
    let wall_s = t_wave.elapsed().as_secs_f64();
    census::save_census_wave_outputs(
        wave_name,
        "nonmonomial_r23_r24",
        total_starts,
        all_hits.len(),
        total_gpu_s,
        total_cpu_wall_s,
        total_cpu_work_s,
        wall_s,
        &clusters,
        &all_hits,
    );
    println!(
        "\n=== Track 2B Non-Monomial Wave {} Complete: {} starts, {} R24 hits, {} components | gpu={:.1}s wall={:.1}s ===",
        wave_name, total_starts, all_hits.len(), clusters.len(), total_gpu_s, wall_s
    );
    for c in &clusters {
        println!(
            "  {:<16} | J_rk={:3} kern={:2} mod={:+3} hits={:4} linf={:.2e} min_tn={:.3} ({})",
            c.id, c.j_rk, c.kern, c.moduli, c.count, c.best_linf, c.min_max_tn, c.sample_ansatz
        );
    }
}

#[cfg(feature = "gpu")]
fn cmd_border_sweep(oct: &OctTables, mode: &str, starts: usize, seed_base: u64, wave_name: &str) {
    let t_wave = Instant::now();
    let groups = build_candidate_groups(oct);
    let (cal_r24, r23_all, r22_all) = border::build_border_catalog(&groups, oct);

    let targets: Vec<&border::BorderTemplate> = match mode {
        "cal" => cal_r24.iter().collect(),
        "r23_sym" => r23_all.iter().filter(|t| t.ans.group_order >= 2).collect(),
        "r23_unc" => r23_all.iter().filter(|t| t.ans.group_order == 1).collect(),
        "r22" => r22_all.iter().collect(),
        other => {
            eprintln!("Unknown border mode: {} (use cal|r23_sym|r23_unc|r22)", other);
            std::process::exit(2);
        }
    };

    println!(
        "=== Track 3 Border-Rank Attack [wave={}, mode={}, templates={}, starts={}, seed={}] ===",
        wave_name,
        mode,
        targets.len(),
        starts,
        seed_base
    );

    let log_path = format!(
        "runs/20261216-octonion-m76-census-border/results/border_{}_{}.jsonl",
        mode, wave_name
    );
    let mut log_f = fs::File::create(&log_path).unwrap();
    let mut total_starts = 0usize;
    let mut total_gpu_s = 0.0f64;
    let mut n_exact_hits = 0usize;

    for (idx, tmpl) in targets.iter().enumerate() {
        let ans = &tmpl.ans;
        let (chunk_sz, n_chunks, s1, topk, s2) = if ans.n_vars <= 200 {
            (2048usize, (starts / 2048).max(1), 320, 256, 500)
        } else if ans.n_vars <= 320 {
            (2048usize, (starts / 2048).max(1), 280, 256, 380)
        } else {
            (1024usize, (starts / 1024).max(1), 240, 128, 260)
        };

        let mut best_x = Vec::new();
        let mut best_l2 = f64::INFINITY;
        let mut best_linf = f64::INFINITY;
        let mut best_tn = f64::INFINITY;
        let mut hits = 0usize;
        let mut gpu_s = 0.0f64;

        for ch in 0..n_chunks {
            let seed = seed_base + (idx as u64) * 100_000 + (ch as u64) * 10_000;
            let init_scale = if ch % 2 == 0 { 0.65 } else { 1.0 };
            let (surv, gs) = run_gpu_batch_survivors(
                ans, chunk_sz, s1, topk, s2, 10.0, 1e-5, init_scale, seed,
            );
            total_starts += chunk_sz;
            total_gpu_s += gs;
            gpu_s += gs;
            for xi in &surv {
                if xi.iter().any(|v| !v.is_finite()) {
                    continue;
                }
                let (l2, linf, tn) = ans.full_512_metrics(xi, oct);
                if linf < 1e-9 && tn < 25.0 {
                    hits += 1;
                }
                if l2 < best_l2 {
                    best_l2 = l2;
                    best_linf = linf;
                    best_tn = tn;
                    best_x = xi.clone();
                }
            }
        }

        let is_hit = best_linf < 1e-9 && best_tn < 25.0;
        if is_hit {
            n_exact_hits += 1;
        }
        let status = if is_hit {
            "EXACT_BORDER_HIT"
        } else if best_l2 < 1e-2 {
            "NEAR_BOUNDARY"
        } else {
            "POSITIVE_FLOOR"
        };

        println!(
            "  [{:2}/{}] {:<34} br={:2} d={} s={:2} eqs={:3} vars={:3} dim={:+4} starts={:4} hits={:3} l2={:.3e} linf={:.3e} tn={:5.2} -> {} ({:.1}s)",
            idx + 1,
            targets.len(),
            ans.name,
            tmpl.border_rank,
            tmpl.border_deg,
            tmpl.n_singular_terms,
            ans.active_eqs.len(),
            ans.n_vars,
            ans.expected_dim,
            chunk_sz * n_chunks,
            hits,
            best_l2,
            best_linf,
            best_tn,
            status,
            gpu_s
        );

        let mut cert_note = String::new();
        if is_hit && mode != "cal" {
            let hit_path = format!(
                "runs/20261216-octonion-m76-census-border/results/BORDER_HIT_{}.json",
                ans.name
            );
            let xs: Vec<String> = best_x.iter().map(|v| format!("{:.17e}", v)).collect();
            let jtxt = format!(
                "{{\"name\":\"{}\",\"border_rank\":{},\"border_deg\":{},\"n_singular\":{},\"res_l2\":{:.6e},\"res_linf\":{:.6e},\"max_tn\":{:.6},\"x\":[{}]}}\n",
                ans.name, tmpl.border_rank, tmpl.border_deg, tmpl.n_singular_terms, best_l2, best_linf, best_tn, xs.join(",")
            );
            fs::write(&hit_path, jtxt).unwrap();
            println!("    *** BREAKTHROUGH HIT SAVED: {} ***", hit_path);

            // Auto 150-digit polish + Krawczyk certification if n_vars <= 300!
            if ans.n_vars <= 300 {
                let sol = m76::polish_150_digits(ans, &best_x, oct);
                println!(
                    "    [CERT] 150-digit polish: red_J_rk={}/{} | full_512_err = 10^({:.2})",
                    sol.reduced_rank,
                    ans.active_eqs.len(),
                    sol.full_512_log10_err
                );
                cert_note = format!("polish_err=10^{:.1},red_rk={}/{}", sol.full_512_log10_err, sol.reduced_rank, ans.active_eqs.len());
                if sol.reduced_rank == ans.active_eqs.len() {
                    let cpath = format!(
                        "runs/20261216-octonion-m76-census-border/results/BORDER_KRAWCZYK_{}.txt",
                        ans.name
                    );
                    let cert = m76::build_and_verify_krawczyk_cert(ans, &sol, &cpath);
                    println!(
                        "    [CERT] Exact checked_i128 Krawczyk: VERIFIED={} | dim={} | K={:.3e} -> {}",
                        cert.verified, cert.r_dim, cert.k_bound_f64, cpath
                    );
                    cert_note.push_str(&format!(",krawczyk_verified={},K={:.3e}", cert.verified, cert.k_bound_f64));
                }
            }
        }

        writeln!(
            log_f,
            "{{\"name\":\"{}\",\"br\":{},\"deg\":{},\"s\":{},\"eqs\":{},\"vars\":{},\"dim\":{},\"starts\":{},\"hits\":{},\"res_l2\":{:.6e},\"res_linf\":{:.6e},\"max_tn\":{:.4},\"status\":\"{}\",\"gpu_s\":{:.2},\"cert\":\"{}\"}}",
            ans.name,
            tmpl.border_rank,
            tmpl.border_deg,
            tmpl.n_singular_terms,
            ans.active_eqs.len(),
            ans.n_vars,
            ans.expected_dim,
            chunk_sz * n_chunks,
            hits,
            best_l2,
            best_linf,
            best_tn,
            status,
            gpu_s,
            cert_note
        )
        .unwrap();
    }

    let wall_s = t_wave.elapsed().as_secs_f64();
    let mut wf = OpenOptions::new()
        .create(true)
        .append(true)
        .open("runs/20261216-octonion-m76-census-border/waves.jsonl")
        .unwrap();
    writeln!(
        wf,
        "{{\"wave\":\"{}\",\"mode\":\"border_{}\",\"starts\":{},\"exact_hits\":{},\"templates\":{},\"gpu_s\":{:.1},\"wall_s\":{:.1}}}",
        wave_name, mode, total_starts, n_exact_hits, targets.len(), total_gpu_s, wall_s
    )
    .unwrap();
    println!(
        "\n=== Border Wave {} ({}) Complete: {} starts, {}/{} templates hit exact bounded | gpu={:.1}s wall={:.1}s ===",
        wave_name, mode, total_starts, n_exact_hits, targets.len(), total_gpu_s, wall_s
    );
}

fn cmd_m76_analyze(oct: &OctTables) {
    let (_groups, _cal, _r23, b24) = build_all_catalog(oct);
    let ans_s123 = b24
        .iter()
        .find(|a| a.name == "V4_N1_S123_R24_6xfree_o4")
        .expect("missing V4_N1_S123_R24_6xfree_o4");
    let ans_p2 = b24
        .iter()
        .find(|a| a.name == "V4_N1_P2_R24_6xfree_o4")
        .expect("missing V4_N1_P2_R24_6xfree_o4");
    m76::run_track1_m76(ans_s123, ans_p2, oct);
}

fn main() {
    let args: Vec<String> = env::args().collect();
    if args.len() < 2 {
        eprintln!("Usage: oct_r23_spin8 <enumerate-subgroups|calibrate|sweep-r23 [starts]|scan-r24 [starts]|m76-analyze|m76-harvest-all41 [replay]|m76-sweep-all41 [orbit_id]|m76-verify-witness <paths...>>");
        std::process::exit(2);
    }
    let oct = build_oct_tables();
    match args[1].as_str() {
        "enumerate-subgroups" => cmd_enumerate(&oct),
        #[cfg(feature = "gpu")]
        "nonmonomial-sweep" => {
            let starts = args.get(2).and_then(|s| s.parse().ok()).unwrap_or(4096);
            let seed = args.get(3).and_then(|s| s.parse().ok()).unwrap_or(340_000);
            let wave = args.get(4).map(|s| s.as_str()).unwrap_or("wave03_nonmonomial");
            cmd_nonmonomial_sweep(&oct, starts, seed, wave);
        }
        #[cfg(feature = "gpu")]
        "border-sweep" => {
            let mode = args.get(2).map(|s| s.as_str()).unwrap_or("cal");
            let starts = args.get(3).and_then(|s| s.parse().ok()).unwrap_or(2048);
            let seed = args.get(4).and_then(|s| s.parse().ok()).unwrap_or(360_000);
            let wave = args.get(5).map(|s| s.as_str()).unwrap_or("wave04_border");
            cmd_border_sweep(&oct, mode, starts, seed, wave);
        }
        #[cfg(feature = "gpu")]
        "border-joint" => {
            let mode = args.get(2).map(|s| s.as_str()).unwrap_or("cal");
            let starts = args.get(3).and_then(|s| s.parse().ok()).unwrap_or(2048);
            let seed = args.get(4).and_then(|s| s.parse().ok()).unwrap_or(380_000);
            let wave = args.get(5).map(|s| s.as_str()).unwrap_or("wave05_joint");
            border_joint::cmd_border_joint(&oct, mode, starts, seed, wave);
        }
        "m76-analyze" => cmd_m76_analyze(&oct),
        #[cfg(feature = "gpu")]
        "oct-final" => final_campaign::command(&oct, &args[2..]),
        #[cfg(feature = "gpu")]
        "m76-harvest-all41" => m76_all::harvest(&oct, args.get(2).map(String::as_str) == Some("replay")),
        "m76-sweep-all41" => m76_all::sweep(&oct, args.get(2).map(String::as_str)),
        "m76-verify-witness" => m76_all::verify_witnesses(&oct, &args[2..]),
        #[cfg(feature = "gpu")]
        "census-r24" => {
            let mode = args.get(2).map(|s| s.as_str()).unwrap_or("weak");
            let starts = args.get(3).and_then(|s| s.parse().ok()).unwrap_or(2048);
            let seed = args.get(4).and_then(|s| s.parse().ok()).unwrap_or(310_000);
            let wave = args.get(5).map(|s| s.as_str()).unwrap_or("wave01");
            let box_b = args.get(6).and_then(|s| s.parse().ok()).unwrap_or(10.0);
            cmd_census_r24(&oct, mode, starts, seed, wave, box_b);
        }
        #[cfg(feature = "gpu")]
        "calibrate" => cmd_calibrate(&oct),
        #[cfg(feature = "gpu")]
        "sweep-r23" => {
            let starts = args.get(2).and_then(|s| s.parse().ok()).unwrap_or(1024);
            let filter = args.get(3).map(|s| s.as_str()).unwrap_or("all");
            cmd_sweep_r23(&oct, starts, filter);
        }
        #[cfg(feature = "gpu")]
        "scan-r24" => {
            let starts = args.get(2).and_then(|s| s.parse().ok()).unwrap_or(1024);
            cmd_scan_r24(&oct, starts);
        }
        other => {
            eprintln!("Unknown subcommand: {}", other);
            std::process::exit(2);
        }
    }
}
