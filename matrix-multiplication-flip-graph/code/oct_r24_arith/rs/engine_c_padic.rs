use crate::*;
use num_bigint::BigInt;
use num_integer::Integer;
use num_traits::{One, Signed, Zero};
use rayon::prelude::*;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::Mutex;
use std::time::Instant;

#[inline]
fn mp(x: i32, p: i32) -> i32 {
    x.rem_euclid(p)
}

fn inv_mod_p(a: i32, p: i32) -> i32 {
    let a = mp(a, p);
    for x in 1..p {
        if (a * x) % p == 1 {
            return x;
        }
    }
    0
}

/// Fast F_p linear solver for m x n system A x = b (returns None if inconsistent).
fn solve_fp(mut a: Vec<Vec<i32>>, mut b: Vec<i32>, p: i32, inv: &[i32]) -> Option<Vec<i32>> {
    let m = a.len();
    let n = a[0].len();
    let mut pivs = Vec::with_capacity(n);
    let mut r = 0;
    for c in 0..n {
        let mut piv = None;
        for i in r..m {
            if a[i][c] != 0 {
                piv = Some(i);
                break;
            }
        }
        let piv = match piv {
            Some(i) => i,
            None => continue,
        };
        a.swap(r, piv);
        b.swap(r, piv);
        let iv = inv[a[r][c] as usize];
        for j in c..n {
            a[r][j] = (a[r][j] * iv) % p;
        }
        b[r] = (b[r] * iv) % p;
        for i in 0..m {
            if i != r && a[i][c] != 0 {
                let f = a[i][c];
                for j in c..n {
                    a[i][j] = mp(a[i][j] - f * a[r][j], p);
                }
                b[i] = mp(b[i] - f * b[r], p);
            }
        }
        pivs.push(c);
        r += 1;
    }
    for i in r..m {
        if b[i] != 0 {
            return None;
        }
    }
    let mut sol = vec![0i32; n];
    for (row_idx, &col) in pivs.iter().enumerate() {
        sol[col] = b[row_idx];
    }
    Some(sol)
}

/// Exact rational reconstruction from residue r (mod M):
/// Finds (n, d) with d > 0, gcd(|n|, d) = 1, |n|, d <= bound < sqrt(M/2), and n == r * d (mod M).
pub fn rational_reconstruct(r: &BigInt, m: &BigInt) -> Option<(BigInt, BigInt)> {
    let mut r0 = m.clone();
    let mut r1 = r.mod_floor(m);
    let mut t0 = BigInt::zero();
    let mut t1 = BigInt::one();
    let bound = (m / BigInt::from(2)).sqrt();
    while r1 > bound {
        let q = &r0 / &r1;
        let r2 = &r0 - &q * &r1;
        let t2 = &t0 - &q * &t1;
        r0 = r1;
        r1 = r2;
        t0 = t1;
        t1 = t2;
    }
    if t1.is_zero() {
        return None;
    }
    let (mut n, mut d) = (r1, t1);
    if d.is_negative() {
        n = -n;
        d = -d;
    }
    if d <= bound && n.abs() <= bound && n.gcd(&d).is_one() {
        Some((n, d))
    } else {
        None
    }
}

/// Solves A x == b (mod p) returning one solution + nullspace basis (for Hensel lift step).
fn solve_fp_with_nullspace(
    mut a: Vec<Vec<i32>>,
    mut b: Vec<i32>,
    p: i32,
    inv: &[i32],
) -> Option<(Vec<i32>, Vec<Vec<i32>>)> {
    let m = a.len();
    let n = a[0].len();
    let mut pivs = Vec::with_capacity(n);
    let mut r = 0;
    for c in 0..n {
        let mut piv = None;
        for i in r..m {
            if a[i][c] != 0 {
                piv = Some(i);
                break;
            }
        }
        let piv = match piv {
            Some(i) => i,
            None => continue,
        };
        a.swap(r, piv);
        b.swap(r, piv);
        let iv = inv[a[r][c] as usize];
        for j in c..n {
            a[r][j] = (a[r][j] * iv) % p;
        }
        b[r] = (b[r] * iv) % p;
        for i in 0..m {
            if i != r && a[i][c] != 0 {
                let f = a[i][c];
                for j in c..n {
                    a[i][j] = mp(a[i][j] - f * a[r][j], p);
                }
                b[i] = mp(b[i] - f * b[r], p);
            }
        }
        pivs.push(c);
        r += 1;
    }
    for i in r..m {
        if b[i] != 0 {
            return None;
        }
    }
    let mut is_piv = vec![false; n];
    for &c in &pivs {
        is_piv[c] = true;
    }
    let mut sol = vec![0i32; n];
    for (row_idx, &col) in pivs.iter().enumerate() {
        sol[col] = b[row_idx];
    }
    let mut ns = Vec::new();
    for f in 0..n {
        if !is_piv[f] {
            let mut v = vec![0i32; n];
            v[f] = 1;
            for (row_idx, &col) in pivs.iter().enumerate() {
                v[col] = mp(-a[row_idx][f], p);
            }
            ns.push(v);
        }
    }
    Some((sol, ns))
}

#[derive(Clone, Debug)]
pub struct EngineCConfig {
    pub wave_name: String,
    pub prime: i32, // 5 or 3
    pub d16_path: String,
    pub time_limit_sec: f64,
    pub seed_base: u64,
    pub out_dir: String,
    pub waves_jsonl: String,
}

/// Engine C:
/// Good-reduction p-adic solver on a 5-free / 3-free D16 block (e.g. grass_d16_m2 or grass_d16_m1):
/// 1. Solves the 192-eq, 100-var D8 completion system over F_p across 16 cores.
/// 2. Hensel-lifts every F_p solution to Z / p^k Z (k = 20) with tangent-projected kernel steps.
/// 3. Applies exact rational reconstruction and immediately filters against the exact division
///    octonion tensor T_O over Q (512/512) to eliminate the Kneser Q_p split-octonion branch!
pub fn run_engine_c_wave(ctx: &OctCtx, cfg: &EngineCConfig) {
    let p = cfg.prime;
    let orbits = crate::phase0_geom::parse_d16_file(&cfg.d16_path);
    let (mm_q, mp_q) = crate::phase0_geom::build_d16_m_mats(ctx, &orbits);
    let mut inv = vec![0i32; p as usize];
    for x in 1..p {
        inv[x as usize] = inv_mod_p(x, p);
    }

    // Verify D16 is p-free on slices 0..4
    let mut w16_04_q = Vec::new();
    for sl in 0..5 {
        let mut rhs = Vec::with_capacity(64);
        for i in 0..8 {
            for j in 0..8 {
                rhs.push(ctx.tf[i][j][sl]);
            }
        }
        let sol = solve_exact(if sl < 2 { &mm_q } else { &mp_q }, &rhs).unwrap();
        for &x in &sol {
            if x.d % (p as i128) == 0 {
                println!(
                    "Engine C ({}): D16 {} has p={} in slice {} denominator; skipping.",
                    cfg.wave_name, cfg.d16_path, p, sl
                );
                return;
            }
        }
        w16_04_q.push(sol);
    }

    // Precompute M_plus (64 x 8) and T5, T6, T7 in i64 and mod p
    let mut mp_i64 = [[0i64; 8]; 64];
    let mut mp_fp = [[0i32; 8]; 64];
    for r in 0..64 {
        for k in 0..8 {
            mp_i64[r][k] = mp_q[r][k].n as i64;
            mp_fp[r][k] = mp(mp_q[r][k].n as i32, p);
        }
    }
    let mut t567_i64 = [[0i64; 64]; 3];
    let mut t567_fp = [[0i32; 64]; 3];
    for s in 0..3 {
        for i in 0..8 {
            for j in 0..8 {
                t567_i64[s][8 * i + j] = ctx.tf[i][j][5 + s].n as i64;
                t567_fp[s][8 * i + j] = mp(ctx.tf[i][j][5 + s].n as i32, p);
            }
        }
    }
    let mut l1_p = [0usize; 8];
    let mut l1_s = [0i32; 8];
    let mut r1_p = [0usize; 8];
    let mut r1_s = [0i32; 8];
    for i in 0..8 {
        for j in 0..8 {
            if ctx.l1[i][j].n != 0 {
                l1_p[i] = j;
                l1_s[i] = ctx.l1[i][j].n as i32;
            }
            if ctx.r1[i][j].n != 0 {
                r1_p[i] = j;
                r1_s[i] = ctx.r1[i][j].n as i32;
            }
        }
    }

    println!(
        "=== ENGINE C ({}): F_{} D8 good-reduction solver + p-adic Hensel lift on {} (time={:.0}s) ===",
        cfg.wave_name, p, cfg.d16_path, cfg.time_limit_sec
    );

    let pool = rayon::ThreadPoolBuilder::new()
        .num_threads(16)
        .build()
        .unwrap();
    let t0 = Instant::now();
    let stop = AtomicBool::new(false);
    let fp_steps = AtomicU64::new(0);
    let fp_hits = AtomicUsize::new(0);
    let hensel_ok = AtomicUsize::new(0);
    let q_verified = AtomicUsize::new(0);
    let cpu_acc = Mutex::new(0.0f64);
    let best_min_err = AtomicUsize::new(192);

    // For a given (u_d8, v_d8) in F_p^{4x8} x F_p^{4x8}, check if all 3 slices (5, 6, 7)
    // lie in span(M_plus[0..8], M_d8[0..4]) over F_p!
    // Even faster: measure total rank deficit / Hamming error over 192 entries and run walksat/tabu!
    pool.install(|| {
        (0..16usize).into_par_iter().for_each(|tid| {
            let c0 = thread_cpu_sec();
            let mut rng = crate::moduli::Rng64(cfg.seed_base + (tid as u64) * 65537 + 29);
            let mut local_steps = 0u64;

            while !stop.load(Ordering::Relaxed) {
                if t0.elapsed().as_secs_f64() >= cfg.time_limit_sec {
                    stop.store(true, Ordering::Relaxed);
                    break;
                }
                // Random start for 4 D8 orbits (u, v, w_567) + w16_567 over F_p
                let mut u = [[0i32; 8]; 4];
                let mut v = [[0i32; 8]; 4];
                let mut wd = [[0i32; 3]; 4];
                let mut w16 = [[0i32; 3]; 8];
                for k in 0..4 {
                    for i in 0..8 {
                        u[k][i] = rng.next_usize(p as usize) as i32;
                        v[k][i] = rng.next_usize(p as usize) as i32;
                    }
                    for s in 0..3 {
                        wd[k][s] = rng.next_usize(p as usize) as i32;
                    }
                }
                for k in 0..8 {
                    for s in 0..3 {
                        w16[k][s] = rng.next_usize(p as usize) as i32;
                    }
                }

                // Compute 4 D8 matrices M_d8[k][64] over F_p
                let make_md8 = |uk: &[i32; 8], vk: &[i32; 8]| -> [i32; 64] {
                    let mut lu = [0i32; 8];
                    let mut rv = [0i32; 8];
                    for i in 0..8 {
                        lu[i] = mp(l1_s[i] * uk[l1_p[i]], p);
                        rv[i] = mp(r1_s[i] * vk[r1_p[i]], p);
                    }
                    let mut m = [0i32; 64];
                    for i in 0..8 {
                        for j in 0..8 {
                            m[8 * i + j] = mp(uk[i] * vk[j] + lu[i] * rv[j], p);
                        }
                    }
                    m
                };

                let mut md8 = [[0i32; 64]; 4];
                for k in 0..4 {
                    md8[k] = make_md8(&u[k], &v[k]);
                }

                let eval_err = |md8: &[[i32; 64]; 4], wd: &[[i32; 3]; 4], w16: &[[i32; 3]; 8]| -> usize {
                    let mut err = 0usize;
                    for s in 0..3 {
                        for r in 0..64 {
                            let mut val = 0i32;
                            for k in 0..8 {
                                val += mp_fp[r][k] * w16[k][s];
                            }
                            for k in 0..4 {
                                val += md8[k][r] * wd[k][s];
                            }
                            if mp(val, p) != t567_fp[s][r] {
                                err += 1;
                            }
                        }
                    }
                    err
                };

                let mut cur_err = eval_err(&md8, &wd, &w16);
                let mut stale = 0usize;
                for step in 0..800 {
                    local_steps += 1;
                    if cur_err == 0 {
                        break;
                    }
                    if step % 80 == 79 {
                        // Exact linear solve for all 36 w-variables (12 per slice) over F_p!
                        let mut mat = vec![vec![0i32; 12]; 64];
                        for r in 0..64 {
                            for k in 0..8 {
                                mat[r][k] = mp_fp[r][k];
                            }
                            for k in 0..4 {
                                mat[r][8 + k] = md8[k][r];
                            }
                        }
                        let mut all_ok = true;
                        let mut nw16 = [[0i32; 3]; 8];
                        let mut nwd = [[0i32; 3]; 4];
                        for s in 0..3 {
                            if let Some(sol) = solve_fp(mat.clone(), t567_fp[s].to_vec(), p, &inv) {
                                for k in 0..8 {
                                    nw16[k][s] = sol[k];
                                }
                                for k in 0..4 {
                                    nwd[k][s] = sol[8 + k];
                                }
                            } else {
                                all_ok = false;
                                break;
                            }
                        }
                        if all_ok {
                            w16 = nw16;
                            wd = nwd;
                            cur_err = 0;
                            break;
                        }
                    }

                    // Greedy coordinate flip in u, v, wd, or w16
                    let choice = rng.next_usize(100);
                    let mut improved = false;
                    if choice < 32 {
                        let k = choice / 8;
                        let i = choice % 8;
                        let orig = u[k][i];
                        let orig_m = md8[k];
                        let mut best_v = orig;
                        let mut best_e = cur_err;
                        for val in 0..p {
                            if val == orig {
                                continue;
                            }
                            u[k][i] = val;
                            md8[k] = make_md8(&u[k], &v[k]);
                            let e = eval_err(&md8, &wd, &w16);
                            if e < best_e || (e <= best_e + 1 && stale > 15 && rng.next_u64() & 7 == 0) || (e == best_e && rng.next_u64() & 3 == 0) {
                                best_e = e;
                                best_v = val;
                            }
                        }
                        if best_v != orig {
                            u[k][i] = best_v;
                            md8[k] = make_md8(&u[k], &v[k]);
                            improved = best_e < cur_err;
                            cur_err = best_e;
                        } else {
                            u[k][i] = orig;
                            md8[k] = orig_m;
                        }
                    } else if choice < 64 {
                        let idx = choice - 32;
                        let k = idx / 8;
                        let i = idx % 8;
                        let orig = v[k][i];
                        let orig_m = md8[k];
                        let mut best_v = orig;
                        let mut best_e = cur_err;
                        for val in 0..p {
                            if val == orig {
                                continue;
                            }
                            v[k][i] = val;
                            md8[k] = make_md8(&u[k], &v[k]);
                            let e = eval_err(&md8, &wd, &w16);
                            if e < best_e || (e <= best_e + 1 && stale > 15 && rng.next_u64() & 7 == 0) || (e == best_e && rng.next_u64() & 3 == 0) {
                                best_e = e;
                                best_v = val;
                            }
                        }
                        if best_v != orig {
                            v[k][i] = best_v;
                            md8[k] = make_md8(&u[k], &v[k]);
                            improved = best_e < cur_err;
                            cur_err = best_e;
                        } else {
                            v[k][i] = orig;
                            md8[k] = orig_m;
                        }
                    } else if choice < 76 {
                        let idx = choice - 64;
                        let k = idx / 3;
                        let s = idx % 3;
                        let orig = wd[k][s];
                        let mut best_v = orig;
                        let mut best_e = cur_err;
                        for val in 0..p {
                            if val == orig {
                                continue;
                            }
                            wd[k][s] = val;
                            let e = eval_err(&md8, &wd, &w16);
                            if e < best_e {
                                best_e = e;
                                best_v = val;
                            }
                        }
                        wd[k][s] = best_v;
                        improved = best_e < cur_err;
                        cur_err = best_e;
                    } else {
                        let idx = choice - 76;
                        let k = idx / 3;
                        let s = idx % 3;
                        let orig = w16[k][s];
                        let mut best_v = orig;
                        let mut best_e = cur_err;
                        for val in 0..p {
                            if val == orig {
                                continue;
                            }
                            w16[k][s] = val;
                            let e = eval_err(&md8, &wd, &w16);
                            if e < best_e {
                                best_e = e;
                                best_v = val;
                            }
                        }
                        w16[k][s] = best_v;
                        improved = best_e < cur_err;
                        cur_err = best_e;
                    }
                    if improved {
                        stale = 0;
                    } else {
                        stale += 1;
                        if stale > 120 {
                            break;
                        }
                    }
                }

                best_min_err.fetch_min(cur_err, Ordering::Relaxed);
                if cur_err == 0 {
                    fp_hits.fetch_add(1, Ordering::Relaxed);
                    // Attempt p-adic Hensel lift from F_p to Z / p^20 Z!
                    if let Some(lifted) = hensel_lift_d8(
                        p, &inv, &mp_i64, &t567_i64, &l1_p, &l1_s, &r1_p, &r1_s, &u, &v, &wd, &w16,
                        20, &mut rng,
                    ) {
                        hensel_ok.fetch_add(1, Ordering::Relaxed);
                        // Attempt exact rational reconstruction & 512/512 Q verification!
                        if try_verify_lifted(ctx, &orbits, &w16_04_q, &lifted, p, &cfg.out_dir, &cfg.wave_name) {
                            q_verified.fetch_add(1, Ordering::Relaxed);
                        }
                    }
                }
            }
            fp_steps.fetch_add(local_steps, Ordering::Relaxed);
            let c1 = thread_cpu_sec();
            *cpu_acc.lock().unwrap() += c1 - c0;
        });
    });

    let wall = t0.elapsed().as_secs_f64();
    let sum_cpu = *cpu_acc.lock().unwrap();
    let eff_par = if wall > 0.0 { sum_cpu / wall } else { 0.0 };
    let n_steps = fp_steps.load(Ordering::Relaxed);
    let n_fp = fp_hits.load(Ordering::Relaxed);
    let n_hl = hensel_ok.load(Ordering::Relaxed);
    let n_qv = q_verified.load(Ordering::Relaxed);
    let min_e = best_min_err.load(Ordering::Relaxed);

    println!(
        "Engine C ({}, F_{}) DONE: wall={:.2}s, sum_cpu={:.2}s, eff_par={:.2}/16 | fp_steps={}, min_err={}/192, fp_hits={}, hensel_ok={}, Q_verified_512={}",
        cfg.wave_name, p, wall, sum_cpu, eff_par, n_steps, min_e, n_fp, n_hl, n_qv
    );

    let line = format!(
        "{{\"wave\":\"{}\",\"engine\":\"C_padic_lift\",\"prime\":{},\"d16\":\"{}\",\"wall_sec\":{:.2},\"sum_cpu_sec\":{:.2},\"eff_par\":{:.3},\"fp_steps\":{},\"min_fp_err\":{},\"fp_hits\":{},\"hensel_ok\":{},\"q_verified\":{}}}\n",
        cfg.wave_name, p, cfg.d16_path, wall, sum_cpu, eff_par, n_steps, min_e, n_fp, n_hl, n_qv
    );
    if !cfg.waves_jsonl.is_empty() {
        let mut f = OpenOptions::new()
            .create(true)
            .append(true)
            .open(&cfg.waves_jsonl)
            .unwrap();
        f.write_all(line.as_bytes()).unwrap();
    }
}

/// Linear p-adic Hensel lift from mod p to mod p^target_k using BigInt arithmetic.
pub(crate) fn hensel_lift_d8(
    p: i32,
    inv: &[i32],
    mp_i64: &[[i64; 8]; 64],
    t567_i64: &[[i64; 64]; 3],
    l1_p: &[usize; 8],
    l1_s: &[i32; 8],
    r1_p: &[usize; 8],
    r1_s: &[i32; 8],
    u0: &[[i32; 8]; 4],
    v0: &[[i32; 8]; 4],
    wd0: &[[i32; 3]; 4],
    w160: &[[i32; 3]; 8],
    target_k: u32,
    rng: &mut crate::moduli::Rng64,
) -> Option<(Vec<BigInt>, BigInt)> {
    // Pack 100 vars: 0..24 w16, 24..56 u, 56..88 v, 88..100 wd
    let mut x = vec![BigInt::zero(); 100];
    for k in 0..8 {
        for s in 0..3 {
            x[8 * s + k] = BigInt::from(w160[k][s]);
        }
    }
    for k in 0..4 {
        for i in 0..8 {
            x[24 + 8 * k + i] = BigInt::from(u0[k][i]);
            x[56 + 8 * k + i] = BigInt::from(v0[k][i]);
        }
        for s in 0..3 {
            x[88 + 3 * k + s] = BigInt::from(wd0[k][s]);
        }
    }

    // Build Jacobian J mod p (192 x 100) at x0
    let mut j_fp = vec![vec![0i32; 100]; 192];
    for s in 0..3 {
        for r in 0..64 {
            let row = 64 * s + r;
            for k in 0..8 {
                j_fp[row][8 * s + k] = mp(mp_i64[r][k] as i32, p);
            }
        }
    }
    for k in 0..4 {
        let mut lu = [0i32; 8];
        let mut rv = [0i32; 8];
        for i in 0..8 {
            lu[i] = mp(l1_s[i] * u0[k][l1_p[i]], p);
            rv[i] = mp(r1_s[i] * v0[k][r1_p[i]], p);
        }
        for i in 0..8 {
            for j in 0..8 {
                let r = 8 * i + j;
                let m_ij = mp(u0[k][i] * v0[k][j] + lu[i] * rv[j], p);
                for s in 0..3 {
                    let row = 64 * s + r;
                    let ws = wd0[k][s];
                    j_fp[row][88 + 3 * k + s] = m_ij;
                    j_fp[row][24 + 8 * k + i] = mp(j_fp[row][24 + 8 * k + i] + ws * v0[k][j], p);
                    j_fp[row][24 + 8 * k + l1_p[i]] =
                        mp(j_fp[row][24 + 8 * k + l1_p[i]] + ws * l1_s[i] * rv[j], p);
                    j_fp[row][56 + 8 * k + j] = mp(j_fp[row][56 + 8 * k + j] + ws * u0[k][i], p);
                    j_fp[row][56 + 8 * k + r1_p[j]] =
                        mp(j_fp[row][56 + 8 * k + r1_p[j]] + ws * lu[i] * r1_s[j], p);
                }
            }
        }
    }

    let bp = BigInt::from(p);
    let mut mod_pk = bp.clone();
    for _step in 1..target_k {
        let next_mod = &mod_pk * &bp;
        // Evaluate F(x) mod next_mod, divide by mod_pk -> rhs mod p
        let mut rhs = vec![0i32; 192];
        for s in 0..3 {
            for r in 0..64 {
                let mut val = -BigInt::from(t567_i64[s][r]);
                for k in 0..8 {
                    val += BigInt::from(mp_i64[r][k]) * &x[8 * s + k];
                }
                val = val.mod_floor(&next_mod);
                rhs[64 * s + r] = 0; // accumulated below
                let _ = val;
            }
        }
        // Full evaluation of F(x) mod next_mod
        let mut fval = vec![BigInt::zero(); 192];
        for s in 0..3 {
            for r in 0..64 {
                let mut val = -BigInt::from(t567_i64[s][r]);
                for k in 0..8 {
                    val += BigInt::from(mp_i64[r][k]) * &x[8 * s + k];
                }
                fval[64 * s + r] = val;
            }
        }
        for k in 0..4 {
            let mut lu = vec![BigInt::zero(); 8];
            let mut rv = vec![BigInt::zero(); 8];
            for i in 0..8 {
                lu[i] = BigInt::from(l1_s[i]) * &x[24 + 8 * k + l1_p[i]];
                rv[i] = BigInt::from(r1_s[i]) * &x[56 + 8 * k + r1_p[i]];
            }
            for i in 0..8 {
                for j in 0..8 {
                    let m_ij = (&x[24 + 8 * k + i] * &x[56 + 8 * k + j] + &lu[i] * &rv[j])
                        .mod_floor(&next_mod);
                    let r = 8 * i + j;
                    for s in 0..3 {
                        fval[64 * s + r] =
                            (&fval[64 * s + r] + &m_ij * &x[88 + 3 * k + s]).mod_floor(&next_mod);
                    }
                }
            }
        }
        for e in 0..192 {
            let rem = fval[e].mod_floor(&next_mod);
            if !(rem.mod_floor(&mod_pk)).is_zero() {
                return None;
            }
            let qv = (&rem / &mod_pk).mod_floor(&bp);
            let q_i32 = qv.to_string().parse::<i32>().ok()?;
            rhs[e] = mp(-q_i32, p);
        }
        let (mut dx, ns) = solve_fp_with_nullspace(j_fp.clone(), rhs, p, inv)?;
        // Randomize free kernel coordinates slightly to avoid degenerate branches
        for v in &ns {
            let c = rng.next_usize(p as usize) as i32;
            if c != 0 {
                for i in 0..100 {
                    dx[i] = mp(dx[i] + c * v[i], p);
                }
            }
        }
        for i in 0..100 {
            x[i] = (&x[i] + BigInt::from(dx[i]) * &mod_pk).mod_floor(&next_mod);
        }
        mod_pk = next_mod;
    }
    Some((x, mod_pk))
}

fn try_verify_lifted(
    ctx: &OctCtx,
    orbits: &[(i128, [i128; 8])],
    w16_04_q: &[Vec<Q>],
    lifted: &(Vec<BigInt>, BigInt),
    prime: i32,
    out_dir: &str,
    wave_name: &str,
) -> bool {
    let (xv, mod_m) = lifted;
    let mut rec = Vec::with_capacity(100);
    for v in xv {
        let (n, d) = match rational_reconstruct(v, mod_m) {
            Some(nd) => nd,
            None => return false,
        };
        let n128 = match n.to_string().parse::<i128>() {
            Ok(v) => v,
            Err(_) => return false,
        };
        let d128 = match d.to_string().parse::<i128>() {
            Ok(v) => v,
            Err(_) => return false,
        };
        match Q::new(n128, d128) {
            Some(q) => rec.push(q),
            None => return false,
        }
    }

    // Build full 24-term scheme and verify 512/512!
    let mut u12 = Vec::with_capacity(12);
    let mut v12 = Vec::with_capacity(12);
    let mut w12 = Vec::with_capacity(12);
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
        let mut wq = [Q::ZERO; 8];
        for sl in 0..5 {
            wq[sl] = w16_04_q[sl][k];
        }
        for s in 0..3 {
            wq[5 + s] = rec[8 * s + k];
        }
        u12.push(uq);
        v12.push(vq);
        w12.push(wq);
    }
    for k in 0..4 {
        let mut uq = [Q::ZERO; 8];
        let mut vq = [Q::ZERO; 8];
        for i in 0..8 {
            uq[i] = rec[24 + 8 * k + i];
            vq[i] = rec[56 + 8 * k + i];
        }
        let (ui, su) = match clear_vec8(&uq) {
            Some(v) => v,
            None => return false,
        };
        let (vi, sv) = match clear_vec8(&vq) {
            Some(v) => v,
            None => return false,
        };
        let sc = match su.mul(sv) {
            Some(v) => v,
            None => return false,
        };
        let mut up = [Q::ZERO; 8];
        let mut vp = [Q::ZERO; 8];
        for i in 0..8 {
            up[i] = Q::from_i(ui[i]);
            vp[i] = Q::from_i(vi[i]);
        }
        let mut wq = [Q::ZERO; 8];
        for s in 0..3 {
            wq[5 + s] = match rec[88 + 3 * k + s].mul(sc) {
                Some(v) => v,
                None => return false,
            };
        }
        u12.push(up);
        v12.push(vp);
        w12.push(wq);
    }
    let mut u24 = u12.clone();
    let mut v24 = v12.clone();
    let mut w24 = w12.clone();
    for k in 0..12 {
        u24.push(mv8(&ctx.l1, &u12[k]).unwrap());
        v24.push(mv8(&ctx.r1, &v12[k]).unwrap());
        w24.push(mv8(&ctx.b1, &w12[k]).unwrap());
    }
    let sc = Scheme {
        u: u24,
        v: v24,
        w: w24,
    };
    if !verify_scheme_i128(ctx, &sc) {
        return false;
    }
    let bal = balance_diagonal_gauge(&sc);
    let st = match bal.stats() {
        Some(s) => s,
        None => return false,
    };
    println!(
        "  *** ENGINE C EXACT Q-VERIFIED 512/512 LIFT FROM F_{}: ring={}, D={} ({}), max_abs={}, nnz={} ***",
        prime, st.ring_name, st.lcm_den, format_factors(st.lcm_den), st.max_abs, st.nnz
    );
    let out_file = format!(
        "{}/results/octonion_r24_padic_p{}_{}_D{}.txt",
        out_dir,
        prime,
        st.ring_name.replace('[', "").replace(']', "").replace('/', "_"),
        st.lcm_den
    );
    let txt = bal.format_text(
        "octonion_r24_padic_winner",
        &format!("Engine C F_{} p-adic Hensel lift (wave={})", prime, wave_name),
        "<M_e1> (order 2, 12 orbits)",
    );
    let _ = fs::write(&out_file, txt);
    true
}
