//! Multi-threaded Rust solver for two unexplored paths on the S3-equivariant
//! rank-24 octonion multiplication variety M_{S3}:
//!
//! Mode 1 (`tau-sweep`):
//!   Order-12 symmetry S3 x <tau>, where tau(u (x) v (x) w) = conj(v) (x) conj(u) (x) conj(w)
//!   is the exact octonion conjugation anti-automorphism commuting with G2 (and S3).
//!   Reduces the 512 Brent equations to 44 canonical equations.
//!   Exhaustively tests all valid rank-24 (3*Fix2 + 3*Orb6) tau-invariant ansatze
//!   (plus odd-orbit Fix1/Fix3 variants) via Levenberg-Marquardt, verifies every hit on
//!   all 512 Brent equations, computes local Jacobian rank & moduli count, and exports
//!   converged solutions to JSON.
//!
//! Mode 2 (`norm-min`):
//!   Riemannian projected-gradient + Gauss-Newton retraction directly on the 20D smooth
//!   manifold M_{S3} (88 equations in 108 variables), starting from x* AND from fresh
//!   random smooth points on M_{S3}. Minimizes:
//!     - `etot`: total Spin(8)- and scaling-invariant term energy sum_r ||u_r||^2 ||v_r||^2 ||w_r||^2
//!     - `hhh`:  Frobenius norm squared of the 6-term HHH quaternion block ||T_HHH^(6)||_F^2
//!     - `eqsig`: equal-signature + low-energy strata (s0=s1, s3=s4, s0=0, etc.)
//!   Exports all converged minimal-energy / minimal-norm / special-stratum points to JSON
//!   for 220-digit mpmath polishing and PSLQ over Q, Q(sqrt(3)), and degree <= 12.

use std::collections::BTreeMap;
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
// Octonion Cayley-Dickson tensor, S3 automorphisms, and conjugation tau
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
const S3_SGN: [i32; 8] = [1, 1, 1, 1, 1, -1, 1, -1];
const PI2: [usize; 8] = [0, 1, 2, 3, 6, 7, 4, 5];
const S2_SGN: [i32; 8] = [1, 1, -1, -1, -1, 1, -1, 1];
const EPS: [i32; 8] = [1, -1, -1, -1, -1, -1, -1, -1];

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
    let p3 = (PI3, S3_SGN);
    let p2 = (PI2, S2_SGN);
    let p32 = compose_sp(p3, p3);
    [id, p3, p32, p2, compose_sp(p2, p3), compose_sp(p2, p32)]
}

fn p2_conj_sp() -> ([usize; 8], [i32; 8]) {
    let mut sg = [0i32; 8];
    for i in 0..8 {
        sg[i] = S2_SGN[i] * EPS[i];
    }
    (PI2, sg)
}

fn conj_sp() -> ([usize; 8], [i32; 8]) {
    ([0, 1, 2, 3, 4, 5, 6, 7], EPS)
}

type LinVec = [Vec<(usize, f64)>; 8];

fn apply_sp_to_lin(p: ([usize; 8], [i32; 8]), lin: &LinVec) -> LinVec {
    let mut out: LinVec = std::array::from_fn(|_| Vec::new());
    for i in 0..8 {
        let s = p.1[i] as f64;
        for &(var, c) in &lin[i] {
            out[p.0[i]].push((var, c * s));
        }
    }
    out
}

#[derive(Clone)]
struct LinTerm {
    u: LinVec,
    v: LinVec,
    w: LinVec,
}

fn apply_sp_to_term(p: ([usize; 8], [i32; 8]), t: &LinTerm) -> LinTerm {
    LinTerm {
        u: apply_sp_to_lin(p, &t.u),
        v: apply_sp_to_lin(p, &t.v),
        w: apply_sp_to_lin(p, &t.w),
    }
}

fn apply_tau_to_term(t: &LinTerm) -> LinTerm {
    let cj = conj_sp();
    LinTerm {
        u: apply_sp_to_lin(cj, &t.v),
        v: apply_sp_to_lin(cj, &t.u),
        w: apply_sp_to_lin(cj, &t.w),
    }
}

// Subspace parameterizations
fn mode_h(base: usize) -> LinVec {
    // H = Fix(P3) = span(e0, e1, e2+e4+e6, e3+e5-e7) (4 vars)
    let mut m: LinVec = std::array::from_fn(|_| Vec::new());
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

fn mode_e0(base: usize) -> LinVec {
    // Fix(conj) = span(e0) (1 var)
    let mut m: LinVec = std::array::from_fn(|_| Vec::new());
    m[0].push((base, 1.0));
    m
}

fn mode_h_fix_p2conj(base: usize) -> LinVec {
    // Fix(P2 o conj) intersect H = span(e0, e2+e4+e6, e3+e5-e7) (3 vars)
    let mut m: LinVec = std::array::from_fn(|_| Vec::new());
    m[0].push((base, 1.0));
    m[2].push((base + 1, 1.0));
    m[4].push((base + 1, 1.0));
    m[6].push((base + 1, 1.0));
    m[3].push((base + 2, 1.0));
    m[5].push((base + 2, 1.0));
    m[7].push((base + 2, -1.0));
    m
}

fn mode_o_full(base: usize) -> LinVec {
    // Full O = R^8 (8 vars)
    std::array::from_fn(|i| vec![(base + i, 1.0)])
}

fn mode_o_fix_p2conj(base: usize) -> LinVec {
    // Fix(P2 o conj) in O = span(e0, e2, e3, e4+e6, e5-e7) (5 vars)
    let mut m: LinVec = std::array::from_fn(|_| Vec::new());
    m[0].push((base, 1.0));
    m[2].push((base + 1, 1.0));
    m[3].push((base + 2, 1.0));
    m[4].push((base + 3, 1.0));
    m[6].push((base + 3, 1.0));
    m[5].push((base + 4, 1.0));
    m[7].push((base + 4, -1.0));
    m
}

fn mode_fix_s3(base: usize) -> LinVec {
    // Fix(S3) = span(e0, e1) (2 vars)
    let mut m: LinVec = std::array::from_fn(|_| Vec::new());
    m[0].push((base, 1.0));
    m[1].push((base + 1, 1.0));
    m
}

fn mode_fix_p2(base: usize) -> LinVec {
    // Fix(P2) = span(e0, e1, e4-e6, e5+e7) (4 vars)
    let mut m: LinVec = std::array::from_fn(|_| Vec::new());
    m[0].push((base, 1.0));
    m[1].push((base + 1, 1.0));
    m[4].push((base + 2, 1.0));
    m[6].push((base + 2, -1.0));
    m[5].push((base + 3, 1.0));
    m[7].push((base + 3, 1.0));
    m
}

fn mode_fix_p2_and_conj(base: usize) -> LinVec {
    // Fix(P2) intersect Fix(conj) = span(e0) (1 var)
    mode_e0(base)
}

#[derive(Clone, Copy, Debug)]
enum TauOrbit {
    F2Id,    // 2 terms, 5 vars (1 scale -> 4 geom): a in H, b = conj(a), c in span(e0)
    F2P2,    // 2 terms, 7 vars (1 scale -> 6 geom): a in H, b = P2(conj(a)), c in Fix(P2oConj) cap H
    F2Pair,  // 4 terms, 12 vars (2 scales -> 10 geom): t, P2 t, tau t, P2 tau t in H
    O6Id,    // 6 terms, 9 vars (1 scale -> 8 geom): u in O, v = conj(u), w in span(e0)
    O6P2,    // 6 terms, 13 vars (1 scale -> 12 geom): u in O, v = P2(conj(u)), w in Fix(P2oConj)
    O6Pair,  // 12 terms, 24 vars (2 scales -> 22 geom): S3(t) + S3(tau t)
    F1Id,    // 1 term, 3 vars: u in Fix(S3), v = conj(u), w in span(e0)
    F1Pair,  // 2 terms, 6 vars: t, tau(t) in Fix(S3)
    F3Id,    // 3 terms, 5 vars: u in Fix(P2), v = conj(u), w in span(e0), P3-orbit
    F3Pair,  // 6 terms, 12 vars: P3(t) + P3(tau t) with t in Fix(P2)
}

impl TauOrbit {
    fn n_scales(self) -> usize {
        match self {
            TauOrbit::F2Id | TauOrbit::F2P2 | TauOrbit::O6Id | TauOrbit::O6P2
            | TauOrbit::F1Id | TauOrbit::F3Id => 1,
            TauOrbit::F2Pair | TauOrbit::O6Pair | TauOrbit::F1Pair | TauOrbit::F3Pair => 2,
        }
    }
}

fn build_s3_eqs(oct: &[[[i32; 8]; 8]; 8]) -> Vec<(usize, usize, usize, f64)> {
    let elems = s3_elements();
    let mut visited = [[[false; 8]; 8]; 8];
    let mut eqs = Vec::new();
    for a in 0..8 {
        for b in 0..8 {
            for c in 0..8 {
                if visited[a][b][c] {
                    continue;
                }
                let mut orb: BTreeMap<(usize, usize, usize), i32> = BTreeMap::new();
                let mut cancel = false;
                for &(pi, sg) in &elems {
                    let key = (pi[a], pi[b], pi[c]);
                    let s = sg[a] * sg[b] * sg[c];
                    if let Some(&prev) = orb.get(&key) {
                        if prev != s {
                            cancel = true;
                        }
                    }
                    orb.insert(key, s);
                }
                for &(x, y, z) in orb.keys() {
                    visited[x][y][z] = true;
                }
                if !cancel {
                    let &(ra, rb, rc) = orb.keys().next().unwrap();
                    eqs.push((ra, rb, rc, oct[ra][rb][rc] as f64));
                }
            }
        }
    }
    assert_eq!(eqs.len(), 88);
    eqs
}

fn build_s3_tau_eqs(oct: &[[[i32; 8]; 8]; 8]) -> Vec<(usize, usize, usize, f64)> {
    let elems = s3_elements();
    let mut visited = [[[false; 8]; 8]; 8];
    let mut eqs = Vec::new();
    for a in 0..8 {
        for b in 0..8 {
            for c in 0..8 {
                if visited[a][b][c] {
                    continue;
                }
                let mut orb: BTreeMap<(usize, usize, usize), i32> = BTreeMap::new();
                let mut cancel = false;
                for &(pi, sg) in &elems {
                    for use_tau in [false, true] {
                        let mut a1 = pi[a];
                        let mut b1 = pi[b];
                        let c1 = pi[c];
                        let mut s = sg[a] * sg[b] * sg[c];
                        if use_tau {
                            s *= EPS[a1] * EPS[b1] * EPS[c1];
                            std::mem::swap(&mut a1, &mut b1);
                        }
                        let key = (a1, b1, c1);
                        if let Some(&prev) = orb.get(&key) {
                            if prev != s {
                                cancel = true;
                            }
                        }
                        orb.insert(key, s);
                    }
                }
                for &(x, y, z) in orb.keys() {
                    visited[x][y][z] = true;
                }
                if !cancel {
                    let &(ra, rb, rc) = orb.keys().next().unwrap();
                    eqs.push((ra, rb, rc, oct[ra][rb][rc] as f64));
                }
            }
        }
    }
    assert_eq!(eqs.len(), 44);
    eqs
}

#[derive(Clone)]
struct Ansatz {
    name: String,
    n_vars: usize,
    n_scales: usize,
    terms: Vec<LinTerm>,
    eqs: Vec<(usize, usize, usize, f64)>,
}

fn build_tau_ansatz(name: &str, orbits: &[TauOrbit], oct: &[[[i32; 8]; 8]; 8]) -> Ansatz {
    let elems = s3_elements();
    let p2 = (PI2, S2_SGN);
    let cj = conj_sp();
    let p2c = p2_conj_sp();
    let mut terms = Vec::new();
    let mut cur = 0usize;
    let mut n_scales = 0usize;

    for &orb in orbits {
        n_scales += orb.n_scales();
        match orb {
            TauOrbit::F2Id => {
                let a = mode_h(cur);
                let b = apply_sp_to_lin(cj, &a);
                let c = mode_e0(cur + 4);
                cur += 5;
                let t = LinTerm { u: a, v: b, w: c };
                terms.push(t.clone());
                terms.push(apply_sp_to_term(p2, &t));
            }
            TauOrbit::F2P2 => {
                let a = mode_h(cur);
                let b = apply_sp_to_lin(p2c, &a);
                let c = mode_h_fix_p2conj(cur + 4);
                cur += 7;
                let t = LinTerm { u: a, v: b, w: c };
                terms.push(t.clone());
                terms.push(apply_sp_to_term(p2, &t));
            }
            TauOrbit::F2Pair => {
                let a = mode_h(cur);
                let b = mode_h(cur + 4);
                let c = mode_h(cur + 8);
                cur += 12;
                let t = LinTerm { u: a, v: b, w: c };
                let tt = apply_tau_to_term(&t);
                terms.push(t.clone());
                terms.push(apply_sp_to_term(p2, &t));
                terms.push(tt.clone());
                terms.push(apply_sp_to_term(p2, &tt));
            }
            TauOrbit::O6Id => {
                let u = mode_o_full(cur);
                let v = apply_sp_to_lin(cj, &u);
                let w = mode_e0(cur + 8);
                cur += 9;
                let t = LinTerm { u, v, w };
                for &g in &elems {
                    terms.push(apply_sp_to_term(g, &t));
                }
            }
            TauOrbit::O6P2 => {
                let u = mode_o_full(cur);
                let v = apply_sp_to_lin(p2c, &u);
                let w = mode_o_fix_p2conj(cur + 8);
                cur += 13;
                let t = LinTerm { u, v, w };
                for &g in &elems {
                    terms.push(apply_sp_to_term(g, &t));
                }
            }
            TauOrbit::O6Pair => {
                let u = mode_o_full(cur);
                let v = mode_o_full(cur + 8);
                let w = mode_o_full(cur + 16);
                cur += 24;
                let t = LinTerm { u, v, w };
                let tt = apply_tau_to_term(&t);
                for &g in &elems {
                    terms.push(apply_sp_to_term(g, &t));
                }
                for &g in &elems {
                    terms.push(apply_sp_to_term(g, &tt));
                }
            }
            TauOrbit::F1Id => {
                let u = mode_fix_s3(cur);
                let v = apply_sp_to_lin(cj, &u);
                let w = mode_e0(cur + 2);
                cur += 3;
                terms.push(LinTerm { u, v, w });
            }
            TauOrbit::F1Pair => {
                let u = mode_fix_s3(cur);
                let v = mode_fix_s3(cur + 2);
                let w = mode_fix_s3(cur + 4);
                cur += 6;
                let t = LinTerm { u, v, w };
                let tt = apply_tau_to_term(&t);
                terms.push(t);
                terms.push(tt);
            }
            TauOrbit::F3Id => {
                let u = mode_fix_p2(cur);
                let v = apply_sp_to_lin(cj, &u);
                let w = mode_fix_p2_and_conj(cur + 4);
                cur += 5;
                let t = LinTerm { u, v, w };
                for &g in &elems[0..3] {
                    terms.push(apply_sp_to_term(g, &t));
                }
            }
            TauOrbit::F3Pair => {
                let u = mode_fix_p2(cur);
                let v = mode_fix_p2(cur + 4);
                let w = mode_fix_p2(cur + 8);
                cur += 12;
                let t = LinTerm { u, v, w };
                let tt = apply_tau_to_term(&t);
                for &g in &elems[0..3] {
                    terms.push(apply_sp_to_term(g, &t));
                }
                for &g in &elems[0..3] {
                    terms.push(apply_sp_to_term(g, &tt));
                }
            }
        }
    }

    let eqs = build_s3_tau_eqs(oct);
    let ans = Ansatz {
        name: name.to_string(),
        n_vars: cur,
        n_scales,
        terms,
        eqs,
    };
    verify_ansatz_equivariance(&ans, true);
    ans
}

fn build_s3_full_ansatz(oct: &[[[i32; 8]; 8]; 8]) -> Ansatz {
    // Exact same 108-variable S3 layout as oct_r24_s3_krawczyk.cert.txt:
    //   0..36:  3 Fix2 pairs (a_k, b_k, c_k in H, 12 vars each)
    //   36..108: 3 Orb6 orbits (u_k, v_k, w_k in O, 24 vars each)
    let elems = s3_elements();
    let p2 = (PI2, S2_SGN);
    let mut terms = Vec::with_capacity(24);
    for k in 0..3 {
        let base = 12 * k;
        let t = LinTerm {
            u: mode_h(base),
            v: mode_h(base + 4),
            w: mode_h(base + 8),
        };
        terms.push(t.clone());
        terms.push(apply_sp_to_term(p2, &t));
    }
    for k in 0..3 {
        let base = 36 + 24 * k;
        let t = LinTerm {
            u: mode_o_full(base),
            v: mode_o_full(base + 8),
            w: mode_o_full(base + 16),
        };
        for &g in &elems {
            terms.push(apply_sp_to_term(g, &t));
        }
    }
    let eqs = build_s3_eqs(oct);
    let ans = Ansatz {
        name: "S3_3f2_3o6".to_string(),
        n_vars: 108,
        n_scales: 12,
        terms,
        eqs,
    };
    verify_ansatz_equivariance(&ans, false);
    ans
}

#[inline]
fn eval_lin(lin: &LinVec, x: &[f64]) -> [f64; 8] {
    let mut out = [0.0f64; 8];
    for i in 0..8 {
        let mut s = 0.0;
        for &(var, c) in &lin[i] {
            s += c * x[var];
        }
        out[i] = s;
    }
    out
}

fn eval_full_tensor(ans: &Ansatz, x: &[f64]) -> [[[f64; 8]; 8]; 8] {
    let mut d = [[[0.0f64; 8]; 8]; 8];
    for t in &ans.terms {
        let u = eval_lin(&t.u, x);
        let v = eval_lin(&t.v, x);
        let w = eval_lin(&t.w, x);
        for a in 0..8 {
            if u[a] == 0.0 {
                continue;
            }
            for b in 0..8 {
                let uv = u[a] * v[b];
                if uv == 0.0 {
                    continue;
                }
                for c in 0..8 {
                    d[a][b][c] += uv * w[c];
                }
            }
        }
    }
    d
}

fn verify_ansatz_equivariance(ans: &Ansatz, check_tau: bool) {
    let mut rng = Rng(0x123456789abcdef0 ^ (ans.n_vars as u64));
    let x: Vec<f64> = (0..ans.n_vars).map(|_| rng.next_normal()).collect();
    let d = eval_full_tensor(ans, &x);
    let elems = s3_elements();
    let mut max_s3 = 0.0f64;
    for &(pi, sg) in &elems {
        for a in 0..8 {
            for b in 0..8 {
                for c in 0..8 {
                    let s = (sg[a] * sg[b] * sg[c]) as f64;
                    let diff = (d[pi[a]][pi[b]][pi[c]] - s * d[a][b][c]).abs();
                    if diff > max_s3 {
                        max_s3 = diff;
                    }
                }
            }
        }
    }
    assert!(
        max_s3 < 1e-11,
        "Ansatz {} failed S3 equivariance: {}",
        ans.name,
        max_s3
    );
    if check_tau {
        let mut max_tau = 0.0f64;
        for a in 0..8 {
            for b in 0..8 {
                for c in 0..8 {
                    let s = (EPS[a] * EPS[b] * EPS[c]) as f64;
                    let diff = (d[b][a][c] - s * d[a][b][c]).abs();
                    if diff > max_tau {
                        max_tau = diff;
                    }
                }
            }
        }
        assert!(
            max_tau < 1e-11,
            "Ansatz {} failed tau equivariance: {}",
            ans.name,
            max_tau
        );
    }
}

fn eval_res_jac(ans: &Ansatz, x: &[f64], f: &mut [f64], j: &mut [f64]) {
    let n = ans.n_vars;
    for v in f.iter_mut() {
        *v = 0.0;
    }
    for v in j.iter_mut() {
        *v = 0.0;
    }
    let nt = ans.terms.len();
    let mut us = Vec::with_capacity(nt);
    let mut vs = Vec::with_capacity(nt);
    let mut ws = Vec::with_capacity(nt);
    for t in &ans.terms {
        us.push(eval_lin(&t.u, x));
        vs.push(eval_lin(&t.v, x));
        ws.push(eval_lin(&t.w, x));
    }
    for (row, &(a, b, c, rhs)) in ans.eqs.iter().enumerate() {
        let mut val = -rhs;
        let row_off = row * n;
        for ti in 0..nt {
            let ua = us[ti][a];
            let vb = vs[ti][b];
            let wc = ws[ti][c];
            val += ua * vb * wc;
            let vw = vb * wc;
            let uw = ua * wc;
            let uv = ua * vb;
            let t = &ans.terms[ti];
            for &(var, coef) in &t.u[a] {
                j[row_off + var] += coef * vw;
            }
            for &(var, coef) in &t.v[b] {
                j[row_off + var] += coef * uw;
            }
            for &(var, coef) in &t.w[c] {
                j[row_off + var] += coef * uv;
            }
        }
        f[row] = val;
    }
}

fn eval_res_only(ans: &Ansatz, x: &[f64], f: &mut [f64]) -> f64 {
    let nt = ans.terms.len();
    let mut us = Vec::with_capacity(nt);
    let mut vs = Vec::with_capacity(nt);
    let mut ws = Vec::with_capacity(nt);
    for t in &ans.terms {
        us.push(eval_lin(&t.u, x));
        vs.push(eval_lin(&t.v, x));
        ws.push(eval_lin(&t.w, x));
    }
    let mut ss = 0.0;
    for (row, &(a, b, c, rhs)) in ans.eqs.iter().enumerate() {
        let mut val = -rhs;
        for ti in 0..nt {
            val += us[ti][a] * vs[ti][b] * ws[ti][c];
        }
        f[row] = val;
        ss += val * val;
    }
    ss.sqrt()
}

fn full_512_max_err(ans: &Ansatz, x: &[f64], oct: &[[[i32; 8]; 8]; 8]) -> f64 {
    let d = eval_full_tensor(ans, x);
    let mut me = 0.0f64;
    for a in 0..8 {
        for b in 0..8 {
            for c in 0..8 {
                let err = (d[a][b][c] - oct[a][b][c] as f64).abs();
                if err > me {
                    me = err;
                }
            }
        }
    }
    me
}

// ---------------------------------------------------------------------------
// Dense linear algebra: Cholesky + Gaussian elimination with complete/partial pivot
// ---------------------------------------------------------------------------

fn solve_spd_cholesky(a_in: &[f64], b: &[f64], n: usize) -> Option<Vec<f64>> {
    let mut l = vec![0.0f64; n * n];
    for i in 0..n {
        for j in 0..=i {
            let mut sum = a_in[i * n + j];
            for k in 0..j {
                sum -= l[i * n + k] * l[j * n + k];
            }
            if i == j {
                if sum <= 1e-30 || !sum.is_finite() {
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

/// Numerical rank via Gaussian elimination with complete pivoting.
/// Returns (rank, smallest_kept_pivot, largest_dropped_pivot).
fn numerical_rank_pivots(mat: &[f64], m: usize, n: usize, tol: f64) -> (usize, f64, f64) {
    let mut a = mat.to_vec();
    let kmax = m.min(n);
    let mut rank = 0usize;
    let mut min_kept = f64::INFINITY;
    let mut max_drop = 0.0f64;
    for k in 0..kmax {
        let mut best_val = 0.0;
        let mut best_r = k;
        let mut best_c = k;
        for r in k..m {
            for c in k..n {
                let v = a[r * n + c].abs();
                if v > best_val {
                    best_val = v;
                    best_r = r;
                    best_c = c;
                }
            }
        }
        if best_val < tol {
            max_drop = best_val;
            break;
        }
        if best_r != k {
            for c in k..n {
                a.swap(k * n + c, best_r * n + c);
            }
        }
        if best_c != k {
            for r in 0..m {
                a.swap(r * n + k, r * n + best_c);
            }
        }
        let piv = a[k * n + k];
        if piv.abs() < min_kept {
            min_kept = piv.abs();
        }
        rank += 1;
        for r in (k + 1)..m {
            let fac = a[r * n + k] / piv;
            if fac == 0.0 {
                continue;
            }
            a[r * n + k] = 0.0;
            for c in (k + 1)..n {
                a[r * n + c] -= fac * a[k * n + c];
            }
        }
    }
    (rank, min_kept, max_drop)
}

// ---------------------------------------------------------------------------
// Diagnostics on a rank-24 decomposition: signatures, E_tot, HHH_norm
// ---------------------------------------------------------------------------

fn term_metrics(ans: &Ansatz, x: &[f64], oct: &[[[i32; 8]; 8]; 8]) -> (Vec<f64>, f64, f64) {
    let mut sigs = Vec::with_capacity(ans.terms.len());
    let mut e_tot = 0.0;
    for t in &ans.terms {
        let u = eval_lin(&t.u, x);
        let v = eval_lin(&t.v, x);
        let w = eval_lin(&t.w, x);
        let un: f64 = u.iter().map(|z| z * z).sum();
        let vn: f64 = v.iter().map(|z| z * z).sum();
        let wn: f64 = w.iter().map(|z| z * z).sum();
        e_tot += un * vn * wn;
        let mut s = 0.0;
        for a in 0..8 {
            if u[a] == 0.0 {
                continue;
            }
            for b in 0..8 {
                let uv = u[a] * v[b];
                if uv == 0.0 {
                    continue;
                }
                for c in 0..8 {
                    if oct[a][b][c] != 0 {
                        s += (oct[a][b][c] as f64) * uv * w[c];
                    }
                }
            }
        }
        sigs.push(s);
    }
    // HHH Frobenius norm of first 6 terms (if ans has >= 6 terms in H)
    let mut hhh_sq = 0.0;
    if ans.terms.len() >= 6 {
        let mut d6 = [[[0.0f64; 8]; 8]; 8];
        for t in &ans.terms[0..6] {
            let u = eval_lin(&t.u, x);
            let v = eval_lin(&t.v, x);
            let w = eval_lin(&t.w, x);
            for a in 0..8 {
                for b in 0..8 {
                    let uv = u[a] * v[b];
                    for c in 0..8 {
                        d6[a][b][c] += uv * w[c];
                    }
                }
            }
        }
        for a in 0..8 {
            for b in 0..8 {
                for c in 0..8 {
                    hhh_sq += d6[a][b][c] * d6[a][b][c];
                }
            }
        }
    }
    (sigs, e_tot, hhh_sq.sqrt())
}

// ---------------------------------------------------------------------------
// Levenberg-Marquardt solver (works for both over- and under-determined systems)
// ---------------------------------------------------------------------------

fn run_lm(ans: &Ansatz, x_init: &[f64], max_iters: usize, max_box: f64) -> (Vec<f64>, f64, f64) {
    let m = ans.eqs.len();
    let n = ans.n_vars;
    let mut x = x_init.to_vec();
    let mut f = vec![0.0; m];
    let mut f_try = vec![0.0; m];
    let mut j = vec![0.0; m * n];
    let mut jtj = vec![0.0; n * n];
    let mut jtf = vec![0.0; n];
    let mut a_mat = vec![0.0; n * n];
    let mut x_try = vec![0.0; n];

    let mut res = eval_res_only(ans, &x, &mut f);
    let mut lambda = 1e-2f64;

    for _it in 0..max_iters {
        if res < 1e-13 {
            break;
        }
        eval_res_jac(ans, &x, &mut f, &mut j);
        // Compute J^T J and -J^T f
        for v in jtj.iter_mut() {
            *v = 0.0;
        }
        for v in jtf.iter_mut() {
            *v = 0.0;
        }
        for r in 0..m {
            let fr = f[r];
            let row = &j[r * n..(r + 1) * n];
            for c1 in 0..n {
                let v1 = row[c1];
                if v1 == 0.0 {
                    continue;
                }
                jtf[c1] -= v1 * fr;
                for c2 in 0..=c1 {
                    jtj[c1 * n + c2] += v1 * row[c2];
                }
            }
        }
        for c1 in 0..n {
            for c2 in 0..c1 {
                jtj[c2 * n + c1] = jtj[c1 * n + c2];
            }
        }

        let mut accepted = false;
        for _ in 0..14 {
            a_mat.copy_from_slice(&jtj);
            for i in 0..n {
                let diag = a_mat[i * n + i];
                a_mat[i * n + i] += lambda * (diag.max(1e-6) + 1e-4);
            }
            if let Some(dx) = solve_spd_cholesky(&a_mat, &jtf, n) {
                let mut ok = true;
                let mut max_abs = 0.0f64;
                for i in 0..n {
                    let v = x[i] + dx[i];
                    if !v.is_finite() {
                        ok = false;
                        break;
                    }
                    if v.abs() > max_abs {
                        max_abs = v.abs();
                    }
                    x_try[i] = v;
                }
                if ok && max_abs <= max_box {
                    let r_try = eval_res_only(ans, &x_try, &mut f_try);
                    if r_try < res {
                        x.copy_from_slice(&x_try);
                        f.copy_from_slice(&f_try);
                        res = r_try;
                        lambda = (lambda * 0.3).max(1e-13);
                        accepted = true;
                        break;
                    }
                }
            }
            lambda = (lambda * 5.0).min(1e10);
        }
        if !accepted && lambda >= 1e9 {
            break;
        }
    }

    let max_x = x.iter().map(|v| v.abs()).fold(0.0f64, f64::max);
    (x, res, max_x)
}

// ---------------------------------------------------------------------------
// Mode 1: Comprehensive S3 x <tau> sweep
// ---------------------------------------------------------------------------

struct TauConfigSpec {
    name: &'static str,
    orbits: Vec<TauOrbit>,
}

fn build_tau_catalog() -> Vec<TauConfigSpec> {
    use TauOrbit::*;
    vec![
        // Category A: 1 Fix2_self + 1 Fix2_pair + 1 Orb6_self + 1 Orb6_pair (24 terms)
        TauConfigSpec { name: "f2p2_f2pair_o6p2_o6pair", orbits: vec![F2P2, F2Pair, O6P2, O6Pair] },
        TauConfigSpec { name: "f2id_f2pair_o6p2_o6pair", orbits: vec![F2Id, F2Pair, O6P2, O6Pair] },
        TauConfigSpec { name: "f2p2_f2pair_o6id_o6pair", orbits: vec![F2P2, F2Pair, O6Id, O6Pair] },
        TauConfigSpec { name: "f2id_f2pair_o6id_o6pair", orbits: vec![F2Id, F2Pair, O6Id, O6Pair] },

        // Category B: 3 Fix2_self + 1 Orb6_self + 1 Orb6_pair (24 terms)
        TauConfigSpec { name: "3f2p2_o6p2_o6pair", orbits: vec![F2P2, F2P2, F2P2, O6P2, O6Pair] },
        TauConfigSpec { name: "2f2p2_1f2id_o6p2_o6pair", orbits: vec![F2P2, F2P2, F2Id, O6P2, O6Pair] },
        TauConfigSpec { name: "1f2p2_2f2id_o6p2_o6pair", orbits: vec![F2P2, F2Id, F2Id, O6P2, O6Pair] },
        TauConfigSpec { name: "3f2id_o6p2_o6pair", orbits: vec![F2Id, F2Id, F2Id, O6P2, O6Pair] },
        TauConfigSpec { name: "3f2p2_o6id_o6pair", orbits: vec![F2P2, F2P2, F2P2, O6Id, O6Pair] },
        TauConfigSpec { name: "2f2p2_1f2id_o6id_o6pair", orbits: vec![F2P2, F2P2, F2Id, O6Id, O6Pair] },

        // Category C: 1 Fix2_self + 1 Fix2_pair + 3 Orb6_self (24 terms)
        TauConfigSpec { name: "f2p2_f2pair_3o6p2", orbits: vec![F2P2, F2Pair, O6P2, O6P2, O6P2] },
        TauConfigSpec { name: "f2id_f2pair_3o6p2", orbits: vec![F2Id, F2Pair, O6P2, O6P2, O6P2] },
        TauConfigSpec { name: "f2p2_f2pair_2o6p2_1o6id", orbits: vec![F2P2, F2Pair, O6P2, O6P2, O6Id] },
        TauConfigSpec { name: "f2id_f2pair_2o6p2_1o6id", orbits: vec![F2Id, F2Pair, O6P2, O6P2, O6Id] },
        TauConfigSpec { name: "f2p2_f2pair_1o6p2_2o6id", orbits: vec![F2P2, F2Pair, O6P2, O6Id, O6Id] },

        // Category D: 3 Fix2_self + 3 Orb6_self (all 6 orbits self-stable! 24 terms)
        TauConfigSpec { name: "3f2p2_3o6p2", orbits: vec![F2P2, F2P2, F2P2, O6P2, O6P2, O6P2] },
        TauConfigSpec { name: "2f2p2_1f2id_3o6p2", orbits: vec![F2P2, F2P2, F2Id, O6P2, O6P2, O6P2] },
        TauConfigSpec { name: "3f2p2_2o6p2_1o6id", orbits: vec![F2P2, F2P2, F2P2, O6P2, O6P2, O6Id] },
        TauConfigSpec { name: "2f2p2_1f2id_2o6p2_1o6id", orbits: vec![F2P2, F2P2, F2Id, O6P2, O6P2, O6Id] },
        TauConfigSpec { name: "1f2p2_2f2id_2o6p2_1o6id", orbits: vec![F2P2, F2Id, F2Id, O6P2, O6P2, O6Id] },

        // Category E: Odd-orbit S3 x <tau> variants (avoids mod-2 parity obstruction! 24 terms)
        TauConfigSpec { name: "odd_f3pair_3o6p2", orbits: vec![F3Pair, O6P2, O6P2, O6P2] },
        TauConfigSpec { name: "odd_f3pair_o6p2_o6pair", orbits: vec![F3Pair, O6P2, O6Pair] },
        TauConfigSpec { name: "odd_f1pair_f2pair_o6p2_o6pair", orbits: vec![F1Pair, F2Pair, O6P2, O6Pair] },
        TauConfigSpec { name: "odd_2f1id_f2pair_o6p2_o6pair", orbits: vec![F1Id, F1Id, F2Pair, O6P2, O6Pair] },
        TauConfigSpec { name: "odd_f1id_f2p2_f3id_o6p2_o6pair", orbits: vec![F1Id, F2P2, F3Id, O6P2, O6Pair] },
    ]
}

fn run_tau_sweep(threads: usize, starts: usize, max_iters: usize, out_json: Option<String>) {
    let oct = build_oct_tensor();
    let specs = build_tau_catalog();
    let t_global = Instant::now();
    println!(
        "=== S3 x <tau> Sweep: {} configs, {} starts/config, {} LM iters, {} threads ===",
        specs.len(),
        starts,
        max_iters,
        threads
    );
    println!(
        "{:<34} {:>4} {:>4} {:>4} {:>7} {:>10} {:>10} {:>7} {:>6} {:>9}",
        "config", "vars", "geom", "eqs", "hits", "best_res", "full512", "max|x|", "Jrk", "E_tot"
    );

    let mut saved_hits: Vec<String> = Vec::new();

    for (ci, spec) in specs.iter().enumerate() {
        let ans = Arc::new(build_tau_ansatz(spec.name, &spec.orbits, &oct));
        assert_eq!(ans.terms.len(), 24, "Config {} rank != 24", spec.name);
        let geom = ans.n_vars - ans.n_scales;
        let next_start = Arc::new(AtomicUsize::new(0));
        let results: Arc<Mutex<Vec<(usize, Vec<f64>, f64, f64)>>> = Arc::new(Mutex::new(Vec::new()));

        let mut handles = Vec::new();
        for tid in 0..threads {
            let ans_c = Arc::clone(&ans);
            let ns_c = Arc::clone(&next_start);
            let res_c = Arc::clone(&results);
            let seed_base = 0x517cc1b727220a95u64
                .wrapping_add((ci as u64).wrapping_mul(0x9e3779b97f4a7c15))
                .wrapping_add((tid as u64).wrapping_mul(0xbf58476d1ce4e5b9));
            handles.push(thread::spawn(move || {
                let mut local = Vec::new();
                loop {
                    let s = ns_c.fetch_add(1, Ordering::Relaxed);
                    if s >= starts {
                        break;
                    }
                    let mut rng = Rng(seed_base ^ ((s as u64).wrapping_mul(0x94d049bb133111eb)));
                    let scale = if s % 2 == 0 { 0.7 } else { 1.3 };
                    let x0: Vec<f64> = (0..ans_c.n_vars).map(|_| rng.next_normal() * scale).collect();
                    let (xf, r, mx) = run_lm(&ans_c, &x0, max_iters, 500.0);
                    local.push((s, xf, r, mx));
                }
                res_c.lock().unwrap().extend(local);
            }));
        }
        for h in handles {
            h.join().unwrap();
        }

        let mut all = results.lock().unwrap();
        all.sort_by(|a, b| a.2.partial_cmp(&b.2).unwrap_or(std::cmp::Ordering::Equal));
        let hits: Vec<_> = all.iter().filter(|item| item.2 < 1e-9 && item.3 < 100.0).collect();
        let best = &all[0];
        let full_err = full_512_max_err(&ans, &best.1, &oct);
        let (sigs, e_tot, hhh_norm) = term_metrics(&ans, &best.1, &oct);

        let mut f_tmp = vec![0.0; ans.eqs.len()];
        let mut j_tmp = vec![0.0; ans.eqs.len() * ans.n_vars];
        eval_res_jac(&ans, &best.1, &mut f_tmp, &mut j_tmp);
        let (jrk, piv_min, piv_drop) = numerical_rank_pivots(&j_tmp, ans.eqs.len(), ans.n_vars, 1e-7);

        println!(
            "{:<34} {:>4} {:>4} {:>4} {:>3}/{:<3} {:>10.3e} {:>10.3e} {:>7.2} {:>3}/{:<2} {:>9.2}",
            spec.name,
            ans.n_vars,
            geom,
            ans.eqs.len(),
            hits.len(),
            starts,
            best.2,
            full_err,
            best.3,
            jrk,
            ans.eqs.len(),
            e_tot
        );

        if !hits.is_empty() {
            println!(
                "  >>> HIT! {} | hits={}/{} | Jrk={}/{} (piv_min={:.2e}, drop={:.2e}) | geom_dim={} | HHH={:.3} | E_tot={:.3}",
                spec.name,
                hits.len(),
                starts,
                jrk,
                ans.eqs.len(),
                piv_min,
                piv_drop,
                (ans.n_vars as isize) - (jrk as isize) - (ans.n_scales as isize),
                hhh_norm,
                e_tot
            );
            // Print unique orbit signatures
            let sig_str: Vec<String> = sigs.iter().map(|s| format!("{:.5}", s)).collect();
            println!("      sigs(24): [{}]", sig_str.join(", "));
            // Save up to 5 distinct lowest-energy hits
            let mut sorted_hits = hits.clone();
            sorted_hits.sort_by(|a, b| {
                let ea = term_metrics(&ans, &a.1, &oct).1;
                let eb = term_metrics(&ans, &b.1, &oct).1;
                ea.partial_cmp(&eb).unwrap()
            });
            for (hi, h_item) in sorted_hits.iter().take(5).enumerate() {
                let fe = full_512_max_err(&ans, &h_item.1, &oct);
                let (hsigs, he, hhhh) = term_metrics(&ans, &h_item.1, &oct);
                let x_json: Vec<String> = h_item.1.iter().map(|v| format!("{:.17e}", v)).collect();
                let s_json: Vec<String> = hsigs.iter().map(|v| format!("{:.10e}", v)).collect();
                saved_hits.push(format!(
                    "{{\"config\":\"{}\",\"hit_idx\":{},\"n_vars\":{},\"n_scales\":{},\"j_rank\":{},\"res\":{:.6e},\"full512\":{:.6e},\"e_tot\":{:.12e},\"hhh_norm\":{:.12e},\"sigs\":[{}],\"x\":[{}]}}",
                    spec.name, hi, ans.n_vars, ans.n_scales, jrk, h_item.2, fe, he, hhhh,
                    s_json.join(","), x_json.join(",")
                ));
            }
        }
    }

    println!("Total tau-sweep elapsed: {:.2} s (saved {} hit records)", t_global.elapsed().as_secs_f64(), saved_hits.len());
    if let Some(path) = out_json {
        let body = format!("[\n{}\n]\n", saved_hits.join(",\n"));
        fs::write(&path, body).expect("write tau json");
        println!("Wrote {}", path);
    }
}

// ---------------------------------------------------------------------------
// Certificate loader for x* (108 variables)
// ---------------------------------------------------------------------------

fn run_tau_deep(threads: usize, starts: usize, max_iters: usize) {
    let oct = build_oct_tensor();
    let ans = Arc::new(build_tau_ansatz(
        "f2p2_f2pair_o6p2_o6pair",
        &[TauOrbit::F2P2, TauOrbit::F2Pair, TauOrbit::O6P2, TauOrbit::O6Pair],
        &oct,
    ));
    println!(
        "=== Deep Diagnostic on f2p2_f2pair_o6p2_o6pair (56 vars, 50 geom, 44 eqs): {} starts x {} iters ===",
        starts, max_iters
    );
    println!("{:<8} {:>8} {:>11} {:>11} {:>9} {:>12}", "box", "hits", "best_res", "full512", "max|x|", "E_tot");
    for &box_lim in &[3.0f64, 6.0, 15.0, 50.0, 500.0] {
        let next_s = Arc::new(AtomicUsize::new(0));
        let results: Arc<Mutex<Vec<(Vec<f64>, f64, f64)>>> = Arc::new(Mutex::new(Vec::new()));
        let mut handles = Vec::new();
        for tid in 0..threads {
            let ans_c = Arc::clone(&ans);
            let ns_c = Arc::clone(&next_s);
            let res_c = Arc::clone(&results);
            handles.push(thread::spawn(move || {
                let mut local = Vec::new();
                loop {
                    let s = ns_c.fetch_add(1, Ordering::Relaxed);
                    if s >= starts {
                        break;
                    }
                    let mut rng = Rng(0x9e3779b97f4a7c15u64 ^ ((s as u64).wrapping_mul(0xbf58476d1ce4e5b9)) ^ ((tid as u64) << 3) ^ (box_lim.to_bits()));
                    let x0: Vec<f64> = (0..ans_c.n_vars).map(|_| rng.next_normal() * 0.8).collect();
                    let (xf, r, mx) = run_lm(&ans_c, &x0, max_iters, box_lim);
                    local.push((xf, r, mx));
                }
                res_c.lock().unwrap().extend(local);
            }));
        }
        for h in handles {
            h.join().unwrap();
        }
        let mut all = results.lock().unwrap();
        all.sort_by(|a, b| a.1.partial_cmp(&b.1).unwrap_or(std::cmp::Ordering::Equal));
        let hits = all.iter().filter(|it| it.1 < 1e-9).count();
        let best = &all[0];
        let fe = full_512_max_err(&ans, &best.0, &oct);
        let (_, e_tot, _) = term_metrics(&ans, &best.0, &oct);
        println!(
            "{:<8.1} {:>4}/{:<3} {:>11.3e} {:>11.3e} {:>9.3} {:>12.2e}",
            box_lim, hits, starts, best.1, fe, best.2, e_tot
        );
    }
}

fn load_xstar_108(cert_path: &str) -> Vec<f64> {
    let txt = fs::read_to_string(cert_path).expect("read cert");
    let mut shift_x: u32 = 26;
    let mut x0 = Vec::new();
    for line in txt.lines() {
        let l = line.trim();
        if l.contains("shift_x=") {
            for tok in l.split_whitespace() {
                if let Some(v) = tok.strip_prefix("shift_x=") {
                    shift_x = v.parse().unwrap();
                }
            }
        } else if let Some(rest) = l.strip_prefix("X0_NUM:") {
            for p in rest.trim().split(',') {
                let p = p.trim();
                if !p.is_empty() {
                    let v: i128 = p.parse().unwrap();
                    x0.push((v as f64) / ((1u64 << shift_x) as f64));
                }
            }
        }
    }
    assert_eq!(x0.len(), 108, "Expected 108 entries in X0_NUM");
    x0
}

// ---------------------------------------------------------------------------
// Mode 2: Riemannian projected-gradient + Gauss-Newton retraction on M_{S3}
// ---------------------------------------------------------------------------

/// Rebalance scaling gauges on the 6 generators of S3_3f2_3o6 so ||u|| = ||v|| = ||w||
/// for each generator. Exact symmetry of F(z)=0, E_tot, HHH_norm, and signatures!
fn rebalance_s3_scales(z: &mut [f64]) {
    // 3 Fix2 pairs in H: coords (0,1,2,3) with squared norms (1, 1, 3, 3)
    for k in 0..3 {
        let b = 12 * k;
        let nu = (z[b]*z[b] + z[b+1]*z[b+1] + 3.0*z[b+2]*z[b+2] + 3.0*z[b+3]*z[b+3]).sqrt();
        let nv = (z[b+4]*z[b+4] + z[b+5]*z[b+5] + 3.0*z[b+6]*z[b+6] + 3.0*z[b+7]*z[b+7]).sqrt();
        let nw = (z[b+8]*z[b+8] + z[b+9]*z[b+9] + 3.0*z[b+10]*z[b+10] + 3.0*z[b+11]*z[b+11]).sqrt();
        if nu > 1e-12 && nv > 1e-12 && nw > 1e-12 {
            let g = (nu * nv * nw).cbrt();
            let su = g / nu;
            let sv = g / nv;
            let sw = g / nw;
            for i in 0..4 {
                z[b + i] *= su;
                z[b + 4 + i] *= sv;
                z[b + 8 + i] *= sw;
            }
        }
    }
    // 3 Orb6 generators in O: coords 0..8
    for k in 0..3 {
        let b = 36 + 24 * k;
        let nu = (0..8).map(|i| z[b+i]*z[b+i]).sum::<f64>().sqrt();
        let nv = (0..8).map(|i| z[b+8+i]*z[b+8+i]).sum::<f64>().sqrt();
        let nw = (0..8).map(|i| z[b+16+i]*z[b+16+i]).sum::<f64>().sqrt();
        if nu > 1e-12 && nv > 1e-12 && nw > 1e-12 {
            let g = (nu * nv * nw).cbrt();
            let su = g / nu;
            let sv = g / nv;
            let sw = g / nw;
            for i in 0..8 {
                z[b + i] *= su;
                z[b + 8 + i] *= sv;
                z[b + 16 + i] *= sw;
            }
        }
    }
}

/// Retract z onto F(z) = 0 using minimum-norm Gauss-Newton steps:
///   dz = -J^T (J J^T)^{-1} F(z)
fn retract_onto_ms3(ans: &Ansatz, z: &mut [f64], max_steps: usize) -> Option<f64> {
    let m = 88usize;
    let n = 108usize;
    let mut f = vec![0.0; m];
    let mut j = vec![0.0; m * n];
    let mut jjt = vec![0.0; m * m];

    for _ in 0..max_steps {
        eval_res_jac(ans, z, &mut f, &mut j);
        let inf_norm = f.iter().map(|v| v.abs()).fold(0.0f64, f64::max);
        if inf_norm < 1e-13 {
            return Some(inf_norm);
        }
        for v in jjt.iter_mut() {
            *v = 0.0;
        }
        for r1 in 0..m {
            let row1 = &j[r1 * n..(r1 + 1) * n];
            for r2 in 0..=r1 {
                let row2 = &j[r2 * n..(r2 + 1) * n];
                let mut s = 0.0;
                for c in 0..n {
                    s += row1[c] * row2[c];
                }
                jjt[r1 * m + r2] = s;
                jjt[r2 * m + r1] = s;
            }
        }
        let y = solve_spd_cholesky(&jjt, &f, m)?;
        let mut step_sq = 0.0;
        for c in 0..n {
            let mut dz = 0.0;
            for r in 0..m {
                dz += j[r * n + c] * y[r];
            }
            if !dz.is_finite() {
                return None;
            }
            z[c] -= dz;
            step_sq += dz * dz;
        }
        if step_sq > 100.0 {
            return None;
        }
    }
    let res_l2 = eval_res_only(ans, z, &mut f);
    let inf_norm = f.iter().map(|v| v.abs()).fold(0.0f64, f64::max);
    if res_l2 < 1e-11 {
        Some(inf_norm)
    } else {
        None
    }
}

#[derive(Clone, Copy, Debug)]
enum ObjKind {
    ETot,       // sum_{r=0..23} ||u_r||^2 ||v_r||^2 ||w_r||^2
    HhhNormSq,  // ||T_HHH^(6)||_F^2
    Mixed,      // E_tot + 0.5 * ||T_HHH^(6)||_F^2
    EqSig,      // (s0-s1)^2 + (s3-s4)^2 + 1e-3 * E_tot (pull toward tau-compatible signature stratum!)
    ZeroSig0,   // s0^2 + 1e-3 * E_tot
}

fn eval_objective_s3(ans: &Ansatz, z: &[f64], oct: &[[[i32; 8]; 8]; 8], kind: ObjKind) -> f64 {
    match kind {
        ObjKind::ETot => {
            let mut e = 0.0;
            for k in 0..3 {
                let b = 12 * k;
                let nu = z[b]*z[b] + z[b+1]*z[b+1] + 3.0*z[b+2]*z[b+2] + 3.0*z[b+3]*z[b+3];
                let nv = z[b+4]*z[b+4] + z[b+5]*z[b+5] + 3.0*z[b+6]*z[b+6] + 3.0*z[b+7]*z[b+7];
                let nw = z[b+8]*z[b+8] + z[b+9]*z[b+9] + 3.0*z[b+10]*z[b+10] + 3.0*z[b+11]*z[b+11];
                e += 2.0 * nu * nv * nw;
            }
            for k in 0..3 {
                let b = 36 + 24 * k;
                let nu: f64 = (0..8).map(|i| z[b+i]*z[b+i]).sum();
                let nv: f64 = (0..8).map(|i| z[b+8+i]*z[b+8+i]).sum();
                let nw: f64 = (0..8).map(|i| z[b+16+i]*z[b+16+i]).sum();
                e += 6.0 * nu * nv * nw;
            }
            e
        }
        ObjKind::HhhNormSq => {
            let (_, _, hhh) = term_metrics(ans, z, oct);
            hhh * hhh
        }
        ObjKind::Mixed => {
            let (_, e, hhh) = term_metrics(ans, z, oct);
            e + 0.5 * hhh * hhh
        }
        ObjKind::EqSig => {
            let (sigs, e, _) = term_metrics(ans, z, oct);
            // Orbits are at indices 0, 2, 4 (Fix2) and 6, 12, 18 (Orb6)
            let d1 = sigs[0] - sigs[2];
            let d2 = sigs[6] - sigs[12];
            100.0 * (d1 * d1 + d2 * d2) + 1e-3 * e
        }
        ObjKind::ZeroSig0 => {
            let (sigs, e, _) = term_metrics(ans, z, oct);
            100.0 * (sigs[0] * sigs[0]) + 1e-3 * e
        }
    }
}

fn eval_grad_fd(ans: &Ansatz, z: &[f64], oct: &[[[i32; 8]; 8]; 8], kind: ObjKind) -> Vec<f64> {
    let n = z.len();
    let mut g = vec![0.0; n];
    let mut zt = z.to_vec();
    let h = 1e-6;
    for i in 0..n {
        let orig = zt[i];
        zt[i] = orig + h;
        let fp = eval_objective_s3(ans, &zt, oct, kind);
        zt[i] = orig - h;
        let fm = eval_objective_s3(ans, &zt, oct, kind);
        zt[i] = orig;
        g[i] = (fp - fm) / (2.0 * h);
    }
    g
}

fn project_onto_tangent(j: &[f64], g: &[f64], m: usize, n: usize) -> Option<Vec<f64>> {
    let mut jjt = vec![0.0; m * m];
    let mut jg = vec![0.0; m];
    for r1 in 0..m {
        let row1 = &j[r1 * n..(r1 + 1) * n];
        let mut s = 0.0;
        for c in 0..n {
            s += row1[c] * g[c];
        }
        jg[r1] = s;
        for r2 in 0..=r1 {
            let row2 = &j[r2 * n..(r2 + 1) * n];
            let mut d = 0.0;
            for c in 0..n {
                d += row1[c] * row2[c];
            }
            jjt[r1 * m + r2] = d;
            jjt[r2 * m + r1] = d;
        }
    }
    let lam = solve_spd_cholesky(&jjt, &jg, m)?;
    let mut gt = g.to_vec();
    for r in 0..m {
        let lr = lam[r];
        let row = &j[r * n..(r + 1) * n];
        for c in 0..n {
            gt[c] -= lr * row[c];
        }
    }
    Some(gt)
}

/// Riemannian projected gradient descent with Barzilai-Borwein step & Armijo backtracking
/// directly on M_{S3} (keeping ||F(z)||_inf < 1e-13 at every step).
fn optimize_on_ms3(
    ans: &Ansatz,
    z_start: &[f64],
    oct: &[[[i32; 8]; 8]; 8],
    kind: ObjKind,
    max_steps: usize,
) -> (Vec<f64>, f64, f64, usize) {
    let m = 88usize;
    let n = 108usize;
    let mut z = z_start.to_vec();
    rebalance_s3_scales(&mut z);
    if retract_onto_ms3(ans, &mut z, 10).is_none() {
        return (z, f64::INFINITY, f64::INFINITY, 0);
    }
    let mut val = eval_objective_s3(ans, &z, oct, kind);
    let mut f = vec![0.0; m];
    let mut j = vec![0.0; m * n];
    let mut alpha_init = 0.05f64;
    let mut last_gnorm = f64::INFINITY;
    let mut steps_done = 0usize;

    for step in 0..max_steps {
        steps_done = step + 1;
        eval_res_jac(ans, &z, &mut f, &mut j);
        let g = eval_grad_fd(ans, &z, oct, kind);
        let Some(gt) = project_onto_tangent(&j, &g, m, n) else {
            break;
        };
        let gnorm = gt.iter().map(|v| v * v).sum::<f64>().sqrt();
        last_gnorm = gnorm;
        if gnorm < 1e-8 {
            break;
        }
        // Normalize direction to avoid huge initial jumps
        let d_scale = 1.0 / gnorm.max(1.0);
        let mut alpha = alpha_init;
        let mut accepted = false;
        for _ in 0..24 {
            let mut z_try = z.clone();
            for i in 0..n {
                z_try[i] -= alpha * d_scale * gt[i];
            }
            if retract_onto_ms3(ans, &mut z_try, 8).is_some() {
                let v_try = eval_objective_s3(ans, &z_try, oct, kind);
                if v_try < val - 1e-12 * alpha * gnorm {
                    rebalance_s3_scales(&mut z_try);
                    if retract_onto_ms3(ans, &mut z_try, 4).is_some() {
                        z = z_try;
                        val = v_try;
                        alpha_init = (alpha * 1.4).min(2.0);
                        accepted = true;
                        break;
                    }
                }
            }
            alpha *= 0.5;
            if alpha < 1e-11 {
                break;
            }
        }
        if !accepted {
            break;
        }
    }
    (z, val, last_gnorm, steps_done)
}

fn run_norm_min(cert_path: &str, threads: usize, rand_seeds: usize, max_steps: usize, out_json: Option<String>) {
    let oct = build_oct_tensor();
    let ans = Arc::new(build_s3_full_ansatz(&oct));
    let mut xstar = load_xstar_108(cert_path);
    retract_onto_ms3(&ans, &mut xstar, 12).expect("x* retract");
    let (s0, e0, h0) = term_metrics(&ans, &xstar, &oct);
    println!("=== Riemannian Continuation on M_S3 (88 eqs in 108 vars) ===");
    println!(
        "Start x*: E_tot = {:.6}, HHH_norm = {:.6}, sigs = [{:.5}, {:.5}, {:.5} | {:.5}, {:.5}, {:.5}]",
        e0, h0, s0[0], s0[2], s0[4], s0[6], s0[12], s0[18]
    );

    // 1. Harvest additional diverse smooth starting points on M_S3 via fast LM
    println!("Harvesting fresh smooth points on M_S3 ({} LM starts on {} threads)...", rand_seeds, threads);
    let pool: Arc<Mutex<Vec<(String, Vec<f64>)>>> = Arc::new(Mutex::new(vec![("xstar".to_string(), xstar.clone())]));
    let next_s = Arc::new(AtomicUsize::new(0));
    let mut handles = Vec::new();
    for tid in 0..threads {
        let ans_c = Arc::clone(&ans);
        let pool_c = Arc::clone(&pool);
        let ns_c = Arc::clone(&next_s);
        handles.push(thread::spawn(move || {
            let mut local = Vec::new();
            loop {
                let s = ns_c.fetch_add(1, Ordering::Relaxed);
                if s >= rand_seeds {
                    break;
                }
                let mut rng = Rng(0x243f6a8885a308d3u64 ^ ((s as u64).wrapping_mul(0x9e3779b97f4a7c15)) ^ (tid as u64));
                let x0: Vec<f64> = (0..108).map(|_| rng.next_normal() * 0.8).collect();
                let (mut xf, r, mx) = run_lm(&ans_c, &x0, 500, 100.0);
                if r < 1e-11 && mx < 50.0 {
                    rebalance_s3_scales(&mut xf);
                    if retract_onto_ms3(&ans_c, &mut xf, 8).is_some() {
                        local.push((format!("rand_{}", s), xf));
                    }
                }
            }
            pool_c.lock().unwrap().extend(local);
        }));
    }
    for h in handles {
        h.join().unwrap();
    }

    let starts_vec = pool.lock().unwrap().clone();
    println!("Collected {} smooth starting points on M_S3 (including x*).", starts_vec.len());

    // 2. Run Riemannian minimization for each objective across all collected starting points
    let objectives = [
        ("etot", ObjKind::ETot),
        ("hhh", ObjKind::HhhNormSq),
        ("mixed", ObjKind::Mixed),
        ("eqsig", ObjKind::EqSig),
        ("zerosig0", ObjKind::ZeroSig0),
    ];

    let mut tasks: Vec<(String, String, ObjKind, Vec<f64>)> = Vec::new();
    for (sname, z0) in &starts_vec {
        for &(oname, okind) in &objectives {
            // Run all 5 objectives on xstar and first 15 random points; etot + hhh on the rest
            if sname == "xstar" || tasks.len() < 80 || matches!(okind, ObjKind::ETot | ObjKind::HhhNormSq) {
                tasks.push((sname.clone(), oname.to_string(), okind, z0.clone()));
            }
        }
    }

    println!("Running {} Riemannian continuation jobs (max_steps={}) on {} threads...", tasks.len(), max_steps, threads);
    let tasks = Arc::new(tasks);
    let next_t = Arc::new(AtomicUsize::new(0));
    let out_rows: Arc<Mutex<Vec<(String, String, Vec<f64>, f64, f64, f64, f64, Vec<f64>, usize)>>> =
        Arc::new(Mutex::new(Vec::new()));

    let mut handles2 = Vec::new();
    for _ in 0..threads {
        let ans_c = Arc::clone(&ans);
        let tasks_c = Arc::clone(&tasks);
        let nt_c = Arc::clone(&next_t);
        let out_c = Arc::clone(&out_rows);
        handles2.push(thread::spawn(move || {
            let mut local = Vec::new();
            loop {
                let idx = nt_c.fetch_add(1, Ordering::Relaxed);
                if idx >= tasks_c.len() {
                    break;
                }
                let (ref sname, ref oname, okind, ref z0) = tasks_c[idx];
                let (zf, val, gnorm, steps) = optimize_on_ms3(&ans_c, z0, &oct, okind, max_steps);
                let fe = full_512_max_err(&ans_c, &zf, &oct);
                let (sigs, etot, hhh) = term_metrics(&ans_c, &zf, &oct);
                let s6 = vec![sigs[0], sigs[2], sigs[4], sigs[6], sigs[12], sigs[18]];
                local.push((sname.clone(), oname.clone(), zf, val, gnorm, etot, hhh, s6, steps));
                if fe > 1e-9 {
                    eprintln!("WARN: {}:{} drifted full512={:.2e}", sname, oname, fe);
                }
            }
            out_c.lock().unwrap().extend(local);
        }));
    }
    for h in handles2 {
        h.join().unwrap();
    }

    let rows = out_rows.lock().unwrap();
    for &(oname, _) in &objectives {
        let mut sub: Vec<_> = rows.iter().filter(|r| r.1 == oname).collect();
        sub.sort_by(|a, b| a.3.partial_cmp(&b.3).unwrap_or(std::cmp::Ordering::Equal));
        println!("\n--- Top results for objective '{}' ({} runs) ---", oname, sub.len());
        println!(
            "{:<10} {:>10} {:>9} {:>8} {:>9} {:>5}  {}",
            "start", "obj_val", "E_tot", "HHH", "|grad_T|", "steps", "signatures [f0,f1,f2 | o0,o1,o2]"
        );
        for r in sub.iter().take(8) {
            println!(
                "{:<10} {:>10.5} {:>9.4} {:>8.4} {:>9.2e} {:>5}  [{:+.5}, {:+.5}, {:+.5} | {:+.5}, {:+.5}, {:+.5}]",
                r.0, r.3, r.5, r.6, r.4, r.8,
                r.7[0], r.7[1], r.7[2], r.7[3], r.7[4], r.7[5]
            );
        }
    }

    // Export top results per objective to JSON for 220-digit mpmath polishing & PSLQ!
    if let Some(path) = out_json {
        let mut recs = Vec::new();
        for &(oname, _) in &objectives {
            let mut sub: Vec<_> = rows.iter().filter(|r| r.1 == oname).collect();
            sub.sort_by(|a, b| a.3.partial_cmp(&b.3).unwrap_or(std::cmp::Ordering::Equal));
            for (rank_i, r) in sub.iter().take(6).enumerate() {
                let fe = full_512_max_err(&ans, &r.2, &oct);
                let x_json: Vec<String> = r.2.iter().map(|v| format!("{:.17e}", v)).collect();
                let s_json: Vec<String> = r.7.iter().map(|v| format!("{:.12e}", v)).collect();
                recs.push(format!(
                    "{{\"objective\":\"{}\",\"rank\":{},\"start\":\"{}\",\"obj_val\":{:.12e},\"e_tot\":{:.12e},\"hhh_norm\":{:.12e},\"grad_tan\":{:.6e},\"full512\":{:.6e},\"steps\":{},\"s6\":[{}],\"z108\":[{}]}}",
                    oname, rank_i, r.0, r.3, r.5, r.6, r.4, fe, r.8, s_json.join(","), x_json.join(",")
                ));
            }
        }
        // Keep rows borrow alive cleanly
        let _ = rows.len();
        fs::write(&path, format!("[\n{}\n]\n", recs.join(",\n"))).expect("write norm json");
        println!("\nWrote {} candidate records to {}", recs.len(), path);
    }
}

fn main() {
    let args: Vec<String> = env::args().collect();
    if args.len() < 2 {
        eprintln!("Usage:");
        eprintln!("  oct_tau_and_norm tau-sweep [--threads 12] [--starts 200] [--iters 1200] [--out path.json]");
        eprintln!("  oct_tau_and_norm norm-min  [--cert path] [--threads 12] [--rand-seeds 120] [--steps 1500] [--out path.json]");
        std::process::exit(1);
    }
    let mut threads = 12usize;
    let mut starts = 200usize;
    let mut iters = 1200usize;
    let mut rand_seeds = 120usize;
    let mut steps = 1500usize;
    let mut cert = "runs/20261202T0830Z-octonion-r24-real-cert/results/oct_r24_s3_krawczyk.cert.txt".to_string();
    let mut out: Option<String> = None;

    let mut i = 2;
    while i < args.len() {
        match args[i].as_str() {
            "--threads" => { threads = args[i+1].parse().unwrap(); i += 2; }
            "--starts" => { starts = args[i+1].parse().unwrap(); i += 2; }
            "--iters" => { iters = args[i+1].parse().unwrap(); i += 2; }
            "--rand-seeds" => { rand_seeds = args[i+1].parse().unwrap(); i += 2; }
            "--steps" => { steps = args[i+1].parse().unwrap(); i += 2; }
            "--cert" => { cert = args[i+1].clone(); i += 2; }
            "--out" => { out = Some(args[i+1].clone()); i += 2; }
            other => { eprintln!("Unknown arg: {}", other); std::process::exit(1); }
        }
    }

    match args[1].as_str() {
        "tau-sweep" => run_tau_sweep(threads, starts, iters, out),
        "tau-deep" => run_tau_deep(threads, starts, iters),
        "norm-min" => run_norm_min(&cert, threads, rand_seeds, steps, out),
        other => { eprintln!("Unknown mode: {}", other); std::process::exit(1); }
    }
}
