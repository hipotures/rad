//! Hybrid ALS + dual Levenberg-Marquardt solver over R for the 8x8x8 Cayley-Dickson octonion
//! multiplication tensor T_O (Agent Opus Proposal 5: decide real rank 24 vs calibrated rank 25).
//!
//! Usage:
//!   fmm oct-lm RANK STARTS [--threads N] [--seed S] [--out PATH] [--lm-steps K] [--als-steps K]

use fmm::rng::Rng;
use fmm::scheme::Format;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Instant;

const D: usize = 8;
const M: usize = 512;

/// Nonzero entries (a, b, c, val) of T_O (64 entries in {-1, +1}).
fn oct_entries() -> Vec<(usize, usize, usize, f64)> {
    let fmt = Format::parse("oct").unwrap();
    let mut out = Vec::with_capacity(64);
    for a in 0..D {
        for b in 0..D {
            for c in 0..D {
                let v = fmt.target_entry(a, b, c);
                if v != 0 {
                    out.push((a, b, c, v as f64));
                }
            }
        }
    }
    out
}

fn oct_dense() -> [f64; M] {
    let mut t = [0.0f64; M];
    for (a, b, c, v) in oct_entries() {
        t[(a * D + b) * D + c] = v;
    }
    t
}

/// Box-Muller standard normal from Rng.
fn randn(rng: &mut Rng) -> f64 {
    let u1: f64 = ((rng.next_u64() >> 11) as f64 + 0.5) * (1.0 / (1u64 << 53) as f64);
    let u2: f64 = ((rng.next_u64() >> 11) as f64) * (1.0 / (1u64 << 53) as f64);
    (-2.0 * u1.ln()).sqrt() * (std::f64::consts::TAU * u2).cos()
}

/// In-place Cholesky factorization A = L L^T on lower triangle of an n x n row-major SPD matrix.
fn cholesky(a: &mut [f64], n: usize) -> bool {
    for i in 0..n {
        let row_i = i * n;
        for j in 0..=i {
            let row_j = j * n;
            let mut sum = a[row_i + j];
            for k in 0..j {
                sum -= a[row_i + k] * a[row_j + k];
            }
            if i == j {
                if sum <= 1e-30 || !sum.is_finite() {
                    return false;
                }
                a[row_i + j] = sum.sqrt();
            } else {
                a[row_i + j] = sum / a[row_j + j];
            }
        }
    }
    true
}

/// Solve (L L^T) x = b in-place using lower-triangular Cholesky factor `l` (n x n row-major).
fn cholesky_solve(l: &[f64], n: usize, b: &mut [f64]) {
    for i in 0..n {
        let row_i = i * n;
        let mut s = b[i];
        for k in 0..i {
            s -= l[row_i + k] * b[k];
        }
        b[i] = s / l[row_i + i];
    }
    for i in (0..n).rev() {
        let mut s = b[i];
        for k in (i + 1)..n {
            s -= l[k * n + i] * b[k];
        }
        b[i] = s / l[i * n + i];
    }
}

/// Rebalance column norms so ||u_r|| = ||v_r|| = ||w_r||, returning max_r (||u_r||*||v_r||*||w_r||).
fn rebalance(u: &mut [f64], v: &mut [f64], w: &mut [f64], r: usize) -> f64 {
    let mut max_term = 0.0f64;
    for k in 0..r {
        let mut nu = 0.0;
        let mut nv = 0.0;
        let mut nw = 0.0;
        for i in 0..D {
            nu += u[i * r + k] * u[i * r + k];
            nv += v[i * r + k] * v[i * r + k];
            nw += w[i * r + k] * w[i * r + k];
        }
        nu = nu.sqrt();
        nv = nv.sqrt();
        nw = nw.sqrt();
        let prod = nu * nv * nw;
        if prod > max_term {
            max_term = prod;
        }
        if nu > 1e-15 && nv > 1e-15 && nw > 1e-15 {
            let s = prod.cbrt();
            let su = s / nu;
            let sv = s / nv;
            let sw = s / nw;
            for i in 0..D {
                u[i * r + k] *= su;
                v[i * r + k] *= sv;
                w[i * r + k] *= sw;
            }
        }
    }
    max_term
}

/// Evaluate residual res[a,b,c] = sum_k u[a,k]*v[b,k]*w[c,k] - target[a,b,c], return ||res||_2^2.
fn eval_residual(u: &[f64], v: &[f64], w: &[f64], r: usize, target: &[f64; M], res: &mut [f64; M]) -> f64 {
    for i in 0..M {
        res[i] = -target[i];
    }
    for k in 0..r {
        for a in 0..D {
            let ua = u[a * r + k];
            if ua == 0.0 {
                continue;
            }
            for b in 0..D {
                let uab = ua * v[b * r + k];
                let base = (a * D + b) * D;
                for c in 0..D {
                    res[base + c] += uab * w[c * r + k];
                }
            }
        }
    }
    let mut sq = 0.0;
    for &x in res.iter() {
        sq += x * x;
    }
    sq
}

/// One regularized ALS update of factor `mode` (0=U, 1=V, 2=W).
fn als_step_mode(
    u: &mut [f64],
    v: &mut [f64],
    w: &mut [f64],
    r: usize,
    mode: usize,
    reg: f64,
    entries: &[(usize, usize, usize, f64)],
    gram: &mut [f64],
    rhs: &mut [f64],
) {
    let (f1, f2): (&[f64], &[f64]) = match mode {
        0 => (v, w),
        1 => (u, w),
        _ => (u, v),
    };
    // Gram = (F1^T F1) * (F2^T F2) + reg * I
    for p in 0..r {
        for q in 0..=p {
            let mut g1 = 0.0;
            let mut g2 = 0.0;
            for i in 0..D {
                g1 += f1[i * r + p] * f1[i * r + q];
                g2 += f2[i * r + p] * f2[i * r + q];
            }
            let val = g1 * g2 + if p == q { reg } else { 0.0 };
            gram[p * r + q] = val;
            gram[q * r + p] = val;
        }
    }
    if !cholesky(gram, r) {
        return;
    }
    rhs.fill(0.0);
    for &(a, b, c, val) in entries {
        let (row_idx, i1, i2) = match mode {
            0 => (a, b, c),
            1 => (b, a, c),
            _ => (c, a, b),
        };
        let off = row_idx * r;
        let o1 = i1 * r;
        let o2 = i2 * r;
        for k in 0..r {
            rhs[off + k] += val * f1[o1 + k] * f2[o2 + k];
        }
    }
    for row_idx in 0..D {
        cholesky_solve(gram, r, &mut rhs[row_idx * r..(row_idx + 1) * r]);
    }
    let dst = match mode {
        0 => u,
        1 => v,
        _ => w,
    };
    dst.copy_from_slice(rhs);
}

#[derive(Clone)]
struct RunResult {
    seed: u64,
    res_l2: f64,
    max_term_norm: f64,
    u: Vec<f64>,
    v: Vec<f64>,
    w: Vec<f64>,
}

fn solve_one(
    r: usize,
    seed: u64,
    als_steps: usize,
    lm_steps: usize,
    entries: &[(usize, usize, usize, f64)],
    target: &[f64; M],
) -> RunResult {
    let mut rng = Rng::new(seed);
    let mut u = vec![0.0f64; D * r];
    let mut v = vec![0.0f64; D * r];
    let mut w = vec![0.0f64; D * r];
    for x in u.iter_mut().chain(v.iter_mut()).chain(w.iter_mut()) {
        *x = 0.5 * randn(&mut rng);
    }

    let mut gram = vec![0.0f64; r * r];
    let mut rhs = vec![0.0f64; D * r];
    for it in 0..als_steps {
        let reg = if it < als_steps / 3 {
            1e-2
        } else if it < 2 * als_steps / 3 {
            1e-4
        } else {
            1e-6
        };
        als_step_mode(&mut u, &mut v, &mut w, r, 0, reg, entries, &mut gram, &mut rhs);
        als_step_mode(&mut u, &mut v, &mut w, r, 1, reg, entries, &mut gram, &mut rhs);
        als_step_mode(&mut u, &mut v, &mut w, r, 2, reg, entries, &mut gram, &mut rhs);
        rebalance(&mut u, &mut v, &mut w, r);
    }

    // Phase 2: Dual Levenberg-Marquardt using exact 3x(64x64) block structure of J J^T (512x512).
    let mut res = [0.0f64; M];
    let mut res_try = [0.0f64; M];
    let mut sq = eval_residual(&u, &v, &w, r, target, &mut res);
    let mut lam = 1e-3f64;

    let mut jjt = vec![0.0f64; M * M];
    let mut g_vw = vec![0.0f64; 64 * 64];
    let mut g_uw = vec![0.0f64; 64 * 64];
    let mut g_uv = vec![0.0f64; 64 * 64];
    let mut vw = vec![0.0f64; 64 * r];
    let mut uw = vec![0.0f64; 64 * r];
    let mut uv = vec![0.0f64; 64 * r];
    let mut y = [0.0f64; M];
    let mut u2 = vec![0.0f64; D * r];
    let mut v2 = vec![0.0f64; D * r];
    let mut w2 = vec![0.0f64; D * r];

    for _ in 0..lm_steps {
        if sq < 1e-26 {
            break;
        }
        // Precompute pair products (64 x R)
        for i in 0..D {
            for j in 0..D {
                let p = (i * D + j) * r;
                let oi = i * r;
                let oj = j * r;
                for k in 0..r {
                    vw[p + k] = v[oi + k] * w[oj + k];
                    uw[p + k] = u[oi + k] * w[oj + k];
                    uv[p + k] = u[oi + k] * v[oj + k];
                }
            }
        }
        // Compute 64x64 Gram blocks (lower triangle)
        for p in 0..64 {
            let pp = p * r;
            for q in 0..=p {
                let qq = q * r;
                let mut svw = 0.0;
                let mut suw = 0.0;
                let mut suv = 0.0;
                for k in 0..r {
                    svw += vw[pp + k] * vw[qq + k];
                    suw += uw[pp + k] * uw[qq + k];
                    suv += uv[pp + k] * uv[qq + k];
                }
                g_vw[p * 64 + q] = svw;
                g_vw[q * 64 + p] = svw;
                g_uw[p * 64 + q] = suw;
                g_uw[q * 64 + p] = suw;
                g_uv[p * 64 + q] = suv;
                g_uv[q * 64 + p] = suv;
            }
        }

        // Try LM damping updates without recomputing Gram blocks
        let mut accepted = false;
        for _ in 0..8 {
            jjt.fill(0.0);
            // Block 1: a1 == a2 -> g_vw[(b1,c1), (b2,c2)]
            for a in 0..D {
                let abase = a * 64;
                for p in 0..64 {
                    let row = (abase + p) * M + abase;
                    let gbase = p * 64;
                    for q in 0..=p {
                        jjt[row + q] += g_vw[gbase + q];
                    }
                }
            }
            // Block 2: b1 == b2 -> g_uw[(a1,c1), (a2,c2)]
            for b in 0..D {
                for a1 in 0..D {
                    for c1 in 0..D {
                        let idx1 = (a1 * D + b) * D + c1;
                        let p = a1 * D + c1;
                        let row = idx1 * M;
                        for a2 in 0..=a1 {
                            let c2_max = if a2 == a1 { c1 } else { D - 1 };
                            for c2 in 0..=c2_max {
                                let idx2 = (a2 * D + b) * D + c2;
                                jjt[row + idx2] += g_uw[p * 64 + a2 * D + c2];
                            }
                        }
                    }
                }
            }
            // Block 3: c1 == c2 -> g_uv[(a1,b1), (a2,b2)]
            for c in 0..D {
                for a1 in 0..D {
                    for b1 in 0..D {
                        let idx1 = (a1 * D + b1) * D + c;
                        let p = a1 * D + b1;
                        let row = idx1 * M;
                        for a2 in 0..=a1 {
                            let b2_max = if a2 == a1 { b1 } else { D - 1 };
                            for b2 in 0..=b2_max {
                                let idx2 = (a2 * D + b2) * D + c;
                                jjt[row + idx2] += g_uv[p * 64 + a2 * D + b2];
                            }
                        }
                    }
                }
            }
            for i in 0..M {
                jjt[i * M + i] += lam;
                y[i] = -res[i];
            }
            if !cholesky(&mut jjt, M) {
                lam *= 10.0;
                continue;
            }
            cholesky_solve(&jjt, M, &mut y);
            // dx = J^T y
            u2.copy_from_slice(&u);
            v2.copy_from_slice(&v);
            w2.copy_from_slice(&w);
            for a in 0..D {
                for b in 0..D {
                    let ab = a * D + b;
                    let base = ab * D;
                    for c in 0..D {
                        let yi = y[base + c];
                        let p_vw = (b * D + c) * r;
                        let p_uw = (a * D + c) * r;
                        let p_uv = ab * r;
                        let oa = a * r;
                        let ob = b * r;
                        let oc = c * r;
                        for k in 0..r {
                            u2[oa + k] += yi * vw[p_vw + k];
                            v2[ob + k] += yi * uw[p_uw + k];
                            w2[oc + k] += yi * uv[p_uv + k];
                        }
                    }
                }
            }
            let sq2 = eval_residual(&u2, &v2, &w2, r, target, &mut res_try);
            if sq2 < sq {
                u.copy_from_slice(&u2);
                v.copy_from_slice(&v2);
                w.copy_from_slice(&w2);
                rebalance(&mut u, &mut v, &mut w, r);
                sq = eval_residual(&u, &v, &w, r, target, &mut res);
                lam = (lam * 0.3).max(1e-14);
                accepted = true;
                break;
            } else {
                lam *= 5.0;
                if lam > 1e8 {
                    break;
                }
            }
        }
        if !accepted {
            break;
        }
    }

    let max_term_norm = rebalance(&mut u, &mut v, &mut w, r);
    RunResult { seed, res_l2: sq.sqrt(), max_term_norm, u, v, w }
}

pub fn main(args: &[String]) -> i32 {
    if args.len() < 2 {
        eprintln!("usage: fmm oct-lm RANK STARTS [--threads N] [--seed S] [--als-steps K] [--lm-steps K] [--out PATH]");
        return 2;
    }
    let rank: usize = args[0].parse().unwrap_or(0);
    let starts: usize = args[1].parse().unwrap_or(0);
    if rank == 0 || starts == 0 {
        eprintln!("oct-lm: invalid RANK or STARTS");
        return 2;
    }
    let mut threads = 8usize;
    let mut seed0 = 700001u64;
    let mut als_steps = 250usize;
    let mut lm_steps = 80usize;
    let mut out_path: Option<String> = None;
    let mut i = 2;
    while i < args.len() {
        match args[i].as_str() {
            "--threads" => { threads = args[i + 1].parse().unwrap_or(8); i += 2; }
            "--seed" => { seed0 = args[i + 1].parse().unwrap_or(700001); i += 2; }
            "--als-steps" => { als_steps = args[i + 1].parse().unwrap_or(250); i += 2; }
            "--lm-steps" => { lm_steps = args[i + 1].parse().unwrap_or(80); i += 2; }
            "--out" => { out_path = Some(args[i + 1].clone()); i += 2; }
            other => { eprintln!("oct-lm: unknown flag {other}"); return 2; }
        }
    }

    let entries = Arc::new(oct_entries());
    let target = Arc::new(oct_dense());
    let next_idx = Arc::new(AtomicUsize::new(0));
    let stats = Arc::new(Mutex::new((
        0usize,            // converged_bounded (res < 1e-9 && max_norm < 50)
        0usize,            // converged_unbounded (res < 1e-9 && max_norm >= 50)
        0usize,            // near (res < 1e-4)
        Option::<RunResult>::None,
    )));
    let t0 = Instant::now();

    let handles: Vec<_> = (0..threads)
        .map(|_| {
            let entries = entries.clone();
            let target = target.clone();
            let next_idx = next_idx.clone();
            let stats = stats.clone();
            std::thread::spawn(move || {
                loop {
                    let idx = next_idx.fetch_add(1, Ordering::Relaxed);
                    if idx >= starts {
                        break;
                    }
                    let seed = seed0.wrapping_add((idx as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15));
                    let r = solve_one(rank, seed, als_steps, lm_steps, &entries, &target);
                    let mut st = stats.lock().unwrap();
                    if r.res_l2 < 1e-9 {
                        if r.max_term_norm < 50.0 {
                            st.0 += 1;
                        } else {
                            st.1 += 1;
                        }
                    } else if r.res_l2 < 1e-4 {
                        st.2 += 1;
                    }
                    let better = match &st.3 {
                        None => true,
                        Some(b) => r.res_l2 < b.res_l2,
                    };
                    if better {
                        st.3 = Some(r);
                    }
                }
            })
        })
        .collect();
    for h in handles {
        h.join().unwrap();
    }

    let st = stats.lock().unwrap();
    let el = t0.elapsed().as_secs_f64();
    let best = st.3.as_ref().unwrap();
    println!(
        "{{\"rank\":{},\"starts\":{},\"threads\":{},\"als_steps\":{},\"lm_steps\":{},\"seconds\":{:.3},\"converged_bounded\":{},\"converged_blowup\":{},\"near_1e4\":{},\"best_res_l2\":{:.6e},\"best_max_term_norm\":{:.4},\"best_seed\":{}}}",
        rank, starts, threads, als_steps, lm_steps, el, st.0, st.1, st.2, best.res_l2, best.max_term_norm, best.seed
    );
    if let Some(path) = out_path {
        let mut s = format!(
            "# oct-lm rank={} res_l2={:.6e} max_term_norm={:.4} seed={}\nshape=oct\n",
            rank, best.res_l2, best.max_term_norm, best.seed
        );
        for k in 0..rank {
            let fv = |m: &[f64]| (0..D).map(|i| format!("{:.12}", m[i * rank + k])).collect::<Vec<_>>().join(",");
            s.push_str(&format!("{k}: {} | {} | {}\n", fv(&best.u), fv(&best.v), fv(&best.w)));
        }
        if let Err(e) = std::fs::write(&path, s) {
            eprintln!("oct-lm: write {path}: {e}");
            return 2;
        }
    }
    0
}
