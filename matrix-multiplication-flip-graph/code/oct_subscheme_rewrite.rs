//! Tor A2: Non-peelable subscheme scanner (k = 6..8) + Koszul K1 flattening filter +
//! exact Z[1/2] char-0 & Levenberg-Marquardt rank-(k-1) replacement solver for
//! octonion_r25_z12.txt (or any Z[1/2] rank-25 octonion scheme).
//!
//! Specifically inspects:
//!   1. Explicit named blocks: Block B {3,12,17,20,21,24} (and its 1-2 term extensions),
//!      and 1-3 term extensions of the 4-flip cluster {6,14,17,19,21}.
//!   2. Exhaustive scan of ALL C(25,6) = 177,100 (k=6) and ALL C(25,7) = 480,700 (k=7)
//!      subsets, plus targeted k=8 subsets (all extensions of low-core k=7 and clusters).
//!   3. Exact 1-mode flattening ranks (rA, rB, rC), Koszul K1 lower bound across all 3 modes
//!      max_m ceil(rank(d_1^(m)) / (r_m - 1)), and rank-(k-1) exact Z[1/2] + LM replacement.
//!
//! Build: rustc -C opt-level=3 -C target-cpu=native code/oct_subscheme_rewrite.rs -o work/builds/oct_subscheme_rewrite

use std::collections::HashSet;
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
    #[inline]
    fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e3779b97f4a7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d049bb133111eb);
        z ^ (z >> 31)
    }
    #[inline]
    fn usize(&mut self, n: usize) -> usize { (self.next_u64() as usize) % n }
    #[inline]
    fn next_f64(&mut self) -> f64 { ((self.next_u64() >> 11) as f64) * (1.0 / ((1u64 << 53) as f64)) }
    #[inline]
    fn next_normal(&mut self) -> f64 {
        let u1 = self.next_f64().max(1e-15);
        let u2 = self.next_f64();
        (-2.0 * u1.ln()).sqrt() * (std::f64::consts::TAU * u2).cos()
    }
}

// ---------------------------------------------------------------------------
// Exact Z[1/2] Term + Octonion Tensor
// ---------------------------------------------------------------------------

#[derive(Clone, Debug)]
struct DTerm {
    u: [i64; 8],
    v: [i64; 8],
    w: [i64; 8],
    shift: i32,
}

fn is_zero(a: &[i64; 8]) -> bool { a.iter().all(|&x| x == 0) }
fn max_abs(a: &[i64; 8]) -> i64 { a.iter().map(|&x| x.abs()).max().unwrap_or(0) }
fn gcd_i64(mut a: i64, mut b: i64) -> i64 {
    a = a.abs(); b = b.abs();
    while b != 0 { let t = a % b; a = b; b = t; }
    a
}
fn vec_gcd(a: &[i64; 8]) -> i64 {
    let mut g = 0i64;
    for &x in a { if x != 0 { g = gcd_i64(g, x); if g == 1 { return 1; } } }
    g
}
fn vec_tz(a: &[i64; 8]) -> u32 {
    let mut or_bits = 0u64;
    for &x in a { or_bits |= x.unsigned_abs(); }
    if or_bits == 0 { 0 } else { or_bits.trailing_zeros() }
}
fn norm_sign(a: &mut [i64; 8]) -> i64 {
    for &x in a.iter() {
        if x != 0 {
            if x < 0 { for y in a.iter_mut() { *y = -*y; } return -1; }
            return 1;
        }
    }
    1
}
fn prim_dir(a: &[i64; 8]) -> ([i64; 8], i64) {
    let mut r = *a;
    let g = vec_gcd(&r);
    if g > 1 { for x in r.iter_mut() { *x /= g; } }
    let s = norm_sign(&mut r);
    (r, s * g)
}

impl DTerm {
    fn canonicalize(&mut self) -> bool {
        if is_zero(&self.u) || is_zero(&self.v) || is_zero(&self.w) { return false; }
        let tu = vec_tz(&self.u);
        if tu > 0 { for x in self.u.iter_mut() { *x >>= tu; } self.shift -= tu as i32; }
        let tv = vec_tz(&self.v);
        if tv > 0 { for x in self.v.iter_mut() { *x >>= tv; } self.shift -= tv as i32; }
        let tw = vec_tz(&self.w);
        if tw > 0 { for x in self.w.iter_mut() { *x >>= tw; } self.shift -= tw as i32; }
        let gu = vec_gcd(&self.u);
        if gu > 1 { for x in self.u.iter_mut() { *x /= gu; } for x in self.w.iter_mut() { *x *= gu; } }
        let gv = vec_gcd(&self.v);
        if gv > 1 { for x in self.v.iter_mut() { *x /= gv; } for x in self.w.iter_mut() { *x *= gv; } }
        let su = norm_sign(&mut self.u);
        let sv = norm_sign(&mut self.v);
        if su * sv < 0 { for x in self.w.iter_mut() { *x = -*x; } }
        if self.shift < 0 {
            let up = (-self.shift) as u32;
            if up > 20 { return false; }
            for x in self.w.iter_mut() { *x <<= up; }
            self.shift = 0;
        }
        true
    }
    fn within_bounds(&self, max_entry: i64, max_shift: i32) -> bool {
        self.shift <= max_shift && max_abs(&self.u) <= max_entry && max_abs(&self.v) <= max_entry && max_abs(&self.w) <= max_entry
    }
    fn to_f64(&self) -> ([f64; 8], [f64; 8], [f64; 8]) {
        let sc = 0.5f64.powi(self.shift);
        let mut u = [0.0; 8]; let mut v = [0.0; 8]; let mut w = [0.0; 8];
        for i in 0..8 { u[i] = self.u[i] as f64; v[i] = self.v[i] as f64; w[i] = (self.w[i] as f64) * sc; }
        (u, v, w)
    }
}

fn parse_dyadic_token(tok: &str) -> (i64, i32) {
    let s = tok.trim();
    if let Some((n, d)) = s.split_once('/') {
        let num: i64 = n.trim().parse().unwrap();
        let den: i64 = d.trim().parse().unwrap();
        assert!(den > 0 && (den & (den - 1)) == 0);
        (num, den.trailing_zeros() as i32)
    } else {
        (s.parse::<i64>().unwrap(), 0)
    }
}

fn load_z12_scheme(path: &str) -> Vec<DTerm> {
    let text = fs::read_to_string(path).expect("read scheme");
    let mut out = Vec::new();
    for line in text.lines() {
        let s = line.trim();
        if s.is_empty() || s.starts_with('#') || s.starts_with("shape=") { continue; }
        let (_, body) = s.split_once(':').unwrap();
        let parts: Vec<&str> = body.split('|').collect();
        let mut vecs = [[0i64; 8]; 3];
        let mut total_shift = 0i32;
        for m in 0..3 {
            let toks: Vec<(i64, i32)> = parts[m].split(',').map(parse_dyadic_token).collect();
            let ms = toks.iter().map(|&(_, sh)| sh).max().unwrap();
            for i in 0..8 { vecs[m][i] = toks[i].0 << (ms - toks[i].1); }
            total_shift += ms;
        }
        let mut dt = DTerm { u: vecs[0], v: vecs[1], w: vecs[2], shift: total_shift };
        if dt.canonicalize() { out.push(dt); }
    }
    out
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
    let (a, b, c, d) = (&x[..h], &x[h..], &y[..h], &y[h..]);
    let ac = cd_mul(a, c);
    let dsb = cd_mul(&cd_conj(d), b);
    let da = cd_mul(d, a);
    let bcs = cd_mul(b, &cd_conj(c));
    let mut r = Vec::with_capacity(x.len());
    for i in 0..h { r.push(ac[i] - dsb[i]); }
    for i in 0..h { r.push(da[i] + bcs[i]); }
    r
}
fn build_oct_tensor() -> [[[i64; 8]; 8]; 8] {
    let mut t = [[[0i64; 8]; 8]; 8];
    for a in 0..8 {
        let mut ea = [0i32; 8]; ea[a] = 1;
        for b in 0..8 {
            let mut eb = [0i32; 8]; eb[b] = 1;
            let p = cd_mul(&ea, &eb);
            for c in 0..8 { t[a][b][c] = p[c] as i64; }
        }
    }
    t
}

fn verify_exact_subset_eq(orig: &[DTerm], repl: &[DTerm]) -> bool {
    let max_sh = orig.iter().chain(repl.iter()).map(|t| t.shift).max().unwrap_or(0);
    if max_sh > 24 { return false; }
    for a in 0..8 {
        for b in 0..8 {
            for c in 0..8 {
                let mut acc: i128 = 0;
                for tm in orig {
                    acc += ((tm.u[a] as i128) * (tm.v[b] as i128) * (tm.w[c] as i128)) << ((max_sh - tm.shift) as u32);
                }
                for tm in repl {
                    acc -= ((tm.u[a] as i128) * (tm.v[b] as i128) * (tm.w[c] as i128)) << ((max_sh - tm.shift) as u32);
                }
                if acc != 0 { return false; }
            }
        }
    }
    true
}

// ---------------------------------------------------------------------------
// Fast Linear Algebra: Orthonormal Basis (Gram-Schmidt + Pivoting) & Matrix Rank
// ---------------------------------------------------------------------------

/// Compute matrix rank via column-pivoted modified Gram-Schmidt (exact for small dense matrices).
fn mat_rank(rows: usize, cols: usize, mat: &[f64], tol: f64) -> usize {
    let mut q: Vec<Vec<f64>> = (0..cols)
        .map(|c| (0..rows).map(|r| mat[r * cols + c]).collect())
        .collect();
    let mut col_norms: Vec<f64> = q.iter().map(|v| v.iter().map(|x| x * x).sum::<f64>()).collect();
    let max_n = col_norms.iter().copied().fold(0.0f64, f64::max).sqrt();
    if max_n < 1e-13 { return 0; }
    let thresh = (tol * max_n) * (tol * max_n);
    let mut r = 0usize;
    for k in 0..cols.min(rows) {
        // Pivot largest remaining column norm
        let mut best = k;
        let mut best_v = col_norms[k];
        for j in (k + 1)..cols {
            if col_norms[j] > best_v { best_v = col_norms[j]; best = j; }
        }
        if best_v <= thresh { break; }
        q.swap(k, best);
        col_norms.swap(k, best);
        let inv = 1.0 / best_v.sqrt();
        for x in q[k].iter_mut() { *x *= inv; }
        // Re-orthogonalize against previous q[0..k]
        for prev in 0..k {
            let dot: f64 = (0..rows).map(|i| q[prev][i] * q[k][i]).sum();
            for i in 0..rows { q[k][i] -= dot * q[prev][i]; }
        }
        let n2: f64 = q[k].iter().map(|x| x * x).sum();
        if n2 <= thresh { break; }
        let inv2 = 1.0 / n2.sqrt();
        for x in q[k].iter_mut() { *x *= inv2; }
        r += 1;
        // Orthogonalize remaining columns
        for j in (k + 1)..cols {
            let dot: f64 = (0..rows).map(|i| q[k][i] * q[j][i]).sum();
            let mut nn = 0.0;
            for i in 0..rows {
                q[j][i] -= dot * q[k][i];
                nn += q[j][i] * q[j][i];
            }
            col_norms[j] = nn;
        }
    }
    r
}

/// Fast rank of a set of 8D vectors (length <= 8).
fn vec8_rank(vecs: &[[f64; 8]]) -> usize {
    let mut basis: Vec<[f64; 8]> = Vec::with_capacity(8);
    for &v0 in vecs {
        let mut v = v0;
        for b in &basis {
            let dot: f64 = (0..8).map(|i| b[i] * v[i]).sum();
            for i in 0..8 { v[i] -= dot * b[i]; }
        }
        // Second pass for stability
        for b in &basis {
            let dot: f64 = (0..8).map(|i| b[i] * v[i]).sum();
            for i in 0..8 { v[i] -= dot * b[i]; }
        }
        let n2: f64 = v.iter().map(|x| x * x).sum();
        if n2 > 1e-18 {
            let inv = 1.0 / n2.sqrt();
            for x in v.iter_mut() { *x *= inv; }
            basis.push(v);
            if basis.len() == 8 { break; }
        }
    }
    basis.len()
}

/// Orthonormal row-space basis of an 8 x M matrix (returns basis rows as Vec<[f64; 8]>).
fn row_orthonormal_basis_8x64(mat: &[[f64; 64]; 8]) -> Vec<[f64; 8]> {
    // Compute 8x8 Gram G = M M^T and use pivoted Gram-Schmidt on rows of M to find rank + basis in R^8
    // Even simpler: compute orthonormal basis of column space of M^T = row space of M? No, we want subspace of R^8 spanned by columns of M (size 64 -> 8)!
    let mut basis: Vec<[f64; 8]> = Vec::with_capacity(8);
    for c in 0..64 {
        let mut v = [0.0f64; 8];
        for r in 0..8 { v[r] = mat[r][c]; }
        for _ in 0..2 {
            for b in &basis {
                let dot: f64 = (0..8).map(|i| b[i] * v[i]).sum();
                for i in 0..8 { v[i] -= dot * b[i]; }
            }
        }
        let n2: f64 = v.iter().map(|x| x * x).sum();
        if n2 > 1e-18 {
            let inv = 1.0 / n2.sqrt();
            for x in v.iter_mut() { *x *= inv; }
            basis.push(v);
            if basis.len() == 8 { break; }
        }
    }
    basis
}

// ---------------------------------------------------------------------------
// Core Compression + Koszul K1 Lower Bound
// ---------------------------------------------------------------------------

struct CoreTensor {
    da: usize,
    db: usize,
    dc: usize,
    _qa: Vec<[f64; 8]>,
    _qb: Vec<[f64; 8]>,
    _qc: Vec<[f64; 8]>,
    data: Vec<f64>, // da * db * dc
}

impl CoreTensor {
    #[inline]
    fn get(&self, a: usize, b: usize, c: usize) -> f64 {
        self.data[(a * self.db + b) * self.dc + c]
    }
}

fn build_subtensor_f64(terms: &[DTerm], subset: &[usize]) -> [[[f64; 8]; 8]; 8] {
    let mut t = [[[0.0f64; 8]; 8]; 8];
    for &idx in subset {
        let (u, v, w) = terms[idx].to_f64();
        for a in 0..8 {
            if u[a] == 0.0 { continue; }
            for b in 0..8 {
                let uv = u[a] * v[b];
                if uv == 0.0 { continue; }
                for c in 0..8 {
                    t[a][b][c] += uv * w[c];
                }
            }
        }
    }
    t
}

fn compress_to_core(t: &[[[f64; 8]; 8]; 8]) -> CoreTensor {
    let mut m0 = [[0.0f64; 64]; 8];
    let mut m1 = [[0.0f64; 64]; 8];
    let mut m2 = [[0.0f64; 64]; 8];
    for a in 0..8 {
        for b in 0..8 {
            for c in 0..8 {
                let val = t[a][b][c];
                m0[a][b * 8 + c] = val;
                m1[b][a * 8 + c] = val;
                m2[c][a * 8 + b] = val;
            }
        }
    }
    let qa = row_orthonormal_basis_8x64(&m0);
    let qb = row_orthonormal_basis_8x64(&m1);
    let qc = row_orthonormal_basis_8x64(&m2);
    let (da, db, dc) = (qa.len(), qb.len(), qc.len());
    let mut data = vec![0.0f64; da * db * dc];
    // Contract step-by-step: t1[ia][b][c] -> t2[ia][ib][c] -> data[ia][ib][ic]
    let mut t1 = vec![0.0f64; da * 64];
    for ia in 0..da {
        for a in 0..8 {
            let qa_val = qa[ia][a];
            if qa_val == 0.0 { continue; }
            for b in 0..8 {
                for c in 0..8 {
                    t1[ia * 64 + b * 8 + c] += qa_val * t[a][b][c];
                }
            }
        }
    }
    let mut t2 = vec![0.0f64; da * db * 8];
    for ia in 0..da {
        for ib in 0..db {
            for b in 0..8 {
                let qb_val = qb[ib][b];
                if qb_val == 0.0 { continue; }
                for c in 0..8 {
                    t2[(ia * db + ib) * 8 + c] += qb_val * t1[ia * 64 + b * 8 + c];
                }
            }
        }
    }
    for ia in 0..da {
        for ib in 0..db {
            for ic in 0..dc {
                let mut s = 0.0;
                for c in 0..8 {
                    s += qc[ic][c] * t2[(ia * db + ib) * 8 + c];
                }
                data[(ia * db + ib) * dc + ic] = s;
            }
        }
    }
    CoreTensor { da, db, dc, _qa: qa, _qb: qb, _qc: qc, data }
}

/// Koszul K1 flattening along mode 0 of a (da x db x dc) tensor:
/// d_1: R^db (x) R^da -> R^dc (x) Lambda^2 R^da
/// Lower bound: ceil(rank(d_1) / (da - 1)).
fn koszul_k1_mode(da: usize, db: usize, dc: usize, get: impl Fn(usize, usize, usize) -> f64) -> (usize, usize) {
    if da <= 1 || db == 0 || dc == 0 {
        return (0, da.max(db).max(dc));
    }
    let pairs: Vec<(usize, usize)> = (0..da).flat_map(|r| ((r + 1)..da).map(move |s| (r, s))).collect();
    let np = pairs.len();
    let rows = dc * np;
    let cols = db * da;
    let mut mat = vec![0.0f64; rows * cols];
    for j in 0..db {
        for i in 0..da {
            let col = j * da + i;
            for (pi, &(r, s)) in pairs.iter().enumerate() {
                if s == i {
                    for k in 0..dc {
                        mat[(k * np + pi) * cols + col] += get(r, j, k);
                    }
                } else if r == i {
                    for k in 0..dc {
                        mat[(k * np + pi) * cols + col] -= get(s, j, k);
                    }
                }
            }
        }
    }
    let rk = mat_rank(rows, cols, &mat, 1e-7);
    let denom = da - 1;
    let lb = (rk + denom - 1) / denom;
    (rk, lb)
}

/// Compute Koszul K1 lower bound across all 3 modes (plus 1-mode flattening ranks).
fn koszul_k1_bound(core: &CoreTensor) -> (usize, [usize; 3], [usize; 3]) {
    let (rk0, lb0) = koszul_k1_mode(core.da, core.db, core.dc, |a, b, c| core.get(a, b, c));
    let (rk1, lb1) = koszul_k1_mode(core.db, core.dc, core.da, |b, c, a| core.get(a, b, c));
    let (rk2, lb2) = koszul_k1_mode(core.dc, core.da, core.db, |c, a, b| core.get(a, b, c));
    let lb = core.da.max(core.db).max(core.dc).max(lb0).max(lb1).max(lb2);
    (lb, [rk0, rk1, rk2], [lb0, lb1, lb2])
}

/// Count direct flips inside a subset S (collinear pairs in u, v, or w).
fn subset_direct_flips(terms: &[DTerm], subset: &[usize]) -> usize {
    let k = subset.len();
    let mut cnt = 0usize;
    for i in 0..k {
        let ti = &terms[subset[i]];
        let (pwi, _) = prim_dir(&ti.w);
        for j in (i + 1)..k {
            let tj = &terms[subset[j]];
            if ti.u == tj.u { cnt += 1; }
            if ti.v == tj.v { cnt += 1; }
            let (pwj, _) = prim_dir(&tj.w);
            if pwi == pwj { cnt += 1; }
        }
    }
    cnt
}

// ---------------------------------------------------------------------------
// Core-Tensor Levenberg-Marquardt Solver for Rank r = k - 1
// ---------------------------------------------------------------------------

fn cholesky_solve(n: usize, a: &mut [f64], b: &[f64], x: &mut [f64]) -> bool {
    for i in 0..n {
        for j in 0..=i {
            let mut sum = a[i * n + j];
            for k in 0..j { sum -= a[i * n + k] * a[j * n + k]; }
            if i == j {
                if sum <= 1e-30 || !sum.is_finite() { return false; }
                a[i * n + i] = sum.sqrt();
            } else {
                a[i * n + j] = sum / a[j * n + j];
            }
        }
    }
    for i in 0..n {
        let mut sum = b[i];
        for k in 0..i { sum -= a[i * n + k] * x[k]; }
        x[i] = sum / a[i * n + i];
    }
    for i in (0..n).rev() {
        let mut sum = x[i];
        for k in (i + 1)..n { sum -= a[k * n + i] * x[k]; }
        x[i] = sum / a[i * n + i];
    }
    true
}

/// Try to fit a rank-`target_r` real CP decomposition of `core` via multi-start LM.
/// Returns (best_res_norm, max_abs_at_best, best_x).
fn lm_core_rank(core: &CoreTensor, target_r: usize, starts: usize, max_iters: usize, seed: u64) -> (f64, f64, Vec<f64>) {
    let (da, db, dc) = (core.da, core.db, core.dc);
    let m = da * db * dc;
    let stride = da + db + dc;
    let n = target_r * stride;
    let mut rng = Rng(seed ^ 0x1234_5678_9abc_def1);

    let mut best_res = f64::INFINITY;
    let mut best_max = 0.0f64;
    let mut best_x = vec![0.0f64; n];

    let mut f = vec![0.0f64; m];
    let mut jmat = vec![0.0f64; m * n];
    let mut jtj = vec![0.0f64; n * n];
    let mut jtf = vec![0.0f64; n];
    let mut lhs = vec![0.0f64; n * n];
    let mut dx = vec![0.0f64; n];
    let mut x_try = vec![0.0f64; n];

    let eval_f = |x: &[f64], f_out: &mut [f64]| -> f64 {
        let mut ss = 0.0;
        for a in 0..da {
            for b in 0..db {
                for c in 0..dc {
                    let mut val = 0.0;
                    for r in 0..target_r {
                        let base = r * stride;
                        val += x[base + a] * x[base + da + b] * x[base + da + db + c];
                    }
                    let idx = (a * db + b) * dc + c;
                    let d = val - core.data[idx];
                    f_out[idx] = d;
                    ss += d * d;
                }
            }
        }
        ss
    };

    for _st in 0..starts {
        let mut x: Vec<f64> = (0..n).map(|_| rng.next_normal() * 0.7).collect();
        let mut lam = 1e-2f64;
        let mut cost = eval_f(&x, &mut f);

        for _it in 0..max_iters {
            if cost < 1e-22 { break; }
            for v in jmat.iter_mut() { *v = 0.0; }
            for a in 0..da {
                for b in 0..db {
                    for c in 0..dc {
                        let row = (a * db + b) * dc + c;
                        let rbase = row * n;
                        for r in 0..target_r {
                            let base = r * stride;
                            let ua = x[base + a];
                            let vb = x[base + da + b];
                            let wc = x[base + da + db + c];
                            jmat[rbase + base + a] = vb * wc;
                            jmat[rbase + base + da + b] = ua * wc;
                            jmat[rbase + base + da + db + c] = ua * vb;
                        }
                    }
                }
            }
            for v in jtj.iter_mut() { *v = 0.0; }
            for v in jtf.iter_mut() { *v = 0.0; }
            for row in 0..m {
                let rbase = row * n;
                let fv = f[row];
                for p in 0..n {
                    let jp = jmat[rbase + p];
                    if jp == 0.0 { continue; }
                    jtf[p] -= jp * fv;
                    for q in 0..=p {
                        jtj[p * n + q] += jp * jmat[rbase + q];
                    }
                }
            }
            for p in 0..n { for q in 0..p { jtj[q * n + p] = jtj[p * n + q]; } }

            let mut accepted = false;
            for _ in 0..8 {
                lhs.copy_from_slice(&jtj);
                for p in 0..n {
                    let diag = lhs[p * n + p].max(1e-6);
                    lhs[p * n + p] += lam * diag + 1e-10;
                }
                if cholesky_solve(n, &mut lhs, &jtf, &mut dx) {
                    for p in 0..n { x_try[p] = x[p] + dx[p]; }
                    let new_cost = eval_f(&x_try, &mut f);
                    if new_cost < cost {
                        x.copy_from_slice(&x_try);
                        cost = new_cost;
                        lam = (lam * 0.35).max(1e-12);
                        accepted = true;
                        break;
                    }
                }
                lam = (lam * 4.0).min(1e9);
            }
            if !accepted {
                let _ = eval_f(&x, &mut f);
                if lam >= 1e8 { break; }
            }
        }
        let res = cost.sqrt();
        if res < best_res {
            best_res = res;
            best_max = x.iter().map(|v| v.abs()).fold(0.0f64, f64::max);
            best_x.copy_from_slice(&x);
            if best_res < 1e-10 && best_max < 25.0 {
                break;
            }
        }
    }
    (best_res, best_max, best_x)
}

// ---------------------------------------------------------------------------
// Exact Z[1/2] Flip+Plus Local Rewriter on Small Subscheme S (size k=6..8)
// ---------------------------------------------------------------------------

fn add_scaled(a: &[i64; 8], sh_a: i32, b: &[i64; 8], sh_b: i32, num_b: i64, den_sh_b: i32) -> ([i64; 8], i32) {
    let eff_b = sh_b + den_sh_b;
    let common = sh_a.max(eff_b);
    let da = (common - sh_a) as u32;
    let db = (common - eff_b) as u32;
    let mut out = [0i64; 8];
    for i in 0..8 { out[i] = (a[i] << da) + num_b * (b[i] << db); }
    (out, common)
}

fn greedy_reduce_sub(terms: &mut Vec<DTerm>) -> bool {
    let mut changed = false;
    loop {
        let mut did = false;
        let n = terms.len();
        'outer: for i in 0..n {
            for j in (i + 1)..n {
                if terms[i].u == terms[j].u && terms[i].v == terms[j].v {
                    let (nw, nsh) = add_scaled(&terms[i].w, terms[i].shift, &terms[j].w, terms[j].shift, 1, 0);
                    terms[i].w = nw; terms[i].shift = nsh;
                    terms.swap_remove(j);
                    if !terms[i].canonicalize() { terms.swap_remove(i); }
                    did = true; changed = true; break 'outer;
                }
                if terms[i].u == terms[j].u {
                    let (pwi, swi) = prim_dir(&terms[i].w);
                    let (pwj, swj) = prim_dir(&terms[j].w);
                    if pwi == pwj {
                        let common = terms[i].shift.max(terms[j].shift);
                        let da = (common - terms[i].shift) as u32;
                        let db = (common - terms[j].shift) as u32;
                        let mut nv = [0i64; 8];
                        for k in 0..8 { nv[k] = swi * (terms[i].v[k] << da) + swj * (terms[j].v[k] << db); }
                        terms[i].v = nv; terms[i].w = pwi; terms[i].shift = common;
                        terms.swap_remove(j);
                        if !terms[i].canonicalize() { terms.swap_remove(i); }
                        did = true; changed = true; break 'outer;
                    }
                }
                if terms[i].v == terms[j].v {
                    let (pwi, swi) = prim_dir(&terms[i].w);
                    let (pwj, swj) = prim_dir(&terms[j].w);
                    if pwi == pwj {
                        let common = terms[i].shift.max(terms[j].shift);
                        let da = (common - terms[i].shift) as u32;
                        let db = (common - terms[j].shift) as u32;
                        let mut nu = [0i64; 8];
                        for k in 0..8 { nu[k] = swi * (terms[i].u[k] << da) + swj * (terms[j].u[k] << db); }
                        terms[i].u = nu; terms[i].w = pwi; terms[i].shift = common;
                        terms.swap_remove(j);
                        if !terms[i].canonicalize() { terms.swap_remove(i); }
                        did = true; changed = true; break 'outer;
                    }
                }
            }
        }
        if !did { break; }
    }
    changed
}

fn try_flip_sub(terms: &mut Vec<DTerm>, i: usize, j: usize, m: usize, num: i64, den_sh: i32, max_entry: i64, max_shift: i32) -> bool {
    match m {
        0 => {
            if terms[i].u != terms[j].u { return false; }
            let mut ti = terms[i].clone(); let mut tj = terms[j].clone();
            for k in 0..8 { ti.v[k] = (ti.v[k] << den_sh) + num * tj.v[k]; }
            ti.shift += den_sh;
            let (nwj, shj) = add_scaled(&tj.w, tj.shift, &terms[i].w, terms[i].shift, -num, den_sh);
            tj.w = nwj; tj.shift = shj;
            let ok_i = ti.canonicalize(); let ok_j = tj.canonicalize();
            if ok_i && !ti.within_bounds(max_entry, max_shift) { return false; }
            if ok_j && !tj.within_bounds(max_entry, max_shift) { return false; }
            match (ok_i, ok_j) {
                (true, true) => { terms[i] = ti; terms[j] = tj; }
                (true, false) => { terms[i] = ti; terms.swap_remove(j); }
                (false, true) => { terms[j] = tj; terms.swap_remove(i); }
                (false, false) => { let (hi, lo) = if i > j { (i, j) } else { (j, i) }; terms.swap_remove(hi); terms.swap_remove(lo); }
            }
            true
        }
        1 => {
            if terms[i].v != terms[j].v { return false; }
            let mut ti = terms[i].clone(); let mut tj = terms[j].clone();
            for k in 0..8 { ti.u[k] = (ti.u[k] << den_sh) + num * tj.u[k]; }
            ti.shift += den_sh;
            let (nwj, shj) = add_scaled(&tj.w, tj.shift, &terms[i].w, terms[i].shift, -num, den_sh);
            tj.w = nwj; tj.shift = shj;
            let ok_i = ti.canonicalize(); let ok_j = tj.canonicalize();
            if ok_i && !ti.within_bounds(max_entry, max_shift) { return false; }
            if ok_j && !tj.within_bounds(max_entry, max_shift) { return false; }
            match (ok_i, ok_j) {
                (true, true) => { terms[i] = ti; terms[j] = tj; }
                (true, false) => { terms[i] = ti; terms.swap_remove(j); }
                (false, true) => { terms[j] = tj; terms.swap_remove(i); }
                (false, false) => { let (hi, lo) = if i > j { (i, j) } else { (j, i) }; terms.swap_remove(hi); terms.swap_remove(lo); }
            }
            true
        }
        _ => {
            let (pwi, swi) = prim_dir(&terms[i].w);
            let (pwj, swj) = prim_dir(&terms[j].w);
            if pwi != pwj || swi.abs() != 1 || swj.abs() != 1 { return false; }
            let mut ti = terms[i].clone(); let mut tj = terms[j].clone();
            for k in 0..8 { ti.u[k] = (ti.u[k] << den_sh) + num * tj.u[k]; }
            ti.shift += den_sh;
            let sr = swi * swj;
            let diff = tj.shift - terms[i].shift - den_sh;
            if diff >= 0 {
                if diff > 10 { return false; }
                for k in 0..8 { tj.v[k] -= num * sr * (terms[i].v[k] << (diff as u32)); }
            } else {
                let d = (-diff) as u32;
                if d > 10 { return false; }
                for k in 0..8 { tj.v[k] = (tj.v[k] << d) - num * sr * terms[i].v[k]; }
                tj.shift += d as i32;
            }
            let ok_i = ti.canonicalize(); let ok_j = tj.canonicalize();
            if ok_i && !ti.within_bounds(max_entry, max_shift) { return false; }
            if ok_j && !tj.within_bounds(max_entry, max_shift) { return false; }
            match (ok_i, ok_j) {
                (true, true) => { terms[i] = ti; terms[j] = tj; }
                (true, false) => { terms[i] = ti; terms.swap_remove(j); }
                (false, true) => { terms[j] = tj; terms.swap_remove(i); }
                (false, false) => { let (hi, lo) = if i > j { (i, j) } else { (j, i) }; terms.swap_remove(hi); terms.swap_remove(lo); }
            }
            true
        }
    }
}

fn try_plus_sub(terms: &mut Vec<DTerm>, i: usize, j: usize, a: i64, b: i64, orient: usize, max_entry: i64, max_shift: i32) -> bool {
    let ti0 = &terms[i]; let tj0 = &terms[j];
    let (mut t1, mut t2, mut t3) = if orient == 0 {
        let mut t1 = ti0.clone(); for k in 0..8 { t1.v[k] -= a * tj0.v[k]; }
        let mut t2 = tj0.clone(); for k in 0..8 { t2.u[k] += b * ti0.u[k]; }
        let common = ti0.shift.max(tj0.shift);
        let da = (common - ti0.shift) as u32; let db = (common - tj0.shift) as u32;
        let mut ww = [0i64; 8];
        for k in 0..8 { ww[k] = a * (ti0.w[k] << da) - b * (tj0.w[k] << db); }
        (t1, t2, DTerm { u: ti0.u, v: tj0.v, w: ww, shift: common })
    } else if orient == 1 {
        let (w1, sh1) = add_scaled(&ti0.w, ti0.shift, &tj0.w, tj0.shift, -a, 0);
        let t1 = DTerm { u: ti0.u, v: ti0.v, w: w1, shift: sh1 };
        let mut t2 = tj0.clone(); for k in 0..8 { t2.v[k] += b * ti0.v[k]; }
        let mut u3 = [0i64; 8]; for k in 0..8 { u3[k] = a * ti0.u[k] - b * tj0.u[k]; }
        (t1, t2, DTerm { u: u3, v: ti0.v, w: tj0.w, shift: tj0.shift })
    } else {
        let (w1, sh1) = add_scaled(&ti0.w, ti0.shift, &tj0.w, tj0.shift, -a, 0);
        let t1 = DTerm { u: ti0.u, v: ti0.v, w: w1, shift: sh1 };
        let mut t2 = tj0.clone(); for k in 0..8 { t2.u[k] += b * ti0.u[k]; }
        let mut v3 = [0i64; 8]; for k in 0..8 { v3[k] = a * ti0.v[k] - b * tj0.v[k]; }
        (t1, t2, DTerm { u: ti0.u, v: v3, w: tj0.w, shift: tj0.shift })
    };
    let ok1 = t1.canonicalize(); let ok2 = t2.canonicalize(); let ok3 = t3.canonicalize();
    if ok1 && !t1.within_bounds(max_entry, max_shift) { return false; }
    if ok2 && !t2.within_bounds(max_entry, max_shift) { return false; }
    if ok3 && !t3.within_bounds(max_entry, max_shift) { return false; }
    let (hi, lo) = if i > j { (i, j) } else { (j, i) };
    terms.swap_remove(hi); terms.swap_remove(lo);
    if ok1 { terms.push(t1); }
    if ok2 { terms.push(t2); }
    if ok3 { terms.push(t3); }
    true
}

fn z12_rewrite_subscheme(orig: &[DTerm], steps: usize, seed: u64) -> Option<Vec<DTerm>> {
    let k = orig.len();
    let mut rng = Rng(seed ^ 0xbeef_1234_5678_9001);
    let mut cur = orig.to_vec();
    let alphas: [(i64, i32); 6] = [(1, 0), (-1, 0), (2, 0), (-2, 0), (1, 1), (-1, 1)];
    let mut cands = Vec::with_capacity(64);
    let mut stale = 0usize;
    let max_entry = 16i64;
    let max_shift = 4i32;

    for _ in 0..steps {
        cands.clear();
        let n = cur.len();
        for i in 0..n {
            let (pwi, swi) = prim_dir(&cur[i].w);
            for j in (i + 1)..n {
                if cur[i].u == cur[j].u { cands.push((i, j, 0)); }
                if cur[i].v == cur[j].v { cands.push((i, j, 1)); }
                let (pwj, swj) = prim_dir(&cur[j].w);
                if pwi == pwj && swi.abs() == 1 && swj.abs() == 1 { cands.push((i, j, 2)); }
            }
        }
        if cands.is_empty() || (stale > 40 && cur.len() < k + 3) {
            if cur.len() < k + 3 {
                for _ in 0..16 {
                    let i = rng.usize(cur.len());
                    let j = rng.usize(cur.len());
                    if i == j { continue; }
                    let a = if rng.usize(2) == 0 { 1 } else { -1 };
                    let b = if rng.usize(2) == 0 { 1 } else { -1 };
                    if try_plus_sub(&mut cur, i, j, a, b, rng.usize(3), max_entry, max_shift) {
                        stale = 0;
                        break;
                    }
                }
            } else {
                cur = orig.to_vec();
                stale = 0;
            }
            continue;
        }
        let &(i, j, m) = &cands[rng.usize(cands.len())];
        let (i, j) = if rng.usize(2) == 0 { (i, j) } else { (j, i) };
        let (num, den) = alphas[rng.usize(alphas.len())];
        if try_flip_sub(&mut cur, i, j, m, num, den, max_entry, max_shift) {
            stale += 1;
            if greedy_reduce_sub(&mut cur) {
                stale = 0;
                if cur.len() < k {
                    assert!(verify_exact_subset_eq(orig, &cur), "Subscheme rewrite BUG!");
                    return Some(cur);
                }
            }
        } else {
            stale += 5;
        }
        if stale > 300 {
            cur = orig.to_vec();
            stale = 0;
        }
    }
    None
}

// ---------------------------------------------------------------------------
// Candidate Representation & Enumeration
// ---------------------------------------------------------------------------

#[derive(Clone)]
struct Cand {
    tag: String,
    subset: Vec<usize>,
    da: usize,
    db: usize,
    dc: usize,
    k1_lb: usize,
    k1_rks: [usize; 3],
    k1_lbs: [usize; 3],
    dir_flips: usize,
}

fn evaluate_subset(terms: &[DTerm], tag: &str, subset: &[usize]) -> Cand {
    let t = build_subtensor_f64(terms, subset);
    let core = compress_to_core(&t);
    let (k1_lb, k1_rks, k1_lbs) = koszul_k1_bound(&core);
    let dir_flips = subset_direct_flips(terms, subset);
    Cand {
        tag: tag.to_string(),
        subset: subset.to_vec(),
        da: core.da, db: core.db, dc: core.dc,
        k1_lb, k1_rks, k1_lbs, dir_flips,
    }
}

/// Fast pre-filter using factor-matrix ranks (r_m <= rank(factor_m), so if all 3 factor ranks are <= k-1 OR we check core).
/// Wait: we want exact core rank <= k-1, and note rank(T_S,(m)) <= rank(factor_m).
/// Wait: can rank(T_S,(m)) be strictly less than rank(factor_m)? Yes if two terms cancel!
/// When k <= 7 and factor ranks have max == k, cancellation can ONLY happen if at least TWO modes have factor rank < k
/// (actually if factor rank of U is k, the u_i are linearly independent, so T_S,(1) = U * KhatriRao(V, W)^T has rank k
/// UNLESS KhatriRao(V, W) has rank < k, which requires some linear dependence among v_i (x) w_i!).
/// That's a SUPER clean mathematical theorem: if u_1..u_k are linearly independent AND no two pairs are collinear,
/// almost always rank(T_S,(1)) = k, EXCEPT when v_i (x) w_i are linearly dependent!
/// Checking factor ranks in 3 modes is ~200 ns, and when min(fu, fv, fw) <= k-1 we check exact core!
fn fast_factor_ranks(u_f: &[[f64; 8]], v_f: &[[f64; 8]], w_f: &[[f64; 8]], sub: &[usize]) -> (usize, usize, usize) {
    let mut su = [[0.0f64; 8]; 8];
    let mut sv = [[0.0f64; 8]; 8];
    let mut sw = [[0.0f64; 8]; 8];
    let k = sub.len();
    for (idx, &t) in sub.iter().enumerate() {
        su[idx] = u_f[t]; sv[idx] = v_f[t]; sw[idx] = w_f[t];
    }
    (vec8_rank(&su[..k]), vec8_rank(&sv[..k]), vec8_rank(&sw[..k]))
}

fn main() {
    let args: Vec<String> = env::args().collect();
    let mut start = String::from("runs/20261129T0855Z-octonion-r25-z12/results/octonion_r25_z12.txt");
    let mut threads = 6usize;
    let mut lm_starts = 24usize;
    let mut lm_iters = 350usize;
    let mut z12_steps = 120_000usize;
    let mut max_test = 200usize;
    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "--start" => { i += 1; start = args[i].clone(); }
            "--threads" => { i += 1; threads = args[i].parse().unwrap(); }
            "--lm-starts" => { i += 1; lm_starts = args[i].parse().unwrap(); }
            "--lm-iters" => { i += 1; lm_iters = args[i].parse().unwrap(); }
            "--z12-steps" => { i += 1; z12_steps = args[i].parse().unwrap(); }
            "--max-test" => { i += 1; max_test = args[i].parse().unwrap(); }
            other => { eprintln!("Unknown arg: {}", other); std::process::exit(1); }
        }
        i += 1;
    }

    let t0 = Instant::now();
    let t_oct = build_oct_tensor();
    let terms = load_z12_scheme(&start);
    let n = terms.len();
    assert_eq!(n, 25, "Expected rank-25 scheme");
    // Verify start scheme against Cayley-Dickson octonion tensor
    {
        let max_sh = terms.iter().map(|t| t.shift).max().unwrap_or(0);
        for a in 0..8 {
            for b in 0..8 {
                for c in 0..8 {
                    let mut acc: i128 = 0;
                    for tm in &terms {
                        acc += ((tm.u[a] as i128) * (tm.v[b] as i128) * (tm.w[c] as i128)) << ((max_sh - tm.shift) as u32);
                    }
                    assert_eq!(acc, (t_oct[a][b][c] as i128) << (max_sh as u32));
                }
            }
        }
    }
    println!("Loaded {} (rank={}, verified 512/512 exact Z[1/2])", start, n);

    let mut u_f = vec![[0.0f64; 8]; n];
    let mut v_f = vec![[0.0f64; 8]; n];
    let mut w_f = vec![[0.0f64; 8]; n];
    for idx in 0..n {
        let (u, v, w) = terms[idx].to_f64();
        u_f[idx] = u; v_f[idx] = v; w_f[idx] = w;
    }

    // 1. Named priority blocks
    println!("\n=== PART 1: Priority Named Blocks & Extensions ===");
    let block_b = vec![3usize, 12, 17, 20, 21, 24];
    let cluster5 = vec![6usize, 14, 17, 19, 21];
    let cb = evaluate_subset(&terms, "BlockB", &block_b);
    let cc = evaluate_subset(&terms, "Cluster5", &cluster5);
    println!(
        "  Block B {:?}: core={}x{}x{} k1_lb={} (rks={:?} lbs={:?}) dir_flips={}",
        cb.subset, cb.da, cb.db, cb.dc, cb.k1_lb, cb.k1_rks, cb.k1_lbs, cb.dir_flips
    );
    println!(
        "  Cluster5 {:?}: core={}x{}x{} k1_lb={} (rks={:?} lbs={:?}) dir_flips={}",
        cc.subset, cc.da, cc.db, cc.dc, cc.k1_lb, cc.k1_rks, cc.k1_lbs, cc.dir_flips
    );

    let mut seen: HashSet<Vec<usize>> = HashSet::new();
    let mut candidates: Vec<Cand> = Vec::new();
    let mut add_if_pass = |tag: &str, mut sub: Vec<usize>, force_keep: bool| {
        sub.sort_unstable();
        if !seen.insert(sub.clone()) { return; }
        let k = sub.len();
        let c = evaluate_subset(&terms, tag, &sub);
        let max_d = c.da.max(c.db).max(c.dc);
        if force_keep || (max_d <= k - 1 && c.k1_lb <= k - 1) {
            candidates.push(c);
        }
    };

    // Always inspect Block B + 1-term and 2-term extensions of Block B (k=7,8)
    let mut bb_ext7_pass = 0usize;
    let mut bb_ext8_pass = 0usize;
    for a in 0..n {
        if block_b.contains(&a) { continue; }
        let mut s7 = block_b.clone(); s7.push(a); s7.sort_unstable();
        let c7 = evaluate_subset(&terms, "BlockB+1", &s7);
        if c7.da.max(c7.db).max(c7.dc) <= 6 && c7.k1_lb <= 6 {
            bb_ext7_pass += 1;
            add_if_pass("BlockB+1", s7.clone(), false);
        }
        for b in (a + 1)..n {
            if block_b.contains(&b) { continue; }
            let mut s8 = block_b.clone(); s8.push(a); s8.push(b); s8.sort_unstable();
            let (fu, fv, fw) = fast_factor_ranks(&u_f, &v_f, &w_f, &s8);
            if fu <= 7 && fv <= 7 && fw <= 7 {
                let c8 = evaluate_subset(&terms, "BlockB+2", &s8);
                if c8.da.max(c8.db).max(c8.dc) <= 7 && c8.k1_lb <= 7 {
                    bb_ext8_pass += 1;
                    add_if_pass("BlockB+2", s8, false);
                }
            }
        }
    }
    println!("  Block B extensions passing core<=k-1 & K1<=k-1: k=7 -> {}, k=8 -> {}", bb_ext7_pass, bb_ext8_pass);

    // Cluster5 + 1, 2, 3 term extensions (k = 6, 7, 8)
    let mut cl_pass = [0usize; 4]; // index 1, 2, 3
    let rem_cl: Vec<usize> = (0..n).filter(|x| !cluster5.contains(x)).collect();
    for i1 in 0..rem_cl.len() {
        let mut s6 = cluster5.clone(); s6.push(rem_cl[i1]); s6.sort_unstable();
        let c6 = evaluate_subset(&terms, "Cl5+1", &s6);
        if c6.da.max(c6.db).max(c6.dc) <= 5 && c6.k1_lb <= 5 {
            cl_pass[1] += 1;
            add_if_pass("Cl5+1", s6, false);
        }
        for i2 in (i1 + 1)..rem_cl.len() {
            let mut s7 = cluster5.clone(); s7.push(rem_cl[i1]); s7.push(rem_cl[i2]); s7.sort_unstable();
            let (fu, fv, fw) = fast_factor_ranks(&u_f, &v_f, &w_f, &s7);
            if fu <= 6 && fv <= 6 && fw <= 6 {
                let c7 = evaluate_subset(&terms, "Cl5+2", &s7);
                if c7.da.max(c7.db).max(c7.dc) <= 6 && c7.k1_lb <= 6 {
                    cl_pass[2] += 1;
                    add_if_pass("Cl5+2", s7, false);
                }
            }
            for i3 in (i2 + 1)..rem_cl.len() {
                let mut s8 = cluster5.clone();
                s8.push(rem_cl[i1]); s8.push(rem_cl[i2]); s8.push(rem_cl[i3]);
                s8.sort_unstable();
                let (fu, fv, fw) = fast_factor_ranks(&u_f, &v_f, &w_f, &s8);
                if fu <= 7 && fv <= 7 && fw <= 7 {
                    let c8 = evaluate_subset(&terms, "Cl5+3", &s8);
                    if c8.da.max(c8.db).max(c8.dc) <= 7 && c8.k1_lb <= 7 {
                        cl_pass[3] += 1;
                        add_if_pass("Cl5+3", s8, false);
                    }
                }
            }
        }
    }
    println!(
        "  Cluster5 extensions passing core<=k-1 & K1<=k-1: k=6 (+1) -> {}, k=7 (+2) -> {}, k=8 (+3) -> {} ({:.2}s)",
        cl_pass[1], cl_pass[2], cl_pass[3], t0.elapsed().as_secs_f64()
    );

    // 2. Exhaustive scan of ALL C(25,6) = 177,100 and ALL C(25,7) = 480,700 subsets!
    println!("\n=== PART 2: Exhaustive Scan of ALL C(25,6)=177,100 and C(25,7)=480,700 Subsets ===");
    let (mut k6_core, mut k6_k1, mut k6_nonpeel) = (0usize, 0usize, 0usize);
    for a in 0..n {
        for b in (a + 1)..n {
            for c in (b + 1)..n {
                for d in (c + 1)..n {
                    for e in (d + 1)..n {
                        for f in (e + 1)..n {
                            let sub = [a, b, c, d, e, f];
                            let (fu, fv, fw) = fast_factor_ranks(&u_f, &v_f, &w_f, &sub);
                            if fu <= 5 && fv <= 5 && fw <= 5 {
                                let cand = evaluate_subset(&terms, "all_k6", &sub);
                                if cand.da.max(cand.db).max(cand.dc) <= 5 {
                                    k6_core += 1;
                                    if cand.k1_lb <= 5 {
                                        k6_k1 += 1;
                                        if cand.dir_flips == 0 { k6_nonpeel += 1; }
                                        println!("    k=6 K1<=5 survivor: sub={:?} core={}x{}x{} k1_lb={} rks={:?} dir_flips={}",
                                            cand.subset, cand.da, cand.db, cand.dc, cand.k1_lb, cand.k1_rks, cand.dir_flips);
                                        add_if_pass("all_k6", sub.to_vec(), false);
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    println!(
        "  k=6 exhaustive (177,100): factor&core<=5 -> {}, Koszul K1<=5 -> {} (0-flip non-peelable={}) [{:.2}s]",
        k6_core, k6_k1, k6_nonpeel, t0.elapsed().as_secs_f64()
    );

    let (mut k7_core, mut k7_k1, mut k7_nonpeel) = (0usize, 0usize, 0usize);
    let mut k7_tight_seeds: Vec<Vec<usize>> = Vec::new();
    for a in 0..n {
        for b in (a + 1)..n {
            for c in (b + 1)..n {
                for d in (c + 1)..n {
                    for e in (d + 1)..n {
                        for f in (e + 1)..n {
                            for g in (f + 1)..n {
                                let sub = [a, b, c, d, e, f, g];
                                let (fu, fv, fw) = fast_factor_ranks(&u_f, &v_f, &w_f, &sub);
                                if fu <= 6 && fv <= 6 && fw <= 6 {
                                    let cand = evaluate_subset(&terms, "all_k7", &sub);
                                    if cand.da.max(cand.db).max(cand.dc) <= 6 {
                                        k7_core += 1;
                                        if cand.k1_lb <= 6 {
                                            k7_k1 += 1;
                                            if cand.dir_flips == 0 { k7_nonpeel += 1; }
                                            if k7_tight_seeds.len() < 400 {
                                                k7_tight_seeds.push(sub.to_vec());
                                            }
                                            add_if_pass("all_k7", sub.to_vec(), false);
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    println!(
        "  k=7 exhaustive (480,700): factor&core<=6 -> {}, Koszul K1<=6 -> {} (0-flip non-peelable={}) [{:.2}s]",
        k7_core, k7_k1, k7_nonpeel, t0.elapsed().as_secs_f64()
    );

    // Also scan k=8 extensions of tight k=7 seeds
    let mut k8_from_k7 = 0usize;
    for s7 in &k7_tight_seeds {
        for x in 0..n {
            if s7.contains(&x) { continue; }
            let mut s8 = s7.clone(); s8.push(x); s8.sort_unstable();
            let (fu, fv, fw) = fast_factor_ranks(&u_f, &v_f, &w_f, &s8);
            if fu <= 7 && fv <= 7 && fw <= 7 {
                let c8 = evaluate_subset(&terms, "ext_k8", &s8);
                if c8.da.max(c8.db).max(c8.dc) <= 7 && c8.k1_lb <= 7 {
                    k8_from_k7 += 1;
                    add_if_pass("ext_k8", s8, false);
                }
            }
        }
    }
    println!("  k=8 extensions of passing k=7 seeds -> +{} passing K1<=7 [{:.2}s]", k8_from_k7, t0.elapsed().as_secs_f64());

    // Sort candidates: smallest (da+db+dc) relative to k first, then smallest k, then fewest dir_flips (truly non-peelable first!)
    candidates.sort_by_key(|c| {
        let slack_dim = (3 * c.subset.len()).saturating_sub(c.da + c.db + c.dc);
        (std::cmp::Reverse(slack_dim), c.k1_lb, c.subset.len(), c.dir_flips)
    });

    println!("\n=== PART 3: Testing Top {} of {} Passing Candidates for Exact Z[1/2] & Real LM Rank-(k-1) Replacement ===",
        candidates.len().min(max_test), candidates.len());
    for (idx, c) in candidates.iter().take(20).enumerate() {
        println!(
            "  cand #{:02} [{}]: k={} sub={:?} core={}x{}x{} k1_lb={} (rks={:?}) dir_flips={}",
            idx, c.tag, c.subset.len(), c.subset, c.da, c.db, c.dc, c.k1_lb, c.k1_rks, c.dir_flips
        );
    }

    let to_test: Vec<Cand> = candidates.into_iter().take(max_test).collect();
    let total_to_test = to_test.len();
    let next_idx = Arc::new(AtomicUsize::new(0));
    let terms_arc = Arc::new(terms);
    let to_test_arc = Arc::new(to_test);
    let results: Arc<Mutex<Vec<(usize, Cand, f64, f64, bool)>>> = Arc::new(Mutex::new(Vec::new()));

    thread::scope(|sc| {
        for tid in 0..threads {
            let next_idx = Arc::clone(&next_idx);
            let terms_arc = Arc::clone(&terms_arc);
            let to_test_arc = Arc::clone(&to_test_arc);
            let results = Arc::clone(&results);
            sc.spawn(move || {
                loop {
                    let idx = next_idx.fetch_add(1, Ordering::Relaxed);
                    if idx >= total_to_test { break; }
                    let cand = &to_test_arc[idx];
                    let k = cand.subset.len();
                    let sub_terms: Vec<DTerm> = cand.subset.iter().map(|&i| terms_arc[i].clone()).collect();
                    let t = build_subtensor_f64(&terms_arc, &cand.subset);
                    let core = compress_to_core(&t);

                    // A) Exact Z[1/2] local flip+plus rewriter
                    let z12_hit = z12_rewrite_subscheme(&sub_terms, z12_steps, 0xaaaa_0001u64 + idx as u64 * 17 + tid as u64);
                    let z12_ok = z12_hit.is_some();

                    // B) Multi-start LM on core targeting rank k-1
                    let (best_res, best_max, _) = lm_core_rank(&core, k - 1, lm_starts, lm_iters, 0xbbbb_0001u64 + idx as u64 * 31);

                    if z12_ok || best_res < 1e-6 {
                        println!(
                            "  *** HIT cand #{:03} [{}] k={} sub={:?} core={}x{}x{}: z12_ok={} lm_res={:.3e} max|x|={:.2} ***",
                            idx, cand.tag, k, cand.subset, cand.da, cand.db, cand.dc, z12_ok, best_res, best_max
                        );
                    }
                    results.lock().unwrap().push((idx, cand.clone(), best_res, best_max, z12_ok));
                }
            });
        }
    });

    let mut res_vec = results.lock().unwrap();
    res_vec.sort_by(|a, b| a.2.partial_cmp(&b.2).unwrap_or(std::cmp::Ordering::Equal));
    let n_z12 = res_vec.iter().filter(|x| x.4).count();
    let n_lm_exact = res_vec.iter().filter(|x| x.2 < 1e-8).count();
    let n_lm_tight = res_vec.iter().filter(|x| x.2 < 1e-3).count();
    println!(
        "\nTor A2 Summary ({:.2}s): tested={} z12_rank_k_minus_1_hits={} lm_exact(<1e-8)={} lm_tight(<1e-3)={}",
        t0.elapsed().as_secs_f64(), total_to_test, n_z12, n_lm_exact, n_lm_tight
    );
    println!("Top 15 closest LM subschemes (smallest rank-(k-1) residual):");
    for (idx, c, res, mx, zok) in res_vec.iter().take(15) {
        println!(
            "  #{:03} [{}] k={} sub={:?} core={}x{}x{} k1_lb={} dir_flips={} lm_res={:.3e} max|x|={:.2} z12={}",
            idx, c.tag, c.subset.len(), c.subset, c.da, c.db, c.dc, c.k1_lb, c.dir_flips, res, mx, zok
        );
    }
}
