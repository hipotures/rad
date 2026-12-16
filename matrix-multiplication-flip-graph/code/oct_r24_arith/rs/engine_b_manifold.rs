use crate::*;
use rayon::prelude::*;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Mutex;
use std::time::Instant;

/// Engine B: Deep 15D M_89 Manifold Lattice-Snapping & Height Descent.
///
/// Works directly on the 288-variable <M_{e1}>-equivariant 12-orbit stratum (M_89):
///   x = [u_0..11 (96), v_0..11 (96), w_0..11 (96)]  (288 f64 vars)
///   F(x) = 0  (256 independent equivariant octonion tensor equations)
///
/// Every step projects the gradient of an arithmetic-attraction potential Phi_target(x)
/// onto the exact tangent space ker(J(x)) via 256x256 Cholesky of (J J^T + eps I),
/// followed by projected Newton-LM correction keeping res_linf < 1e-13.
///
/// Whenever U, V snap close to small integers, attempts exact Q linear solve for W
/// and verifies 512/512 over Q.

const NV: usize = 288;
const NE: usize = 256;

struct EquivCtx {
    // 256 independent (a, b, c) triples for <M_{e1}>-equivariant equations:
    // Taking a in 0..4 (4 values) x b in 0..8 x c in 0..8 = 256 equations!
    // Wait: let's verify! L1 maps {0,1}->{1,0}, {2,3}->{3,2}, {4,5}->{5,4}, {6,7}->{7,6}!
    // So taking a in {0, 2, 4, 6} (4 values) x b in 0..8 x c in 0..8 = 256 equations
    // gives an EXACT 1-to-1 set of orbit representatives for the 512 equations!
    a_idx: [usize; 4],
    t_target: [f64; NE],
    l1_perm: [usize; 8],
    l1_sgn: [f64; 8],
    r1_perm: [usize; 8],
    r1_sgn: [f64; 8],
    b1_sgn: [f64; 8],
}

impl EquivCtx {
    fn new(ctx: &OctCtx) -> Self {
        let a_idx = [0, 2, 4, 6];
        let mut t_target = [0.0f64; NE];
        for (ai, &a) in a_idx.iter().enumerate() {
            for b in 0..8 {
                for c in 0..8 {
                    t_target[ai * 64 + b * 8 + c] = ctx.tf[a][b][c].n as f64;
                }
            }
        }
        let mut l1_perm = [0usize; 8];
        let mut l1_sgn = [0.0f64; 8];
        let mut r1_perm = [0usize; 8];
        let mut r1_sgn = [0.0f64; 8];
        let mut b1_sgn = [0.0f64; 8];
        for i in 0..8 {
            for j in 0..8 {
                if ctx.l1[i][j].n != 0 {
                    l1_perm[i] = j;
                    l1_sgn[i] = ctx.l1[i][j].n as f64;
                }
                if ctx.r1[i][j].n != 0 {
                    r1_perm[i] = j;
                    r1_sgn[i] = ctx.r1[i][j].n as f64;
                }
            }
            b1_sgn[i] = ctx.b1[i][i].n as f64;
        }
        EquivCtx {
            a_idx,
            t_target,
            l1_perm,
            l1_sgn,
            r1_perm,
            r1_sgn,
            b1_sgn,
        }
    }

    #[inline]
    fn eval_res(&self, x: &[f64; NV], res: &mut [f64; NE]) {
        for e in 0..NE {
            res[e] = -self.t_target[e];
        }
        for k in 0..12 {
            let u = &x[8 * k..8 * k + 8];
            let v = &x[96 + 8 * k..96 + 8 * k + 8];
            let w = &x[192 + 8 * k..192 + 8 * k + 8];
            let mut lu = [0.0f64; 8];
            let mut rv = [0.0f64; 8];
            let mut bw = [0.0f64; 8];
            for i in 0..8 {
                lu[i] = self.l1_sgn[i] * u[self.l1_perm[i]];
                rv[i] = self.r1_sgn[i] * v[self.r1_perm[i]];
                bw[i] = self.b1_sgn[i] * w[i];
            }
            for (ai, &a) in self.a_idx.iter().enumerate() {
                let ua = u[a];
                let lua = lu[a];
                for b in 0..8 {
                    let uv1 = ua * v[b];
                    let uv2 = lua * rv[b];
                    let base = ai * 64 + b * 8;
                    for c in 0..8 {
                        res[base + c] += uv1 * w[c] + uv2 * bw[c];
                    }
                }
            }
        }
    }

    /// Build 256 x 288 Jacobian J (row-major)
    fn build_jac(&self, x: &[f64; NV], jmat: &mut [f64]) {
        jmat.fill(0.0);
        for k in 0..12 {
            let u = &x[8 * k..8 * k + 8];
            let v = &x[96 + 8 * k..96 + 8 * k + 8];
            let w = &x[192 + 8 * k..192 + 8 * k + 8];
            let mut lu = [0.0f64; 8];
            let mut rv = [0.0f64; 8];
            let mut bw = [0.0f64; 8];
            for i in 0..8 {
                lu[i] = self.l1_sgn[i] * u[self.l1_perm[i]];
                rv[i] = self.r1_sgn[i] * v[self.r1_perm[i]];
                bw[i] = self.b1_sgn[i] * w[i];
            }
            let u_off = 8 * k;
            let v_off = 96 + 8 * k;
            let w_off = 192 + 8 * k;
            for (ai, &a) in self.a_idx.iter().enumerate() {
                let ua = u[a];
                let lua = lu[a];
                let pa = self.l1_perm[a];
                let sa = self.l1_sgn[a];
                for b in 0..8 {
                    let vb = v[b];
                    let rvb = rv[b];
                    let pb = self.r1_perm[b];
                    let sb = self.r1_sgn[b];
                    let uv1 = ua * vb;
                    let uv2 = lua * rvb;
                    let base_e = ai * 64 + b * 8;
                    for c in 0..8 {
                        let row = (base_e + c) * NV;
                        let wc = w[c];
                        let bwc = bw[c];
                        // d/du
                        jmat[row + u_off + a] += vb * wc;
                        jmat[row + u_off + pa] += sa * rvb * bwc;
                        // d/dv
                        jmat[row + v_off + b] += ua * wc;
                        jmat[row + v_off + pb] += sb * lua * bwc;
                        // d/dw
                        jmat[row + w_off + c] += uv1 + uv2 * self.b1_sgn[c];
                    }
                }
            }
        }
    }
}

/// Computes A = J J^T + eps I (256 x 256) and Cholesky-factors A = L L^T.
fn factor_jjt(jmat: &[f64], eps: f64, l: &mut [f64]) -> bool {
    // Compute lower triangle of J J^T into l
    for i in 0..NE {
        let ri = &jmat[i * NV..(i + 1) * NV];
        for j in 0..=i {
            let rj = &jmat[j * NV..(j + 1) * NV];
            let mut s = 0.0f64;
            for k in 0..NV {
                s += ri[k] * rj[k];
            }
            l[i * NE + j] = s;
        }
        l[i * NE + i] += eps;
    }
    // In-place Cholesky on lower triangle of l
    for i in 0..NE {
        for j in 0..=i {
            let mut sum = l[i * NE + j];
            for k in 0..j {
                sum -= l[i * NE + k] * l[j * NE + k];
            }
            if i == j {
                if sum <= 1e-22 {
                    return false;
                }
                l[i * NE + j] = sum.sqrt();
            } else {
                l[i * NE + j] = sum / l[j * NE + j];
            }
        }
    }
    true
}

fn chol_solve_256(l: &[f64], b: &[f64; NE], x: &mut [f64; NE]) {
    let mut y = [0.0f64; NE];
    for i in 0..NE {
        let mut s = b[i];
        let row = i * NE;
        for k in 0..i {
            s -= l[row + k] * y[k];
        }
        y[i] = s / l[row + i];
    }
    for i in (0..NE).rev() {
        let mut s = y[i];
        for k in (i + 1)..NE {
            s -= l[k * NE + i] * x[k];
        }
        x[i] = s / l[i * NE + i];
    }
}

/// Project vector g onto ker(J): d = g - J^T (J J^T + eps I)^{-1} (J g)
fn project_kernel(jmat: &[f64], l: &[f64], g: &[f64; NV], out: &mut [f64; NV]) {
    let mut jg = [0.0f64; NE];
    for i in 0..NE {
        let row = &jmat[i * NV..(i + 1) * NV];
        let mut s = 0.0;
        for k in 0..NV {
            s += row[k] * g[k];
        }
        jg[i] = s;
    }
    let mut y = [0.0f64; NE];
    chol_solve_256(l, &jg, &mut y);
    *out = *g;
    for i in 0..NE {
        let yi = y[i];
        let row = &jmat[i * NV..(i + 1) * NV];
        for k in 0..NV {
            out[k] -= row[k] * yi;
        }
    }
}

/// Newton-LM projection back onto F(x) = 0 using J^T (J J^T + lam I)^{-1} r
fn newton_correct(
    ec: &EquivCtx,
    x: &mut [f64; NV],
    jmat: &mut [f64],
    l: &mut [f64],
    max_iters: usize,
) -> f64 {
    let mut res = [0.0f64; NE];
    ec.eval_res(x, &mut res);
    let mut r_inf = res.iter().map(|v| v.abs()).fold(0.0f64, f64::max);
    let mut lam = 1e-10f64;
    for _ in 0..max_iters {
        if r_inf < 1e-13 {
            break;
        }
        ec.build_jac(x, jmat);
        if !factor_jjt(jmat, lam, l) {
            lam = (lam * 100.0).min(1e-2);
            continue;
        }
        let mut y = [0.0f64; NE];
        chol_solve_256(l, &res, &mut y);
        let mut x_new = *x;
        for i in 0..NE {
            let yi = y[i];
            let row = &jmat[i * NV..(i + 1) * NV];
            for k in 0..NV {
                x_new[k] -= row[k] * yi;
            }
        }
        let mut res_new = [0.0f64; NE];
        ec.eval_res(&x_new, &mut res_new);
        let r_new = res_new.iter().map(|v| v.abs()).fold(0.0f64, f64::max);
        if r_new < r_inf {
            *x = x_new;
            res = res_new;
            r_inf = r_new;
            lam = (lam * 0.1).max(1e-13);
        } else {
            lam = (lam * 10.0).min(1e-1);
        }
    }
    r_inf
}

/// Compute smooth arithmetic-attraction potential Phi(x) and its gradient g(x).
/// When `amplify_unsnapped` is true, boosts weight 4x on coordinates still > 0.08 from lattice!
fn eval_potential(x: &[f64; NV], scale_w: f64, bound: f64, amplify_unsnapped: bool, grad: &mut [f64; NV]) -> f64 {
    let pi = std::f64::consts::PI;
    let mut phi = 0.0f64;
    // U and V: attract to integers (scale = 1.0)
    for i in 0..192 {
        let xi = x[i];
        let err = (xi - xi.round()).abs();
        let wt = if amplify_unsnapped && err > 0.08 { 4.0 } else { 1.0 };
        let s = (pi * xi).sin();
        let c = (pi * xi).cos();
        phi += wt * s * s;
        grad[i] = wt * 2.0 * pi * s * c;
        let ax = xi.abs();
        if ax > bound {
            let d = ax - bound;
            phi += 2.0 * d * d;
            grad[i] += 4.0 * d * xi.signum();
        }
        phi += 0.002 * (xi * xi + 1e-4).sqrt();
        grad[i] += 0.002 * xi / (xi * xi + 1e-4).sqrt();
    }
    // W: attract to 1/scale_w multiples
    for i in 192..288 {
        let xi = x[i];
        let arg = pi * scale_w * xi;
        let s = arg.sin();
        let c = arg.cos();
        phi += 1.5 * s * s;
        grad[i] = 3.0 * pi * scale_w * s * c;
        let ax = xi.abs();
        if ax > 4.0 {
            let d = ax - 4.0;
            phi += 2.0 * d * d;
            grad[i] += 4.0 * d * xi.signum();
        }
    }
    phi
}

/// Count how many U,V coordinates are within tol of an integer and W within tol of 1/scale_w
fn snapped_stats(x: &[f64; NV], scale_w: f64, tol: f64) -> (usize, usize, f64) {
    let mut uv_snap = 0usize;
    let mut w_snap = 0usize;
    let mut max_uv_err = 0.0f64;
    for i in 0..192 {
        let e = (x[i] - x[i].round()).abs();
        if e < tol {
            uv_snap += 1;
        }
        if e > max_uv_err {
            max_uv_err = e;
        }
    }
    for i in 192..288 {
        let e = (x[i] * scale_w - (x[i] * scale_w).round()).abs() / scale_w;
        if e < tol {
            w_snap += 1;
        }
    }
    (uv_snap, w_snap, max_uv_err)
}

/// Attempt exact rational snap: round U, V to nearest integers, solve for W EXACTLY over Q,
/// and verify 512/512!
fn try_exact_snap(ctx: &OctCtx, x: &[f64; NV]) -> Option<(Scheme, SchemeStats)> {
    let mut u12 = [[Q::ZERO; 8]; 12];
    let mut v12 = [[Q::ZERO; 8]; 12];
    for k in 0..12 {
        let mut any_u = false;
        let mut any_v = false;
        for i in 0..8 {
            let ui = x[8 * k + i].round() as i128;
            let vi = x[96 + 8 * k + i].round() as i128;
            if ui != 0 {
                any_u = true;
            }
            if vi != 0 {
                any_v = true;
            }
            u12[k][i] = Q::from_i(ui);
            v12[k][i] = Q::from_i(vi);
        }
        if !any_u || !any_v {
            return None;
        }
        // Reduce u12[k] and v12[k] to primitive integers
        let (up, _) = clear_vec8(&u12[k])?;
        let (vp, _) = clear_vec8(&v12[k])?;
        for i in 0..8 {
            u12[k][i] = Q::from_i(up[i]);
            v12[k][i] = Q::from_i(vp[i]);
        }
    }

    // Build M_minus and M_plus (64 x 12) over Q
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

    // Solve all 8 slices exactly over Q!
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

    // Assemble 24 terms and verify 512/512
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

/// Build an exact M_89 starting point from baseline octonion_r24_z30_balanced or from a grass_d16 + LM D8 hit.
fn build_seed_pool(ctx: &OctCtx, ec: &EquivCtx, seed_base: u64) -> Vec<[f64; NV]> {
    let mut seeds = Vec::new();

    // Seed 0: our Wave-3 record octonion_r24_d8_Z1_6_D48 (Z[1/6], D=48, max_abs=8, nnz=354)
    if let Ok(txt) = fs::read_to_string(
        "runs/20261216-octonion-r24-m89-deep-campaign/results/octonion_r24_d8_Z1_6_D48.txt",
    ) {
        if let Ok(sc) = Scheme::parse_text(&txt) {
            let mut x = [0.0f64; NV];
            for k in 0..12 {
                for i in 0..8 {
                    x[8 * k + i] = (sc.u[k][i].n as f64) / (sc.u[k][i].d as f64);
                    x[96 + 8 * k + i] = (sc.v[k][i].n as f64) / (sc.v[k][i].d as f64);
                    x[192 + 8 * k + i] = (sc.w[k][i].n as f64) / (sc.w[k][i].d as f64);
                }
            }
            for _ in 0..24 {
                seeds.push(x);
            }
        }
    }

    // Seed 1: baseline octonion_r24_z30 (primitive U, V)
    if let Some(b) = construct_m89(
        ctx,
        Q::from_i(3),
        Q::new(2, 3).unwrap(),
        Q::new(1, 2).unwrap(),
        1,
        12,
        false,
    ) {
        let mut x = [0.0f64; NV];
        for k in 0..12 {
            for i in 0..8 {
                x[8 * k + i] = b.scheme.u[k][i].n as f64;
                x[96 + 8 * k + i] = b.scheme.v[k][i].n as f64;
                x[192 + 8 * k + i] = (b.scheme.w[k][i].n as f64) / (b.scheme.w[k][i].d as f64);
            }
        }
        seeds.push(x);
    }

    // Seed 1..N: exact LM completions of grass_d16_m2 (Z[1/2]) and grass_d16_m1 (Z[1/6])
    for (pi, path) in [
        "runs/20261202T2253Z-octonion-r24-2groups-and-grassmannian/results/grass_d16_m2.txt",
        "runs/20261202T2253Z-octonion-r24-2groups-and-grassmannian/results/grass_d16_m1.txt",
    ]
    .iter()
    .enumerate()
    {
        let orbits = crate::phase0_geom::parse_d16_file(path);
        let (mm_q, mp_q) = crate::phase0_geom::build_d16_m_mats(ctx, &orbits);
        // Solve W16[:, 0..4]
        let mut w16_04 = [[0.0f64; 5]; 8];
        for sl in 0..5 {
            let mut rhs = Vec::with_capacity(64);
            for i in 0..8 {
                for j in 0..8 {
                    rhs.push(ctx.tf[i][j][sl]);
                }
            }
            let sol = solve_exact(if sl < 2 { &mm_q } else { &mp_q }, &rhs).unwrap();
            for k in 0..8 {
                w16_04[k][sl] = (sol[k].n as f64) / (sol[k].d as f64);
            }
        }
        let mut u16_f = [[0.0f64; 8]; 8];
        let mut v16_f = [[0.0f64; 8]; 8];
        for k in 0..8 {
            let mut uq = [Q::ZERO; 8];
            for i in 0..8 {
                uq[i] = Q::from_i(orbits[k].1[i]);
                u16_f[k][i] = orbits[k].1[i] as f64;
            }
            let j4u = mv8(&ctx.j4, &uq).unwrap();
            for i in 0..8 {
                v16_f[k][i] = (j4u[i].n * orbits[k].0) as f64;
            }
        }
        // Generate exact full-288 LM completions from each grass_d16 using 256 starts
        let pool = rayon::ThreadPoolBuilder::new().num_threads(16).build().unwrap();
        let found: Vec<[f64; NV]> = pool.install(|| {
            (0..256usize)
                .into_par_iter()
                .filter_map(|idx| {
                    let mut rng = crate::moduli::Rng64(seed_base + (pi as u64) * 5000 + idx as u64 * 17 + 3);
                    let mut x = [0.0f64; NV];
                    for k in 0..8 {
                        for i in 0..8 {
                            x[8 * k + i] = u16_f[k][i];
                            x[96 + 8 * k + i] = v16_f[k][i];
                        }
                        for sl in 0..5 {
                            x[192 + 8 * k + sl] = w16_04[k][sl];
                        }
                        for sl in 5..8 {
                            x[192 + 8 * k + sl] = (rng.next_f64() - 0.5) * 0.5;
                        }
                    }
                    for k in 8..12 {
                        for i in 0..8 {
                            x[8 * k + i] = (rng.next_f64() - 0.5) * 1.5;
                            x[96 + 8 * k + i] = (rng.next_f64() - 0.5) * 1.5;
                        }
                        for sl in 5..8 {
                            x[192 + 8 * k + sl] = (rng.next_f64() - 0.5) * 0.8;
                        }
                    }
                    let mut jmat = vec![0.0f64; NE * NV];
                    let mut l = vec![0.0f64; NE * NE];
                    let r = newton_correct(ec, &mut x, &mut jmat, &mut l, 80);
                    if r < 1e-12 {
                        Some(x)
                    } else {
                        None
                    }
                })
                .collect()
        });
        seeds.extend(found.into_iter().take(24));
    }
    seeds
}

#[derive(Clone, Debug)]
pub struct EngineBConfig {
    pub wave_name: String,
    pub target_ring: u32, // 2 -> Z[1/2], 6 -> Z[1/6], 10 -> Z[1/10]
    pub num_trajs: usize,
    pub steps_per_traj: usize,
    pub seed_base: u64,
    pub time_limit_sec: f64,
    pub out_dir: String,
    pub waves_jsonl: String,
}

pub fn run_engine_b_wave(ctx: &OctCtx, cfg: &EngineBConfig) {
    let ec = EquivCtx::new(ctx);
    let seed_pool = build_seed_pool(ctx, &ec, cfg.seed_base);
    println!(
        "=== ENGINE B ({}): target=Z[1/{}], {} trajs x {} steps, {} base manifold seeds, time_limit={:.0}s ===",
        cfg.wave_name,
        cfg.target_ring,
        cfg.num_trajs,
        cfg.steps_per_traj,
        seed_pool.len(),
        cfg.time_limit_sec
    );

    let scales: Vec<f64> = match cfg.target_ring {
        2 => vec![4.0, 8.0, 16.0, 32.0, 64.0],
        6 => vec![12.0, 24.0, 36.0, 48.0, 72.0, 144.0],
        10 => vec![20.0, 40.0, 80.0, 100.0, 200.0],
        _ => vec![16.0, 32.0, 48.0, 60.0],
    };

    let pool = rayon::ThreadPoolBuilder::new()
        .num_threads(16)
        .build()
        .unwrap();

    let t_wall0 = Instant::now();
    let stop_flag = AtomicBool::new(false);
    let done_trajs = AtomicUsize::new(0);
    let exact_snaps = AtomicUsize::new(0);
    let better_hits = AtomicUsize::new(0);
    let cpu_acc = Mutex::new(0.0f64);
    let best_snap_uv = AtomicUsize::new(0);
    let best_snap_tot = AtomicUsize::new(0);
    let best_winner: Mutex<Option<(Scheme, SchemeStats)>> = Mutex::new(None);

    // Current record to beat: Z[1/6], D=48, max_abs=8, nnz=354
    let base_key = ((3usize, 6i128), 48i128, 8i128, 354usize);

    pool.install(|| {
        (0..cfg.num_trajs).into_par_iter().for_each(|tid| {
            if stop_flag.load(Ordering::Relaxed) {
                return;
            }
            if t_wall0.elapsed().as_secs_f64() >= cfg.time_limit_sec {
                stop_flag.store(true, Ordering::Relaxed);
                return;
            }
            let c0 = thread_cpu_sec();
            let mut rng = crate::moduli::Rng64(cfg.seed_base + (tid as u64) * 9973 + 13);
            let mut x = seed_pool[tid % seed_pool.len()];
            let scale_w = scales[tid % scales.len()];

            let mut jmat = vec![0.0f64; NE * NV];
            let mut l = vec![0.0f64; NE * NE];
            let mut g = [0.0f64; NV];
            let mut d = [0.0f64; NV];

            // Random tangent-space kick along the 15D moduli space to diversify!
            ec.build_jac(&x, &mut jmat);
            if factor_jjt(&jmat, 1e-11, &mut l) {
                for i in 0..NV {
                    g[i] = (rng.next_f64() - 0.5) * 2.0;
                }
                project_kernel(&jmat, &l, &g, &mut d);
                let dn: f64 = d.iter().map(|v| v * v).sum::<f64>().sqrt().max(1e-12);
                let kick = 0.05 + 0.6 * rng.next_f64();
                for i in 0..NV {
                    x[i] += (kick / dn) * d[i];
                }
                let r = newton_correct(&ec, &mut x, &mut jmat, &mut l, 15);
                if r > 1e-10 {
                    // Revert to clean seed if kick left manifold
                    x = seed_pool[tid % seed_pool.len()];
                }
            }

            let mut lr = 0.04f64;
            let mut best_local_uv = 0usize;
            let mut best_local_tot = 0usize;
            let mut amp = false;
            let mut cur_phi = eval_potential(&x, scale_w, 12.0, amp, &mut g);

            for step in 0..cfg.steps_per_traj {
                if step % 32 == 0 && t_wall0.elapsed().as_secs_f64() >= cfg.time_limit_sec {
                    stop_flag.store(true, Ordering::Relaxed);
                    break;
                }
                ec.build_jac(&x, &mut jmat);
                if !factor_jjt(&jmat, 1e-11, &mut l) {
                    break;
                }
                project_kernel(&jmat, &l, &g, &mut d);
                let dn: f64 = d.iter().map(|v| v * v).sum::<f64>().sqrt();
                if dn < 1e-10 {
                    break;
                }

                // Backtracking line search along tangent + Newton projection
                let mut accepted = false;
                let mut step_sz = lr.min(0.5 / dn.max(1.0));
                for _bt in 0..5 {
                    let mut x_try = x;
                    for i in 0..NV {
                        x_try[i] -= step_sz * d[i];
                    }
                    let r = newton_correct(&ec, &mut x_try, &mut jmat, &mut l, 6);
                    if r < 1e-12 {
                        let mut g_try = [0.0f64; NV];
                        let phi_try = eval_potential(&x_try, scale_w, 12.0, amp, &mut g_try);
                        if phi_try < cur_phi {
                            x = x_try;
                            g = g_try;
                            cur_phi = phi_try;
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

                // Periodic snap check
                if step % 25 == 24 || step + 1 == cfg.steps_per_traj {
                    let (uv_s, w_s, max_uv_e) = snapped_stats(&x, scale_w, 0.08);
                    let tot = uv_s + w_s;
                    if uv_s > best_local_uv {
                        best_local_uv = uv_s;
                    }
                    if tot > best_local_tot {
                        best_local_tot = tot;
                    }
                    if !amp && uv_s >= 162 {
                        amp = true;
                        cur_phi = eval_potential(&x, scale_w, 12.0, amp, &mut g);
                        lr = 0.03;
                    }
                    if uv_s >= 178 {
                        // Save compact near-snap checkpoint for offline algebraic inspection
                        let ns_path = format!("work/oct-cpu/deep-m89/near_snaps_{}.jsonl", cfg.wave_name);
                        if let Ok(mut f) = OpenOptions::new().create(true).append(true).open(&ns_path) {
                            let unsnapped: Vec<String> = (0..192)
                                .filter(|&i| (x[i] - x[i].round()).abs() >= 0.08)
                                .map(|i| format!("{}:{:.6}", i, x[i]))
                                .collect();
                            let _ = writeln!(
                                f,
                                "{{\"tid\":{},\"step\":{},\"scale_w\":{},\"uv_snap\":{},\"tot_snap\":{},\"max_uv_err\":{:.5},\"unsnapped\":{:?}}}",
                                tid, step, scale_w, uv_s, tot, max_uv_e, unsnapped
                            );
                        }
                    }
                    if uv_s >= 186 || max_uv_e < 0.12 {
                        if let Some((sc, st)) = try_exact_snap(ctx, &x) {
                            exact_snaps.fetch_add(1, Ordering::Relaxed);
                            let key = (st.rr, st.lcm_den, st.max_abs, st.nnz);
                            if key < base_key {
                                better_hits.fetch_add(1, Ordering::Relaxed);
                                let mut bw = best_winner.lock().unwrap();
                                let replace = bw.as_ref().map_or(true, |(_, bst)| {
                                    key < (bst.rr, bst.lcm_den, bst.max_abs, bst.nnz)
                                });
                                if replace {
                                    println!(
                                        "  *** NEW RECORD (Engine B, traj {}): ring={}, D={} ({}), max_abs={}, nnz={} ***",
                                        tid, st.ring_name, st.lcm_den, format_factors(st.lcm_den), st.max_abs, st.nnz
                                    );
                                    let out_file = format!(
                                        "{}/results/octonion_r24_{}_D{}.txt",
                                        cfg.out_dir,
                                        st.ring_name.replace('[', "").replace(']', "").replace('/', "_"),
                                        st.lcm_den
                                    );
                                    let txt = sc.format_text(
                                        "octonion_r24_new_record",
                                        &format!("Engine B 15D M_89 manifold snap (wave={}, tid={})", cfg.wave_name, tid),
                                        "<M_e1> (order 2, 12 orbits)",
                                    );
                                    let _ = fs::write(&out_file, txt);
                                    *bw = Some((sc, st));
                                }
                            }
                        }
                    }
                }
            }

            best_snap_uv.fetch_max(best_local_uv, Ordering::Relaxed);
            best_snap_tot.fetch_max(best_local_tot, Ordering::Relaxed);
            done_trajs.fetch_add(1, Ordering::Relaxed);
            let c1 = thread_cpu_sec();
            *cpu_acc.lock().unwrap() += c1 - c0;
        });
    });

    let wall = t_wall0.elapsed().as_secs_f64();
    let sum_cpu = *cpu_acc.lock().unwrap();
    let eff_par = if wall > 0.0 { sum_cpu / wall } else { 0.0 };
    let n_done = done_trajs.load(Ordering::Relaxed);
    let n_snaps = exact_snaps.load(Ordering::Relaxed);
    let n_better = better_hits.load(Ordering::Relaxed);
    let max_uv_s = best_snap_uv.load(Ordering::Relaxed);
    let max_tot_s = best_snap_tot.load(Ordering::Relaxed);

    println!(
        "Engine B ({}) DONE: trajs={}/{}, wall={:.2}s, sum_cpu={:.2}s, eff_par={:.2}/16, max_uv_snap={}/192, max_tot_snap={}/288, exact_snaps={}, better_hits={}",
        cfg.wave_name, n_done, cfg.num_trajs, wall, sum_cpu, eff_par, max_uv_s, max_tot_s, n_snaps, n_better
    );

    let line = format!(
        "{{\"wave\":\"{}\",\"engine\":\"B_manifold_snap\",\"target\":\"Z[1/{}]\",\"trajs_done\":{},\"steps_per_traj\":{},\"wall_sec\":{:.2},\"sum_cpu_sec\":{:.2},\"eff_par\":{:.3},\"max_uv_snap\":{},\"max_tot_snap\":{},\"exact_snaps\":{},\"better_hits\":{}}}\n",
        cfg.wave_name, cfg.target_ring, n_done, cfg.steps_per_traj, wall, sum_cpu, eff_par, max_uv_s, max_tot_s, n_snaps, n_better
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
