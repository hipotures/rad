//! Track 3B: Rust driver for the joint degree-1 Laurent-series CUDA solver
//! `cuda/oct_border.cu`, solving (F^(0)(x0) = 0, F^(1)(x0, x1, xreg) = T_O)
//! for arbitrary non-pairwise s-term cancellations (s up to r) across Spin(8)
//! subgroups at r=24 (calibration), r=23, and r=22.

use std::fs::{self, OpenOptions};
use std::io::Write;
use std::time::Instant;

use crate::oct::{Ansatz, CudaEqEntry, OctTables};
use crate::subgroups::{build_candidate_groups, enumerate_partitions_for_rank};

#[cfg(feature = "gpu")]
unsafe extern "C" {
    fn oct_gpu_border_d1_batch(
        s_terms: i32,
        r_terms: i32,
        n_vars0: i32,
        n_vars_r: i32,
        n_eqs: i32,
        s_nnz: i32,
        r_nnz: i32,
        h_eqs: *const CudaEqEntry,
        h_s_row_ptr: *const i32,
        h_s_col_var: *const i32,
        h_s_col_coef: *const f32,
        h_r_row_ptr: *const i32,
        h_r_col_var: *const i32,
        h_r_col_coef: *const f32,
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
        out_time_s: *mut f64,
    ) -> i32;
}

/// Independently evaluate full 512/512 residuals of BOTH F^(0) = 0 and F^(1) = T_O in f64.
/// Returns (res0_l2, res0_linf, res1_l2, res1_linf, max_abs_x, max_abs_x0).
pub fn eval_joint_full_512(
    ans_s: &Ansatz,
    ans_r: Option<&Ansatz>,
    x: &[f64],
    oct: &OctTables,
) -> (f64, f64, f64, f64, f64, f64) {
    let n0 = ans_s.n_vars;
    let x0 = &x[0..n0];
    let x1 = &x[n0..2 * n0];
    let f0 = ans_s.eval_factors(x0);
    let f1 = ans_s.eval_factors(x1);
    let fr = ans_r.map(|a| a.eval_factors(&x[2 * n0..]));

    let mut d0 = [[[0.0f64; 8]; 8]; 8];
    let mut d1 = [[[0.0f64; 8]; 8]; 8];
    for k in 0..ans_s.rank {
        for a in 0..8 {
            let u0 = f0[k][0][a];
            let u1 = f1[k][0][a];
            for b in 0..8 {
                let v0 = f0[k][1][b];
                let v1 = f1[k][1][b];
                let u0v0 = u0 * v0;
                let u1v0_u0v1 = u1 * v0 + u0 * v1;
                for c in 0..8 {
                    let w0 = f0[k][2][c];
                    let w1 = f1[k][2][c];
                    d0[a][b][c] += u0v0 * w0;
                    d1[a][b][c] += u1v0_u0v1 * w0 + u0v0 * w1;
                }
            }
        }
    }
    if let Some(ref fvec) = fr {
        for f in fvec {
            for a in 0..8 {
                for b in 0..8 {
                    let uv = f[0][a] * f[1][b];
                    for c in 0..8 {
                        d1[a][b][c] += uv * f[2][c];
                    }
                }
            }
        }
    }

    let mut ss0 = 0.0;
    let mut linf0 = 0.0f64;
    let mut ss1 = 0.0;
    let mut linf1 = 0.0f64;
    for a in 0..8 {
        for b in 0..8 {
            for c in 0..8 {
                let e0 = d0[a][b][c].abs();
                let e1 = (d1[a][b][c] - oct.t[a][b][c] as f64).abs();
                ss0 += e0 * e0;
                ss1 += e1 * e1;
                linf0 = linf0.max(e0);
                linf1 = linf1.max(e1);
            }
        }
    }
    let max_x = x.iter().map(|v| v.abs()).fold(0.0f64, f64::max);
    let max_x0 = x0.iter().map(|v| v.abs()).fold(0.0f64, f64::max);
    (ss0.sqrt(), linf0, ss1.sqrt(), linf1, max_x, max_x0)
}

struct JointSpec {
    name: String,
    border_rank: usize,
    s_terms: usize,
    ans_s: Ansatz,
    ans_r: Option<Ansatz>,
}

#[cfg(feature = "gpu")]
pub fn cmd_border_joint(
    oct: &OctTables,
    mode: &str,
    starts: usize,
    seed_base: u64,
    wave_name: &str,
) {
    let t_wave = Instant::now();
    let groups = build_candidate_groups(oct);
    let find_g = |name: &str| {
        groups
            .iter()
            .find(|g| g.name == name)
            .unwrap_or_else(|| panic!("missing group {}", name))
    };

    let mut specs: Vec<JointSpec> = Vec::new();
    let push_all_sing = |specs: &mut Vec<JointSpec>, gname: &str, r: usize| {
        let g = find_g(gname);
        let a = enumerate_partitions_for_rank(g, r, 1);
        if let Some(ans_s) = a.into_iter().next() {
            specs.push(JointSpec {
                name: format!("JOINT_{}_BR{}_d1_s{}", gname, r, r),
                border_rank: r,
                s_terms: r,
                ans_s,
                ans_r: None,
            });
        }
    };
    let push_split = |specs: &mut Vec<JointSpec>, gname: &str, s: usize, r_reg: usize| {
        let g = find_g(gname);
        let a_s = enumerate_partitions_for_rank(g, s, 1);
        let a_r = enumerate_partitions_for_rank(g, r_reg, 1);
        if let (Some(ans_s), Some(ans_r)) = (a_s.into_iter().next(), a_r.into_iter().next()) {
            specs.push(JointSpec {
                name: format!("JOINT_{}_BR{}_d1_s{}_r{}", gname, s + r_reg, s, r_reg),
                border_rank: s + r_reg,
                s_terms: s,
                ans_s,
                ans_r: Some(ans_r),
            });
        }
    };

    match mode {
        "cal" => {
            push_all_sing(&mut specs, "V4_N1_S123", 24);
            push_all_sing(&mut specs, "V4_M1_S123", 24);
            push_all_sing(&mut specs, "V4_N1_P2", 24);
        }
        "r23" => {
            push_all_sing(&mut specs, "V4_N1_S123", 23);
            push_all_sing(&mut specs, "V4_N1_P2", 23);
            push_all_sing(&mut specs, "V4_N1_N2", 23);
            push_all_sing(&mut specs, "V4_N1_RM1", 23);
            push_all_sing(&mut specs, "V4_RM1_S123", 23);
            push_all_sing(&mut specs, "V4_RM1_S246", 23);
            push_all_sing(&mut specs, "C3_TAU", 23);
            push_all_sing(&mut specs, "C2_N1", 23);
            push_split(&mut specs, "C2_N1", 22, 1);
            push_split(&mut specs, "C2_N1", 12, 11);
            push_split(&mut specs, "C2_N1", 8, 15);
            push_all_sing(&mut specs, "C2_RN1", 23);
            push_all_sing(&mut specs, "C2_RM1", 23);
            push_all_sing(&mut specs, "C2_RHO", 23);
        }
        "r22" => {
            push_all_sing(&mut specs, "V4_N1_S123", 22);
            push_all_sing(&mut specs, "V4_N1_P2", 22);
            push_all_sing(&mut specs, "V4_M1_S123", 22);
            push_all_sing(&mut specs, "C2_M1", 22);
            push_all_sing(&mut specs, "C2_N1", 22);
            push_all_sing(&mut specs, "C2_RHO", 22);
            push_all_sing(&mut specs, "C2_RM1", 22);
        }
        other => {
            eprintln!("Unknown border-joint mode: {} (use cal|r23|r22)", other);
            std::process::exit(2);
        }
    }

    println!(
        "=== Track 3B Joint Laurent (F^0=0, F^1=T_O) Attack [wave={}, mode={}, templates={}, starts={}, seed={}] ===",
        wave_name,
        mode,
        specs.len(),
        starts,
        seed_base
    );

    let log_path = format!(
        "runs/20261216-octonion-m76-census-border/results/border_joint_{}_{}.jsonl",
        mode, wave_name
    );
    let mut log_f = fs::File::create(&log_path).unwrap();
    let mut total_starts = 0usize;
    let mut total_gpu_s = 0.0f64;
    let mut n_exact_hits = 0usize;

    for (idx, sp) in specs.iter().enumerate() {
        let csr_s = sp.ans_s.to_csr();
        let (r_terms, n_vars_r, r_row_ptr, r_col_var, r_col_coef) = if let Some(ref ar) = sp.ans_r {
            let cr = ar.to_csr();
            (ar.rank, ar.n_vars, cr.row_ptr, cr.col_var, cr.col_coef)
        } else {
            (0usize, 0usize, vec![0i32], Vec::new(), Vec::new())
        };
        let n_vars = 2 * sp.ans_s.n_vars + n_vars_r;
        let n_eqs = sp.ans_s.active_eqs.len();

        let (chunk_sz, n_chunks, s1, topk, s2) = if n_vars <= 300 {
            (2048usize, (starts / 2048).max(1), 280, 256, 420)
        } else if n_vars <= 420 {
            (1024usize, (starts / 1024).max(1), 240, 128, 320)
        } else {
            (1024usize, (starts / 1024).max(1), 200, 128, 260)
        };

        let mut best_x = Vec::new();
        let mut best_tot = f64::INFINITY;
        let mut best_m = (f64::INFINITY, f64::INFINITY, f64::INFINITY, f64::INFINITY, 0.0, 0.0);
        let mut hits = 0usize;
        let mut gpu_s = 0.0f64;

        for ch in 0..n_chunks {
            let k = chunk_sz.min(topk);
            let mut out_x = vec![0.0f64; k * n_vars];
            let mut out_res = vec![0.0f64; k];
            let mut gs = 0.0f64;
            let seed = seed_base + (idx as u64) * 100_000 + (ch as u64) * 10_000;
            let init_scale = if ch % 2 == 0 { 0.65 } else { 1.0 };

            let rc = unsafe {
                oct_gpu_border_d1_batch(
                    sp.s_terms as i32,
                    r_terms as i32,
                    sp.ans_s.n_vars as i32,
                    n_vars_r as i32,
                    n_eqs as i32,
                    csr_s.col_var.len() as i32,
                    r_col_var.len() as i32,
                    csr_s.eqs.as_ptr(),
                    csr_s.row_ptr.as_ptr(),
                    csr_s.col_var.as_ptr(),
                    csr_s.col_coef.as_ptr(),
                    r_row_ptr.as_ptr(),
                    if r_col_var.is_empty() { std::ptr::null() } else { r_col_var.as_ptr() },
                    if r_col_coef.is_empty() { std::ptr::null() } else { r_col_coef.as_ptr() },
                    chunk_sz as i32,
                    s1 as i32,
                    k as i32,
                    s2 as i32,
                    10.0,
                    1e-5,
                    init_scale,
                    seed,
                    out_x.as_mut_ptr(),
                    out_res.as_mut_ptr(),
                    &mut gs as *mut f64,
                )
            };
            assert_eq!(rc, 0, "CUDA oct_gpu_border_d1_batch failed on {}", sp.name);
            total_starts += chunk_sz;
            total_gpu_s += gs;
            gpu_s += gs;

            for i in 0..k {
                let xi = &out_x[i * n_vars..(i + 1) * n_vars];
                if xi.iter().any(|v| !v.is_finite()) {
                    continue;
                }
                let m = eval_joint_full_512(&sp.ans_s, sp.ans_r.as_ref(), xi, oct);
                let tot = (m.0 * m.0 + m.2 * m.2).sqrt();
                if m.1 < 1e-9 && m.3 < 1e-9 && m.4 < 25.0 {
                    hits += 1;
                }
                if tot < best_tot {
                    best_tot = tot;
                    best_m = m;
                    best_x = xi.to_vec();
                }
            }
        }

        let is_hit = best_m.1 < 1e-9 && best_m.3 < 1e-9 && best_m.4 < 25.0;
        if is_hit {
            n_exact_hits += 1;
        }
        let status = if is_hit {
            "EXACT_JOINT_BORDER_HIT"
        } else if best_tot < 1e-2 {
            "NEAR_BOUNDARY"
        } else {
            "POSITIVE_FLOOR"
        };

        println!(
            "  [{:2}/{}] {:<32} br={:2} s={:2} eqs={:3} vars={:3} starts={:4} hits={:3} r0_inf={:.2e} r1_inf={:.2e} max_x={:5.2} x0={:4.2} -> {} ({:.1}s)",
            idx + 1,
            specs.len(),
            sp.name,
            sp.border_rank,
            sp.s_terms,
            2 * n_eqs,
            n_vars,
            chunk_sz * n_chunks,
            hits,
            best_m.1,
            best_m.3,
            best_m.4,
            best_m.5,
            status,
            gpu_s
        );

        if is_hit && mode != "cal" {
            let hit_path = format!(
                "runs/20261216-octonion-m76-census-border/results/JOINT_BORDER_HIT_{}.json",
                sp.name
            );
            let xs: Vec<String> = best_x.iter().map(|v| format!("{:.17e}", v)).collect();
            let jtxt = format!(
                "{{\"name\":\"{}\",\"border_rank\":{},\"s_terms\":{},\"r0_linf\":{:.6e},\"r1_linf\":{:.6e},\"max_x\":{:.4},\"max_x0\":{:.4},\"x\":[{}]}}\n",
                sp.name, sp.border_rank, sp.s_terms, best_m.1, best_m.3, best_m.4, best_m.5, xs.join(",")
            );
            fs::write(&hit_path, jtxt).unwrap();
            println!("    *** BREAKTHROUGH JOINT BORDER HIT SAVED: {} ***", hit_path);
        }

        writeln!(
            log_f,
            "{{\"name\":\"{}\",\"br\":{},\"s\":{},\"eqs\":{},\"vars\":{},\"starts\":{},\"hits\":{},\"r0_l2\":{:.6e},\"r0_linf\":{:.6e},\"r1_l2\":{:.6e},\"r1_linf\":{:.6e},\"max_x\":{:.4},\"max_x0\":{:.4},\"status\":\"{}\",\"gpu_s\":{:.2}}}",
            sp.name,
            sp.border_rank,
            sp.s_terms,
            2 * n_eqs,
            n_vars,
            chunk_sz * n_chunks,
            hits,
            best_m.0,
            best_m.1,
            best_m.2,
            best_m.3,
            best_m.4,
            best_m.5,
            status,
            gpu_s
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
        "{{\"wave\":\"{}\",\"mode\":\"joint_{}\",\"starts\":{},\"exact_hits\":{},\"templates\":{},\"gpu_s\":{:.1},\"wall_s\":{:.1}}}",
        wave_name, mode, total_starts, n_exact_hits, specs.len(), total_gpu_s, wall_s
    )
    .unwrap();
    println!(
        "\n=== Joint Border Wave {} ({}) Complete: {} starts, {}/{} templates hit | gpu={:.1}s wall={:.1}s ===",
        wave_name, mode, total_starts, n_exact_hits, specs.len(), total_gpu_s, wall_s
    );
}
