//! 8-thread Rust Levenberg-Marquardt explorer for Gold Shot #2:
//!   - S3-equivariant sigma-conjugate-pair descent from O_s(Q(i)) -> R / Q
//!     for (s, p) = (15, 3), (18, 2), (21, 1) (complex rank 21, 22, 23 -> real/Q rank 24)
//!   - S3-equivariant pure-real ansatze with odd-size orbits (Fix3, Fix1; no mod-2 obstruction)
//!   - Unconstrained sigma-equivariant (15, 3), (18, 2), (21, 1) on full 512 Brent eqs.
//!
//! Each conjugate pair z + conj(z) = 2 Re(u (x) v (x) w) is expanded via Gauss's exact
//! 3-term identity:
//!   Re((uR + i uI)(vR + i vI)(wR + i wI))
//!     = uR (x) vR (x) (wR + wI)
//!     - uI (x) vI (x) (wR - wI)
//!     - (uR + uI) (x) (vR + vI) (x) wI
//! which is exact over EVERY ring (so any rational point gives an explicit Q rank-24 scheme!).

use std::env;
use std::fs;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Instant;

// ---------------------------------------------------------------------------
// PRNG
// ---------------------------------------------------------------------------

struct Rng(u64);
impl Rng {
    fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e3779b97f4a7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d049bb133111eb);
        z ^ (z >> 31)
    }
    fn next_f64(&mut self) -> f64 {
        ((self.next_u64() >> 11) as f64) * (1.0 / ((1u64 << 53) as f64))
    }
    fn next_normal(&mut self) -> f64 {
        let u1 = self.next_f64().max(1e-15);
        let u2 = self.next_f64();
        (-2.0 * u1.ln()).sqrt() * (std::f64::consts::TAU * u2).cos()
    }
}

// ---------------------------------------------------------------------------
// Octonion Cayley-Dickson tensor + S3 automorphisms
// ---------------------------------------------------------------------------

fn cd_conj(x: &[i32]) -> Vec<i32> {
    if x.len() == 1 {
        return vec![x[0]];
    }
    let h = x.len() / 2;
    let mut r = cd_conj(&x[..h]);
    for &v in &x[h..] {
        r.push(-v);
    }
    r
}

fn cd_mul(x: &[i32], y: &[i32]) -> Vec<i32> {
    if x.len() == 1 {
        return vec![x[0] * y[0]];
    }
    let h = x.len() / 2;
    let (a, b) = (&x[..h], &x[h..]);
    let (c, d) = (&y[..h], &y[h..]);
    let ac = cd_mul(a, c);
    let dsb = cd_mul(&cd_conj(d), b);
    let da = cd_mul(d, a);
    let bcs = cd_mul(b, &cd_conj(c));
    let mut r = Vec::with_capacity(x.len());
    for i in 0..h {
        r.push(ac[i] - dsb[i]);
    }
    for i in 0..h {
        r.push(da[i] + bcs[i]);
    }
    r
}

fn build_oct_tensor() -> [[[i32; 8]; 8]; 8] {
    let mut t = [[[0i32; 8]; 8]; 8];
    for a in 0..8 {
        let mut ea = [0i32; 8];
        ea[a] = 1;
        for b in 0..8 {
            let mut eb = [0i32; 8];
            eb[b] = 1;
            let p = cd_mul(&ea, &eb);
            for c in 0..8 {
                t[a][b][c] = p[c];
            }
        }
    }
    t
}

const PI3: [usize; 8] = [0, 1, 4, 5, 6, 7, 2, 3];
const S3: [i32; 8] = [1, 1, 1, 1, 1, -1, 1, -1];
const PI2: [usize; 8] = [0, 1, 2, 3, 6, 7, 4, 5];
const S2: [i32; 8] = [1, 1, -1, -1, -1, 1, -1, 1];

fn compose_sp(p1: ([usize; 8], [i32; 8]), p2: ([usize; 8], [i32; 8])) -> ([usize; 8], [i32; 8]) {
    let mut pi = [0usize; 8];
    let mut sg = [0i32; 8];
    for i in 0..8 {
        pi[i] = p1.0[p2.0[i]];
        sg[i] = p2.1[i] * p1.1[p2.0[i]];
    }
    (pi, sg)
}

fn s3_elements() -> [([usize; 8], [i32; 8]); 6] {
    let id = ([0, 1, 2, 3, 4, 5, 6, 7], [1; 8]);
    let p3 = (PI3, S3);
    let p2 = (PI2, S2);
    let p32 = compose_sp(p3, p3);
    [id, p3, p32, p2, compose_sp(p2, p3), compose_sp(p2, p32)]
}

fn apply_sp_to_lin(p: ([usize; 8], [i32; 8]), lin: &[Vec<(usize, f64)>; 8]) -> [Vec<(usize, f64)>; 8] {
    let mut out: [Vec<(usize, f64)>; 8] = std::array::from_fn(|_| Vec::new());
    for i in 0..8 {
        let s = p.1[i] as f64;
        for &(var, c) in &lin[i] {
            out[p.0[i]].push((var, c * s));
        }
    }
    out
}

fn add_lin(a: &[Vec<(usize, f64)>; 8], b: &[Vec<(usize, f64)>; 8], sb: f64) -> [Vec<(usize, f64)>; 8] {
    std::array::from_fn(|i| {
        let mut v = a[i].clone();
        for &(var, c) in &b[i] {
            v.push((var, c * sb));
        }
        v
    })
}

fn scale_lin(a: &[Vec<(usize, f64)>; 8], s: f64) -> [Vec<(usize, f64)>; 8] {
    std::array::from_fn(|i| a[i].iter().map(|&(var, c)| (var, c * s)).collect())
}

// A general rank-1 term whose factor vectors u, v, w are linear combinations of variables x[0..n_vars].
#[derive(Clone)]
struct LinTerm {
    u: [Vec<(usize, f64)>; 8],
    v: [Vec<(usize, f64)>; 8],
    w: [Vec<(usize, f64)>; 8],
}

#[derive(Clone, Copy, Debug)]
enum OrbitKind {
    Fix1,      // 1 real term, 6 vars (Fix(S3))
    Fix2,      // 2 real terms, 12 vars (Fix(P3) pair under P2)
    Fix3,      // 3 real terms, 12 vars (Fix(P2) orbit under P3)
    Orb6,      // 6 real terms, 24 vars (full S3 orbit)
    ConjPair1, // 1 conj pair -> 3 real terms via Gauss, 12 vars (Fix(P3) with P2(z)=conj(z))
    ConjOrb3,  // 3 conj pairs -> 9 real terms via Gauss, 24 vars (P2(z)=conj(z), P3 orbit)
}

#[derive(Clone)]
struct Ansatz {
    _name: String,
    n_vars: usize,
    terms: Vec<LinTerm>, // expanded real rank-1 terms (length 24 for rank 24!)
    eqs: Vec<(usize, usize, usize, f64)>, // (a, b, c, T[a][b][c])
}

fn make_mode_fix1(base: usize) -> [Vec<(usize, f64)>; 8] {
    let mut m: [Vec<(usize, f64)>; 8] = std::array::from_fn(|_| Vec::new());
    m[0].push((base, 1.0));
    m[1].push((base + 1, 1.0));
    m
}

fn make_mode_fix_p3(base: usize) -> [Vec<(usize, f64)>; 8] {
    // e0, e1, e2+e4+e6, e3+e5-e7
    let mut m: [Vec<(usize, f64)>; 8] = std::array::from_fn(|_| Vec::new());
    m[0].push((base, 1.0));
    m[1].push((base + 1, 1.0));
    m[2].push((base + 2, 1.0));
    m[4].push((base + 2, 1.0));
    m[6].push((base + 2, 1.0));
    m[3].push((base + 3, 1.0));
    m[5].push((base + 3, 1.0));
    m[7].push((base + 3, -1.0));
    m
}

fn make_mode_fix_p3_anti_p2(base: usize) -> [Vec<(usize, f64)>; 8] {
    // e2+e4+e6, e3+e5-e7
    let mut m: [Vec<(usize, f64)>; 8] = std::array::from_fn(|_| Vec::new());
    m[2].push((base, 1.0));
    m[4].push((base, 1.0));
    m[6].push((base, 1.0));
    m[3].push((base + 1, 1.0));
    m[5].push((base + 1, 1.0));
    m[7].push((base + 1, -1.0));
    m
}

fn make_mode_fix_p2(base: usize) -> [Vec<(usize, f64)>; 8] {
    // e0, e1, e4-e6, e5+e7
    let mut m: [Vec<(usize, f64)>; 8] = std::array::from_fn(|_| Vec::new());
    m[0].push((base, 1.0));
    m[1].push((base + 1, 1.0));
    m[4].push((base + 2, 1.0));
    m[6].push((base + 2, -1.0));
    m[5].push((base + 3, 1.0));
    m[7].push((base + 3, 1.0));
    m
}

fn make_mode_anti_p2(base: usize) -> [Vec<(usize, f64)>; 8] {
    // e2, e3, e4+e6, e5-e7
    let mut m: [Vec<(usize, f64)>; 8] = std::array::from_fn(|_| Vec::new());
    m[2].push((base, 1.0));
    m[3].push((base + 1, 1.0));
    m[4].push((base + 2, 1.0));
    m[6].push((base + 2, 1.0));
    m[5].push((base + 3, 1.0));
    m[7].push((base + 3, -1.0));
    m
}

fn make_mode_full8(base: usize) -> [Vec<(usize, f64)>; 8] {
    std::array::from_fn(|i| vec![(base + i, 1.0)])
}

/// Push 3 real rank-1 terms equal to Re((uR + i uI)(x)(vR + i vI)(x)(wR + i wI)).
fn push_gauss_pair(
    terms: &mut Vec<LinTerm>,
    ur: &[Vec<(usize, f64)>; 8],
    ui: &[Vec<(usize, f64)>; 8],
    vr: &[Vec<(usize, f64)>; 8],
    vi: &[Vec<(usize, f64)>; 8],
    wr: &[Vec<(usize, f64)>; 8],
    wi: &[Vec<(usize, f64)>; 8],
) {
    // Term 1: uR (x) vR (x) (wR + wI)
    terms.push(LinTerm {
        u: ur.clone(),
        v: vr.clone(),
        w: add_lin(wr, wi, 1.0),
    });
    // Term 2: - uI (x) vI (x) (wR - wI) = uI (x) vI (x) (wI - wR)
    terms.push(LinTerm {
        u: ui.clone(),
        v: vi.clone(),
        w: add_lin(wi, wr, -1.0),
    });
    // Term 3: - (uR + uI) (x) (vR + vI) (x) wI
    terms.push(LinTerm {
        u: add_lin(ur, ui, 1.0),
        v: add_lin(vr, vi, 1.0),
        w: scale_lin(wi, -1.0),
    });
}

fn s3_reduced_eqs(t: &[[[i32; 8]; 8]; 8]) -> Vec<(usize, usize, usize, f64)> {
    let elems = s3_elements();
    let mut seen = [[[false; 8]; 8]; 8];
    let mut eqs = Vec::new();
    for a in 0..8 {
        for b in 0..8 {
            for c in 0..8 {
                if seen[a][b][c] {
                    continue;
                }
                let mut anti = false;
                for (pi, sg) in elems {
                    let (aa, bb, cc) = (pi[a], pi[b], pi[c]);
                    let ss = sg[a] * sg[b] * sg[c];
                    if aa == a && bb == b && cc == c && ss == -1 {
                        anti = true;
                    }
                    seen[aa][bb][cc] = true;
                }
                if !anti {
                    eqs.push((a, b, c, t[a][b][c] as f64));
                }
            }
        }
    }
    assert_eq!(eqs.len(), 88);
    eqs
}

fn build_s3_ansatz(name: &str, spec: &[OrbitKind], t: &[[[i32; 8]; 8]; 8]) -> Ansatz {
    let elems = s3_elements();
    let p2 = elems[3];
    let mut terms = Vec::new();
    let mut var_cur = 0usize;

    for &kind in spec {
        match kind {
            OrbitKind::Fix1 => {
                let u = make_mode_fix1(var_cur);
                let v = make_mode_fix1(var_cur + 2);
                let w = make_mode_fix1(var_cur + 4);
                var_cur += 6;
                terms.push(LinTerm { u, v, w });
            }
            OrbitKind::Fix2 => {
                let u0 = make_mode_fix_p3(var_cur);
                let v0 = make_mode_fix_p3(var_cur + 4);
                let w0 = make_mode_fix_p3(var_cur + 8);
                var_cur += 12;
                let u1 = apply_sp_to_lin(p2, &u0);
                let v1 = apply_sp_to_lin(p2, &v0);
                let w1 = apply_sp_to_lin(p2, &w0);
                terms.push(LinTerm { u: u0, v: v0, w: w0 });
                terms.push(LinTerm { u: u1, v: v1, w: w1 });
            }
            OrbitKind::Fix3 => {
                let u0 = make_mode_fix_p2(var_cur);
                let v0 = make_mode_fix_p2(var_cur + 4);
                let w0 = make_mode_fix_p2(var_cur + 8);
                var_cur += 12;
                for g in 0..3 {
                    terms.push(LinTerm {
                        u: apply_sp_to_lin(elems[g], &u0),
                        v: apply_sp_to_lin(elems[g], &v0),
                        w: apply_sp_to_lin(elems[g], &w0),
                    });
                }
            }
            OrbitKind::Orb6 => {
                let u0 = make_mode_full8(var_cur);
                let v0 = make_mode_full8(var_cur + 8);
                let w0 = make_mode_full8(var_cur + 16);
                var_cur += 24;
                for g in 0..6 {
                    terms.push(LinTerm {
                        u: apply_sp_to_lin(elems[g], &u0),
                        v: apply_sp_to_lin(elems[g], &v0),
                        w: apply_sp_to_lin(elems[g], &w0),
                    });
                }
            }
            OrbitKind::ConjPair1 => {
                let ur = make_mode_fix1(var_cur);
                let ui = make_mode_fix_p3_anti_p2(var_cur + 2);
                let vr = make_mode_fix1(var_cur + 4);
                let vi = make_mode_fix_p3_anti_p2(var_cur + 6);
                let wr = make_mode_fix1(var_cur + 8);
                let wi = make_mode_fix_p3_anti_p2(var_cur + 10);
                var_cur += 12;
                push_gauss_pair(&mut terms, &ur, &ui, &vr, &vi, &wr, &wi);
            }
            OrbitKind::ConjOrb3 => {
                let ur0 = make_mode_fix_p2(var_cur);
                let ui0 = make_mode_anti_p2(var_cur + 4);
                let vr0 = make_mode_fix_p2(var_cur + 8);
                let vi0 = make_mode_anti_p2(var_cur + 12);
                let wr0 = make_mode_fix_p2(var_cur + 16);
                let wi0 = make_mode_anti_p2(var_cur + 20);
                var_cur += 24;
                for g in 0..3 {
                    let ur = apply_sp_to_lin(elems[g], &ur0);
                    let ui = apply_sp_to_lin(elems[g], &ui0);
                    let vr = apply_sp_to_lin(elems[g], &vr0);
                    let vi = apply_sp_to_lin(elems[g], &vi0);
                    let wr = apply_sp_to_lin(elems[g], &wr0);
                    let wi = apply_sp_to_lin(elems[g], &wi0);
                    push_gauss_pair(&mut terms, &ur, &ui, &vr, &vi, &wr, &wi);
                }
            }
        }
    }

    Ansatz {
        _name: name.to_string(),
        n_vars: var_cur,
        terms,
        eqs: s3_reduced_eqs(t),
    }
}

fn build_unconstrained_sp(name: &str, s_real: usize, p_pairs: usize, t: &[[[i32; 8]; 8]; 8]) -> Ansatz {
    let mut terms = Vec::with_capacity(s_real + 3 * p_pairs);
    let mut var_cur = 0usize;
    for _ in 0..s_real {
        let u = make_mode_full8(var_cur);
        let v = make_mode_full8(var_cur + 8);
        let w = make_mode_full8(var_cur + 16);
        var_cur += 24;
        terms.push(LinTerm { u, v, w });
    }
    for _ in 0..p_pairs {
        let ur = make_mode_full8(var_cur);
        let ui = make_mode_full8(var_cur + 8);
        let vr = make_mode_full8(var_cur + 16);
        let vi = make_mode_full8(var_cur + 24);
        let wr = make_mode_full8(var_cur + 32);
        let wi = make_mode_full8(var_cur + 40);
        var_cur += 48;
        push_gauss_pair(&mut terms, &ur, &ui, &vr, &vi, &wr, &wi);
    }
    let mut eqs = Vec::with_capacity(512);
    for a in 0..8 {
        for b in 0..8 {
            for c in 0..8 {
                eqs.push((a, b, c, t[a][b][c] as f64));
            }
        }
    }
    Ansatz {
        _name: name.to_string(),
        n_vars: var_cur,
        terms,
        eqs,
    }
}

// ---------------------------------------------------------------------------
// Fast Residual + Jacobian evaluation & Cholesky LM
// ---------------------------------------------------------------------------

fn eval_res_and_jac(ans: &Ansatz, x: &[f64], f_out: &mut [f64], j_out: &mut [f64]) -> f64 {
    let n = ans.n_vars;
    let r_len = ans.terms.len();

    let mut u_val = vec![[0.0f64; 8]; r_len];
    let mut v_val = vec![[0.0f64; 8]; r_len];
    let mut w_val = vec![[0.0f64; 8]; r_len];
    for (r, tm) in ans.terms.iter().enumerate() {
        for a in 0..8 {
            let mut s = 0.0;
            for &(vi, c) in &tm.u[a] { s += c * x[vi]; }
            u_val[r][a] = s;
            let mut s = 0.0;
            for &(vi, c) in &tm.v[a] { s += c * x[vi]; }
            v_val[r][a] = s;
            let mut s = 0.0;
            for &(vi, c) in &tm.w[a] { s += c * x[vi]; }
            w_val[r][a] = s;
        }
    }

    for v in j_out.iter_mut() {
        *v = 0.0;
    }

    let mut ss = 0.0f64;
    for (ei, &(a, b, c, rhs)) in ans.eqs.iter().enumerate() {
        let mut val = -rhs;
        let row = ei * n;
        for r in 0..r_len {
            let ua = u_val[r][a];
            let vb = v_val[r][b];
            let wc = w_val[r][c];
            val += ua * vb * wc;
            let vw = vb * wc;
            let uw = ua * wc;
            let uv = ua * vb;
            let tm = &ans.terms[r];
            for &(vi, coef) in &tm.u[a] {
                j_out[row + vi] += coef * vw;
            }
            for &(vi, coef) in &tm.v[b] {
                j_out[row + vi] += coef * uw;
            }
            for &(vi, coef) in &tm.w[c] {
                j_out[row + vi] += coef * uv;
            }
        }
        f_out[ei] = val;
        ss += val * val;
    }
    ss
}

fn eval_res_only(ans: &Ansatz, x: &[f64]) -> f64 {
    let r_len = ans.terms.len();
    let mut u_val = vec![[0.0f64; 8]; r_len];
    let mut v_val = vec![[0.0f64; 8]; r_len];
    let mut w_val = vec![[0.0f64; 8]; r_len];
    for (r, tm) in ans.terms.iter().enumerate() {
        for a in 0..8 {
            let mut s = 0.0;
            for &(vi, c) in &tm.u[a] { s += c * x[vi]; }
            u_val[r][a] = s;
            let mut s = 0.0;
            for &(vi, c) in &tm.v[a] { s += c * x[vi]; }
            v_val[r][a] = s;
            let mut s = 0.0;
            for &(vi, c) in &tm.w[a] { s += c * x[vi]; }
            w_val[r][a] = s;
        }
    }
    let mut ss = 0.0f64;
    for &(a, b, c, rhs) in &ans.eqs {
        let mut val = -rhs;
        for r in 0..r_len {
            val += u_val[r][a] * v_val[r][b] * w_val[r][c];
        }
        ss += val * val;
    }
    ss
}

/// Verify full 512 Brent equations independently!
fn eval_full_512_max_err(ans: &Ansatz, x: &[f64], t: &[[[i32; 8]; 8]; 8]) -> f64 {
    let r_len = ans.terms.len();
    let mut u_val = vec![[0.0f64; 8]; r_len];
    let mut v_val = vec![[0.0f64; 8]; r_len];
    let mut w_val = vec![[0.0f64; 8]; r_len];
    for (r, tm) in ans.terms.iter().enumerate() {
        for a in 0..8 {
            let mut s = 0.0;
            for &(vi, c) in &tm.u[a] { s += c * x[vi]; }
            u_val[r][a] = s;
            let mut s = 0.0;
            for &(vi, c) in &tm.v[a] { s += c * x[vi]; }
            v_val[r][a] = s;
            let mut s = 0.0;
            for &(vi, c) in &tm.w[a] { s += c * x[vi]; }
            w_val[r][a] = s;
        }
    }
    let mut max_e = 0.0f64;
    for a in 0..8 {
        for b in 0..8 {
            for c in 0..8 {
                let mut val = -(t[a][b][c] as f64);
                for r in 0..r_len {
                    val += u_val[r][a] * v_val[r][b] * w_val[r][c];
                }
                if val.abs() > max_e {
                    max_e = val.abs();
                }
            }
        }
    }
    max_e
}

/// Cholesky solve for symmetric positive definite A (n x n) in-place.
fn cholesky_solve(a: &mut [f64], b: &mut [f64], n: usize) -> bool {
    for i in 0..n {
        for j in 0..=i {
            let mut sum = a[i * n + j];
            for k in 0..j {
                sum -= a[i * n + k] * a[j * n + k];
            }
            if i == j {
                if sum <= 1e-30 || !sum.is_finite() {
                    return false;
                }
                a[i * n + j] = sum.sqrt();
            } else {
                a[i * n + j] = sum / a[j * n + j];
            }
        }
    }
    for i in 0..n {
        let mut sum = b[i];
        for k in 0..i {
            sum -= a[i * n + k] * b[k];
        }
        b[i] = sum / a[i * n + i];
    }
    for i in (0..n).rev() {
        let mut sum = b[i];
        for k in (i + 1)..n {
            sum -= a[k * n + i] * b[k];
        }
        b[i] = sum / a[i * n + i];
    }
    true
}

fn lm_solve(ans: &Ansatz, seed: u64, max_iters: usize) -> (f64, Vec<f64>, f64) {
    let n = ans.n_vars;
    let m = ans.eqs.len();
    let mut rng = Rng(seed);
    let mut x: Vec<f64> = (0..n).map(|_| 0.45 * rng.next_normal()).collect();

    let mut f = vec![0.0f64; m];
    let mut jac = vec![0.0f64; m * n];
    let mut h = vec![0.0f64; n * n];
    let mut g = vec![0.0f64; n];
    let mut x_try = vec![0.0f64; n];

    let mut ss = eval_res_and_jac(ans, &x, &mut f, &mut jac);
    let mut lam = 1e-2f64;

    for _it in 0..max_iters {
        if ss < 1e-24 {
            break;
        }
        // Form H = J^T J (lower triangle) and g = J^T f
        for i in 0..n {
            g[i] = 0.0;
            for j in 0..=i {
                h[i * n + j] = 0.0;
            }
        }
        for r in 0..m {
            let row = r * n;
            let fr = f[r];
            for i in 0..n {
                let ji = jac[row + i];
                if ji == 0.0 {
                    continue;
                }
                g[i] += ji * fr;
                let hi = i * n;
                for j in 0..=i {
                    h[hi + j] += ji * jac[row + j];
                }
            }
        }

        let mut accepted = false;
        for _ in 0..8 {
            let mut a = h.clone();
            for i in 0..n {
                let d = a[i * n + i];
                a[i * n + i] = d + lam * (1.0 + d);
            }
            let mut dx = g.clone();
            if cholesky_solve(&mut a, &mut dx, n) {
                for i in 0..n {
                    x_try[i] = x[i] - dx[i];
                }
                let ss_try = eval_res_only(ans, &x_try);
                if ss_try < ss && ss_try.is_finite() {
                    x.copy_from_slice(&x_try);
                    ss = eval_res_and_jac(ans, &x, &mut f, &mut jac);
                    lam = (lam * 0.4).max(1e-12);
                    accepted = true;
                    break;
                }
            }
            lam = (lam * 4.0).min(1e8);
        }
        if !accepted {
            if lam >= 1e7 {
                break;
            }
        }
        // Bail early if clearly trapped in high residual after half iters
        let max_x = x.iter().map(|v| v.abs()).fold(0.0f64, f64::max);
        if max_x > 1e5 {
            break;
        }
    }

    let max_x = x.iter().map(|v| v.abs()).fold(0.0f64, f64::max);
    (ss.sqrt(), x, max_x)
}

fn main() {
    let args: Vec<String> = env::args().collect();
    let mut threads = 8usize;
    let mut s3_starts = 80usize;
    let mut unc_starts = 16usize;
    let mut max_iters = 220usize;
    let mut deep_hot = false;
    let mut out_dir = String::from("work/tmp/zorn_hits");
    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "--threads" => { i += 1; threads = args[i].parse().unwrap(); }
            "--s3-starts" => { i += 1; s3_starts = args[i].parse().unwrap(); }
            "--unc-starts" => { i += 1; unc_starts = args[i].parse().unwrap(); }
            "--max-iters" => { i += 1; max_iters = args[i].parse().unwrap(); }
            "--deep-hot" => { deep_hot = true; }
            "--out-dir" => { i += 1; out_dir = args[i].clone(); }
            other => { eprintln!("Unknown arg: {}", other); std::process::exit(1); }
        }
        i += 1;
    }
    fs::create_dir_all(&out_dir).unwrap();

    let t = build_oct_tensor();
    let t_arc = Arc::new(t);

    use OrbitKind::*;
    let s3_configs: Vec<(&str, Vec<OrbitKind>)> = if deep_hot {
        vec![
            ("ctrl_real_3o6_3f2",          vec![Orb6, Orb6, Orb6, Fix2, Fix2, Fix2]),
            ("hot_18_2_2c1_3o6",           vec![ConjPair1, ConjPair1, Orb6, Orb6, Orb6]),
            ("hot_21_1_1c1_3o6_f2_f1",     vec![ConjPair1, Orb6, Orb6, Orb6, Fix2, Fix1]),
            ("hot_21_1_1c1_3o6_1f3",       vec![ConjPair1, Orb6, Orb6, Orb6, Fix3]),
            ("hot_21_1_1c1_3o6_3f1",       vec![ConjPair1, Orb6, Orb6, Orb6, Fix1, Fix1, Fix1]),
            ("hot_real_3o6_f3_f2_f1",      vec![Orb6, Orb6, Orb6, Fix3, Fix2, Fix1]),
            ("hot_real_3o6_2f2_2f1",       vec![Orb6, Orb6, Orb6, Fix2, Fix2, Fix1, Fix1]),
            ("hot_real_3o6_1f2_4f1",       vec![Orb6, Orb6, Orb6, Fix2, Fix1, Fix1, Fix1, Fix1]),
            ("hot_real_3o6_1f3_3f1",       vec![Orb6, Orb6, Orb6, Fix3, Fix1, Fix1, Fix1]),
            ("hot_15_3_3c1_2o6_f3",        vec![ConjPair1, ConjPair1, ConjPair1, Orb6, Orb6, Fix3]),
            ("hot_15_3_3c1_2o6_f2_f1",     vec![ConjPair1, ConjPair1, ConjPair1, Orb6, Orb6, Fix2, Fix1]),
        ]
    } else {
        vec![
            // === Complex rank 21 -> real/Q rank 24: (s, p) = (15, 3) ===
            ("s3_15_3_c3_2o6_3f1",       vec![ConjOrb3, Orb6, Orb6, Fix1, Fix1, Fix1]),
            ("s3_15_3_c3_2o6_f2_f1",     vec![ConjOrb3, Orb6, Orb6, Fix2, Fix1]),
            ("s3_15_3_c3_2o6_f3",        vec![ConjOrb3, Orb6, Orb6, Fix3]),
            ("s3_15_3_c3_1o6_3f3",       vec![ConjOrb3, Orb6, Fix3, Fix3, Fix3]),
            ("s3_15_3_c3_1o6_2f3_f2_f1", vec![ConjOrb3, Orb6, Fix3, Fix3, Fix2, Fix1]),
            ("s3_15_3_c3_1o6_1f3_3f2",   vec![ConjOrb3, Orb6, Fix3, Fix2, Fix2, Fix2]),
            ("s3_15_3_c3_3f3_3f2",       vec![ConjOrb3, Fix3, Fix3, Fix3, Fix2, Fix2, Fix2]),
            // === Complex rank 22 -> real/Q rank 24: (s, p) = (18, 2) ===
            ("s3_18_2_2c1_3o6",          vec![ConjPair1, ConjPair1, Orb6, Orb6, Orb6]),
            ("s3_18_2_2c1_2o6_3f2",      vec![ConjPair1, ConjPair1, Orb6, Orb6, Fix2, Fix2, Fix2]),
            ("s3_18_2_2c1_2o6_2f3",      vec![ConjPair1, ConjPair1, Orb6, Orb6, Fix3, Fix3]),
            ("s3_18_2_2c1_2o6_f3_f2_f1", vec![ConjPair1, ConjPair1, Orb6, Orb6, Fix3, Fix2, Fix1]),
            ("s3_18_2_2c1_1o6_4f3",      vec![ConjPair1, ConjPair1, Orb6, Fix3, Fix3, Fix3, Fix3]),
            ("s3_18_2_2c1_1o6_2f3_3f2",  vec![ConjPair1, ConjPair1, Orb6, Fix3, Fix3, Fix2, Fix2, Fix2]),
            // === Complex rank 23 -> real/Q rank 24: (s, p) = (21, 1) ===
            ("s3_21_1_1c1_3o6_1f3",      vec![ConjPair1, Orb6, Orb6, Orb6, Fix3]),
            ("s3_21_1_1c1_3o6_f2_f1",    vec![ConjPair1, Orb6, Orb6, Orb6, Fix2, Fix1]),
            ("s3_21_1_1c1_2o6_3f2_1f3",  vec![ConjPair1, Orb6, Orb6, Fix2, Fix2, Fix2, Fix3]),
            ("s3_21_1_1c1_2o6_3f3",      vec![ConjPair1, Orb6, Orb6, Fix3, Fix3, Fix3]),
            ("s3_21_1_1c1_2o6_2f3_f2_f1",vec![ConjPair1, Orb6, Orb6, Fix3, Fix3, Fix2, Fix1]),
            // === Pure-real S3 rank-24 with ODD orbits (Fix3/Fix1: ZERO mod-2 obstruction!) ===
            ("s3_real_3o6_2f3",          vec![Orb6, Orb6, Orb6, Fix3, Fix3]),
            ("s3_real_2o6_4f3",          vec![Orb6, Orb6, Fix3, Fix3, Fix3, Fix3]),
            ("s3_real_2o6_2f3_3f2",      vec![Orb6, Orb6, Fix3, Fix3, Fix2, Fix2, Fix2]),
            ("s3_real_3o6_f3_f2_f1",     vec![Orb6, Orb6, Orb6, Fix3, Fix2, Fix1]),
        ]
    };

    println!("=== PHASE 1: {} S3 Conjugate-Pair & Odd-Orbit Rank-24 Ansatze ({} starts, {} iters, {} threads) ===",
             s3_configs.len(), s3_starts, max_iters, threads);
    let t_all = Instant::now();

    for (cid, (name, spec)) in s3_configs.iter().enumerate() {
        let ans = Arc::new(build_s3_ansatz(name, spec, &t));
        assert_eq!(ans.terms.len(), 24, "Expected 24 real terms for {}", name);
        let t0 = Instant::now();
        let next = Arc::new(AtomicUsize::new(0));
        let hits = Arc::new(AtomicUsize::new(0));
        let best: Arc<Mutex<(f64, f64, Vec<f64>)>> = Arc::new(Mutex::new((1e9, 0.0, Vec::new())));

        thread::scope(|sc| {
            for _ in 0..threads {
                let ans = Arc::clone(&ans);
                let next = Arc::clone(&next);
                let hits = Arc::clone(&hits);
                let best = Arc::clone(&best);
                let t_arc = Arc::clone(&t_arc);
                sc.spawn(move || {
                    loop {
                        let s_idx = next.fetch_add(1, Ordering::Relaxed);
                        if s_idx >= s3_starts {
                            break;
                        }
                        let seed = 0x20261202_0000_0000u64 ^ ((cid as u64 + 1) * 0x1000_0003) ^ (s_idx as u64 * 0x9e3779b97f4a7c15);
                        let (res, x, max_x) = lm_solve(&ans, seed, max_iters);
                        if res < 1e-10 {
                            let full_err = eval_full_512_max_err(&ans, &x, &t_arc);
                            if full_err < 1e-9 {
                                hits.fetch_add(1, Ordering::Relaxed);
                            }
                        }
                        let mut b = best.lock().unwrap();
                        if res < b.0 {
                            *b = (res, max_x, x);
                        }
                    }
                });
            }
        });

        let (best_res, best_max_x, best_x) = best.lock().unwrap().clone();
        let n_hits = hits.load(Ordering::Relaxed);
        let full_err = if !best_x.is_empty() { eval_full_512_max_err(&ans, &best_x, &t) } else { 1e9 };
        println!(
            "  [{:5.2}s] {:28} vars={:3} hits={:2}/{} best_res={:.3e} full512={:.3e} max|x|={:.2}",
            t0.elapsed().as_secs_f64(),
            name,
            ans.n_vars,
            n_hits,
            s3_starts,
            best_res,
            full_err,
            best_max_x
        );
        if full_err < 1e-9 {
            let path = format!("{}/{}.json", out_dir, name);
            let mut s = format!("{{\"name\":\"{}\",\"n_vars\":{},\"best_res\":{:.3e},\"full512\":{:.3e},\"hits\":{},\"x\":[",
                                name, ans.n_vars, best_res, full_err, n_hits);
            for (j, v) in best_x.iter().enumerate() {
                if j > 0 { s.push(','); }
                s.push_str(&format!("{:.17e}", v));
            }
            s.push_str("]}\n");
            fs::write(&path, s).unwrap();
        }
    }

    if unc_starts == 0 {
        println!("\nDeep hot S3 sweep complete in {:.2}s.", t_all.elapsed().as_secs_f64());
        return;
    }

    // === PHASE 2: Unconstrained sigma-equivariant (15,3), (18,2), (21,1) ===
    println!("\n=== PHASE 2: Unconstrained Zorn Conjugate-Pair Descent ({} starts each, {} threads) ===",
             unc_starts, threads);
    let unc_configs = [
        ("unc_15_3_rC21_to_R24", 15usize, 3usize),
        ("unc_18_2_rC22_to_R24", 18usize, 2usize),
        ("unc_21_1_rC23_to_R24", 21usize, 1usize),
    ];
    for (cid, &(name, s_real, p_pairs)) in unc_configs.iter().enumerate() {
        let ans = Arc::new(build_unconstrained_sp(name, s_real, p_pairs, &t));
        assert_eq!(ans.terms.len(), 24);
        let t0 = Instant::now();
        let next = Arc::new(AtomicUsize::new(0));
        let hits = Arc::new(AtomicUsize::new(0));
        let best: Arc<Mutex<(f64, f64, Vec<f64>)>> = Arc::new(Mutex::new((1e9, 0.0, Vec::new())));

        thread::scope(|sc| {
            for _ in 0..threads {
                let ans = Arc::clone(&ans);
                let next = Arc::clone(&next);
                let hits = Arc::clone(&hits);
                let best = Arc::clone(&best);
                let t_arc = Arc::clone(&t_arc);
                sc.spawn(move || {
                    loop {
                        let s_idx = next.fetch_add(1, Ordering::Relaxed);
                        if s_idx >= unc_starts {
                            break;
                        }
                        let seed = 0x99990000_0000_0000u64 ^ ((cid as u64 + 1) * 0x1000_0007) ^ (s_idx as u64 * 0x9e3779b97f4a7c15);
                        let (res, x, max_x) = lm_solve(&ans, seed, 250);
                        if res < 1e-10 {
                            let full_err = eval_full_512_max_err(&ans, &x, &t_arc);
                            if full_err < 1e-9 {
                                hits.fetch_add(1, Ordering::Relaxed);
                            }
                        }
                        let mut b = best.lock().unwrap();
                        if res < b.0 {
                            *b = (res, max_x, x);
                        }
                    }
                });
            }
        });

        let (best_res, best_max_x, best_x) = best.lock().unwrap().clone();
        let n_hits = hits.load(Ordering::Relaxed);
        let full_err = if !best_x.is_empty() { eval_full_512_max_err(&ans, &best_x, &t) } else { 1e9 };
        println!(
            "  [{:5.2}s] {:28} vars={:3} hits={:2}/{} best_res={:.3e} full512={:.3e} max|x|={:.2}",
            t0.elapsed().as_secs_f64(),
            name,
            ans.n_vars,
            n_hits,
            unc_starts,
            best_res,
            full_err,
            best_max_x
        );
        if full_err < 1e-9 {
            let path = format!("{}/{}.json", out_dir, name);
            let mut s = format!("{{\"name\":\"{}\",\"n_vars\":{},\"best_res\":{:.3e},\"full512\":{:.3e},\"hits\":{},\"x\":[",
                                name, ans.n_vars, best_res, full_err, n_hits);
            for (j, v) in best_x.iter().enumerate() {
                if j > 0 { s.push(','); }
                s.push_str(&format!("{:.17e}", v));
            }
            s.push_str("]}\n");
            fs::write(&path, s).unwrap();
        }
    }

    println!("\nAll Gold Shot #2 sweeps complete in {:.2}s.", t_all.elapsed().as_secs_f64());
}
