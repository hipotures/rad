use crate::*;
use rayon::prelude::*;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Mutex;
use std::time::Instant;

const NV: usize = 100;
const NE: usize = 192;

fn chol_factor_100(a: &[f64], l: &mut [f64]) -> bool {
    for i in 0..NV {
        for j in 0..=i {
            let mut sum = a[i * NV + j];
            for k in 0..j {
                sum -= l[i * NV + k] * l[j * NV + k];
            }
            if i == j {
                if sum <= 1e-22 {
                    return false;
                }
                l[i * NV + j] = sum.sqrt();
            } else {
                l[i * NV + j] = sum / l[j * NV + j];
            }
        }
    }
    true
}

fn chol_solve_100(l: &[f64], b: &[f64; NV], x: &mut [f64; NV]) {
    let mut y = [0.0f64; NV];
    for i in 0..NV {
        let mut s = b[i];
        let row = i * NV;
        for k in 0..i {
            s -= l[row + k] * y[k];
        }
        y[i] = s / l[row + i];
    }
    for i in (0..NV).rev() {
        let mut s = y[i];
        for k in (i + 1)..NV {
            s -= l[k * NV + i] * x[k];
        }
        x[i] = s / l[i * NV + i];
    }
}

struct D8Ctx {
    mp: [[f64; 64]; 8],
    t567: [[f64; 64]; 3],
    l1_p: [usize; 8],
    l1_s: [f64; 8],
    r1_p: [usize; 8],
    r1_s: [f64; 8],
}

impl D8Ctx {
    fn eval_res(&self, x: &[f64; NV], res: &mut [f64; NE]) {
        for s in 0..3 {
            for p in 0..64 {
                let mut val = -self.t567[s][p];
                for k in 0..8 {
                    val += self.mp[k][p] * x[8 * s + k];
                }
                res[64 * s + p] = val;
            }
        }
        for k in 0..4 {
            let u = &x[24 + 8 * k..24 + 8 * (k + 1)];
            let v = &x[56 + 8 * k..56 + 8 * (k + 1)];
            let mut lu = [0.0f64; 8];
            let mut rv = [0.0f64; 8];
            for i in 0..8 {
                lu[i] = self.l1_s[i] * u[self.l1_p[i]];
                rv[i] = self.r1_s[i] * v[self.r1_p[i]];
            }
            let wk = &x[88 + 3 * k..88 + 3 * (k + 1)];
            for i in 0..8 {
                for j in 0..8 {
                    let m_ij = u[i] * v[j] + lu[i] * rv[j];
                    let p = 8 * i + j;
                    res[p] += m_ij * wk[0];
                    res[64 + p] += m_ij * wk[1];
                    res[128 + p] += m_ij * wk[2];
                }
            }
        }
    }

    fn build_jac(&self, x: &[f64; NV], jmat: &mut [f64]) {
        jmat.fill(0.0);
        for s in 0..3 {
            for p in 0..64 {
                let row = (64 * s + p) * NV;
                for k in 0..8 {
                    jmat[row + 8 * s + k] = self.mp[k][p];
                }
            }
        }
        for k in 0..4 {
            let u = &x[24 + 8 * k..24 + 8 * (k + 1)];
            let v = &x[56 + 8 * k..56 + 8 * (k + 1)];
            let mut lu = [0.0f64; 8];
            let mut rv = [0.0f64; 8];
            for i in 0..8 {
                lu[i] = self.l1_s[i] * u[self.l1_p[i]];
                rv[i] = self.r1_s[i] * v[self.r1_p[i]];
            }
            let wk = &x[88 + 3 * k..88 + 3 * (k + 1)];
            for i in 0..8 {
                let pi = self.l1_p[i];
                let si = self.l1_s[i];
                for j in 0..8 {
                    let pj = self.r1_p[j];
                    let sj = self.r1_s[j];
                    let p = 8 * i + j;
                    let m_ij = u[i] * v[j] + lu[i] * rv[j];
                    for s in 0..3 {
                        let row = (64 * s + p) * NV;
                        let ws = wk[s];
                        jmat[row + 88 + 3 * k + s] = m_ij;
                        jmat[row + 24 + 8 * k + i] += ws * v[j];
                        jmat[row + 24 + 8 * k + pi] += ws * si * rv[j];
                        jmat[row + 56 + 8 * k + j] += ws * u[i];
                        jmat[row + 56 + 8 * k + pj] += ws * lu[i] * sj;
                    }
                }
            }
        }
    }

    fn build_jtj_jtr(&self, jmat: &[f64], res: &[f64; NE], a: &mut [f64], g: &mut [f64; NV]) {
        a.fill(0.0);
        *g = [0.0; NV];
        for e in 0..NE {
            let row = &jmat[e * NV..(e + 1) * NV];
            let re = res[e];
            for i in 0..NV {
                let ji = row[i];
                if ji != 0.0 {
                    g[i] -= ji * re;
                    let arow = i * NV;
                    for j in i..NV {
                        let jj = row[j];
                        if jj != 0.0 {
                            a[arow + j] += ji * jj;
                        }
                    }
                }
            }
        }
        for i in 0..NV {
            for j in 0..i {
                a[i * NV + j] = a[j * NV + i];
            }
        }
    }

    fn lm_solve(&self, x: &mut [f64; NV], max_iters: usize, init_lam: f64) -> f64 {
        let mut res = [0.0f64; NE];
        self.eval_res(x, &mut res);
        let mut err2: f64 = res.iter().map(|v| v * v).sum();
        let mut lam = init_lam;
        let mut jmat = vec![0.0f64; NE * NV];
        let mut a = vec![0.0f64; NV * NV];
        let mut l = vec![0.0f64; NV * NV];
        let mut g = [0.0f64; NV];
        let mut dx = [0.0f64; NV];
        for _ in 0..max_iters {
            if err2 < 1e-26 {
                break;
            }
            self.build_jac(x, &mut jmat);
            self.build_jtj_jtr(&jmat, &res, &mut a, &mut g);
            for i in 0..NV {
                a[i * NV + i] += lam;
            }
            if chol_factor_100(&a, &mut l) {
                chol_solve_100(&l, &g, &mut dx);
                let mut xn = *x;
                for i in 0..NV {
                    xn[i] += dx[i];
                }
                let mut rn = [0.0f64; NE];
                self.eval_res(&xn, &mut rn);
                let e2n: f64 = rn.iter().map(|v| v * v).sum();
                if e2n < err2 {
                    *x = xn;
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
        err2.sqrt()
    }
}

fn eval_d8_potential(x: &[f64; NV], scale_w: f64, amp: bool, grad: &mut [f64; NV]) -> f64 {
    let pi = std::f64::consts::PI;
    let mut phi = 0.0f64;
    // 0..24: w16_567 (attract to 1/scale_w)
    for i in 0..24 {
        let xi = x[i];
        let arg = pi * scale_w * xi;
        let s = arg.sin();
        let c = arg.cos();
        phi += 1.5 * s * s;
        grad[i] = 3.0 * pi * scale_w * s * c;
    }
    // 24..88: u_d8 and v_d8 (attract to small integers)
    for i in 24..88 {
        let xi = x[i];
        let err = (xi - xi.round()).abs();
        let wt = if amp && err > 0.08 { 4.0 } else { 1.0 };
        let s = (pi * xi).sin();
        let c = (pi * xi).cos();
        phi += wt * s * s;
        grad[i] = wt * 2.0 * pi * s * c;
        let ax = xi.abs();
        if ax > 10.0 {
            let d = ax - 10.0;
            phi += 2.0 * d * d;
            grad[i] += 4.0 * d * xi.signum();
        }
        phi += 0.002 * (xi * xi + 1e-4).sqrt();
        grad[i] += 0.002 * xi / (xi * xi + 1e-4).sqrt();
    }
    // 88..100: w_d8 (attract to 1/scale_w)
    for i in 88..100 {
        let xi = x[i];
        let arg = pi * scale_w * xi;
        let s = arg.sin();
        let c = arg.cos();
        phi += 1.5 * s * s;
        grad[i] = 3.0 * pi * scale_w * s * c;
    }
    phi
}

fn try_exact_d8_snap(
    ctx: &OctCtx,
    d16_orbits: &[(i128, [i128; 8])],
    x: &[f64; NV],
) -> Option<(Scheme, SchemeStats)> {
    let mut u12 = [[Q::ZERO; 8]; 12];
    let mut v12 = [[Q::ZERO; 8]; 12];
    for k in 0..8 {
        for i in 0..8 {
            u12[k][i] = Q::from_i(d16_orbits[k].1[i]);
        }
        let j4u = mv8(&ctx.j4, &u12[k])?;
        for i in 0..8 {
            v12[k][i] = j4u[i].mul(Q::from_i(d16_orbits[k].0))?;
        }
    }
    for k in 0..4 {
        let mut any_u = false;
        let mut any_v = false;
        for i in 0..8 {
            let ui = x[24 + 8 * k + i].round() as i128;
            let vi = x[56 + 8 * k + i].round() as i128;
            if ui != 0 {
                any_u = true;
            }
            if vi != 0 {
                any_v = true;
            }
            u12[8 + k][i] = Q::from_i(ui);
            v12[8 + k][i] = Q::from_i(vi);
        }
        if !any_u || !any_v {
            return None;
        }
        let (up, _) = clear_vec8(&u12[8 + k])?;
        let (vp, _) = clear_vec8(&v12[8 + k])?;
        for i in 0..8 {
            u12[8 + k][i] = Q::from_i(up[i]);
            v12[8 + k][i] = Q::from_i(vp[i]);
        }
    }

    let mut m_minus = vec![vec![Q::ZERO; 12]; 64];
    let mut m_plus = vec![vec![Q::ZERO; 12]; 64];
    for k in 0..12 {
        let lu = mv8(&ctx.l1, &u12[k])?;
        let rv = mv8(&ctx.r1, &v12[k])?;
        for i in 0..8 {
            for j in 0..8 {
                let p1 = u12[k][i].mul(v12[k][j])?;
                let p2 = lu[i].mul(rv[j])?;
                m_minus[8 * i + j][k] = p1.sub(p2)?;
                m_plus[8 * i + j][k] = p1.add(p2)?;
            }
        }
    }
    let mut w12 = [[Q::ZERO; 8]; 12];
    for sl in 0..8 {
        let mut rhs = Vec::with_capacity(64);
        for i in 0..8 {
            for j in 0..8 {
                rhs.push(ctx.tf[i][j][sl]);
            }
        }
        let sol = solve_exact(if sl < 2 { &m_minus } else { &m_plus }, &rhs)?;
        for k in 0..12 {
            w12[k][sl] = sol[k];
        }
    }
    let mut u24 = Vec::with_capacity(24);
    let mut v24 = Vec::with_capacity(24);
    let mut w24 = Vec::with_capacity(24);
    for k in 0..12 {
        u24.push(u12[k]);
        v24.push(v12[k]);
        w24.push(w12[k]);
    }
    for k in 0..12 {
        u24.push(mv8(&ctx.l1, &u12[k])?);
        v24.push(mv8(&ctx.r1, &v12[k])?);
        w24.push(mv8(&ctx.b1, &w12[k])?);
    }
    let sc = Scheme {
        u: u24,
        v: v24,
        w: w24,
    };
    if !verify_scheme_i128(ctx, &sc) {
        return None;
    }
    let bal = balance_diagonal_gauge(&sc);
    if !verify_scheme_i128(ctx, &bal) {
        return None;
    }
    let st = bal.stats()?;
    Some((bal, st))
}

pub fn run_engine_b_d8_wave(
    ctx: &OctCtx,
    jsonl_path: &str,
    wave_name: &str,
    target_ring: u32,
    time_limit_sec: f64,
    seed_base: u64,
    only_z2_bases: bool,
    only_f3_full: bool,
    out_dir: &str,
    waves_jsonl: &str,
) {
    let content = fs::read_to_string(jsonl_path).expect("read harvested jsonl");
    let mut raw_bases: Vec<(usize, String, i128, Vec<(i128, [i128; 8])>)> = Vec::new();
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
            let orig_id = raw_bases.len();
            raw_bases.push((orig_id, ring, lcm04, orbits));
        }
    }
    // Also add grass_d16_m2 and grass_d16_m1
    let id_m2 = raw_bases.len();
    raw_bases.push((
        id_m2,
        "Z[1/2]".to_string(),
        16,
        crate::phase0_geom::parse_d16_file(
            "runs/20261202T2253Z-octonion-r24-2groups-and-grassmannian/results/grass_d16_m2.txt",
        ),
    ));
    let id_m1 = raw_bases.len();
    raw_bases.push((
        id_m1,
        "Z[1/6]".to_string(),
        12,
        crate::phase0_geom::parse_d16_file(
            "runs/20261202T2253Z-octonion-r24-2groups-and-grassmannian/results/grass_d16_m1.txt",
        ),
    ));

    let mut bases: Vec<(usize, String, i128, Vec<(i128, [i128; 8])>)> = Vec::new();
    for (orig_id, ring, lcm04, orbits) in raw_bases {
        if only_z2_bases && !ring.starts_with("Z[1/2]") {
            continue;
        }
        if only_f3_full {
            let (_, mp_q) = crate::phase0_geom::build_d16_m_mats(ctx, &orbits);
            if crate::screen_harvested::rank_mod_p_64x8(&mp_q, 3) < 8 {
                continue;
            }
        }
        bases.push((orig_id, ring, lcm04, orbits));
    }
    assert!(!bases.is_empty(), "No D16 bases left after filtering!");

    let scales: Vec<f64> = match target_ring {
        2 => vec![4.0, 8.0, 16.0, 32.0, 64.0],
        6 => vec![12.0, 24.0, 48.0, 72.0],
        10 => vec![20.0, 40.0, 80.0],
        _ => vec![16.0, 32.0],
    };

    println!(
        "=== ENGINE B-D8 ({}): target=Z[1/{}], {} clean D16 bases (only_z2={}, only_f3_full={}), 100-var 5D D8-manifold snapper, time={:.0}s ===",
        wave_name,
        target_ring,
        bases.len(),
        only_z2_bases,
        only_f3_full,
        time_limit_sec
    );

    let mut l1_p = [0usize; 8];
    let mut l1_s = [0.0f64; 8];
    let mut r1_p = [0usize; 8];
    let mut r1_s = [0.0f64; 8];
    for i in 0..8 {
        for j in 0..8 {
            if ctx.l1[i][j].n != 0 {
                l1_p[i] = j;
                l1_s[i] = ctx.l1[i][j].n as f64;
            }
            if ctx.r1[i][j].n != 0 {
                r1_p[i] = j;
                r1_s[i] = ctx.r1[i][j].n as f64;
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

    // Prebuild D8Ctx for all bases
    let d8_ctxs: Vec<D8Ctx> = bases
        .iter()
        .map(|(_, _, _, orbits)| {
            let (_, mp_q) = crate::phase0_geom::build_d16_m_mats(ctx, orbits);
            let mut mp = [[0.0f64; 64]; 8];
            for k in 0..8 {
                for p in 0..64 {
                    mp[k][p] = (mp_q[p][k].n as f64) / (mp_q[p][k].d as f64);
                }
            }
            D8Ctx {
                mp,
                t567,
                l1_p,
                l1_s,
                r1_p,
                r1_s,
            }
        })
        .collect();

    let pool = rayon::ThreadPoolBuilder::new()
        .num_threads(16)
        .build()
        .unwrap();
    let t0 = Instant::now();
    let stop = AtomicBool::new(false);
    let trajs_done = AtomicUsize::new(0);
    let converged_d8 = AtomicUsize::new(0);
    let max_d8_uv_snap = AtomicUsize::new(0);
    let max_d8_tot_snap = AtomicUsize::new(0);
    let exact_snaps = AtomicUsize::new(0);
    let better_hits = AtomicUsize::new(0);
    let cpu_acc = Mutex::new(0.0f64);
    // Current record to beat: Z[1/6], D=48, max_abs=8, nnz=338
    let best_key = Mutex::new(((3usize, 6i128), 48i128, 8i128, 338usize));

    pool.install(|| {
        (0..16usize).into_par_iter().for_each(|tid| {
            let c0 = thread_cpu_sec();
            let mut rng = crate::moduli::Rng64(seed_base + (tid as u64) * 131071 + 41);
            let mut jmat = vec![0.0f64; NE * NV];
            let mut a = vec![0.0f64; NV * NV];
            let mut l = vec![0.0f64; NV * NV];
            let mut res = [0.0f64; NE];
            let mut g_dummy = [0.0f64; NV];
            let mut grad = [0.0f64; NV];
            let mut dir = [0.0f64; NV];

            let mut iter_count = 0usize;
            while !stop.load(Ordering::Relaxed) {
                if t0.elapsed().as_secs_f64() >= time_limit_sec {
                    stop.store(true, Ordering::Relaxed);
                    break;
                }
                let bidx = (tid + iter_count * 16) % bases.len();
                let scale_w = scales[(tid + iter_count) % scales.len()];
                iter_count += 1;

                let dctx = &d8_ctxs[bidx];
                let mut x = [0.0f64; NV];
                for i in 0..NV {
                    x[i] = (rng.next_f64() - 0.5) * 1.6;
                }
                let r0 = dctx.lm_solve(&mut x, 110, 1e-2);
                trajs_done.fetch_add(1, Ordering::Relaxed);
                if r0 > 1e-11 {
                    continue;
                }
                converged_d8.fetch_add(1, Ordering::Relaxed);

                // Now descend Phi along the 5D D8 tangent space via Tikhonov-filtered kernel projection!
                let mut amp = false;
                let mut cur_phi = eval_d8_potential(&x, scale_w, amp, &mut grad);
                let mut lr = 0.05f64;
                for step in 0..220 {
                    if step % 32 == 0 && t0.elapsed().as_secs_f64() >= time_limit_sec {
                        stop.store(true, Ordering::Relaxed);
                        break;
                    }
                    dctx.eval_res(&x, &mut res);
                    dctx.build_jac(&x, &mut jmat);
                    dctx.build_jtj_jtr(&jmat, &res, &mut a, &mut g_dummy);
                    let eps = 1e-8;
                    for i in 0..NV {
                        a[i * NV + i] += eps;
                    }
                    if !chol_factor_100(&a, &mut l) {
                        break;
                    }
                    // dir = eps * (J^T J + eps I)^{-1} grad  ≈  Proj_{ker(J)}(grad)
                    chol_solve_100(&l, &grad, &mut dir);
                    for i in 0..NV {
                        dir[i] *= eps;
                    }
                    let dn: f64 = dir.iter().map(|v| v * v).sum::<f64>().sqrt();
                    if dn < 1e-10 {
                        break;
                    }
                    let mut accepted = false;
                    let mut step_sz = lr.min(0.4 / dn.max(1.0));
                    for _bt in 0..4 {
                        let mut xt = x;
                        for i in 0..NV {
                            xt[i] -= step_sz * dir[i];
                        }
                        let rt = dctx.lm_solve(&mut xt, 8, 1e-9);
                        if rt < 1e-11 {
                            let mut gt = [0.0f64; NV];
                            let pt = eval_d8_potential(&xt, scale_w, amp, &mut gt);
                            if pt < cur_phi {
                                x = xt;
                                grad = gt;
                                cur_phi = pt;
                                lr = (lr * 1.15).min(0.25);
                                accepted = true;
                                break;
                            }
                        }
                        step_sz *= 0.4;
                    }
                    if !accepted {
                        lr *= 0.5;
                        if lr < 1e-6 {
                            break;
                        }
                    }
                    if step % 20 == 19 || step == 219 {
                        let mut uv_s = 0usize;
                        let mut w_s = 0usize;
                        for i in 24..88 {
                            if (x[i] - x[i].round()).abs() < 0.08 {
                                uv_s += 1;
                            }
                        }
                        for i in (0..24).chain(88..100) {
                            if (x[i] * scale_w - (x[i] * scale_w).round()).abs() / scale_w < 0.08 {
                                w_s += 1;
                            }
                        }
                        max_d8_uv_snap.fetch_max(uv_s, Ordering::Relaxed);
                        max_d8_tot_snap.fetch_max(uv_s + w_s, Ordering::Relaxed);
                        if !amp && uv_s >= 50 {
                            amp = true;
                            cur_phi = eval_d8_potential(&x, scale_w, amp, &mut grad);
                        }
                        if uv_s >= 58 {
                            if let Some((sc, st)) = try_exact_d8_snap(ctx, &bases[bidx].3, &x) {
                                exact_snaps.fetch_add(1, Ordering::Relaxed);
                                let key = (st.rr, st.lcm_den, st.max_abs, st.nnz);
                                if st.lcm_den <= 4096 {
                                    println!(
                                        "  [EXACT_SNAP] base #{} ({}): ring={}, D={} ({}), max_abs={}, nnz={}",
                                        bases[bidx].0, bases[bidx].1, st.ring_name, st.lcm_den, format_factors(st.lcm_den), st.max_abs, st.nnz
                                    );
                                }
                                let mut bk = best_key.lock().unwrap();
                                if key < *bk {
                                    *bk = key;
                                    better_hits.fetch_add(1, Ordering::Relaxed);
                                    println!(
                                        "  *** NEW RECORD (Engine B-D8, base #{} {}): ring={}, D={} ({}), max_abs={}, nnz={} ***",
                                        bases[bidx].0, bases[bidx].1, st.ring_name, st.lcm_den, format_factors(st.lcm_den), st.max_abs, st.nnz
                                    );
                                    let out_file = format!(
                                        "{}/results/octonion_r24_d8_{}_D{}.txt",
                                        out_dir,
                                        st.ring_name.replace('[', "").replace(']', "").replace('/', "_"),
                                        st.lcm_den
                                    );
                                    let txt = sc.format_text(
                                        "octonion_r24_d8_record",
                                        &format!("Engine B-D8 5D manifold snap on base #{} (wave={})", bases[bidx].0, wave_name),
                                        "<M_e1> (order 2, 12 orbits)",
                                    );
                                    let _ = fs::write(&out_file, txt);
                                }
                            }
                        }
                    }
                }
            }
            let c1 = thread_cpu_sec();
            *cpu_acc.lock().unwrap() += c1 - c0;
        });
    });

    let wall = t0.elapsed().as_secs_f64();
    let sum_cpu = *cpu_acc.lock().unwrap();
    let eff_par = if wall > 0.0 { sum_cpu / wall } else { 0.0 };
    let n_tr = trajs_done.load(Ordering::Relaxed);
    let n_cv = converged_d8.load(Ordering::Relaxed);
    let m_uv = max_d8_uv_snap.load(Ordering::Relaxed);
    let m_tot = max_d8_tot_snap.load(Ordering::Relaxed);
    let n_ex = exact_snaps.load(Ordering::Relaxed);
    let n_bt = better_hits.load(Ordering::Relaxed);

    println!(
        "Engine B-D8 ({}) DONE: wall={:.2}s, sum_cpu={:.2}s, eff_par={:.2}/16 | starts={}, converged_D8={}, max_d8_uv_snap={}/64 (total_uv={}/192), max_d8_tot_snap={}/100, exact_snaps={}, better_hits={}",
        wave_name, wall, sum_cpu, eff_par, n_tr, n_cv, m_uv, 128 + m_uv, m_tot, n_ex, n_bt
    );

    if !waves_jsonl.is_empty() {
        let line = format!(
            "{{\"wave\":\"{}\",\"engine\":\"B_d8_submanifold\",\"target\":\"Z[1/{}]\",\"d16_bases\":{},\"starts\":{},\"converged_d8\":{},\"wall_sec\":{:.2},\"sum_cpu_sec\":{:.2},\"eff_par\":{:.3},\"max_d8_uv_snap\":{},\"max_total_uv_snap\":{},\"max_d8_tot_snap\":{},\"exact_snaps\":{},\"better_hits\":{}}}\n",
            wave_name, target_ring, bases.len(), n_tr, n_cv, wall, sum_cpu, eff_par, m_uv, 128 + m_uv, m_tot, n_ex, n_bt
        );
        let mut f = OpenOptions::new()
            .create(true)
            .append(true)
            .open(waves_jsonl)
            .unwrap();
        f.write_all(line.as_bytes()).unwrap();
    }
}
