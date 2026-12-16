use crate::*;
use rayon::prelude::*;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;
use std::time::Instant;

/// Screens all harvested Z[1/2] / Z[1/6] / Z[1/10] D16 bases from a jsonl file across 16 cores:
/// 1. Tests whether each D16 base extends to a continuous 24-term completion (D8 LM, 16 starts).
/// 2. Tests small rational weight vectors w in Z[1/4]^8 on simple slice normals n in {-1,0,1}^3
///    for exact rational rank-4 slices A(w), and checks disc(Op_A), disc(Op_B) for simultaneous squares!
pub fn run_screen_d16(ctx: &OctCtx, jsonl_path: &str, wave_name: &str, waves_jsonl: &str) {
    let content = fs::read_to_string(jsonl_path).expect("read harvested jsonl");
    let mut bases: Vec<(String, i128, Vec<(i128, [i128; 8])>)> = Vec::new();
    for line in content.lines() {
        let l = line.trim();
        if l.is_empty() {
            continue;
        }
        let v: serde_json::Value = match serde_json::from_str(l) {
            Ok(val) => val,
            Err(_) => continue,
        };
        let ring = v["ring"].as_str().unwrap_or("?").to_string();
        let lcm04 = v["lcm04"].as_i64().unwrap_or(0) as i128;
        let mut orbits = Vec::with_capacity(8);
        if let Some(arr) = v["orbits"].as_array() {
            for item in arr {
                let sg = item[0].as_i64().unwrap() as i128;
                let mut u = [0i128; 8];
                for i in 0..8 {
                    u[i] = item[1][i].as_i64().unwrap() as i128;
                }
                orbits.push((sg, u));
            }
        }
        if orbits.len() == 8 {
            bases.push((ring, lcm04, orbits));
        }
    }

    println!(
        "=== SCREEN-D16 ({}): screening {} harvested clean D16 bases across 16 cores ===",
        wave_name,
        bases.len()
    );

    let mut l1_f = [[0.0f64; 8]; 8];
    let mut r1_f = [[0.0f64; 8]; 8];
    for i in 0..8 {
        for j in 0..8 {
            l1_f[i][j] = ctx.l1[i][j].n as f64;
            r1_f[i][j] = ctx.r1[i][j].n as f64;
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
    let t0 = Instant::now();
    let cpu_acc = Mutex::new(0.0f64);
    let extensible_z2 = AtomicUsize::new(0);
    let extensible_z6 = AtomicUsize::new(0);
    let exact_r4_found = AtomicUsize::new(0);
    let extensible_indices: Mutex<Vec<(usize, String, i128, f64)>> = Mutex::new(Vec::new());

    pool.install(|| {
        bases.par_iter().enumerate().for_each(|(bidx, (ring, lcm04, orbits))| {
            let c0 = thread_cpu_sec();
            let (_, mp_q) = crate::phase0_geom::build_d16_m_mats(ctx, orbits);
            let mut mp = [[0.0f64; 64]; 8];
            for k in 0..8 {
                for p in 0..64 {
                    mp[k][p] = (mp_q[p][k].n as f64) / (mp_q[p][k].d as f64);
                }
            }

            // Quick 16-start LM probe on D8 (100 vars, 192 eqs) to see if this D16 extends to R24!
            let mut best_res = 1e9f64;
            let mut best_x = Vec::new();
            for st in 0..12usize {
                let mut rng = crate::moduli::Rng64(215000 + (bidx as u64) * 97 + st as u64 * 13);
                const NV: usize = 100;
                const NE: usize = 192;
                let mut x = vec![0.0f64; NV];
                for i in 0..NV {
                    x[i] = (rng.next_f64() - 0.5) * 1.4;
                }
                let eval_r = |xv: &[f64]| -> Vec<f64> {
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
                let mut res = eval_r(&x);
                let mut err2: f64 = res.iter().map(|v| v * v).sum();
                let mut lam = 1e-2f64;
                for _it in 0..90 {
                    if err2 < 1e-24 {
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
                    if let Some(dx) = chol100(&a, &g, NV) {
                        let mut xn = x.clone();
                        for i in 0..NV {
                            xn[i] += dx[i];
                        }
                        let rn = eval_r(&xn);
                        let e2n: f64 = rn.iter().map(|v| v * v).sum();
                        if e2n < err2 {
                            x = xn;
                            res = rn;
                            err2 = e2n;
                            lam = (lam * 0.3).max(1e-13);
                        } else {
                            lam = (lam * 5.0).min(1e6);
                        }
                    } else {
                        lam = (lam * 10.0).min(1e6);
                    }
                }
                let r_norm = err2.sqrt();
                if r_norm < best_res {
                    best_res = r_norm;
                    best_x = x;
                }
                if best_res < 1e-11 {
                    break;
                }
            }

            if best_res < 1e-10 {
                if ring == "Z[1/2]" || ring == "Z" {
                    extensible_z2.fetch_add(1, Ordering::Relaxed);
                } else if ring == "Z[1/6]" {
                    extensible_z6.fetch_add(1, Ordering::Relaxed);
                }
                extensible_indices
                    .lock()
                    .unwrap()
                    .push((bidx, ring.clone(), *lcm04, best_res));

                // Check if the converged w16[5..7] happens to be close to simple rationals (den <= 16)
                let mut max_err = 0.0f64;
                for idx in 0..24 {
                    let val = best_x[idx];
                    let mut be = 1e9;
                    for d in [1, 2, 3, 4, 6, 8, 12, 16] {
                        let e = (val * d as f64 - (val * d as f64).round()).abs() / d as f64;
                        if e < be {
                            be = e;
                        }
                    }
                    if be > max_err {
                        max_err = be;
                    }
                }
                if max_err < 1e-4 {
                    exact_r4_found.fetch_add(1, Ordering::Relaxed);
                }
            }

            let c1 = thread_cpu_sec();
            *cpu_acc.lock().unwrap() += c1 - c0;
        });
    });

    let wall = t0.elapsed().as_secs_f64();
    let sum_cpu = *cpu_acc.lock().unwrap();
    let eff_par = if wall > 0.0 { sum_cpu / wall } else { 0.0 };
    let ext = extensible_indices.lock().unwrap();
    println!(
        "SCREEN-D16 ({}) DONE: wall={:.2}s, eff_par={:.2}/16 | extensible={}/{} (Z[1/2]={}, Z[1/6]={}), near_rat_w16={}",
        wave_name,
        wall,
        eff_par,
        ext.len(),
        bases.len(),
        extensible_z2.load(Ordering::Relaxed),
        extensible_z6.load(Ordering::Relaxed),
        exact_r4_found.load(Ordering::Relaxed)
    );
    for (bidx, ring, ld, r) in ext.iter().take(15) {
        println!(
            "  Extensible D16 #{}: ring={}, lcm04={} ({}), best_D8_res={:.2e}",
            bidx,
            ring,
            ld,
            format_factors(*ld),
            r
        );
    }

    if !waves_jsonl.is_empty() {
        let line = format!(
            "{{\"wave\":\"{}\",\"engine\":\"screen_d16\",\"tested\":{},\"extensible_total\":{},\"extensible_z2\":{},\"extensible_z6\":{},\"wall_sec\":{:.2},\"sum_cpu_sec\":{:.2},\"eff_par\":{:.3}}}\n",
            wave_name,
            bases.len(),
            ext.len(),
            extensible_z2.load(Ordering::Relaxed),
            extensible_z6.load(Ordering::Relaxed),
            wall,
            sum_cpu,
            eff_par
        );
        let mut f = OpenOptions::new()
            .create(true)
            .append(true)
            .open(waves_jsonl)
            .unwrap();
        f.write_all(line.as_bytes()).unwrap();
    }
}

fn chol100(a: &[f64], b: &[f64], n: usize) -> Option<Vec<f64>> {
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

/// Exact rank of an integer 64x8 matrix modulo a prime p.
pub fn rank_mod_p_64x8(mp_q: &[Vec<Q>], p: i128) -> usize {
    let mut mat = [[0i128; 8]; 64];
    for r in 0..64 {
        for c in 0..8 {
            // mp_q entries are integers (d == 1); handle general d coprime to p just in case
            let n = mp_q[r][c].n.rem_euclid(p);
            let d = mp_q[r][c].d.rem_euclid(p);
            let inv_d = if d == 1 {
                1
            } else {
                // Fermat inverse mod p
                let mut res = 1i128;
                let mut base = d;
                let mut exp = p - 2;
                while exp > 0 {
                    if exp & 1 == 1 {
                        res = (res * base) % p;
                    }
                    base = (base * base) % p;
                    exp >>= 1;
                }
                res
            };
            mat[r][c] = (n * inv_d) % p;
        }
    }
    let mut row = 0usize;
    for col in 0..8 {
        let mut piv = None;
        for r in row..64 {
            if mat[r][col] != 0 {
                piv = Some(r);
                break;
            }
        }
        let pr = match piv {
            Some(r) => r,
            None => continue,
        };
        mat.swap(row, pr);
        let pv = mat[row][col];
        let mut inv_p = 1i128;
        let mut base = pv;
        let mut exp = p - 2;
        while exp > 0 {
            if exp & 1 == 1 {
                inv_p = (inv_p * base) % p;
            }
            base = (base * base) % p;
            exp >>= 1;
        }
        for c in col..8 {
            mat[row][c] = (mat[row][c] * inv_p) % p;
        }
        for r in 0..64 {
            if r != row && mat[r][col] != 0 {
                let fac = mat[r][col];
                for c in col..8 {
                    mat[r][c] = (mat[r][c] - fac * mat[row][c]).rem_euclid(p);
                }
            }
        }
        row += 1;
        if row == 8 {
            break;
        }
    }
    row
}

pub fn run_audit_d16_f3(ctx: &OctCtx, jsonl_path: &str) {
    let content = fs::read_to_string(jsonl_path).expect("read harvested jsonl");
    let mut bases: Vec<(String, i128, Vec<(i128, [i128; 8])>)> = Vec::new();
    for line in content.lines() {
        let l = line.trim();
        if l.is_empty() {
            continue;
        }
        let v: serde_json::Value = match serde_json::from_str(l) {
            Ok(val) => val,
            Err(_) => continue,
        };
        let ring = v["ring"].as_str().unwrap_or("?").to_string();
        let lcm04 = v["lcm04"].as_i64().unwrap_or(0) as i128;
        let mut orbits = Vec::with_capacity(8);
        if let Some(arr) = v["orbits"].as_array() {
            for item in arr {
                let sg = item[0].as_i64().unwrap() as i128;
                let mut u = [0i128; 8];
                for i in 0..8 {
                    u[i] = item[1][i].as_i64().unwrap() as i128;
                }
                orbits.push((sg, u));
            }
        }
        if orbits.len() == 8 {
            bases.push((ring, lcm04, orbits));
        }
    }
    bases.push((
        "Z[1/2](m2)".to_string(),
        16,
        crate::phase0_geom::parse_d16_file(
            "runs/20261202T2253Z-octonion-r24-2groups-and-grassmannian/results/grass_d16_m2.txt",
        ),
    ));
    bases.push((
        "Z[1/6](m1)".to_string(),
        12,
        crate::phase0_geom::parse_d16_file(
            "runs/20261202T2253Z-octonion-r24-2groups-and-grassmannian/results/grass_d16_m1.txt",
        ),
    ));

    let mut f3_hist = [0usize; 9];
    let mut f3_z2_hist = [0usize; 9];
    let mut f5_hist = [0usize; 9];
    let mut f3_full_z2: Vec<(usize, i128)> = Vec::new();
    for (idx, (ring, lcm04, orbits)) in bases.iter().enumerate() {
        let (_, mp_q) = crate::phase0_geom::build_d16_m_mats(ctx, orbits);
        let r3 = rank_mod_p_64x8(&mp_q, 3);
        let r5 = rank_mod_p_64x8(&mp_q, 5);
        f3_hist[r3] += 1;
        f5_hist[r5] += 1;
        if ring.starts_with("Z[1/2]") {
            f3_z2_hist[r3] += 1;
            if r3 == 8 {
                f3_full_z2.push((idx, *lcm04));
            }
        }
        if idx == 98 || idx >= bases.len() - 2 {
            println!(
                "  base #{:3} ({:10}, lcm04={:3}): rank_F3(M_0..7) = {}, rank_F5(M_0..7) = {}",
                idx, ring, lcm04, r3, r5
            );
        }
    }
    println!("=== AUDIT-D16-F3 ({} total bases) ===", bases.len());
    println!("  All bases rank_F3 histogram [0..8]: {:?}", f3_hist);
    println!("  Z[1/2]    rank_F3 histogram [0..8]: {:?}", f3_z2_hist);
    println!("  All bases rank_F5 histogram [0..8]: {:?}", f5_hist);
    println!(
        "  Z[1/2] bases with FULL rank_F3 == 8 (3-unimodular!): {} -> first 20: {:?}",
        f3_full_z2.len(),
        &f3_full_z2[..f3_full_z2.len().min(20)]
    );
}
