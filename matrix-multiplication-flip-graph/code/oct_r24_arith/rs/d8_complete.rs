use crate::*;
use rayon::prelude::*;
use std::sync::Mutex;
use std::time::Instant;

fn parse_d16(path: &str) -> Vec<(i128, [i128; 8])> {
    let txt = std::fs::read_to_string(path).unwrap();
    let mut orbits = Vec::new();
    for line in txt.lines() {
        let l = line.trim();
        if !l.starts_with('o') {
            continue;
        }
        let sgn = if l.contains("sgn=+1") { 1i128 } else { -1i128 };
        let u_start = l.find("u=[").unwrap() + 3;
        let u_end = l[u_start..].find(']').unwrap() + u_start;
        let parts: Vec<i128> = l[u_start..u_end]
            .split(',')
            .map(|s| s.trim().parse::<i128>().unwrap())
            .collect();
        let mut arr = [0i128; 8];
        arr.copy_from_slice(&parts);
        orbits.push((sgn, arr));
    }
    orbits
}

/// Checks if a given exact D16 (8 <M_{e1}>-orbits with v_k = +- J4 u_k)
/// admits exact D8 completions, and tests whether any completion can be
/// aligned to rational / Z[1/6] / Z[1/2] coordinates!
pub fn probe_d16_completion(ctx: &OctCtx, path: &str, num_starts: usize, seed_base: u64) {
    println!("=== STEP 2c.5: 16-CORE D8 COMPLETION PROBE FOR {} ===", path);
    let orbits = parse_d16(path);

    let mut mp = [[0.0f64; 64]; 8];
    let mut l1_f = [[0.0f64; 8]; 8];
    let mut r1_f = [[0.0f64; 8]; 8];
    for i in 0..8 {
        for j in 0..8 {
            l1_f[i][j] = ctx.l1[i][j].n as f64;
            r1_f[i][j] = ctx.r1[i][j].n as f64;
        }
    }
    for k in 0..8 {
        let mut uq = [Q::ZERO; 8];
        for i in 0..8 {
            uq[i] = Q::from_i(orbits[k].1[i]);
        }
        let j4u = mv8(&ctx.j4, &uq).unwrap();
        let mut vq = [Q::ZERO; 8];
        for i in 0..8 {
            vq[i] = j4u[i].mul(Q::from_i(orbits[k].0)).unwrap();
        }
        let lu = mv8(&ctx.l1, &uq).unwrap();
        let rv = mv8(&ctx.r1, &vq).unwrap();
        for i in 0..8 {
            for j in 0..8 {
                let p = uq[i]
                    .mul(vq[j])
                    .unwrap()
                    .add(lu[i].mul(rv[j]).unwrap())
                    .unwrap();
                mp[k][8 * i + j] = (p.n as f64) / (p.d as f64);
            }
        }
    }
    let mut t567 = [[0.0f64; 64]; 3];
    for s in 0..3 {
        for i in 0..8 {
            for j in 0..8 {
                t567[s][8 * i + j] = ctx.tf[i][j][5 + s].n as f64;
            }
        }
    }

    let pool = rayon::ThreadPoolBuilder::new()
        .num_threads(16)
        .build()
        .unwrap();
    let cpu_acc = Mutex::new(0.0f64);
    let t0 = Instant::now();

    let results: Vec<(f64, Vec<f64>)> = pool.install(|| {
        (0..num_starts)
            .into_par_iter()
            .map(|idx| {
                let c0 = thread_cpu_sec();
                let mut rng = crate::moduli::Rng64(seed_base + idx as u64 * 31 + 7);
                const NV: usize = 100;
                const NE: usize = 192;
                let mut x = vec![0.0f64; NV];
                for i in 0..NV {
                    x[i] = (rng.next_f64() - 0.5) * 1.5;
                }

                let eval_res = |xv: &[f64]| -> Vec<f64> {
                    let mut r = vec![0.0f64; NE];
                    for s in 0..3 {
                        for p in 0..64 {
                            let mut val = -t567[s][p];
                            for k in 0..8 {
                                val += mp[k][p] * xv[8 * s + k];
                            }
                            r[64 * s + p] = val;
                        }
                    }
                    for k in 0..4 {
                        let u = &xv[24 + 8 * k..24 + 8 * (k + 1)];
                        let v = &xv[56 + 8 * k..56 + 8 * (k + 1)];
                        let mut lu = [0.0f64; 8];
                        let mut rv = [0.0f64; 8];
                        for i in 0..8 {
                            for j in 0..8 {
                                lu[i] += l1_f[i][j] * u[j];
                                rv[i] += r1_f[i][j] * v[j];
                            }
                        }
                        let wk = &xv[88 + 3 * k..88 + 3 * (k + 1)];
                        for i in 0..8 {
                            for j in 0..8 {
                                let m_ij = u[i] * v[j] + lu[i] * rv[j];
                                let p = 8 * i + j;
                                r[p] += m_ij * wk[0];
                                r[64 + p] += m_ij * wk[1];
                                r[128 + p] += m_ij * wk[2];
                            }
                        }
                    }
                    r
                };

                let mut res = eval_res(&x);
                let mut err2: f64 = res.iter().map(|v| v * v).sum();
                let mut lam = 1e-2f64;

                for _iter in 0..160 {
                    if err2 < 1e-26 {
                        break;
                    }
                    let mut jmat = vec![0.0f64; NE * NV];
                    for s in 0..3 {
                        for p in 0..64 {
                            let row = (64 * s + p) * NV;
                            for k in 0..8 {
                                jmat[row + 8 * s + k] = mp[k][p];
                            }
                        }
                    }
                    for k in 0..4 {
                        let u = &x[24 + 8 * k..24 + 8 * (k + 1)];
                        let v = &x[56 + 8 * k..56 + 8 * (k + 1)];
                        let mut lu = [0.0f64; 8];
                        let mut rv = [0.0f64; 8];
                        for i in 0..8 {
                            for j in 0..8 {
                                lu[i] += l1_f[i][j] * u[j];
                                rv[i] += r1_f[i][j] * v[j];
                            }
                        }
                        let wk = &x[88 + 3 * k..88 + 3 * (k + 1)];
                        for i in 0..8 {
                            for j in 0..8 {
                                let p = 8 * i + j;
                                let m_ij = u[i] * v[j] + lu[i] * rv[j];
                                for s in 0..3 {
                                    let row = (64 * s + p) * NV;
                                    let ws = wk[s];
                                    jmat[row + 88 + 3 * k + s] = m_ij;
                                    jmat[row + 24 + 8 * k + i] += ws * v[j];
                                    for q in 0..8 {
                                        if l1_f[i][q] != 0.0 {
                                            jmat[row + 24 + 8 * k + q] += ws * l1_f[i][q] * rv[j];
                                        }
                                    }
                                    jmat[row + 56 + 8 * k + j] += ws * u[i];
                                    for q in 0..8 {
                                        if r1_f[j][q] != 0.0 {
                                            jmat[row + 56 + 8 * k + q] += ws * lu[i] * r1_f[j][q];
                                        }
                                    }
                                }
                            }
                        }
                    }

                    let mut a = vec![0.0f64; NV * NV];
                    let mut g = vec![0.0f64; NV];
                    for e in 0..NE {
                        let row = &jmat[e * NV..(e + 1) * NV];
                        let re = res[e];
                        for i in 0..NV {
                            let ji = row[i];
                            if ji != 0.0 {
                                g[i] -= ji * re;
                                for j in i..NV {
                                    let jj = row[j];
                                    if jj != 0.0 {
                                        a[i * NV + j] += ji * jj;
                                    }
                                }
                            }
                        }
                    }
                    for i in 0..NV {
                        a[i * NV + i] += lam;
                        for j in 0..i {
                            a[i * NV + j] = a[j * NV + i];
                        }
                    }

                    if let Some(dx) = cholesky_solve(&a, &g, NV) {
                        let mut x_new = x.clone();
                        for i in 0..NV {
                            x_new[i] += dx[i];
                        }
                        let res_new = eval_res(&x_new);
                        let err2_new: f64 = res_new.iter().map(|v| v * v).sum();
                        if err2_new < err2 {
                            x = x_new;
                            res = res_new;
                            err2 = err2_new;
                            lam = (lam * 0.3).max(1e-13);
                        } else {
                            lam = (lam * 5.0).min(1e6);
                        }
                    } else {
                        lam = (lam * 10.0).min(1e6);
                    }
                }
                let c1 = thread_cpu_sec();
                *cpu_acc.lock().unwrap() += c1 - c0;
                (err2.sqrt(), x)
            })
            .collect()
    });
    let wall = t0.elapsed().as_secs_f64();
    let sum_cpu = *cpu_acc.lock().unwrap();
    let exact_hits: Vec<&(f64, Vec<f64>)> = results.iter().filter(|r| r.0 < 1e-10).collect();
    println!(
        "  D8 LM probe ({} starts): exact_hits (<1e-10) = {}, wall={:.3}s, eff_par={:.2}/16",
        num_starts,
        exact_hits.len(),
        wall,
        if wall > 0.0 { sum_cpu / wall } else { 0.0 }
    );

    // Inspect the 6 pairwise cross-products of the 4 D8 w-vectors (in R^3) for the first 3 hits:
    // Each cross product n = w_a x w_b gives a direction in (e5, e6, e7) where A(n) = sum_s n_s (T_{5+s} - M_plus w16_s) has rank 4!
    for (hi, (res, xv)) in exact_hits.iter().take(3).enumerate() {
        let mut ws = [[0.0f64; 3]; 4];
        for k in 0..4 {
            let nrm = (xv[88 + 3 * k].powi(2)
                + xv[88 + 3 * k + 1].powi(2)
                + xv[88 + 3 * k + 2].powi(2))
            .sqrt();
            for s in 0..3 {
                ws[k][s] = xv[88 + 3 * k + s] / nrm;
            }
        }
        println!("  Hit #{} (res={:.2e}) normalized D8 w-directions in (e5,e6,e7):", hi, res);
        for k in 0..4 {
            println!(
                "    w_d8[{}] = [{:+.6}, {:+.6}, {:+.6}]",
                k, ws[k][0], ws[k][1], ws[k][2]
            );
        }
        // Check if any w_d8 pair's normal n = w_a x w_b aligns with a coordinate axis or simple rational vector
        for a in 0..4 {
            for b in (a + 1)..4 {
                let n = [
                    ws[a][1] * ws[b][2] - ws[a][2] * ws[b][1],
                    ws[a][2] * ws[b][0] - ws[a][0] * ws[b][2],
                    ws[a][0] * ws[b][1] - ws[a][1] * ws[b][0],
                ];
                let nn = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
                if nn > 1e-6 {
                    let nu = [n[0] / nn, n[1] / nn, n[2] / nn];
                    // Compute combined w16 along nu
                    let mut wn = [0.0f64; 8];
                    for k in 0..8 {
                        wn[k] = nu[0] * xv[k] + nu[1] * xv[8 + k] + nu[2] * xv[16 + k];
                    }
                    let norm_wn: f64 = wn.iter().map(|v| v * v).sum::<f64>().sqrt();
                    if hi == 0 {
                        println!(
                            "    plane({},{}) normal=[{:+.5},{:+.5},{:+.5}] ||w16(n)||={:.6}",
                            a, b, nu[0], nu[1], nu[2], norm_wn
                        );
                    }
                }
            }
        }
    }
}

/// Also test whether the 4 collinear W-pairs (8,20), (9,21), (10,22), (11,23) or
/// wider D8 rotations |a|,|b| <= 50 on baseline (3, 2/3, 1/2) can reduce lcm_den < 216000!
pub fn probe_wide_rot_and_collinear(ctx: &OctCtx) {
    println!("=== STEP 2b EXTRA: WIDE D8 ROTATION (|a|,|b|<=50) ON TOP CANDIDATES ===");
    let top_pts = [
        (Q::from_i(3), Q::new(2, 3).unwrap(), Q::new(1, 2).unwrap()),
        (Q::from_i(2), Q::from_i(1), Q::new(1, 3).unwrap()),
        (Q::from_i(2), Q::new(3, 2).unwrap(), Q::new(1, 3).unwrap()),
        (Q::from_i(3), Q::from_i(1), Q::new(1, 2).unwrap()),
    ];
    for &(pf, qf, tf) in &top_pts {
        if let Some(b) = construct_m89(ctx, pf, qf, tf, 1, 50, true) {
            let st = b.scheme.stats().unwrap();
            let bal = balance_diagonal_gauge(&b.scheme);
            let bst = bal.stats().unwrap();
            println!(
                "  (p={}, q={}, t={}) rot<=50: ring={}, lcm_den={} ({}), raw_max_uv={}, raw_max_dw={}, bal_max_uv={}, bal_max_dw={}, bal_max_abs={}, nnz={}, rot={:?}",
                pf, qf, tf, st.ring_name, st.lcm_den, format_factors(st.lcm_den),
                st.max_uv, st.max_dw, bst.max_uv, bst.max_dw, bst.max_abs, st.nnz, b.rot_ab
            );
        }
    }
}

fn cholesky_solve(a: &[f64], b: &[f64], n: usize) -> Option<Vec<f64>> {
    let mut l = vec![0.0f64; n * n];
    for i in 0..n {
        for j in 0..=i {
            let mut sum = a[i * n + j];
            for k in 0..j {
                sum -= l[i * n + k] * l[j * n + k];
            }
            if i == j {
                if sum <= 1e-18 {
                    return None;
                }
                l[i * n + j] = sum.sqrt();
            } else {
                l[i * n + j] = sum / l[j * n + j];
            }
        }
    }
    let mut y = vec![0.0f64; n];
    for i in 0..n {
        let mut sum = b[i];
        for k in 0..i {
            sum -= l[i * n + k] * y[k];
        }
        y[i] = sum / l[i * n + i];
    }
    let mut x = vec![0.0f64; n];
    for i in (0..n).rev() {
        let mut sum = y[i];
        for k in (i + 1)..n {
            sum -= l[k * n + i] * x[k];
        }
        x[i] = sum / l[i * n + i];
    }
    Some(x)
}
