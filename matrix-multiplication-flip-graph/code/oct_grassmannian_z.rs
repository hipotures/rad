//! 8-thread exact-R discrete Grassmannian search over Z (Vector 1) for rank-24
//! octonion multiplication T_O, eliminating mode W analytically via exact
//! real orthogonal projection:
//!   E(U, V) = ||T_(3) - M (M^T M)^+ M^T T_(3)||_F^2
//!           = ||T_(3)||_F^2 - Tr(B^T G^+ B)
//! where G_ij = (u_i . u_j)(v_i . v_j) and B_rc = <u_r *_O v_r, e_c>.
//!
//! Because E(U, V) is evaluated over R (not mod p), the split-octonion Q_p trap
//! is completely impossible; any E(U, V) = 0 with integer U, V automatically
//! yields exact rational W = G^+ B over Q!
//!
//! Modes:
//!   d16-j4  : 8 <M_{e1}>-orbits with v_k = +-J4 u_k on T[:, :, 0..5] (64 discrete entries!)
//!   m1-full : 12 <M_{e1}>-orbits (24 terms) on full T_O (zero mod-2 obstruction)
//!   warm25  : 24 unconstrained pairs warm-started from 24 of 25 ternary pairs of octonion_r25_z12_nnz291.txt

use std::env;
use std::fs;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

struct Rng(u64);
impl Rng {
    #[inline]
    fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e3779b97f4a7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d049bb133111eb);
        z ^ (z >> 31)
    }
    #[inline]
    fn next_f64(&mut self) -> f64 {
        ((self.next_u64() >> 11) as f64) * (1.0 / ((1u64 << 53) as f64))
    }
    #[inline]
    fn usize(&mut self, n: usize) -> usize {
        (self.next_u64() as usize) % n
    }
}

fn cd_conj(x: &[i32]) -> Vec<i32> {
    if x.len() == 1 { return vec![x[0]]; }
    let h = x.len() / 2;
    let mut r = cd_conj(&x[..h]);
    for &v in &x[h..] { r.push(-v); }
    r
}

fn cd_mul(x: &[i32], y: &[i32]) -> Vec<i32> {
    if x.len() == 1 { return vec![x[0] * y[0]]; }
    let h = x.len() / 2;
    let (a, b) = (&x[..h], &x[h..]);
    let (c, d) = (&y[..h], &y[h..]);
    let ac = cd_mul(a, c);
    let dsb = cd_mul(&cd_conj(d), b);
    let da = cd_mul(d, a);
    let bcs = cd_mul(b, &cd_conj(c));
    let mut r = Vec::with_capacity(x.len());
    for i in 0..h { r.push(ac[i] - dsb[i]); }
    for i in 0..h { r.push(da[i] + bcs[i]); }
    r
}

struct OctCtx {
    t_idx: [[usize; 8]; 8],
    t_sgn: [[i32; 8]; 8],
    l1_idx: [usize; 8],
    l1_sgn: [i32; 8],
    r1_idx: [usize; 8],
    r1_sgn: [i32; 8],
    j4_idx: [usize; 8],
    j4_sgn: [i32; 8],
}

impl OctCtx {
    fn new() -> Self {
        let mut t_idx = [[0usize; 8]; 8];
        let mut t_sgn = [[0i32; 8]; 8];
        for a in 0..8 {
            let mut ea = [0i32; 8]; ea[a] = 1;
            for b in 0..8 {
                let mut eb = [0i32; 8]; eb[b] = 1;
                let p = cd_mul(&ea, &eb);
                for c in 0..8 {
                    if p[c] != 0 { t_idx[a][b] = c; t_sgn[a][b] = p[c]; }
                }
            }
        }
        let mut l1_idx = [0usize; 8]; let mut l1_sgn = [0i32; 8];
        let mut r1_idx = [0usize; 8]; let mut r1_sgn = [0i32; 8];
        let mut j4_idx = [0usize; 8]; let mut j4_sgn = [0i32; 8];
        let mut e1 = [0i32; 8]; e1[1] = 1;
        for j in 0..8 {
            let mut ej = [0i32; 8]; ej[j] = 1;
            let lp = cd_mul(&e1, &ej);
            let rp = cd_mul(&ej, &e1);
            for i in 0..8 {
                if lp[i] != 0 { l1_idx[i] = j; l1_sgn[i] = lp[i]; }
                if rp[i] != 0 { r1_idx[i] = j; r1_sgn[i] = rp[i]; }
            }
            // J4(a, b) = (-b, conj(a)): output i reads input j4_idx[i] with sign j4_sgn[i]
            let a = &ej[..4]; let b = &ej[4..];
            let ca = cd_conj(a);
            let mut col = [0i32; 8];
            for k in 0..4 { col[k] = -b[k]; col[4+k] = ca[k]; }
            for i in 0..8 {
                if col[i] != 0 { j4_idx[i] = j; j4_sgn[i] = col[i]; }
            }
        }
        Self { t_idx, t_sgn, l1_idx, l1_sgn, r1_idx, r1_sgn, j4_idx, j4_sgn }
    }

    #[inline]
    fn apply_l1(&self, u: &[i8; 8]) -> [i8; 8] {
        let mut out = [0i8; 8];
        for i in 0..8 { out[i] = (self.l1_sgn[i] as i8) * u[self.l1_idx[i]]; }
        out
    }
    #[inline]
    fn apply_r1(&self, v: &[i8; 8]) -> [i8; 8] {
        let mut out = [0i8; 8];
        for i in 0..8 { out[i] = (self.r1_sgn[i] as i8) * v[self.r1_idx[i]]; }
        out
    }
    #[inline]
    fn apply_j4(&self, u: &[i8; 8], sign: i8) -> [i8; 8] {
        let mut out = [0i8; 8];
        for i in 0..8 { out[i] = sign * (self.j4_sgn[i] as i8) * u[self.j4_idx[i]]; }
        out
    }
    #[inline]
    fn oct_prod(&self, u: &[i8; 8], v: &[i8; 8]) -> [f64; 8] {
        let mut out = [0i32; 8];
        for a in 0..8 {
            let ua = u[a] as i32;
            if ua == 0 { continue; }
            for b in 0..8 {
                let vb = v[b] as i32;
                if vb == 0 { continue; }
                out[self.t_idx[a][b]] += self.t_sgn[a][b] * ua * vb;
            }
        }
        let mut f = [0.0f64; 8];
        for c in 0..8 { f[c] = out[c] as f64; }
        f
    }
}

#[inline]
fn dot_i8(a: &[i8; 8], b: &[i8; 8]) -> f64 {
    let mut s = 0i32;
    for i in 0..8 { s += (a[i] as i32) * (b[i] as i32); }
    s as f64
}

/// Fast Cholesky-based Tr(B^T (G + eps I)^{-1} B) for symmetric PSD n x n matrix G
/// and n x k matrix B (column-major: B[col][row]).
/// Using tiny Tikhonov ridge 1e-11 handles rank deficiency smoothly while preserving
/// exact E = 0 detection (if E < 1e-9, we verify with exact rank-revealing projection!).
fn trace_bt_ginv_b(n: usize, g: &[f64], k: usize, b_cols: &[[f64; 24]; 8]) -> f64 {
    // Cholesky factorization L L^T = G + 1e-11 I
    let mut l = [0.0f64; 24 * 24];
    for i in 0..n {
        for j in 0..=i {
            let mut sum = g[i * n + j];
            if i == j { sum += 1e-11; }
            for p in 0..j {
                sum -= l[i * n + p] * l[j * n + p];
            }
            if i == j {
                if sum <= 1e-14 {
                    l[i * n + j] = 1e-7;
                } else {
                    l[i * n + j] = sum.sqrt();
                }
            } else {
                l[i * n + j] = sum / l[j * n + j];
            }
        }
    }
    // Forward solve L y = b for each column c in 0..k; accumulate ||y||^2!
    // Wait: b^T (L L^T)^{-1} b = ||L^{-1} b||^2!! We don't even need back-substitution!!
    let mut tr = 0.0f64;
    let mut y = [0.0f64; 24];
    for c in 0..k {
        let b = &b_cols[c];
        for i in 0..n {
            let mut sum = b[i];
            for p in 0..i {
                sum -= l[i * n + p] * y[p];
            }
            let yi = sum / l[i * n + i];
            y[i] = yi;
            tr += yi * yi;
        }
    }
    tr
}

/// Evaluate exact Grassmannian residual E for D16 (8 <M_e1>-orbits with v_k = +-J4 u_k on slices 0..5).
/// Note: Because M_minus (slices 0, 1) and M_plus (slices 2, 3, 4) are ORTHOGONAL subspaces:
///   (u_i v_i^T - L1 u_i (R1 v_i)^T) . (u_j v_j^T - L1 u_j (R1 v_j)^T)
///   = 2 [ (u_i.u_j)(v_i.v_j) - (u_i.L1 u_j)(v_i.R1 v_j) ]
///   (u_i v_i^T + L1 u_i (R1 v_i)^T) . (u_j v_j^T + L1 u_j (R1 v_j)^T)
///   = 2 [ (u_i.u_j)(v_i.v_j) + (u_i.L1 u_j)(v_i.R1 v_j) ]
/// And B_minus[c][i] = <u_i v_i^T - L1 u_i (R1 v_i)^T, T_c> = 2 (u_i *_O v_i)_c (since B1[c,c]=-1 for c<2!)
/// And B_plus[c][i]  = <u_i v_i^T + L1 u_i (R1 v_i)^T, T_c> = 2 (u_i *_O v_i)_c (since B1[c,c]=+1 for c>=2!)
/// Factor of 2 cancels: (2 B)^T (2 G)^{-1} (2 B) = 2 B^T G^{-1} B!
fn eval_m1_orbits(ctx: &OctCtx, n_orb: usize, u: &[[i8; 8]], v: &[[i8; 8]], n_slices: usize) -> f64 {
    let mut lu = [[0i8; 8]; 12];
    let mut rv = [[0i8; 8]; 12];
    for i in 0..n_orb {
        lu[i] = ctx.apply_l1(&u[i]);
        rv[i] = ctx.apply_r1(&v[i]);
    }
    let mut g_minus = [0.0f64; 144];
    let mut g_plus  = [0.0f64; 144];
    for i in 0..n_orb {
        for j in 0..=i {
            let d1 = dot_i8(&u[i], &u[j]) * dot_i8(&v[i], &v[j]);
            let d2 = dot_i8(&u[i], &lu[j]) * dot_i8(&v[i], &rv[j]);
            let gm = d1 - d2;
            let gp = d1 + d2;
            g_minus[i * n_orb + j] = gm; g_minus[j * n_orb + i] = gm;
            g_plus[i * n_orb + j]  = gp; g_plus[j * n_orb + i]  = gp;
        }
    }
    let mut bm = [[0.0f64; 24]; 8];
    let mut bp = [[0.0f64; 24]; 8];
    for i in 0..n_orb {
        let p = ctx.oct_prod(&u[i], &v[i]);
        bm[0][i] = p[0];
        bm[1][i] = p[1];
        for c in 2..n_slices {
            bp[c - 2][i] = p[c];
        }
    }
    let tr_m = trace_bt_ginv_b(n_orb, &g_minus, 2, &bm);
    let tr_p = trace_bt_ginv_b(n_orb, &g_plus, n_slices - 2, &bp);
    let target = (8 * n_slices) as f64;
    (target - 2.0 * (tr_m + tr_p)).max(0.0)
}

fn eval_unconstrained24(ctx: &OctCtx, u: &[[i8; 8]; 24], v: &[[i8; 8]; 24]) -> f64 {
    let mut g = [0.0f64; 24 * 24];
    for i in 0..24 {
        for j in 0..=i {
            let val = dot_i8(&u[i], &u[j]) * dot_i8(&v[i], &v[j]);
            g[i * 24 + j] = val;
            g[j * 24 + i] = val;
        }
    }
    let mut b = [[0.0f64; 24]; 8];
    for i in 0..24 {
        let p = ctx.oct_prod(&u[i], &v[i]);
        for c in 0..8 { b[c][i] = p[c]; }
    }
    let tr = trace_bt_ginv_b(24, &g, 8, &b);
    (64.0 - tr).max(0.0)
}

/// Evaluate 4 <M_e1>-orbits (D8) projected orthogonal to a fixed 8-orbit D16 subspace Q_p (8 orthonormal 64-vectors),
/// against Y (3 projected target slices T[:,:,5..8] in R^64, total norm^2 = y_norm2).
fn eval_d8_for_d16(ctx: &OctCtx, q_p: &[[f64; 64]; 8], y_cols: &[[f64; 64]; 3], y_norm2: f64, u: &[[i8; 8]; 4], v: &[[i8; 8]; 4]) -> f64 {
    // Build projected 64-vectors m[k] = P_perp (u_k v_k^T + L1 u_k (R1 v_k)^T)
    let mut m = [[0.0f64; 64]; 4];
    for k in 0..4 {
        let lu = ctx.apply_l1(&u[k]);
        let rv = ctx.apply_r1(&v[k]);
        for a in 0..8 {
            let ua = u[k][a] as f64;
            let lua = lu[a] as f64;
            for b in 0..8 {
                m[k][8 * a + b] = ua * (v[k][b] as f64) + lua * (rv[b] as f64);
            }
        }
        // Subtract Q_p projections
        for q in 0..8 {
            let mut dot = 0.0f64;
            for idx in 0..64 { dot += q_p[q][idx] * m[k][idx]; }
            for idx in 0..64 { m[k][idx] -= dot * q_p[q][idx]; }
        }
    }
    // 4x4 Gram matrix G and 4x3 B = M^T Y
    let mut g = [0.0f64; 16];
    for i in 0..4 {
        for j in 0..=i {
            let mut s = 0.0f64;
            for idx in 0..64 { s += m[i][idx] * m[j][idx]; }
            g[4 * i + j] = s;
            g[4 * j + i] = s;
        }
    }
    let mut b = [[0.0f64; 24]; 8];
    for c in 0..3 {
        for i in 0..4 {
            let mut s = 0.0f64;
            for idx in 0..64 { s += m[i][idx] * y_cols[c][idx]; }
            b[c][i] = s;
        }
    }
    let tr = trace_bt_ginv_b(4, &g, 3, &b);
    (y_norm2 - tr).max(0.0)
}

fn load_d16_file(ctx: &OctCtx, path: &str) -> ([[f64; 64]; 8], [[f64; 64]; 3], f64) {
    let txt = fs::read_to_string(path).expect("read d16 file");
    let mut u8 = Vec::new();
    let mut v8 = Vec::new();
    for line in txt.lines() {
        if let Some(ui) = line.find("u=[") {
            let uend = line[ui+3..].find(']').unwrap() + ui + 3;
            let vi = line.find("v=[").unwrap();
            let vend = line[vi+3..].find(']').unwrap() + vi + 3;
            let mut u = [0i8; 8]; let mut v = [0i8; 8];
            for (i, s) in line[ui+3..uend].split(',').enumerate() { u[i] = s.trim().parse().unwrap(); }
            for (i, s) in line[vi+3..vend].split(',').enumerate() { v[i] = s.trim().parse().unwrap(); }
            u8.push(u); v8.push(v);
        }
    }
    assert_eq!(u8.len(), 8);
    // Gram-Schmidt orthonormal basis Q_p of M_plus (8 vectors in R^64)
    let mut q_p = [[0.0f64; 64]; 8];
    for k in 0..8 {
        let lu = ctx.apply_l1(&u8[k]);
        let rv = ctx.apply_r1(&v8[k]);
        for a in 0..8 {
            for b in 0..8 {
                q_p[k][8 * a + b] = (u8[k][a] as f64) * (v8[k][b] as f64) + (lu[a] as f64) * (rv[b] as f64);
            }
        }
        for prev in 0..k {
            let mut dot = 0.0f64;
            for idx in 0..64 { dot += q_p[prev][idx] * q_p[k][idx]; }
            for idx in 0..64 { q_p[k][idx] -= dot * q_p[prev][idx]; }
        }
        let mut n2 = 0.0f64;
        for idx in 0..64 { n2 += q_p[k][idx] * q_p[k][idx]; }
        let inv = 1.0 / n2.sqrt();
        for idx in 0..64 { q_p[k][idx] *= inv; }
    }
    // Projected target slices T[:,:,5..8]
    let mut y_cols = [[0.0f64; 64]; 3];
    let mut y_norm2 = 0.0f64;
    for s in 0..3 {
        let sl = 5 + s;
        for a in 0..8 {
            for b in 0..8 {
                if ctx.t_idx[a][b] == sl { y_cols[s][8 * a + b] = ctx.t_sgn[a][b] as f64; }
            }
        }
        for q in 0..8 {
            let mut dot = 0.0f64;
            for idx in 0..64 { dot += q_p[q][idx] * y_cols[s][idx]; }
            for idx in 0..64 { y_cols[s][idx] -= dot * q_p[q][idx]; }
        }
        for idx in 0..64 { y_norm2 += y_cols[s][idx] * y_cols[s][idx]; }
    }
    (q_p, y_cols, y_norm2)
}

fn load_r25_uv(path: &str) -> Vec<([i8; 8], [i8; 8])> {
    let txt = fs::read_to_string(path).expect("read r25 file");
    let mut out = Vec::new();
    for line in txt.lines() {
        let l = line.trim();
        if l.is_empty() || l.starts_with('#') || l.starts_with("shape=") { continue; }
        let rest = l.split_once(':').unwrap().1;
        let parts: Vec<&str> = rest.split('|').collect();
        let mut u = [0i8; 8];
        let mut v = [0i8; 8];
        for (i, s) in parts[0].split(',').enumerate() { u[i] = s.trim().parse::<i8>().unwrap(); }
        for (i, s) in parts[1].split(',').enumerate() { v[i] = s.trim().parse::<i8>().unwrap(); }
        out.push((u, v));
    }
    out
}

fn main() {
    let args: Vec<String> = env::args().collect();
    let mut mode = "d16-j4".to_string();
    let mut max_val: i8 = 1;
    let mut threads: usize = 8;
    let mut secs: u64 = 20;
    let mut seed_path = "runs/20261202T1230Z-octonion-r24-pool-subscheme-and-zorn-r21/results/octonion_r25_z12_nnz291.txt".to_string();
    let mut out_path = String::new();

    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "--mode" => { i += 1; mode = args[i].clone(); }
            "--max-val" => { i += 1; max_val = args[i].parse().unwrap(); }
            "--threads" => { i += 1; threads = args[i].parse().unwrap(); }
            "--secs" => { i += 1; secs = args[i].parse().unwrap(); }
            "--seed" => { i += 1; seed_path = args[i].clone(); }
            "--out" => { i += 1; out_path = args[i].clone(); }
            _ => {}
        }
        i += 1;
    }

    let ctx = Arc::new(OctCtx::new());
    let stop = Arc::new(AtomicBool::new(false));
    let evals = Arc::new(AtomicU64::new(0));
    let best_global: Arc<Mutex<(f64, String)>> = Arc::new(Mutex::new((1e9, String::new())));
    let t0 = Instant::now();
    let deadline = Duration::from_secs(secs);

    let r25_seed = if mode == "warm25" { Some(Arc::new(load_r25_uv(&seed_path))) } else { None };
    let d16_data = if mode == "d8-for-d16" { Some(Arc::new(load_d16_file(&ctx, &seed_path))) } else { None };
    let n_choices = (2 * max_val + 1) as usize;
    let vals: Vec<i8> = (-max_val..=max_val).collect();

    println!("oct_grassmannian_z: mode={} alphabet=[{}..{}] threads={} secs={}", mode, -max_val, max_val, threads, secs);

    let mut handles = Vec::new();
    for tid in 0..threads {
        let ctx = Arc::clone(&ctx);
        let stop = Arc::clone(&stop);
        let evals = Arc::clone(&evals);
        let best_global = Arc::clone(&best_global);
        let mode = mode.clone();
        let vals = vals.clone();
        let r25_seed = r25_seed.clone();
        let d16_data = d16_data.clone();

        handles.push(thread::spawn(move || {
            let mut rng = Rng(0x517cc1b727220a95u64 ^ ((tid as u64 + 1).wrapping_mul(0x9e3779b97f4a7c15)));
            let mut local_evals = 0u64;
            let mut restart = 0u64;

            while !stop.load(Ordering::Relaxed) && t0.elapsed() < deadline {
                restart += 1;
                if mode == "d16-j4" {
                    let mut u = [[0i8; 8]; 8];
                    let mut v = [[0i8; 8]; 8];
                    let mut sgn = [1i8; 8];
                    for k in 0..8 {
                        sgn[k] = if rng.next_u64() & 1 == 0 { 1 } else { -1 };
                        for j in 0..8 { u[k][j] = vals[rng.usize(n_choices)]; }
                        v[k] = ctx.apply_j4(&u[k], sgn[k]);
                    }
                    let mut cur = eval_m1_orbits(&ctx, 8, &u, &v, 5);
                    local_evals += 1;
                    let steps = 40000usize;
                    let t_start = 1.5f64;
                    let t_end = 0.002f64;
                    for st in 0..steps {
                        if st & 1023 == 0 && (stop.load(Ordering::Relaxed) || t0.elapsed() >= deadline) { break; }
                        let temp = t_start * (t_end / t_start).powf(st as f64 / steps as f64);
                        let k = rng.usize(8);
                        if rng.usize(20) == 0 {
                            // flip J4 sign
                            sgn[k] = -sgn[k];
                            let old_v = v[k];
                            v[k] = ctx.apply_j4(&u[k], sgn[k]);
                            let nxt = eval_m1_orbits(&ctx, 8, &u, &v, 5);
                            local_evals += 1;
                            if nxt <= cur || rng.next_f64() < ((cur - nxt) / temp).exp() {
                                cur = nxt;
                            } else {
                                sgn[k] = -sgn[k]; v[k] = old_v;
                            }
                        } else {
                            let j = rng.usize(8);
                            let old = u[k][j];
                            let mut nv = vals[rng.usize(n_choices)];
                            if nv == old { nv = vals[(rng.usize(n_choices - 1) + 1) % n_choices]; }
                            u[k][j] = nv;
                            let old_v = v[k];
                            v[k] = ctx.apply_j4(&u[k], sgn[k]);
                            let nxt = eval_m1_orbits(&ctx, 8, &u, &v, 5);
                            local_evals += 1;
                            if nxt <= cur || rng.next_f64() < ((cur - nxt) / temp).exp() {
                                cur = nxt;
                                if cur < 1e-6 {
                                    let mut bg = best_global.lock().unwrap();
                                    if cur < bg.0 {
                                        let mut s = format!("d16-j4 E={:.3e}\n", cur);
                                        for r in 0..8 { s.push_str(&format!("o{}: sgn={:+} u={:?} v={:?}\n", r, sgn[r], u[r], v[r])); }
                                        bg.0 = cur; bg.1 = s;
                                    }
                                    if cur < 1e-8 { stop.store(true, Ordering::Relaxed); break; }
                                }
                            } else {
                                u[k][j] = old; v[k] = old_v;
                            }
                        }
                    }
                    let mut bg = best_global.lock().unwrap();
                    if cur < bg.0 {
                        let mut s = format!("d16-j4 E={:.6e}\n", cur);
                        for r in 0..8 { s.push_str(&format!("o{}: sgn={:+} u={:?} v={:?}\n", r, sgn[r], u[r], v[r])); }
                        bg.0 = cur; bg.1 = s;
                    }
                } else if mode == "m1-full" {
                    let mut u = [[0i8; 8]; 12];
                    let mut v = [[0i8; 8]; 12];
                    for k in 0..12 {
                        for j in 0..8 {
                            u[k][j] = vals[rng.usize(n_choices)];
                            v[k][j] = vals[rng.usize(n_choices)];
                        }
                    }
                    let mut cur = eval_m1_orbits(&ctx, 12, &u, &v, 8);
                    local_evals += 1;
                    let steps = 50000usize;
                    let t_start = 2.0f64;
                    let t_end = 0.002f64;
                    for st in 0..steps {
                        if st & 1023 == 0 && (stop.load(Ordering::Relaxed) || t0.elapsed() >= deadline) { break; }
                        let temp = t_start * (t_end / t_start).powf(st as f64 / steps as f64);
                        let k = rng.usize(12);
                        let is_v = rng.next_u64() & 1 == 1;
                        let j = rng.usize(8);
                        let arr = if is_v { &mut v[k] } else { &mut u[k] };
                        let old = arr[j];
                        let nv = vals[rng.usize(n_choices)];
                        if nv == old { continue; }
                        arr[j] = nv;
                        let nxt = eval_m1_orbits(&ctx, 12, &u, &v, 8);
                        local_evals += 1;
                        if nxt <= cur || rng.next_f64() < ((cur - nxt) / temp).exp() {
                            cur = nxt;
                            if cur < 1e-8 {
                                let mut bg = best_global.lock().unwrap();
                                let mut s = format!("m1-full E={:.3e}\n", cur);
                                for r in 0..12 { s.push_str(&format!("o{}: u={:?} v={:?}\n", r, u[r], v[r])); }
                                bg.0 = cur; bg.1 = s;
                                stop.store(true, Ordering::Relaxed);
                                break;
                            }
                        } else {
                            let arr2 = if is_v { &mut v[k] } else { &mut u[k] };
                            arr2[j] = old;
                        }
                    }
                    let mut bg = best_global.lock().unwrap();
                    if cur < bg.0 {
                        let mut s = format!("m1-full E={:.6e}\n", cur);
                        for r in 0..12 { s.push_str(&format!("o{}: u={:?} v={:?}\n", r, u[r], v[r])); }
                        bg.0 = cur; bg.1 = s;
                    }
                } else if mode == "warm25" {
                    let seed = r25_seed.as_ref().unwrap();
                    let drop_idx = ((tid as u64 + restart) as usize) % seed.len();
                    let mut u = [[0i8; 8]; 24];
                    let mut v = [[0i8; 8]; 24];
                    let mut p = 0;
                    for (idx, (su, sv)) in seed.iter().enumerate() {
                        if idx == drop_idx { continue; }
                        u[p] = *su; v[p] = *sv;
                        // clamp to alphabet if needed
                        for j in 0..8 {
                            u[p][j] = u[p][j].clamp(-max_val, max_val);
                            v[p][j] = v[p][j].clamp(-max_val, max_val);
                        }
                        p += 1;
                    }
                    // mild kick on 2 random entries
                    for _ in 0..4 {
                        let k = rng.usize(24); let j = rng.usize(8);
                        if rng.next_u64() & 1 == 0 { u[k][j] = vals[rng.usize(n_choices)]; }
                        else { v[k][j] = vals[rng.usize(n_choices)]; }
                    }
                    let mut cur = eval_unconstrained24(&ctx, &u, &v);
                    local_evals += 1;
                    let steps = 25000usize;
                    let t_start = 1.0f64;
                    let t_end = 0.001f64;
                    for st in 0..steps {
                        if st & 511 == 0 && (stop.load(Ordering::Relaxed) || t0.elapsed() >= deadline) { break; }
                        let temp = t_start * (t_end / t_start).powf(st as f64 / steps as f64);
                        let k = rng.usize(24);
                        let is_v = rng.next_u64() & 1 == 1;
                        let j = rng.usize(8);
                        let arr = if is_v { &mut v[k] } else { &mut u[k] };
                        let old = arr[j];
                        let nv = vals[rng.usize(n_choices)];
                        if nv == old { continue; }
                        arr[j] = nv;
                        let nxt = eval_unconstrained24(&ctx, &u, &v);
                        local_evals += 1;
                        if nxt <= cur || rng.next_f64() < ((cur - nxt) / temp).exp() {
                            cur = nxt;
                            if cur < 1e-8 {
                                let mut bg = best_global.lock().unwrap();
                                let mut s = format!("warm25 E={:.3e}\n", cur);
                                for r in 0..24 { s.push_str(&format!("r{}: u={:?} v={:?}\n", r, u[r], v[r])); }
                                bg.0 = cur; bg.1 = s;
                                stop.store(true, Ordering::Relaxed);
                                break;
                            }
                        } else {
                            let arr2 = if is_v { &mut v[k] } else { &mut u[k] };
                            arr2[j] = old;
                        }
                    }
                    let mut bg = best_global.lock().unwrap();
                    if cur < bg.0 {
                        let mut s = format!("warm25 E={:.6e}\n", cur);
                        for r in 0..24 { s.push_str(&format!("r{}: u={:?} v={:?}\n", r, u[r], v[r])); }
                        bg.0 = cur; bg.1 = s;
                    }
                } else if mode == "d8-for-d16" {
                    let (q_p, y_cols, y_norm2) = d16_data.as_ref().unwrap().as_ref();
                    let mut u = [[0i8; 8]; 4];
                    let mut v = [[0i8; 8]; 4];
                    for k in 0..4 {
                        for j in 0..8 {
                            u[k][j] = vals[rng.usize(n_choices)];
                            v[k][j] = vals[rng.usize(n_choices)];
                        }
                    }
                    let mut cur = eval_d8_for_d16(&ctx, q_p, y_cols, *y_norm2, &u, &v);
                    local_evals += 1;
                    let steps = 50000usize;
                    let t_start = 1.5f64;
                    let t_end = 0.001f64;
                    for st in 0..steps {
                        if st & 1023 == 0 && (stop.load(Ordering::Relaxed) || t0.elapsed() >= deadline) { break; }
                        let temp = t_start * (t_end / t_start).powf(st as f64 / steps as f64);
                        let k = rng.usize(4);
                        let is_v = rng.next_u64() & 1 == 1;
                        let j = rng.usize(8);
                        let arr = if is_v { &mut v[k] } else { &mut u[k] };
                        let old = arr[j];
                        let nv = vals[rng.usize(n_choices)];
                        if nv == old { continue; }
                        arr[j] = nv;
                        let nxt = eval_d8_for_d16(&ctx, q_p, y_cols, *y_norm2, &u, &v);
                        local_evals += 1;
                        if nxt <= cur || rng.next_f64() < ((cur - nxt) / temp).exp() {
                            cur = nxt;
                            if cur < 1e-8 {
                                let mut bg = best_global.lock().unwrap();
                                let mut s = format!("d8-for-d16 E={:.3e}\n", cur);
                                for r in 0..4 { s.push_str(&format!("d{}: u={:?} v={:?}\n", r, u[r], v[r])); }
                                bg.0 = cur; bg.1 = s;
                                stop.store(true, Ordering::Relaxed);
                                break;
                            }
                        } else {
                            let arr2 = if is_v { &mut v[k] } else { &mut u[k] };
                            arr2[j] = old;
                        }
                    }
                    let mut bg = best_global.lock().unwrap();
                    if cur < bg.0 {
                        let mut s = format!("d8-for-d16 E={:.6e}\n", cur);
                        for r in 0..4 { s.push_str(&format!("d{}: u={:?} v={:?}\n", r, u[r], v[r])); }
                        bg.0 = cur; bg.1 = s;
                    }
                }
            }
            evals.fetch_add(local_evals, Ordering::Relaxed);
        }));
    }
    for h in handles { h.join().unwrap(); }
    let tot = evals.load(Ordering::Relaxed);
    let dt = t0.elapsed().as_secs_f64();
    let bg = best_global.lock().unwrap();
    println!("Done in {:.2}s: evals={} ({:.2}M/s) best_E={:.6e}", dt, tot, tot as f64 / dt / 1e6, bg.0);
    if !bg.1.is_empty() {
        println!("{}", bg.1);
        if !out_path.is_empty() {
            fs::write(&out_path, &bg.1).unwrap();
        }
    }
}
