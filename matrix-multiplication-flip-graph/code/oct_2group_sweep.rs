//! 8-thread Rust Levenberg-Marquardt explorer for purely rational 2-group symmetries
//! of the 8x8x8 Cayley-Dickson octonion multiplication tensor T_O at rank 24:
//!   - V4 = <sigma_123, sigma_145> < G2          (|G|=4,  128 eqs, pure diagonal +-1)
//!   - C2^3 = <sigma_123, sigma_145, sigma_246>  (|G|=8,   64 eqs, pure diagonal +-1)
//!   - <M_e1> = <(L_e1, R_e1, B_e1)> < Spin(8)   (|G|=2,  256 eqs, ZERO mod-2 obstruction)
//!   - <M_e1, M_e2> < Spin(8)                    (|G|=4,  128 eqs, ZERO mod-2 obstruction)
//!   - <sigma_123, M_e1> < Spin(8)               (|G|=4,  128 eqs)
//!   - V4 x <M_e1> < Spin(8)                     (|G|=8,   64 eqs)
//!   - C2^3 x <M_e1> < Spin(8)                   (|G|=16,  32 eqs)
//!   - V4 x <M_e1, M_e2> < Spin(8)               (|G|=16,  32 eqs)
//!
//! Every ansatz is automatically verified for exact G-equivariance (<1e-11 on all 512 entries)
//! before optimization, and every converged hit is verified on all 512 Brent equations.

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
// Cayley-Dickson octonions & signed-permutation autotopies
// ---------------------------------------------------------------------------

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

fn build_oct_tables() -> ([[[i32; 8]; 8]; 8], [[usize; 8]; 8], [[i32; 8]; 8]) {
    let mut t = [[[0i32; 8]; 8]; 8];
    let mut idx = [[0usize; 8]; 8];
    let mut sgn = [[0i32; 8]; 8];
    for a in 0..8 {
        let mut ea = [0i32; 8];
        ea[a] = 1;
        for b in 0..8 {
            let mut eb = [0i32; 8];
            eb[b] = 1;
            let p = cd_mul(&ea, &eb);
            for c in 0..8 {
                t[a][b][c] = p[c];
                if p[c] != 0 {
                    idx[a][b] = c;
                    sgn[a][b] = p[c];
                }
            }
        }
    }
    (t, idx, sgn)
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
struct SP {
    pi: [usize; 8],
    s: [i32; 8],
}

impl SP {
    const ID: SP = SP { pi: [0,1,2,3,4,5,6,7], s: [1; 8] };
    fn diag(s: [i32; 8]) -> Self { Self { pi: [0,1,2,3,4,5,6,7], s } }
    fn mul(self, o: Self) -> Self {
        let mut pi = [0usize; 8];
        let mut s = [0i32; 8];
        for i in 0..8 {
            pi[i] = self.pi[o.pi[i]];
            s[i] = o.s[i] * self.s[o.pi[i]];
        }
        Self { pi, s }
    }
}

#[derive(Clone, Copy, Debug)]
struct Auto {
    a: SP,
    b: SP,
    c: SP,
}

impl Auto {
    const ID: Auto = Auto { a: SP::ID, b: SP::ID, c: SP::ID };
    fn diag_g2(s: [i32; 8]) -> Self {
        let sp = SP::diag(s);
        Self { a: sp, b: sp, c: sp }
    }
    fn moufang(k: usize, idx: &[[usize; 8]; 8], sgn: &[[i32; 8]; 8]) -> Self {
        let mut l_pi = [0usize; 8]; let mut l_s = [0i32; 8];
        let mut r_pi = [0usize; 8]; let mut r_s = [0i32; 8];
        let mut b_pi = [0usize; 8]; let mut b_s = [0i32; 8];
        for i in 0..8 {
            l_pi[i] = idx[k][i]; l_s[i] = sgn[k][i];
            r_pi[i] = idx[i][k]; r_s[i] = sgn[i][k];
            let j = idx[k][i]; let sj = sgn[k][i];
            b_pi[i] = idx[j][k]; b_s[i] = sj * sgn[j][k];
        }
        Self {
            a: SP { pi: l_pi, s: l_s },
            b: SP { pi: r_pi, s: r_s },
            c: SP { pi: b_pi, s: b_s },
        }
    }
    fn mul(self, o: Self) -> Self {
        Self { a: self.a.mul(o.a), b: self.b.mul(o.b), c: self.c.mul(o.c) }
    }
    /// Canonical key for action on O^{otimes 3} (mod overall (-I,-I,+I) sign ambiguities)
    fn canon_key(self) -> ([usize; 8], [i32; 8], [usize; 8], [i32; 8], [usize; 8], [i32; 8]) {
        let fa = self.a.s[0];
        let fb = self.b.s[0];
        let fc = fa * fb;
        let sa = std::array::from_fn(|i| self.a.s[i] * fa);
        let sb = std::array::from_fn(|i| self.b.s[i] * fb);
        let sc = std::array::from_fn(|i| self.c.s[i] * fc);
        (self.a.pi, sa, self.b.pi, sb, self.c.pi, sc)
    }
}

fn close_group(gens: &[Auto]) -> Vec<Auto> {
    let mut map = BTreeMap::new();
    map.insert(Auto::ID.canon_key(), Auto::ID);
    let mut q = vec![Auto::ID];
    while let Some(cur) = q.pop() {
        for &g in gens {
            let nxt = cur.mul(g);
            let k = nxt.canon_key();
            if !map.contains_key(&k) {
                map.insert(k, nxt);
                q.push(nxt);
            }
        }
    }
    map.into_values().collect()
}

fn build_group_eqs(elems: &[Auto], oct: &[[[i32; 8]; 8]; 8]) -> Vec<(usize, usize, usize, f64)> {
    let mut visited = [[[false; 8]; 8]; 8];
    let mut eqs = Vec::new();
    for a in 0..8 {
        for b in 0..8 {
            for c in 0..8 {
                if visited[a][b][c] { continue; }
                let mut orb: BTreeMap<(usize, usize, usize), i32> = BTreeMap::new();
                let mut cancel = false;
                for &g in elems {
                    let key = (g.a.pi[a], g.b.pi[b], g.c.pi[c]);
                    let s = g.a.s[a] * g.b.s[b] * g.c.s[c];
                    if let Some(&prev) = orb.get(&key) {
                        if prev != s { cancel = true; }
                    }
                    orb.insert(key, s);
                }
                for &(x, y, z) in orb.keys() { visited[x][y][z] = true; }
                if !cancel {
                    let &(ra, rb, rc) = orb.keys().next().unwrap();
                    eqs.push((ra, rb, rc, oct[ra][rb][rc] as f64));
                }
            }
        }
    }
    eqs
}

// ---------------------------------------------------------------------------
// Linear term & subspace builders
// ---------------------------------------------------------------------------

type LinVec = [Vec<(usize, f64)>; 8];

fn apply_sp_to_lin(p: SP, lin: &LinVec) -> LinVec {
    let mut out: LinVec = std::array::from_fn(|_| Vec::new());
    for i in 0..8 {
        let s = p.s[i] as f64;
        for &(var, c) in &lin[i] {
            out[p.pi[i]].push((var, c * s));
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

fn apply_auto_to_term(g: Auto, t: &LinTerm) -> LinTerm {
    LinTerm {
        u: apply_sp_to_lin(g.a, &t.u),
        v: apply_sp_to_lin(g.b, &t.v),
        w: apply_sp_to_lin(g.c, &t.w),
    }
}

fn mode_indices(base: usize, indices: &[usize]) -> LinVec {
    let mut m: LinVec = std::array::from_fn(|_| Vec::new());
    for (k, &idx) in indices.iter().enumerate() {
        m[idx].push((base + k, 1.0));
    }
    m
}

/// Eigenspace indices for a diagonal sign involution s in {+1,-1}^8 with eigenvalue `sign` (+1 or -1).
fn diag_eigenspace_indices(s: [i32; 8], sign: i32) -> Vec<usize> {
    (0..8).filter(|&i| s[i] == sign).collect()
}

/// Coset representatives of H in G (where H is a subgroup of G).
fn coset_reps(g_elems: &[Auto], h_elems: &[Auto]) -> Vec<Auto> {
    let mut covered = std::collections::BTreeSet::new();
    let mut reps = Vec::new();
    for &g in g_elems {
        let k = g.canon_key();
        if covered.contains(&k) { continue; }
        reps.push(g);
        for &h in h_elems {
            covered.insert(g.mul(h).canon_key());
        }
    }
    reps
}

#[derive(Clone)]
struct Ansatz {
    name: String,
    group_name: String,
    n_vars: usize,
    n_scales: usize,
    terms: Vec<LinTerm>,
    eqs: Vec<(usize, usize, usize, f64)>,
}

#[derive(Clone)]
enum OrbitPiece {
    /// Free orbit of size |G| (24 vars, 2 scaling gauges)
    Free,
    /// Stabilized by a diagonal G2 involution `s` with sign triple (ea, eb, ec), ea*eb*ec = +1!
    /// Orbit size = |G|/2 (12 vars, 2 scaling gauges).
    DiagStab([i32; 8], i32, i32, i32),
    /// Stabilized by V4 = <s123, s145> (diagonal, fixes 2D subspaces: {0,1}, {2,3}, {4,5}, {6,7})!
    /// `modes` gives which 2D eigenspace (0={0,1}, 1={2,3}, 2={4,5}, 3={6,7}) for (u, v, w).
    /// Must satisfy XOR(m_u, m_v, m_w) == 0 for V4-invariance! Orbit size = |G|/4 (6 vars, 2 scaling gauges).
    V4Stab(usize, usize, usize),
}

fn build_2group_ansatz(
    name: &str,
    group_name: &str,
    g_elems: &[Auto],
    pieces: &[OrbitPiece],
    oct: &[[[i32; 8]; 8]; 8],
) -> Ansatz {
    let mut terms = Vec::new();
    let mut cur = 0usize;
    let n_scales = pieces.len() * 2;
    let v4_blocks: [[usize; 2]; 4] = [[0, 1], [2, 3], [4, 5], [6, 7]];
    let s123 = [1, 1, 1, 1, -1, -1, -1, -1];
    let s145 = [1, 1, -1, -1, 1, 1, -1, -1];

    for piece in pieces {
        match *piece {
            OrbitPiece::Free => {
                let u = mode_indices(cur, &[0,1,2,3,4,5,6,7]);
                let v = mode_indices(cur + 8, &[0,1,2,3,4,5,6,7]);
                let w = mode_indices(cur + 16, &[0,1,2,3,4,5,6,7]);
                cur += 24;
                let t = LinTerm { u, v, w };
                for &g in g_elems {
                    terms.push(apply_auto_to_term(g, &t));
                }
            }
            OrbitPiece::DiagStab(s, ea, eb, ec) => {
                assert_eq!(ea * eb * ec, 1);
                let ia = diag_eigenspace_indices(s, ea);
                let ib = diag_eigenspace_indices(s, eb);
                let ic = diag_eigenspace_indices(s, ec);
                let u = mode_indices(cur, &ia);
                let v = mode_indices(cur + ia.len(), &ib);
                let w = mode_indices(cur + ia.len() + ib.len(), &ic);
                cur += ia.len() + ib.len() + ic.len();
                let t = LinTerm { u, v, w };
                let h = vec![Auto::ID, Auto::diag_g2(s)];
                for rep in coset_reps(g_elems, &h) {
                    terms.push(apply_auto_to_term(rep, &t));
                }
            }
            OrbitPiece::V4Stab(mu, mv, mw) => {
                assert_eq!(mu ^ mv ^ mw, 0, "V4Stab parity mismatch");
                let u = mode_indices(cur, &v4_blocks[mu]);
                let v = mode_indices(cur + 2, &v4_blocks[mv]);
                let w = mode_indices(cur + 4, &v4_blocks[mw]);
                cur += 6;
                let t = LinTerm { u, v, w };
                let h = close_group(&[Auto::diag_g2(s123), Auto::diag_g2(s145)]);
                for rep in coset_reps(g_elems, &h) {
                    terms.push(apply_auto_to_term(rep, &t));
                }
            }
        }
    }

    let eqs = build_group_eqs(g_elems, oct);
    let ans = Ansatz {
        name: name.to_string(),
        group_name: group_name.to_string(),
        n_vars: cur,
        n_scales,
        terms,
        eqs,
    };
    verify_equivariance(&ans, g_elems);
    ans
}

#[inline]
fn eval_lin(lin: &LinVec, x: &[f64]) -> [f64; 8] {
    let mut out = [0.0f64; 8];
    for i in 0..8 {
        let mut s = 0.0;
        for &(var, c) in &lin[i] { s += c * x[var]; }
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
            if u[a] == 0.0 { continue; }
            for b in 0..8 {
                let uv = u[a] * v[b];
                if uv == 0.0 { continue; }
                for c in 0..8 { d[a][b][c] += uv * w[c]; }
            }
        }
    }
    d
}

fn verify_equivariance(ans: &Ansatz, g_elems: &[Auto]) {
    let mut rng = Rng(0x13579bdf2468ace0 ^ (ans.n_vars as u64) ^ ((ans.eqs.len() as u64) << 16));
    let x: Vec<f64> = (0..ans.n_vars).map(|_| rng.next_normal()).collect();
    let d = eval_full_tensor(ans, &x);
    let mut max_err = 0.0f64;
    for &g in g_elems {
        for a in 0..8 {
            for b in 0..8 {
                for c in 0..8 {
                    let s = (g.a.s[a] * g.b.s[b] * g.c.s[c]) as f64;
                    let diff = (d[g.a.pi[a]][g.b.pi[b]][g.c.pi[c]] - s * d[a][b][c]).abs();
                    if diff > max_err { max_err = diff; }
                }
            }
        }
    }
    assert!(max_err < 1e-11, "Ansatz {} failed {}-equivariance: {}", ans.name, ans.group_name, max_err);
}

fn eval_res_jac(ans: &Ansatz, x: &[f64], f: &mut [f64], j: &mut [f64]) {
    let n = ans.n_vars;
    for v in f.iter_mut() { *v = 0.0; }
    for v in j.iter_mut() { *v = 0.0; }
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
        let roff = row * n;
        for ti in 0..nt {
            let ua = us[ti][a]; let vb = vs[ti][b]; let wc = ws[ti][c];
            val += ua * vb * wc;
            let vw = vb * wc; let uw = ua * wc; let uv = ua * vb;
            let t = &ans.terms[ti];
            for &(var, coef) in &t.u[a] { j[roff + var] += coef * vw; }
            for &(var, coef) in &t.v[b] { j[roff + var] += coef * uw; }
            for &(var, coef) in &t.w[c] { j[roff + var] += coef * uv; }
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
        for ti in 0..nt { val += us[ti][a] * vs[ti][b] * ws[ti][c]; }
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
                if err > me { me = err; }
            }
        }
    }
    me
}

fn total_energy(ans: &Ansatz, x: &[f64]) -> f64 {
    let mut e = 0.0;
    for t in &ans.terms {
        let u = eval_lin(&t.u, x);
        let v = eval_lin(&t.v, x);
        let w = eval_lin(&t.w, x);
        let un: f64 = u.iter().map(|z| z * z).sum();
        let vn: f64 = v.iter().map(|z| z * z).sum();
        let wn: f64 = w.iter().map(|z| z * z).sum();
        e += un * vn * wn;
    }
    e
}

fn solve_spd_cholesky(a_in: &[f64], b: &[f64], n: usize) -> Option<Vec<f64>> {
    let mut l = vec![0.0f64; n * n];
    for i in 0..n {
        for j in 0..=i {
            let mut sum = a_in[i * n + j];
            for k in 0..j { sum -= l[i * n + k] * l[j * n + k]; }
            if i == j {
                if sum <= 1e-30 || !sum.is_finite() { return None; }
                l[i * n + j] = sum.sqrt();
            } else {
                l[i * n + j] = sum / l[j * n + j];
            }
        }
    }
    let mut y = vec![0.0f64; n];
    for i in 0..n {
        let mut sum = b[i];
        for k in 0..i { sum -= l[i * n + k] * y[k]; }
        y[i] = sum / l[i * n + i];
    }
    let mut x = vec![0.0f64; n];
    for i in (0..n).rev() {
        let mut sum = y[i];
        for k in (i + 1)..n { sum -= l[k * n + i] * x[k]; }
        x[i] = sum / l[i * n + i];
    }
    Some(x)
}

fn numerical_rank(mat: &[f64], m: usize, n: usize, tol: f64) -> usize {
    let mut a = mat.to_vec();
    let kmax = m.min(n);
    let mut rank = 0usize;
    for k in 0..kmax {
        let mut best_val = 0.0;
        let mut best_r = k;
        let mut best_c = k;
        for r in k..m {
            for c in k..n {
                let v = a[r * n + c].abs();
                if v > best_val { best_val = v; best_r = r; best_c = c; }
            }
        }
        if best_val < tol { break; }
        if best_r != k { for c in k..n { a.swap(k * n + c, best_r * n + c); } }
        if best_c != k { for r in 0..m { a.swap(r * n + k, r * n + best_c); } }
        let piv = a[k * n + k];
        rank += 1;
        for r in (k + 1)..m {
            let fac = a[r * n + k] / piv;
            if fac == 0.0 { continue; }
            a[r * n + k] = 0.0;
            for c in (k + 1)..n { a[r * n + c] -= fac * a[k * n + c]; }
        }
    }
    rank
}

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

    for _ in 0..max_iters {
        if res < 1e-13 { break; }
        eval_res_jac(ans, &x, &mut f, &mut j);
        for v in jtj.iter_mut() { *v = 0.0; }
        for v in jtf.iter_mut() { *v = 0.0; }
        for r in 0..m {
            let fr = f[r];
            let row = &j[r * n..(r + 1) * n];
            for c1 in 0..n {
                let v1 = row[c1];
                if v1 == 0.0 { continue; }
                jtf[c1] -= v1 * fr;
                for c2 in 0..=c1 { jtj[c1 * n + c2] += v1 * row[c2]; }
            }
        }
        for c1 in 0..n {
            for c2 in 0..c1 { jtj[c2 * n + c1] = jtj[c1 * n + c2]; }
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
                    if !v.is_finite() { ok = false; break; }
                    if v.abs() > max_abs { max_abs = v.abs(); }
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
        if !accepted && lambda >= 1e9 { break; }
    }

    let max_x = x.iter().map(|v| v.abs()).fold(0.0f64, f64::max);
    (x, res, max_x)
}

fn main() {
    let args: Vec<String> = env::args().collect();
    let mut threads = 8usize;
    let mut starts = 80usize;
    let mut iters = 800usize;
    let mut max_box = 500.0f64;
    let mut deep_hot = false;
    let mut out_json: Option<String> = None;
    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "--threads" => { threads = args[i+1].parse().unwrap(); i += 2; }
            "--starts" => { starts = args[i+1].parse().unwrap(); i += 2; }
            "--iters" => { iters = args[i+1].parse().unwrap(); i += 2; }
            "--box" => { max_box = args[i+1].parse().unwrap(); i += 2; }
            "--deep-hot" => { deep_hot = true; i += 1; }
            "--out" => { out_json = Some(args[i+1].clone()); i += 2; }
            other => { eprintln!("Unknown arg: {}", other); std::process::exit(1); }
        }
    }

    let (oct, idx, sgn) = build_oct_tables();
    let s123 = [1, 1, 1, 1, -1, -1, -1, -1];
    let s145 = [1, 1, -1, -1, 1, 1, -1, -1];
    let s176 = [1, 1, -1, -1, -1, -1, 1, 1];
    let s246 = [1, -1, 1, -1, 1, -1, 1, -1];

    let g_123 = Auto::diag_g2(s123);
    let g_145 = Auto::diag_g2(s145);
    let g_246 = Auto::diag_g2(s246);
    let m1 = Auto::moufang(1, &idx, &sgn);
    let m2 = Auto::moufang(2, &idx, &sgn);

    let grp_v4 = close_group(&[g_123, g_145]);
    let grp_c23 = close_group(&[g_123, g_145, g_246]);
    let grp_m1 = close_group(&[m1]);
    let grp_m1m2 = close_group(&[m1, m2]);
    let grp_s123_m1 = close_group(&[g_123, m1]);
    let grp_v4_m1 = close_group(&[g_123, g_145, m1]);
    let grp_c23_m1 = close_group(&[g_123, g_145, g_246, m1]);
    let grp_v4_m1m2 = close_group(&[g_123, g_145, m1, m2]);

    use OrbitPiece::*;
    let catalog: Vec<Ansatz> = if deep_hot {
        vec![
            build_2group_ansatz("s123M1_6o4", "<s123,M1>", &grp_s123_m1, &[Free, Free, Free, Free, Free, Free], &oct),
            build_2group_ansatz("V4_6o4", "V4", &grp_v4, &[Free, Free, Free, Free, Free, Free], &oct),
            build_2group_ansatz("M1M2_6o4", "<M1,M2>", &grp_m1m2, &[Free, Free, Free, Free, Free, Free], &oct),
            build_2group_ansatz("C23_3o8", "C2^3", &grp_c23, &[Free, Free, Free], &oct),
            build_2group_ansatz("M1_12o2", "<M1>", &grp_m1, &[Free, Free, Free, Free, Free, Free, Free, Free, Free, Free, Free, Free], &oct),
        ]
    } else {
        vec![
        // 1. V4 < G2 (128 eqs)
        build_2group_ansatz("V4_6o4", "V4", &grp_v4, &[Free, Free, Free, Free, Free, Free], &oct),
        build_2group_ansatz("V4_5o4_2f2_ppp", "V4", &grp_v4, &[Free, Free, Free, Free, Free, DiagStab(s123,1,1,1), DiagStab(s145,1,1,1)], &oct),
        build_2group_ansatz("V4_5o4_2f2_mix", "V4", &grp_v4, &[Free, Free, Free, Free, Free, DiagStab(s123,1,1,1), DiagStab(s123,1,-1,-1)], &oct),
        build_2group_ansatz("V4_4o4_4f2_s123_ppp", "V4", &grp_v4, &[Free, Free, Free, Free, DiagStab(s123,1,1,1), DiagStab(s123,1,1,1), DiagStab(s123,1,1,1), DiagStab(s123,1,1,1)], &oct),
        build_2group_ansatz("V4_4o4_4f2_s123_all4", "V4", &grp_v4, &[Free, Free, Free, Free, DiagStab(s123,1,1,1), DiagStab(s123,1,-1,-1), DiagStab(s123,-1,1,-1), DiagStab(s123,-1,-1,1)], &oct),
        build_2group_ansatz("V4_4o4_4f2_211_ppp", "V4", &grp_v4, &[Free, Free, Free, Free, DiagStab(s123,1,1,1), DiagStab(s123,1,1,1), DiagStab(s145,1,1,1), DiagStab(s176,1,1,1)], &oct),
        build_2group_ansatz("V4_4o4_4f2_220_mix", "V4", &grp_v4, &[Free, Free, Free, Free, DiagStab(s123,1,1,1), DiagStab(s123,1,-1,-1), DiagStab(s145,1,1,1), DiagStab(s145,-1,1,-1)], &oct),
        build_2group_ansatz("V4_3o4_6f2_222_ppp", "V4", &grp_v4, &[Free, Free, Free, DiagStab(s123,1,1,1), DiagStab(s123,1,1,1), DiagStab(s145,1,1,1), DiagStab(s145,1,1,1), DiagStab(s176,1,1,1), DiagStab(s176,1,1,1)], &oct),
        build_2group_ansatz("V4_5o4_4f1_000", "V4", &grp_v4, &[Free, Free, Free, Free, Free, V4Stab(0,0,0), V4Stab(0,1,1), V4Stab(1,0,1), V4Stab(1,1,0)], &oct),

        // 2. <M_e1, M_e2> < Spin(8) (128 eqs, ZERO mod-2 parity obstruction!)
        build_2group_ansatz("M1M2_6o4", "<M1,M2>", &grp_m1m2, &[Free, Free, Free, Free, Free, Free], &oct),

        // 3. <s123, M_e1> < Spin(8) (128 eqs)
        build_2group_ansatz("s123M1_6o4", "<s123,M1>", &grp_s123_m1, &[Free, Free, Free, Free, Free, Free], &oct),
        build_2group_ansatz("s123M1_5o4_2f2_ppp", "<s123,M1>", &grp_s123_m1, &[Free, Free, Free, Free, Free, DiagStab(s123,1,1,1), DiagStab(s123,1,1,1)], &oct),
        build_2group_ansatz("s123M1_4o4_4f2_all4", "<s123,M1>", &grp_s123_m1, &[Free, Free, Free, Free, DiagStab(s123,1,1,1), DiagStab(s123,1,-1,-1), DiagStab(s123,-1,1,-1), DiagStab(s123,-1,-1,1)], &oct),
        build_2group_ansatz("s123M1_4o4_4f2_ppp", "<s123,M1>", &grp_s123_m1, &[Free, Free, Free, Free, DiagStab(s123,1,1,1), DiagStab(s123,1,1,1), DiagStab(s123,1,1,1), DiagStab(s123,1,1,1)], &oct),

        // 4. V4 x <M_e1> < Spin(8) (64 eqs)
        build_2group_ansatz("V4M1_3o8", "V4x<M1>", &grp_v4_m1, &[Free, Free, Free], &oct),
        build_2group_ansatz("V4M1_2o8_2o4_ppp", "V4x<M1>", &grp_v4_m1, &[Free, Free, DiagStab(s123,1,1,1), DiagStab(s145,1,1,1)], &oct),
        build_2group_ansatz("V4M1_2o8_2o4_s123", "V4x<M1>", &grp_v4_m1, &[Free, Free, DiagStab(s123,1,1,1), DiagStab(s123,1,-1,-1)], &oct),
        build_2group_ansatz("V4M1_2o8_2o4_same", "V4x<M1>", &grp_v4_m1, &[Free, Free, DiagStab(s123,1,1,1), DiagStab(s123,1,1,1)], &oct),

        // 5. C2^3 < G2 (64 eqs, pure diagonal!)
        build_2group_ansatz("C23_3o8", "C2^3", &grp_c23, &[Free, Free, Free], &oct),
        build_2group_ansatz("C23_2o8_2o4_ppp", "C2^3", &grp_c23, &[Free, Free, DiagStab(s123,1,1,1), DiagStab(s145,1,1,1)], &oct),
        build_2group_ansatz("C23_2o8_2o4_s123mix", "C2^3", &grp_c23, &[Free, Free, DiagStab(s123,1,1,1), DiagStab(s123,1,-1,-1)], &oct),
        build_2group_ansatz("C23_2o8_2o4_same", "C2^3", &grp_c23, &[Free, Free, DiagStab(s123,1,1,1), DiagStab(s123,1,1,1)], &oct),

        // 6. Order-16 groups (32 eqs!)
        build_2group_ansatz("C23M1_1o16_1o8_ppp", "C2^3x<M1>", &grp_c23_m1, &[Free, DiagStab(s123,1,1,1)], &oct),
        build_2group_ansatz("C23M1_1o16_1o8_pmm", "C2^3x<M1>", &grp_c23_m1, &[Free, DiagStab(s123,1,-1,-1)], &oct),
        build_2group_ansatz("V4M1M2_1o16_1o8_ppp", "V4x<M1,M2>", &grp_v4_m1m2, &[Free, DiagStab(s123,1,1,1)], &oct),
        build_2group_ansatz("V4M1M2_1o16_1o8_pmm", "V4x<M1,M2>", &grp_v4_m1m2, &[Free, DiagStab(s123,1,-1,-1)], &oct),

        // 7. <M_e1> alone (256 eqs, ZERO mod-2 parity obstruction!) -- fewer starts since 288 vars
        build_2group_ansatz("M1_12o2", "<M1>", &grp_m1, &[Free, Free, Free, Free, Free, Free, Free, Free, Free, Free, Free, Free], &oct),
    ]
    };

    let t0 = Instant::now();
    println!(
        "=== Pure-Rational 2-Group & Moufang Rank-24 Sweep: {} configs, up to {} starts x {} LM iters, {} threads ===",
        catalog.len(), starts, iters, threads
    );
    println!(
        "{:<24} {:<11} {:>4} {:>4} {:>4} {:>7} {:>10} {:>10} {:>7} {:>7} {:>10}",
        "config", "group", "vars", "geom", "eqs", "hits", "best_res", "full512", "max|x|", "Jrk", "E_tot"
    );

    let mut saved_hits = Vec::new();

    for (ci, ans_raw) in catalog.into_iter().enumerate() {
        assert_eq!(ans_raw.terms.len(), 24, "Config {} rank != 24 (got {})", ans_raw.name, ans_raw.terms.len());
        let cfg_starts = if ans_raw.n_vars > 200 { (starts / 3).max(24) } else { starts };
        let cfg_iters = if ans_raw.n_vars > 200 { (iters / 2).max(400) } else { iters };
        let ans = Arc::new(ans_raw);
        let next_s = Arc::new(AtomicUsize::new(0));
        let results: Arc<Mutex<Vec<(Vec<f64>, f64, f64)>>> = Arc::new(Mutex::new(Vec::new()));

        let mut handles = Vec::new();
        for tid in 0..threads {
            let ans_c = Arc::clone(&ans);
            let ns_c = Arc::clone(&next_s);
            let res_c = Arc::clone(&results);
            let seed_base = 0x517cc1b727220a95u64
                .wrapping_add((ci as u64).wrapping_mul(0x9e3779b97f4a7c15))
                .wrapping_add((tid as u64).wrapping_mul(0xbf58476d1ce4e5b9));
            handles.push(thread::spawn(move || {
                let mut local = Vec::new();
                loop {
                    let s = ns_c.fetch_add(1, Ordering::Relaxed);
                    if s >= cfg_starts { break; }
                    let mut rng = Rng(seed_base ^ ((s as u64).wrapping_mul(0x94d049bb133111eb)));
                    let scale = if s % 2 == 0 { 0.7 } else { 1.2 };
                    let x0: Vec<f64> = (0..ans_c.n_vars).map(|_| rng.next_normal() * scale).collect();
                    let (xf, r, mx) = run_lm(&ans_c, &x0, cfg_iters, max_box);
                    local.push((xf, r, mx));
                }
                res_c.lock().unwrap().extend(local);
            }));
        }
        for h in handles { h.join().unwrap(); }

        let mut all = results.lock().unwrap();
        all.sort_by(|a, b| a.1.partial_cmp(&b.1).unwrap_or(std::cmp::Ordering::Equal));
        let hits: Vec<_> = all.iter().filter(|it| it.1 < 1e-9 && it.2 < 100.0).collect();
        let best = &all[0];
        let fe = full_512_max_err(&ans, &best.0, &oct);
        let etot = total_energy(&ans, &best.0);

        let mut f_tmp = vec![0.0; ans.eqs.len()];
        let mut j_tmp = vec![0.0; ans.eqs.len() * ans.n_vars];
        eval_res_jac(&ans, &best.0, &mut f_tmp, &mut j_tmp);
        let jrk = numerical_rank(&j_tmp, ans.eqs.len(), ans.n_vars, 1e-7);

        let geom = ans.n_vars - ans.n_scales;
        println!(
            "{:<24} {:<11} {:>4} {:>4} {:>4} {:>3}/{:<3} {:>10.3e} {:>10.3e} {:>7.2} {:>3}/{:<3} {:>10.2e}",
            ans.name, ans.group_name, ans.n_vars, geom, ans.eqs.len(),
            hits.len(), cfg_starts, best.1, fe, best.2, jrk, ans.eqs.len(), etot
        );

        if !hits.is_empty() {
            println!(
                "  >>> EXACT RANK-24 HIT!! {} ({}) | hits={}/{} | Jrk={}/{} | full512={:.3e} | E_tot={:.4}",
                ans.name, ans.group_name, hits.len(), cfg_starts, jrk, ans.eqs.len(), fe, etot
            );
            let mut sh = hits.clone();
            sh.sort_by(|a, b| total_energy(&ans, &a.0).partial_cmp(&total_energy(&ans, &b.0)).unwrap());
            for (hi, item) in sh.iter().take(5).enumerate() {
                let hfe = full_512_max_err(&ans, &item.0, &oct);
                let he = total_energy(&ans, &item.0);
                let xs: Vec<String> = item.0.iter().map(|v| format!("{:.17e}", v)).collect();
                saved_hits.push(format!(
                    "{{\"config\":\"{}\",\"group\":\"{}\",\"hit_idx\":{},\"n_vars\":{},\"n_scales\":{},\"n_eqs\":{},\"j_rank\":{},\"res\":{:.6e},\"full512\":{:.6e},\"e_tot\":{:.12e},\"x\":[{}]}}",
                    ans.name, ans.group_name, hi, ans.n_vars, ans.n_scales, ans.eqs.len(), jrk, item.1, hfe, he, xs.join(",")
                ));
            }
        }
    }

    println!("\nTotal 2-group sweep elapsed: {:.2} s (saved {} exact hit records)", t0.elapsed().as_secs_f64(), saved_hits.len());
    if let Some(path) = out_json {
        fs::write(&path, format!("[\n{}\n]\n", saved_hits.join(",\n"))).expect("write hits");
        println!("Wrote {}", path);
    }
}
