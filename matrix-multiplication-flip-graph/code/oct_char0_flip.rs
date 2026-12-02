//! 8-thread exact characteristic-0 (Z[1/2] dyadic rational) flip-graph + Plus +
//! C3-orbit flip-graph for the 8x8x8 octonion multiplication tensor T_O (Gold Shot #4).
//!
//! Zero finite-field split-octonion trap: every state is 100% exact over Z[1/2],
//! so any descent to rank <= 24 is IMMEDIATELY a verified Q / Z[1/2] rank-24 scheme!
//!
//! Modes:
//!   direct   --start <octonion_r25_z12.txt> --threads 8 --secs 60
//!   c3-orbit --threads 8 --secs 60

use std::collections::HashSet;
use std::env;
use std::fs;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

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
    fn usize(&mut self, n: usize) -> usize {
        (self.next_u64() as usize) % n
    }
}

// ---------------------------------------------------------------------------
// Octonion Cayley-Dickson tensor + P3 automorphism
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

const PI3: [usize; 8] = [0, 1, 4, 5, 6, 7, 2, 3];
const S3: [i64; 8] = [1, 1, 1, 1, 1, -1, 1, -1];

fn apply_p3(v: &[i64; 8]) -> [i64; 8] {
    let mut out = [0i64; 8];
    for i in 0..8 {
        out[PI3[i]] = S3[i] * v[i];
    }
    out
}

fn apply_p3_k(v: &[i64; 8], k: usize) -> [i64; 8] {
    match k % 3 {
        0 => *v,
        1 => apply_p3(v),
        _ => apply_p3(&apply_p3(v)),
    }
}

// ---------------------------------------------------------------------------
// Exact Z[1/2] Rank-1 Term: 2^(-shift) * u (x) v (x) w
// Stored in fixed-point integer vectors with shift = denominator exponent >= 0.
// Canonical form:
//   - u and v have no common factor of 2, first nonzero entry > 0
//   - w has no common factor of 2 (unless zero)
//   - shift >= 0 (if shift < 0, multiply w by 2^(-shift) and set shift = 0)
// ---------------------------------------------------------------------------

#[derive(Clone, Debug)]
struct DTerm {
    u: [i64; 8],
    v: [i64; 8],
    w: [i64; 8],
    shift: i32,
}

#[inline]
fn is_zero(a: &[i64; 8]) -> bool {
    a.iter().all(|&x| x == 0)
}

#[inline]
fn max_abs(a: &[i64; 8]) -> i64 {
    a.iter().map(|&x| x.abs()).max().unwrap_or(0)
}

#[inline]
fn gcd_i64(mut a: i64, mut b: i64) -> i64 {
    a = a.abs();
    b = b.abs();
    while b != 0 {
        let t = a % b;
        a = b;
        b = t;
    }
    a
}

fn vec_gcd(a: &[i64; 8]) -> i64 {
    let mut g = 0i64;
    for &x in a {
        if x != 0 {
            g = gcd_i64(g, x);
            if g == 1 { return 1; }
        }
    }
    g
}

fn vec_tz(a: &[i64; 8]) -> u32 {
    let mut or_bits = 0u64;
    for &x in a {
        or_bits |= x.unsigned_abs();
    }
    if or_bits == 0 { 0 } else { or_bits.trailing_zeros() }
}

/// Normalize sign so first nonzero entry is > 0. Returns -1 if negated, +1 otherwise.
fn norm_sign(a: &mut [i64; 8]) -> i64 {
    for &x in a.iter() {
        if x != 0 {
            if x < 0 {
                for y in a.iter_mut() { *y = -*y; }
                return -1;
            }
            return 1;
        }
    }
    1
}

/// Primitive canonical direction of a nonzero vector (gcd=1, first nonzero > 0).
fn prim_dir(a: &[i64; 8]) -> ([i64; 8], i64) {
    let mut r = *a;
    let g = vec_gcd(&r);
    if g > 1 {
        for x in r.iter_mut() { *x /= g; }
    }
    let s = norm_sign(&mut r);
    (r, s * g)
}

impl DTerm {
    /// Canonicalize in-place; returns false if term is identically zero.
    fn canonicalize(&mut self) -> bool {
        if is_zero(&self.u) || is_zero(&self.v) || is_zero(&self.w) {
            return false;
        }
        // Factor out powers of 2 from u, v, w
        let tu = vec_tz(&self.u);
        if tu > 0 { for x in self.u.iter_mut() { *x >>= tu; } self.shift -= tu as i32; }
        let tv = vec_tz(&self.v);
        if tv > 0 { for x in self.v.iter_mut() { *x >>= tv; } self.shift -= tv as i32; }
        let tw = vec_tz(&self.w);
        if tw > 0 { for x in self.w.iter_mut() { *x >>= tw; } self.shift -= tw as i32; }

        // Factor out odd gcd from u and v into w (stays strictly in Z[1/2]!)
        let gu = vec_gcd(&self.u);
        if gu > 1 {
            for x in self.u.iter_mut() { *x /= gu; }
            for x in self.w.iter_mut() { *x *= gu; }
        }
        let gv = vec_gcd(&self.v);
        if gv > 1 {
            for x in self.v.iter_mut() { *x /= gv; }
            for x in self.w.iter_mut() { *x *= gv; }
        }

        // Normalize signs of u and v into w
        let su = norm_sign(&mut self.u);
        let sv = norm_sign(&mut self.v);
        if su * sv < 0 {
            for x in self.w.iter_mut() { *x = -*x; }
        }

        if self.shift < 0 {
            let up = (-self.shift) as u32;
            if up > 20 { return false; }
            for x in self.w.iter_mut() { *x <<= up; }
            self.shift = 0;
        }
        true
    }

    fn mode(&self, m: usize) -> &[i64; 8] {
        match m {
            0 => &self.u,
            1 => &self.v,
            _ => &self.w,
        }
    }

    fn within_bounds(&self, max_entry: i64, max_shift: i32) -> bool {
        self.shift <= max_shift
            && max_abs(&self.u) <= max_entry
            && max_abs(&self.v) <= max_entry
            && max_abs(&self.w) <= max_entry
    }
}

fn parse_dyadic_token(tok: &str) -> (i64, i32) {
    let s = tok.trim();
    if let Some((num_s, den_s)) = s.split_once('/') {
        let num: i64 = num_s.trim().parse().unwrap();
        let den: i64 = den_s.trim().parse().unwrap();
        assert!(den > 0 && (den & (den - 1)) == 0, "Non-dyadic den {}", den);
        (num, den.trailing_zeros() as i32)
    } else {
        (s.parse::<i64>().unwrap(), 0)
    }
}

fn load_z12_scheme(path: &str) -> Vec<DTerm> {
    let text = fs::read_to_string(path).expect("read z12 scheme");
    let mut out = Vec::new();
    for line in text.lines() {
        let s = line.trim();
        if s.is_empty() || s.starts_with('#') || s.starts_with("shape=") { continue; }
        let (_, body) = s.split_once(':').unwrap();
        let parts: Vec<&str> = body.split('|').collect();
        assert_eq!(parts.len(), 3);
        let mut vecs = [[0i64; 8]; 3];
        let mut total_shift = 0i32;
        for m in 0..3 {
            let toks: Vec<(i64, i32)> = parts[m].split(',').map(parse_dyadic_token).collect();
            assert_eq!(toks.len(), 8);
            let ms = toks.iter().map(|&(_, sh)| sh).max().unwrap();
            for i in 0..8 {
                vecs[m][i] = toks[i].0 << (ms - toks[i].1);
            }
            total_shift += ms;
        }
        let mut dt = DTerm { u: vecs[0], v: vecs[1], w: vecs[2], shift: total_shift };
        if dt.canonicalize() {
            out.push(dt);
        }
    }
    out
}

fn verify_exact(terms: &[DTerm], t_oct: &[[[i64; 8]; 8]; 8]) -> bool {
    let max_sh = terms.iter().map(|t| t.shift).max().unwrap_or(0);
    assert!(max_sh <= 20, "shift too large to verify in i64: {}", max_sh);
    for a in 0..8 {
        for b in 0..8 {
            for c in 0..8 {
                let mut acc: i128 = 0;
                for tm in terms {
                    let prod = (tm.u[a] as i128) * (tm.v[b] as i128) * (tm.w[c] as i128);
                    acc += prod << ((max_sh - tm.shift) as u32);
                }
                let expected = (t_oct[a][b][c] as i128) << (max_sh as u32);
                if acc != expected {
                    return false;
                }
            }
        }
    }
    true
}

fn format_z12_scheme(terms: &[DTerm]) -> String {
    let mut s = format!("# rank={} exact Z[1/2] octonion scheme\nshape=oct\n", terms.len());
    for (idx, tm) in terms.iter().enumerate() {
        s.push_str(&format!("{}: ", idx));
        // Put 2^(-shift) onto w
        for m in 0..3 {
            if m > 0 { s.push_str(" | "); }
            let v = tm.mode(m);
            for i in 0..8 {
                if i > 0 { s.push_str(", "); }
                if m == 2 && tm.shift > 0 && v[i] != 0 {
                    let tz = v[i].unsigned_abs().trailing_zeros() as i32;
                    if tz >= tm.shift {
                        s.push_str(&format!("{}", v[i] >> tm.shift));
                    } else {
                        let num = v[i] >> tz;
                        let den = 1i64 << (tm.shift - tz);
                        s.push_str(&format!("{}/{}", num, den));
                    }
                } else {
                    s.push_str(&format!("{}", v[i]));
                }
            }
        }
        s.push('\n');
    }
    s
}

// ---------------------------------------------------------------------------
// Exact Z[1/2] operations: Reduce, Flip, Plus
// ---------------------------------------------------------------------------

/// Compute a * 2^sh_a + sign * b * 2^sh_b with minimal common shift.
fn add_scaled(a: &[i64; 8], sh_a: i32, b: &[i64; 8], sh_b: i32, num_b: i64, den_shift_b: i32) -> ([i64; 8], i32) {
    // Represents a * 2^(-sh_a) + num_b * b * 2^(-(sh_b + den_shift_b))
    let eff_b = sh_b + den_shift_b;
    let common = sh_a.max(eff_b);
    let mut out = [0i64; 8];
    let da = (common - sh_a) as u32;
    let db = (common - eff_b) as u32;
    for i in 0..8 {
        out[i] = (a[i] << da) + num_b * (b[i] << db);
    }
    (out, common)
}

/// Greedy exact reduction: merge any pair matching in >=2 modes!
fn greedy_reduce(terms: &mut Vec<DTerm>) -> bool {
    let mut changed = false;
    loop {
        let mut did = false;
        let n = terms.len();
        'outer: for i in 0..n {
            for j in (i + 1)..n {
                // Case 1: u_i == u_j and v_i == v_j (already primitive!)
                if terms[i].u == terms[j].u && terms[i].v == terms[j].v {
                    let (nw, nsh) = add_scaled(&terms[i].w, terms[i].shift, &terms[j].w, terms[j].shift, 1, 0);
                    terms[i].w = nw;
                    terms[i].shift = nsh;
                    terms.swap_remove(j);
                    if !terms[i].canonicalize() {
                        terms.swap_remove(i);
                    }
                    did = true;
                    changed = true;
                    break 'outer;
                }
                // Case 2: u_i == u_j and prim(w_i) == prim(w_j)
                if terms[i].u == terms[j].u {
                    let (pw_i, sw_i) = prim_dir(&terms[i].w);
                    let (pw_j, sw_j) = prim_dir(&terms[j].w);
                    if pw_i == pw_j {
                        // w_i = sw_i * pw, w_j = sw_j * pw
                        // Sum = u (x) (sw_i * 2^-sh_i * v_i + sw_j * 2^-sh_j * v_j) (x) pw
                        let common = terms[i].shift.max(terms[j].shift);
                        let da = (common - terms[i].shift) as u32;
                        let db = (common - terms[j].shift) as u32;
                        let mut nv = [0i64; 8];
                        for k in 0..8 {
                            nv[k] = sw_i * (terms[i].v[k] << da) + sw_j * (terms[j].v[k] << db);
                        }
                        terms[i].v = nv;
                        terms[i].w = pw_i;
                        terms[i].shift = common;
                        terms.swap_remove(j);
                        if !terms[i].canonicalize() {
                            terms.swap_remove(i);
                        }
                        did = true;
                        changed = true;
                        break 'outer;
                    }
                }
                // Case 3: v_i == v_j and prim(w_i) == prim(w_j)
                if terms[i].v == terms[j].v {
                    let (pw_i, sw_i) = prim_dir(&terms[i].w);
                    let (pw_j, sw_j) = prim_dir(&terms[j].w);
                    if pw_i == pw_j {
                        let common = terms[i].shift.max(terms[j].shift);
                        let da = (common - terms[i].shift) as u32;
                        let db = (common - terms[j].shift) as u32;
                        let mut nu = [0i64; 8];
                        for k in 0..8 {
                            nu[k] = sw_i * (terms[i].u[k] << da) + sw_j * (terms[j].u[k] << db);
                        }
                        terms[i].u = nu;
                        terms[i].w = pw_i;
                        terms[i].shift = common;
                        terms.swap_remove(j);
                        if !terms[i].canonicalize() {
                            terms.swap_remove(i);
                        }
                        did = true;
                        changed = true;
                        break 'outer;
                    }
                }
            }
        }
        if !did { break; }
    }
    changed
}

/// Try one exact dyadic flip on pair (i, j) matching in mode `m` with scalar alpha = num / 2^den_sh.
fn try_flip(terms: &mut Vec<DTerm>, i: usize, j: usize, m: usize, num: i64, den_sh: i32, max_entry: i64, max_shift: i32) -> bool {
    // Only allow dyadic flips!
    match m {
        0 => {
            // u_i == u_j:
            // t_i = 2^-si u (x) v_i (x) w_i, t_j = 2^-sj u (x) v_j (x) w_j
            // Replace:
            //   v_i' = v_i + alpha * v_j   (scaled by 2^den_sh -> shift_i' = si + den_sh)
            //   w_j' = 2^-sj w_j - alpha * 2^-si w_i
            if terms[i].u != terms[j].u { return false; }
            let mut ti = terms[i].clone();
            let mut tj = terms[j].clone();
            for k in 0..8 {
                ti.v[k] = (ti.v[k] << den_sh) + num * tj.v[k];
            }
            ti.shift += den_sh;
            let (nwj, shj) = add_scaled(&tj.w, tj.shift, &terms[i].w, terms[i].shift, -num, den_sh);
            tj.w = nwj;
            tj.shift = shj;
            let ok_i = ti.canonicalize();
            let ok_j = tj.canonicalize();
            if ok_i && !ti.within_bounds(max_entry, max_shift) { return false; }
            if ok_j && !tj.within_bounds(max_entry, max_shift) { return false; }
            match (ok_i, ok_j) {
                (true, true) => { terms[i] = ti; terms[j] = tj; }
                (true, false) => { terms[i] = ti; terms.swap_remove(j); }
                (false, true) => { terms[j] = tj; terms.swap_remove(i); }
                (false, false) => {
                    let (hi, lo) = if i > j { (i, j) } else { (j, i) };
                    terms.swap_remove(hi);
                    terms.swap_remove(lo);
                }
            }
            true
        }
        1 => {
            // v_i == v_j: u_i' = u_i + alpha * u_j, w_j' = 2^-sj w_j - alpha * 2^-si w_i
            if terms[i].v != terms[j].v { return false; }
            let mut ti = terms[i].clone();
            let mut tj = terms[j].clone();
            for k in 0..8 {
                ti.u[k] = (ti.u[k] << den_sh) + num * tj.u[k];
            }
            ti.shift += den_sh;
            let (nwj, shj) = add_scaled(&tj.w, tj.shift, &terms[i].w, terms[i].shift, -num, den_sh);
            tj.w = nwj;
            tj.shift = shj;
            let ok_i = ti.canonicalize();
            let ok_j = tj.canonicalize();
            if ok_i && !ti.within_bounds(max_entry, max_shift) { return false; }
            if ok_j && !tj.within_bounds(max_entry, max_shift) { return false; }
            match (ok_i, ok_j) {
                (true, true) => { terms[i] = ti; terms[j] = tj; }
                (true, false) => { terms[i] = ti; terms.swap_remove(j); }
                (false, true) => { terms[j] = tj; terms.swap_remove(i); }
                (false, false) => {
                    let (hi, lo) = if i > j { (i, j) } else { (j, i) };
                    terms.swap_remove(hi);
                    terms.swap_remove(lo);
                }
            }
            true
        }
        _ => {
            // prim(w_i) == prim(w_j): w_i = sw_i * pw, w_j = sw_j * pw
            // Only do exact dyadic flip when sw_i and sw_j are powers of 2 (i.e. +-1 after canonicalize!)
            let (pw_i, sw_i) = prim_dir(&terms[i].w);
            let (pw_j, sw_j) = prim_dir(&terms[j].w);
            if pw_i != pw_j { return false; }
            if sw_i.abs() != 1 || sw_j.abs() != 1 { return false; }
            // t_i = 2^-si * sw_i * u_i (x) v_i (x) pw
            // t_j = 2^-sj * sw_j * u_j (x) v_j (x) pw
            // Put signs onto u_i, u_j temporarily:
            // u_i' = u_i + alpha * (sw_j/sw_i) * 2^(si-sj) u_j? Simpler:
            // With alpha = num * 2^(-den_sh):
            //   u_i' = u_i + alpha * u_j
            //   v_j' = v_j - alpha * (sw_i/sw_j) * 2^(sj - si) * v_i
            // Check: u_i' v_i (2^-si sw_i) + u_j v_j' (2^-sj sw_j)
            //      = u_i v_i 2^-si sw_i + alpha u_j v_i 2^-si sw_i
            //        + u_j v_j 2^-sj sw_j - alpha u_j v_i (sw_i/sw_j) 2^(sj-si) 2^-sj sw_j
            //      = exact!
            let mut ti = terms[i].clone();
            let mut tj = terms[j].clone();
            for k in 0..8 {
                ti.u[k] = (ti.u[k] << den_sh) + num * tj.u[k];
            }
            ti.shift += den_sh;
            let sign_ratio = sw_i * sw_j; // +-1
            // v_j' = v_j * 2^0 - num * sign_ratio * 2^(sj - si - den_sh) * v_i
            let diff = tj.shift - terms[i].shift - den_sh;
            if diff >= 0 {
                if diff > 10 { return false; }
                for k in 0..8 {
                    tj.v[k] = tj.v[k] - num * sign_ratio * (terms[i].v[k] << (diff as u32));
                }
            } else {
                let d = (-diff) as u32;
                if d > 10 { return false; }
                for k in 0..8 {
                    tj.v[k] = (tj.v[k] << d) - num * sign_ratio * terms[i].v[k];
                }
                tj.shift += d as i32;
            }
            let ok_i = ti.canonicalize();
            let ok_j = tj.canonicalize();
            if ok_i && !ti.within_bounds(max_entry, max_shift) { return false; }
            if ok_j && !tj.within_bounds(max_entry, max_shift) { return false; }
            match (ok_i, ok_j) {
                (true, true) => { terms[i] = ti; terms[j] = tj; }
                (true, false) => { terms[i] = ti; terms.swap_remove(j); }
                (false, true) => { terms[j] = tj; terms.swap_remove(i); }
                (false, false) => {
                    let (hi, lo) = if i > j { (i, j) } else { (j, i) };
                    terms.swap_remove(hi);
                    terms.swap_remove(lo);
                }
            }
            true
        }
    }
}

/// Exact Plus move (Arai-Ichikawa-Hukushima 2024) on pair (i, j) in char 0 (Z[1/2]):
///   2^-si u_i v_i w_i + 2^-sj u_j v_j w_j
/// = 2^-si u_i (v_i - a v_j) w_i
/// + 2^-sj (u_j + b u_i) v_j w_j
/// + u_i v_j (a 2^-si w_i - b 2^-sj w_j)
fn try_plus(terms: &mut Vec<DTerm>, i: usize, j: usize, a: i64, b: i64, max_entry: i64, max_shift: i32) -> bool {
    let ti0 = &terms[i];
    let tj0 = &terms[j];

    let mut t1 = ti0.clone();
    for k in 0..8 { t1.v[k] -= a * tj0.v[k]; }

    let mut t2 = tj0.clone();
    for k in 0..8 { t2.u[k] += b * ti0.u[k]; }

    let (w3, sh3) = add_scaled(&ti0.w, ti0.shift, &tj0.w, tj0.shift, -b, 0);
    let (w3_final, sh3_final) = if a == 1 {
        (w3, sh3)
    } else {
        // a * 2^-si w_i - b * 2^-sj w_j
        let common = ti0.shift.max(tj0.shift);
        let da = (common - ti0.shift) as u32;
        let db = (common - tj0.shift) as u32;
        let mut ww = [0i64; 8];
        for k in 0..8 {
            ww[k] = a * (ti0.w[k] << da) - b * (tj0.w[k] << db);
        }
        (ww, common)
    };
    let mut t3 = DTerm { u: ti0.u, v: tj0.v, w: w3_final, shift: sh3_final };

    let ok1 = t1.canonicalize();
    let ok2 = t2.canonicalize();
    let ok3 = t3.canonicalize();
    if ok1 && !t1.within_bounds(max_entry, max_shift) { return false; }
    if ok2 && !t2.within_bounds(max_entry, max_shift) { return false; }
    if ok3 && !t3.within_bounds(max_entry, max_shift) { return false; }

    let (hi, lo) = if i > j { (i, j) } else { (j, i) };
    terms.swap_remove(hi);
    terms.swap_remove(lo);
    if ok1 { terms.push(t1); }
    if ok2 { terms.push(t2); }
    if ok3 { terms.push(t3); }
    true
}

/// Exact Plus move in all 3 mode orientations (0: u_i,v_j; 1: v_i,w_j; 2: u_i,w_j).
fn try_plus_orient(terms: &mut Vec<DTerm>, i: usize, j: usize, a: i64, b: i64, orient: usize, max_entry: i64, max_shift: i32) -> bool {
    if orient == 0 {
        return try_plus(terms, i, j, a, b, max_entry, max_shift);
    }
    let ti0 = &terms[i];
    let tj0 = &terms[j];
    let (w1, sh1) = add_scaled(&ti0.w, ti0.shift, &tj0.w, tj0.shift, -a, 0);
    let mut t1 = DTerm { u: ti0.u, v: ti0.v, w: w1, shift: sh1 };
    let (mut t2, mut t3) = if orient == 1 {
        let mut t2 = tj0.clone();
        for k in 0..8 { t2.v[k] += b * ti0.v[k]; }
        let mut u3 = [0i64; 8];
        for k in 0..8 { u3[k] = a * ti0.u[k] - b * tj0.u[k]; }
        let t3 = DTerm { u: u3, v: ti0.v, w: tj0.w, shift: tj0.shift };
        (t2, t3)
    } else {
        let mut t2 = tj0.clone();
        for k in 0..8 { t2.u[k] += b * ti0.u[k]; }
        let mut v3 = [0i64; 8];
        for k in 0..8 { v3[k] = a * ti0.v[k] - b * tj0.v[k]; }
        let t3 = DTerm { u: ti0.u, v: v3, w: tj0.w, shift: tj0.shift };
        (t2, t3)
    };
    let ok1 = t1.canonicalize();
    let ok2 = t2.canonicalize();
    let ok3 = t3.canonicalize();
    if ok1 && !t1.within_bounds(max_entry, max_shift) { return false; }
    if ok2 && !t2.within_bounds(max_entry, max_shift) { return false; }
    if ok3 && !t3.within_bounds(max_entry, max_shift) { return false; }
    let (hi, lo) = if i > j { (i, j) } else { (j, i) };
    terms.swap_remove(hi);
    terms.swap_remove(lo);
    if ok1 { terms.push(t1); }
    if ok2 { terms.push(t2); }
    if ok3 { terms.push(t3); }
    true
}

fn scheme_nnz(terms: &[DTerm]) -> usize {
    terms.iter().map(|t| {
        t.u.iter().filter(|&&x| x != 0).count()
            + t.v.iter().filter(|&&x| x != 0).count()
            + t.w.iter().filter(|&&x| x != 0).count()
    }).sum()
}

fn scheme_max_shift(terms: &[DTerm]) -> i32 {
    terms.iter().map(|t| t.shift).max().unwrap_or(0)
}

fn scheme_max_entry(terms: &[DTerm]) -> i64 {
    terms.iter().map(|t| max_abs(&t.u).max(max_abs(&t.v)).max(max_abs(&t.w))).max().unwrap_or(0)
}

fn canonical_scheme_hash(terms: &[DTerm]) -> u64 {
    let mut keys: Vec<([i64; 8], [i64; 8], [i64; 8], i32)> = terms.iter()
        .map(|t| (t.u, t.v, t.w, t.shift))
        .collect();
    keys.sort_unstable();
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for (u, v, w, sh) in keys {
        for x in u.iter().chain(v.iter()).chain(w.iter()) {
            h ^= (*x as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15);
            h = h.rotate_left(13).wrapping_mul(0x1000_0000_01b3);
        }
        h ^= (sh as u64).wrapping_add(0x517c_c1b7_2722_0a95);
        h = h.rotate_left(7).wrapping_mul(0x1000_0000_01b3);
    }
    h
}

fn count_flips(terms: &[DTerm]) -> (usize, usize, usize) {
    let n = terms.len();
    let (mut fu, mut fv, mut fw) = (0, 0, 0);
    for i in 0..n {
        let (pwi, swi) = prim_dir(&terms[i].w);
        for j in (i + 1)..n {
            if terms[i].u == terms[j].u { fu += 1; }
            if terms[i].v == terms[j].v { fv += 1; }
            let (pwj, swj) = prim_dir(&terms[j].w);
            if pwi == pwj && swi.abs() == 1 && swj.abs() == 1 { fw += 1; }
        }
    }
    (fu, fv, fw)
}

// ---------------------------------------------------------------------------
// Mode 1: Direct char-0 Z[1/2] flip-graph + Plus from octonion_r25_z12.txt
// ---------------------------------------------------------------------------

fn run_direct(start_path: &str, threads: usize, secs: u64, out_path: &str) {
    let t_oct = Arc::new(build_oct_tensor());
    let start_terms = load_z12_scheme(start_path);
    assert!(verify_exact(&start_terms, &t_oct), "Start scheme failed exact Z[1/2] verification!");
    let (fu, fv, fw) = count_flips(&start_terms);
    println!(
        "Loaded {}: rank={} exact Z[1/2] verified! Direct flips: U={} V={} W={} (total={})",
        start_path, start_terms.len(), fu, fv, fw, fu + fv + fw
    );

    let start_arc = Arc::new(start_terms);
    let best_rank = Arc::new(AtomicUsize::new(start_arc.len()));
    let total_flips = Arc::new(AtomicU64::new(0));
    let total_plus = Arc::new(AtomicU64::new(0));
    let total_reduces = Arc::new(AtomicU64::new(0));
    let found_r24 = Arc::new(AtomicBool::new(false));
    let deadline = Instant::now() + Duration::from_secs(secs);
    let t0 = Instant::now();

    println!(
        "Running {} threads of char-0 Z[1/2] flip-graph + Plus for {}s (bounds: |entry|<=16, shift<=4, slack<=5)...",
        threads, secs
    );

    thread::scope(|sc| {
        for tid in 0..threads {
            let start_arc = Arc::clone(&start_arc);
            let t_oct = Arc::clone(&t_oct);
            let best_rank = Arc::clone(&best_rank);
            let total_flips = Arc::clone(&total_flips);
            let total_plus = Arc::clone(&total_plus);
            let total_reduces = Arc::clone(&total_reduces);
            let found_r24 = Arc::clone(&found_r24);
            let out_p = out_path.to_string();

            sc.spawn(move || {
                let mut rng = Rng(0x5555_aaaa_0001u64 ^ ((tid as u64 + 1) * 0x9e3779b97f4a7c15));
                let max_entry = if tid % 2 == 0 { 8i64 } else { 16i64 };
                let max_shift = if tid % 2 == 0 { 3i32 } else { 4i32 };
                let max_slack = 2 + (tid % 4); // ranks up to 27..30
                let mut cur = (*start_arc).clone();
                let mut local_flips = 0u64;
                let mut local_plus = 0u64;
                let mut local_red = 0u64;
                let mut steps_since_red = 0u64;
                let mut restarts = 0u64;

                let alphas: [(i64, i32); 6] = [(1, 0), (-1, 0), (2, 0), (-2, 0), (1, 1), (-1, 1)];
                let mut flip_cands: Vec<(usize, usize, usize)> = Vec::with_capacity(256);

                while Instant::now() < deadline && !found_r24.load(Ordering::Relaxed) {
                    // Collect all available flip pairs
                    flip_cands.clear();
                    let n = cur.len();
                    for i in 0..n {
                        let (pwi, swi) = prim_dir(&cur[i].w);
                        for j in (i + 1)..n {
                            if cur[i].u == cur[j].u { flip_cands.push((i, j, 0)); }
                            if cur[i].v == cur[j].v { flip_cands.push((i, j, 1)); }
                            let (pwj, swj) = prim_dir(&cur[j].w);
                            if pwi == pwj && swi.abs() == 1 && swj.abs() == 1 {
                                flip_cands.push((i, j, 2));
                            }
                        }
                    }

                    // If stuck or few flips or periodic burst: do Plus move(s)
                    let target_max_rank = start_arc.len() + max_slack;
                    if flip_cands.len() < 8 || (steps_since_red > 150 && cur.len() < target_max_rank) {
                        if cur.len() < target_max_rank {
                            let burst = if cur.len() <= 25 { 1 + rng.usize(3) } else { 1 };
                            for _ in 0..burst {
                                if cur.len() >= target_max_rank { break; }
                                for _ in 0..16 {
                                    let i = rng.usize(cur.len());
                                    let j = rng.usize(cur.len());
                                    if i == j { continue; }
                                    let a = if rng.usize(2) == 0 { 1 } else { -1 };
                                    let b = if rng.usize(2) == 0 { 1 } else { -1 };
                                    if try_plus(&mut cur, i, j, a, b, max_entry, max_shift) {
                                        local_plus += 1;
                                        break;
                                    }
                                }
                            }
                            steps_since_red = 0;
                            continue;
                        } else if steps_since_red > 2500 {
                            // Restart from best/start
                            cur = (*start_arc).clone();
                            steps_since_red = 0;
                            restarts += 1;
                            continue;
                        }
                    }

                    // Execute a random flip
                    let mut flipped = false;
                    for _ in 0..8 {
                        if flip_cands.is_empty() { break; }
                        let &(i, j, m) = &flip_cands[rng.usize(flip_cands.len())];
                        let (i, j) = if rng.usize(2) == 0 { (i, j) } else { (j, i) };
                        let (num, den_sh) = alphas[rng.usize(alphas.len())];
                        if try_flip(&mut cur, i, j, m, num, den_sh, max_entry, max_shift) {
                            local_flips += 1;
                            flipped = true;
                            break;
                        }
                    }
                    if !flipped {
                        steps_since_red += 20;
                        continue;
                    }
                    steps_since_red += 1;

                    let prev_len = cur.len();
                    if greedy_reduce(&mut cur) {
                        local_red += (prev_len - cur.len()) as u64;
                        steps_since_red = 0;
                        let r = cur.len();
                        let prev_best = best_rank.load(Ordering::Relaxed);
                        if r < prev_best {
                            assert!(verify_exact(&cur, &t_oct), "BUG: exact verification failed at rank {}!", r);
                            best_rank.fetch_min(r, Ordering::SeqCst);
                            println!(
                                "  [{:6.2}s T{}] *** NEW EXACT Z[1/2] WORLD RECORD: RANK {} (verified 512/512!) ***",
                                t0.elapsed().as_secs_f64(), tid, r
                            );
                            fs::write(&out_p, format_z12_scheme(&cur)).unwrap();
                            if r <= 24 {
                                found_r24.store(true, Ordering::SeqCst);
                                break;
                            }
                        }
                    }

                    if (local_flips & 0x3fff) == 0 {
                        total_flips.fetch_add(local_flips, Ordering::Relaxed);
                        total_plus.fetch_add(local_plus, Ordering::Relaxed);
                        total_reduces.fetch_add(local_red, Ordering::Relaxed);
                        local_flips = 0;
                        local_plus = 0;
                        local_red = 0;
                    }
                }
                total_flips.fetch_add(local_flips, Ordering::Relaxed);
                total_plus.fetch_add(local_plus, Ordering::Relaxed);
                total_reduces.fetch_add(local_red, Ordering::Relaxed);
                if tid == 0 {
                    println!("  [T0] restarts={}", restarts);
                }
            });
        }
    });

    println!(
        "Direct char-0 Z[1/2] summary ({:.2}s): best_rank={} flips={} plus={} reduces={}",
        t0.elapsed().as_secs_f64(),
        best_rank.load(Ordering::Relaxed),
        total_flips.load(Ordering::Relaxed),
        total_plus.load(Ordering::Relaxed),
        total_reduces.load(Ordering::Relaxed),
    );
}

// ---------------------------------------------------------------------------
// Mode 2: C3-Orbit Flip-Graph in Characteristic 0 (Z[1/2]) from naive rank 64
// ---------------------------------------------------------------------------

#[derive(Clone)]
struct C3Orbit {
    rep: DTerm,
    size: usize, // 1 (P3-fixed) or 3 (full C3 orbit)
}

fn expand_c3_orbits(orbs: &[C3Orbit]) -> Vec<DTerm> {
    let mut out = Vec::new();
    for o in orbs {
        if o.size == 1 {
            out.push(o.rep.clone());
        } else {
            for k in 0..3 {
                let mut tm = DTerm {
                    u: apply_p3_k(&o.rep.u, k),
                    v: apply_p3_k(&o.rep.v, k),
                    w: apply_p3_k(&o.rep.w, k),
                    shift: o.rep.shift,
                };
                if tm.canonicalize() {
                    out.push(tm);
                }
            }
        }
    }
    out
}

fn build_naive_c3_orbits(t_oct: &[[[i64; 8]; 8]; 8]) -> Vec<C3Orbit> {
    let mut seen = [[[false; 8]; 8]; 8];
    let mut orbs = Vec::new();
    for a in 0..8 {
        for b in 0..8 {
            for c in 0..8 {
                if t_oct[a][b][c] == 0 || seen[a][b][c] { continue; }
                let mut u = [0i64; 8]; u[a] = 1;
                let mut v = [0i64; 8]; v[b] = 1;
                let mut w = [0i64; 8]; w[c] = t_oct[a][b][c];
                let mut dt = DTerm { u, v, w, shift: 0 };
                dt.canonicalize();
                // Mark orbit
                let mut cnt = 0usize;
                let (mut aa, mut bb, mut cc) = (a, b, c);
                for _ in 0..3 {
                    if !seen[aa][bb][cc] {
                        seen[aa][bb][cc] = true;
                        cnt += 1;
                    }
                    aa = PI3[aa]; bb = PI3[bb]; cc = PI3[cc];
                }
                orbs.push(C3Orbit { rep: dt, size: cnt });
            }
        }
    }
    orbs
}

fn c3_rank(orbs: &[C3Orbit]) -> usize {
    orbs.iter().map(|o| o.size).sum()
}

/// Check if u_i matches P3^k(u_j) up to primitive canonicalization; returns Some(k).
fn c3_match_dir(a: &[i64; 8], b: &[i64; 8]) -> Option<usize> {
    let (pa, _) = prim_dir(a);
    for k in 0..3 {
        let bk = apply_p3_k(b, k);
        let (pb, _) = prim_dir(&bk);
        if pa == pb {
            return Some(k);
        }
    }
    None
}

fn c3_greedy_reduce(orbs: &mut Vec<C3Orbit>) -> bool {
    let mut changed = false;
    loop {
        let mut did = false;
        let n = orbs.len();
        'outer: for i in 0..n {
            for j in (i + 1)..n {
                if orbs[i].size != orbs[j].size { continue; }
                let max_k = if orbs[i].size == 1 { 1 } else { 3 };
                for k in 0..max_k {
                    let mut rj = DTerm {
                        u: apply_p3_k(&orbs[j].rep.u, k),
                        v: apply_p3_k(&orbs[j].rep.v, k),
                        w: apply_p3_k(&orbs[j].rep.w, k),
                        shift: orbs[j].rep.shift,
                    };
                    rj.canonicalize();
                    if orbs[i].rep.u == rj.u && orbs[i].rep.v == rj.v {
                        let (nw, nsh) = add_scaled(&orbs[i].rep.w, orbs[i].rep.shift, &rj.w, rj.shift, 1, 0);
                        orbs[i].rep.w = nw;
                        orbs[i].rep.shift = nsh;
                        orbs.swap_remove(j);
                        if !orbs[i].rep.canonicalize() {
                            orbs.swap_remove(i);
                        }
                        did = true; changed = true; break 'outer;
                    }
                    if orbs[i].rep.u == rj.u {
                        let (pwi, swi) = prim_dir(&orbs[i].rep.w);
                        let (pwj, swj) = prim_dir(&rj.w);
                        if pwi == pwj {
                            let common = orbs[i].rep.shift.max(rj.shift);
                            let da = (common - orbs[i].rep.shift) as u32;
                            let db = (common - rj.shift) as u32;
                            let mut nv = [0i64; 8];
                            for c in 0..8 { nv[c] = swi * (orbs[i].rep.v[c] << da) + swj * (rj.v[c] << db); }
                            orbs[i].rep.v = nv;
                            orbs[i].rep.w = pwi;
                            orbs[i].rep.shift = common;
                            orbs.swap_remove(j);
                            if !orbs[i].rep.canonicalize() { orbs.swap_remove(i); }
                            did = true; changed = true; break 'outer;
                        }
                    }
                    if orbs[i].rep.v == rj.v {
                        let (pwi, swi) = prim_dir(&orbs[i].rep.w);
                        let (pwj, swj) = prim_dir(&rj.w);
                        if pwi == pwj {
                            let common = orbs[i].rep.shift.max(rj.shift);
                            let da = (common - orbs[i].rep.shift) as u32;
                            let db = (common - rj.shift) as u32;
                            let mut nu = [0i64; 8];
                            for c in 0..8 { nu[c] = swi * (orbs[i].rep.u[c] << da) + swj * (rj.u[c] << db); }
                            orbs[i].rep.u = nu;
                            orbs[i].rep.w = pwi;
                            orbs[i].rep.shift = common;
                            orbs.swap_remove(j);
                            if !orbs[i].rep.canonicalize() { orbs.swap_remove(i); }
                            did = true; changed = true; break 'outer;
                        }
                    }
                }
            }
        }
        if !did { break; }
    }
    changed
}

fn run_c3_orbit(threads: usize, secs: u64, out_path: &str) {
    let t_oct = Arc::new(build_oct_tensor());
    let start_orbs = build_naive_c3_orbits(&t_oct);
    let n_fix = start_orbs.iter().filter(|o| o.size == 1).count();
    let n_o3 = start_orbs.iter().filter(|o| o.size == 3).count();
    assert!(verify_exact(&expand_c3_orbits(&start_orbs), &t_oct), "Naive C3 orbit verification failed!");
    println!(
        "Naive C3 decomposition verified: {} fixed + {} size-3 orbits = rank {}",
        n_fix, n_o3, c3_rank(&start_orbs)
    );

    let start_arc = Arc::new(start_orbs);
    let best_rank = Arc::new(AtomicUsize::new(64));
    let total_flips = Arc::new(AtomicU64::new(0));
    let deadline = Instant::now() + Duration::from_secs(secs);
    let t0 = Instant::now();

    println!("Running {} threads of C3-orbit char-0 Z[1/2] flip-graph for {}s...", threads, secs);

    thread::scope(|sc| {
        for tid in 0..threads {
            let start_arc = Arc::clone(&start_arc);
            let t_oct = Arc::clone(&t_oct);
            let best_rank = Arc::clone(&best_rank);
            let total_flips = Arc::clone(&total_flips);
            let out_p = out_path.to_string();

            sc.spawn(move || {
                let mut rng = Rng(0xc3c3_0000_0001u64 ^ ((tid as u64 + 1) * 0x9e3779b97f4a7c15));
                let max_entry = if tid % 2 == 0 { 4i64 } else { 8i64 };
                let max_shift = if tid % 2 == 0 { 2i32 } else { 3i32 };
                let mut cur = (*start_arc).clone();
                let mut best_local = cur.clone();
                let mut local_flips = 0u64;
                let mut stale = 0u64;
                let alphas: [(i64, i32); 4] = [(1, 0), (-1, 0), (1, 1), (-1, 1)];
                let mut cands: Vec<(usize, usize, usize, usize)> = Vec::with_capacity(256);

                while Instant::now() < deadline {
                    cands.clear();
                    let n = cur.len();
                    for i in 0..n {
                        for j in (i + 1)..n {
                            if cur[i].size != cur[j].size { continue; }
                            let sz = cur[i].size;
                            for m in 0..3 {
                                if let Some(k) = c3_match_dir(cur[i].rep.mode(m), cur[j].rep.mode(m)) {
                                    if sz == 1 && k != 0 { continue; }
                                    if m == 2 {
                                        let (_, swi) = prim_dir(&cur[i].rep.w);
                                        let (_, swj) = prim_dir(&cur[j].rep.w);
                                        if swi.abs() != 1 || swj.abs() != 1 { continue; }
                                    }
                                    cands.push((i, j, m, k));
                                }
                            }
                        }
                    }

                    if cands.is_empty() || stale > 4000 {
                        // Either Plus on two size-3 orbits or restart from best_local / start
                        if stale > 8000 || rng.usize(3) == 0 {
                            cur = if rng.usize(2) == 0 { best_local.clone() } else { (*start_arc).clone() };
                            stale = 0;
                            continue;
                        }
                        // Orbit Plus on two size-3 orbits (adds +3 rank) if rank <= best + 6
                        if c3_rank(&cur) <= c3_rank(&best_local) + 6 {
                            let o3s: Vec<usize> = (0..cur.len()).filter(|&idx| cur[idx].size == 3).collect();
                            if o3s.len() >= 2 {
                                let i = o3s[rng.usize(o3s.len())];
                                let j = o3s[rng.usize(o3s.len())];
                                if i != j {
                                    let k = rng.usize(3);
                                    let mut pair = vec![
                                        cur[i].rep.clone(),
                                        DTerm {
                                            u: apply_p3_k(&cur[j].rep.u, k),
                                            v: apply_p3_k(&cur[j].rep.v, k),
                                            w: apply_p3_k(&cur[j].rep.w, k),
                                            shift: cur[j].rep.shift,
                                        },
                                    ];
                                    pair[1].canonicalize();
                                    let a = if rng.usize(2) == 0 { 1 } else { -1 };
                                    let b = if rng.usize(2) == 0 { 1 } else { -1 };
                                    if try_plus(&mut pair, 0, 1, a, b, max_entry, max_shift) {
                                        let (hi, lo) = if i > j { (i, j) } else { (j, i) };
                                        cur.swap_remove(hi);
                                        cur.swap_remove(lo);
                                        for tm in pair {
                                            cur.push(C3Orbit { rep: tm, size: 3 });
                                        }
                                        stale = 0;
                                        continue;
                                    }
                                }
                            }
                        }
                        cur = best_local.clone();
                        stale = 0;
                        continue;
                    }

                    let &(i, j, m, k) = &cands[rng.usize(cands.len())];
                    let sz = cur[i].size;
                    let mut pair = vec![
                        cur[i].rep.clone(),
                        DTerm {
                            u: apply_p3_k(&cur[j].rep.u, k),
                            v: apply_p3_k(&cur[j].rep.v, k),
                            w: apply_p3_k(&cur[j].rep.w, k),
                            shift: cur[j].rep.shift,
                        },
                    ];
                    pair[1].canonicalize();
                    let (a_i, a_j) = if rng.usize(2) == 0 { (0, 1) } else { (1, 0) };
                    let (num, den_sh) = alphas[rng.usize(alphas.len())];
                    if try_flip(&mut pair, a_i, a_j, m, num, den_sh, max_entry, max_shift) {
                        local_flips += 1;
                        let (hi, lo) = if i > j { (i, j) } else { (j, i) };
                        cur.swap_remove(hi);
                        cur.swap_remove(lo);
                        for tm in pair {
                            cur.push(C3Orbit { rep: tm, size: sz });
                        }
                        stale += 1;
                        if c3_greedy_reduce(&mut cur) {
                            stale = 0;
                            let r = c3_rank(&cur);
                            if r < c3_rank(&best_local) {
                                best_local = cur.clone();
                            }
                            let prev = best_rank.load(Ordering::Relaxed);
                            if r < prev {
                                let exp = expand_c3_orbits(&cur);
                                assert!(verify_exact(&exp, &t_oct), "C3 BUG at rank {}!", r);
                                if best_rank.fetch_min(r, Ordering::SeqCst) > r {
                                    let nf = cur.iter().filter(|o| o.size == 1).count();
                                    let n3 = cur.iter().filter(|o| o.size == 3).count();
                                    println!(
                                        "  [{:6.2}s T{}] C3-orbit new best rank={} ({} fix + {}*3) [verified 512/512!]",
                                        t0.elapsed().as_secs_f64(), tid, r, nf, n3
                                    );
                                    if r <= 27 {
                                        fs::write(&out_p, format_z12_scheme(&exp)).unwrap();
                                    }
                                }
                            }
                        }
                    } else {
                        stale += 5;
                    }
                    if (local_flips & 0x3fff) == 0 {
                        total_flips.fetch_add(local_flips, Ordering::Relaxed);
                        local_flips = 0;
                    }
                }
                total_flips.fetch_add(local_flips, Ordering::Relaxed);
            });
        }
    });

    println!(
        "C3-orbit char-0 Z[1/2] summary ({:.2}s): best_rank={} orbit_flips={}",
        t0.elapsed().as_secs_f64(),
        best_rank.load(Ordering::Relaxed),
        total_flips.load(Ordering::Relaxed),
    );
}

// ---------------------------------------------------------------------------
// Mode 3: Pool-based char-0 Z[1/2] flip-graph + 3-orient Plus (Tor A1)
// Collects diverse rank-25 Z[1/2] schemes reached after Plus+Reduce,
// prioritizing >4 direct flips and smaller nnz, and samples restarts from pool!
// ---------------------------------------------------------------------------

#[derive(Clone)]
struct PoolEntry {
    terms: Vec<DTerm>,
    hash: u64,
    flips: usize,
    nnz: usize,
    max_shift: i32,
    max_entry: i64,
}

impl PoolEntry {
    /// Better score = lower tuple (prefer higher flips, then lower nnz, then smaller shift/entry).
    fn sort_key(&self) -> (std::cmp::Reverse<usize>, usize, i32, i64) {
        (std::cmp::Reverse(self.flips), self.nnz, self.max_shift, self.max_entry)
    }
}

struct R25Pool {
    entries: Vec<PoolEntry>,
    seen: HashSet<u64>,
    max_size: usize,
    total_unique: usize,
    max_flips: usize,
    min_nnz: usize,
    gt4_count: usize,
}

impl R25Pool {
    fn new(start: Vec<DTerm>, max_size: usize) -> Self {
        let (fu, fv, fw) = count_flips(&start);
        let flips = fu + fv + fw;
        let nnz = scheme_nnz(&start);
        let hash = canonical_scheme_hash(&start);
        let entry = PoolEntry {
            max_shift: scheme_max_shift(&start),
            max_entry: scheme_max_entry(&start),
            terms: start,
            hash,
            flips,
            nnz,
        };
        let mut seen = HashSet::new();
        seen.insert(hash);
        Self {
            entries: vec![entry],
            seen,
            max_size,
            total_unique: 1,
            max_flips: flips,
            min_nnz: nnz,
            gt4_count: if flips > 4 { 1 } else { 0 },
        }
    }

    fn try_insert(&mut self, terms: &[DTerm], t_oct: &[[[i64; 8]; 8]; 8]) -> Option<(usize, usize, bool)> {
        if terms.len() != 25 { return None; }
        let hash = canonical_scheme_hash(terms);
        if self.seen.contains(&hash) { return None; }
        assert!(verify_exact(terms, t_oct), "BUG: r25 pool candidate failed exact 512/512 verification!");
        self.seen.insert(hash);
        self.total_unique += 1;
        let (fu, fv, fw) = count_flips(terms);
        let flips = fu + fv + fw;
        let nnz = scheme_nnz(terms);
        let mut record_meta = false;
        if flips > self.max_flips {
            self.max_flips = flips;
            record_meta = true;
        }
        if nnz < self.min_nnz {
            self.min_nnz = nnz;
            record_meta = true;
        }
        if flips > 4 {
            self.gt4_count += 1;
        }
        let entry = PoolEntry {
            terms: terms.to_vec(),
            hash,
            flips,
            nnz,
            max_shift: scheme_max_shift(terms),
            max_entry: scheme_max_entry(terms),
        };
        if self.entries.len() < self.max_size {
            self.entries.push(entry);
            self.entries.sort_by_key(|e| e.sort_key());
        } else {
            // Keep top 75% elite (by flips desc, nnz asc) + replace a random slot in bottom 25% if better or diverse
            let elite = (self.max_size * 3) / 4;
            if entry.sort_key() < self.entries[elite - 1].sort_key() {
                self.entries.pop();
                self.entries.push(entry);
                self.entries.sort_by_key(|e| e.sort_key());
            } else if self.entries.len() > elite {
                let idx = elite + (self.total_unique % (self.entries.len() - elite));
                self.entries[idx] = entry;
            }
        }
        Some((flips, nnz, record_meta))
    }

    fn sample(&self, rng: &mut Rng) -> Vec<DTerm> {
        let n = self.entries.len();
        if n <= 1 { return self.entries[0].terms.clone(); }
        let top = ((n + 3) / 4).max(1).min(n);
        let idx = if rng.usize(10) < 7 {
            // 70%: biased toward top-ranked high-flip / low-nnz schemes
            rng.usize(top)
        } else {
            // 30%: uniform across entire diverse pool
            rng.usize(n)
        };
        self.entries[idx].terms.clone()
    }
}

fn run_pool(start_path: &str, threads: usize, secs: u64, out_path: &str, pool_max: usize, pool_dir: &str) {
    let t_oct = Arc::new(build_oct_tensor());
    let start_terms = load_z12_scheme(start_path);
    assert!(verify_exact(&start_terms, &t_oct), "Start scheme failed exact Z[1/2] verification!");
    let (fu, fv, fw) = count_flips(&start_terms);
    println!(
        "Loaded {}: rank={} nnz={} exact Z[1/2] verified! Direct flips: U={} V={} W={} (total={})",
        start_path, start_terms.len(), scheme_nnz(&start_terms), fu, fv, fw, fu + fv + fw
    );

    let pool = Arc::new(Mutex::new(R25Pool::new(start_terms.clone(), pool_max)));
    let best_rank = Arc::new(AtomicUsize::new(start_terms.len()));
    let total_flips = Arc::new(AtomicU64::new(0));
    let total_plus = Arc::new(AtomicU64::new(0));
    let total_reduces = Arc::new(AtomicU64::new(0));
    let total_restarts = Arc::new(AtomicU64::new(0));
    let found_r24 = Arc::new(AtomicBool::new(false));
    let deadline = Instant::now() + Duration::from_secs(secs);
    let t0 = Instant::now();

    println!(
        "Running {} threads of POOL char-0 Z[1/2] flip-graph + 3-orient Plus for {}s (pool_max={}, bounds: |entry|<=16..32, shift<=4..5, slack<=5)...",
        threads, secs, pool_max
    );

    thread::scope(|sc| {
        for tid in 0..threads {
            let pool = Arc::clone(&pool);
            let t_oct = Arc::clone(&t_oct);
            let best_rank = Arc::clone(&best_rank);
            let total_flips = Arc::clone(&total_flips);
            let total_plus = Arc::clone(&total_plus);
            let total_reduces = Arc::clone(&total_reduces);
            let total_restarts = Arc::clone(&total_restarts);
            let found_r24 = Arc::clone(&found_r24);
            let out_p = out_path.to_string();

            sc.spawn(move || {
                let mut rng = Rng(0x7001_beef_9001u64 ^ ((tid as u64 + 1) * 0x9e3779b97f4a7c15));
                let max_entry = match tid % 3 { 0 => 8i64, 1 => 16i64, _ => 32i64 };
                let max_shift = match tid % 3 { 0 => 3i32, 1 => 4i32, _ => 5i32 };
                let max_slack = 2 + (tid % 4); // ranks up to 27..30
                let mut cur = pool.lock().unwrap().sample(&mut rng);
                let mut local_flips = 0u64;
                let mut local_plus = 0u64;
                let mut local_red = 0u64;
                let mut steps_since_red = 0u64;
                let mut restarts = 0u64;

                let alphas_std: [(i64, i32); 6] = [(1, 0), (-1, 0), (2, 0), (-2, 0), (1, 1), (-1, 1)];
                let alphas_wide: [(i64, i32); 10] = [
                    (1, 0), (-1, 0), (2, 0), (-2, 0), (1, 1), (-1, 1),
                    (1, 2), (-1, 2), (3, 1), (-3, 1),
                ];
                let plus_ab: [(i64, i64); 8] = [
                    (1, 1), (1, -1), (-1, 1), (-1, -1),
                    (2, 1), (1, 2), (-2, 1), (1, -2),
                ];
                let mut flip_cands: Vec<(usize, usize, usize)> = Vec::with_capacity(256);

                while Instant::now() < deadline && !found_r24.load(Ordering::Relaxed) {
                    flip_cands.clear();
                    let n = cur.len();
                    for i in 0..n {
                        let (pwi, swi) = prim_dir(&cur[i].w);
                        for j in (i + 1)..n {
                            if cur[i].u == cur[j].u { flip_cands.push((i, j, 0)); }
                            if cur[i].v == cur[j].v { flip_cands.push((i, j, 1)); }
                            let (pwj, swj) = prim_dir(&cur[j].w);
                            if pwi == pwj && swi.abs() == 1 && swj.abs() == 1 {
                                flip_cands.push((i, j, 2));
                            }
                        }
                    }

                    let target_max_rank = 25 + max_slack;
                    if flip_cands.len() < 6 || (steps_since_red > 120 && cur.len() < target_max_rank) {
                        if cur.len() < target_max_rank {
                            let burst = if cur.len() <= 25 { 1 + rng.usize(3) } else { 1 };
                            for _ in 0..burst {
                                if cur.len() >= target_max_rank { break; }
                                for _ in 0..24 {
                                    let i = rng.usize(cur.len());
                                    let j = rng.usize(cur.len());
                                    if i == j { continue; }
                                    let (a, b) = if tid % 2 == 0 {
                                        plus_ab[rng.usize(4)]
                                    } else {
                                        plus_ab[rng.usize(8)]
                                    };
                                    let orient = rng.usize(3);
                                    if try_plus_orient(&mut cur, i, j, a, b, orient, max_entry, max_shift) {
                                        local_plus += 1;
                                        break;
                                    }
                                }
                            }
                            steps_since_red = 0;
                            continue;
                        } else if steps_since_red > 1800 {
                            cur = pool.lock().unwrap().sample(&mut rng);
                            steps_since_red = 0;
                            restarts += 1;
                            continue;
                        }
                    }

                    let mut flipped = false;
                    for _ in 0..8 {
                        if flip_cands.is_empty() { break; }
                        let &(i, j, m) = &flip_cands[rng.usize(flip_cands.len())];
                        let (i, j) = if rng.usize(2) == 0 { (i, j) } else { (j, i) };
                        let (num, den_sh) = if tid % 2 == 0 {
                            alphas_std[rng.usize(alphas_std.len())]
                        } else {
                            alphas_wide[rng.usize(alphas_wide.len())]
                        };
                        if try_flip(&mut cur, i, j, m, num, den_sh, max_entry, max_shift) {
                            local_flips += 1;
                            flipped = true;
                            break;
                        }
                    }
                    if !flipped {
                        steps_since_red += 25;
                        continue;
                    }
                    steps_since_red += 1;

                    let prev_len = cur.len();
                    let reduced = greedy_reduce(&mut cur);
                    if reduced {
                        local_red += (prev_len - cur.len()) as u64;
                        steps_since_red = 0;
                    }

                    let r = cur.len();
                    if r < 25 {
                        assert!(verify_exact(&cur, &t_oct), "BUG: exact verification failed at rank {}!", r);
                        best_rank.fetch_min(r, Ordering::SeqCst);
                        println!(
                            "  [{:6.2}s T{}] *** NEW EXACT Z[1/2] WORLD RECORD: RANK {} (nnz={}, verified 512/512!) ***",
                            t0.elapsed().as_secs_f64(), tid, r, scheme_nnz(&cur)
                        );
                        fs::write(&out_p, format_z12_scheme(&cur)).unwrap();
                        found_r24.store(true, Ordering::SeqCst);
                        break;
                    } else if r == 25 && (reduced || (local_flips & 0x1f) == 0) {
                        let mut p = pool.lock().unwrap();
                        if let Some((flips, nnz, rec)) = p.try_insert(&cur, &t_oct) {
                            if rec || p.total_unique <= 15 || p.total_unique % 100 == 0 {
                                println!(
                                    "  [{:6.2}s T{}] pool_unique={} (gt4={}, max_flips={}, min_nnz={}) +new r25: flips={} nnz={} sh={}",
                                    t0.elapsed().as_secs_f64(), tid, p.total_unique, p.gt4_count,
                                    p.max_flips, p.min_nnz, flips, nnz, scheme_max_shift(&cur)
                                );
                            }
                        }
                    }

                    if (local_flips & 0x3fff) == 0 {
                        total_flips.fetch_add(local_flips, Ordering::Relaxed);
                        total_plus.fetch_add(local_plus, Ordering::Relaxed);
                        total_reduces.fetch_add(local_red, Ordering::Relaxed);
                        local_flips = 0;
                        local_plus = 0;
                        local_red = 0;
                    }
                }
                total_flips.fetch_add(local_flips, Ordering::Relaxed);
                total_plus.fetch_add(local_plus, Ordering::Relaxed);
                total_reduces.fetch_add(local_red, Ordering::Relaxed);
                total_restarts.fetch_add(restarts, Ordering::Relaxed);
            });
        }
    });

    let p = pool.lock().unwrap();
    let mut flip_hist: std::collections::BTreeMap<usize, usize> = std::collections::BTreeMap::new();
    for e in &p.entries {
        *flip_hist.entry(e.flips).or_insert(0) += 1;
    }
    println!(
        "Pool char-0 Z[1/2] summary ({:.2}s): best_rank={} flips={} plus={} reduces={} restarts={} pool_unique={} pool_kept={} gt4_unique={} max_flips={} min_nnz={}",
        t0.elapsed().as_secs_f64(),
        best_rank.load(Ordering::Relaxed),
        total_flips.load(Ordering::Relaxed),
        total_plus.load(Ordering::Relaxed),
        total_reduces.load(Ordering::Relaxed),
        total_restarts.load(Ordering::Relaxed),
        p.total_unique,
        p.entries.len(),
        p.gt4_count,
        p.max_flips,
        p.min_nnz,
    );
    println!("Kept pool direct-flip histogram: {:?}", flip_hist);
    println!("Top 10 kept rank-25 schemes:");
    for (idx, e) in p.entries.iter().take(10).enumerate() {
        println!(
            "  #{:02}: hash={:016x} flips={:2} nnz={:3} max_sh={} max_entry={}",
            idx, e.hash, e.flips, e.nnz, e.max_shift, e.max_entry
        );
    }
    if !pool_dir.is_empty() {
        fs::create_dir_all(pool_dir).unwrap();
        let mut saved = 0usize;
        for (idx, e) in p.entries.iter().take(24).enumerate() {
            let fname = format!("{}/r25_{:02}_f{}_nnz{}_{:016x}.txt", pool_dir, idx, e.flips, e.nnz, e.hash);
            fs::write(&fname, format_z12_scheme(&e.terms)).unwrap();
            saved += 1;
        }
        println!("Saved top {} pool rank-25 schemes to {}", saved, pool_dir);
    }
}

fn main() {
    let args: Vec<String> = env::args().collect();
    if args.len() < 2 {
        eprintln!("Usage: oct_char0_flip <direct|c3-orbit|pool> [--start <path>] [--threads 8] [--secs 60] [--out <path>] [--pool-max 512] [--pool-dir <dir>]");
        std::process::exit(1);
    }
    let mode = args[1].as_str();
    let mut start = String::from("runs/20261129T0855Z-octonion-r25-z12/results/octonion_r25_z12.txt");
    let mut threads = 8usize;
    let mut secs = 60u64;
    let mut out = String::from("work/tmp/oct_char0_best.txt");
    let mut pool_max = 512usize;
    let mut pool_dir = String::new();
    let mut i = 2;
    while i < args.len() {
        match args[i].as_str() {
            "--start" => { i += 1; start = args[i].clone(); }
            "--threads" => { i += 1; threads = args[i].parse().unwrap(); }
            "--secs" => { i += 1; secs = args[i].parse().unwrap(); }
            "--out" => { i += 1; out = args[i].clone(); }
            "--pool-max" => { i += 1; pool_max = args[i].parse().unwrap(); }
            "--pool-dir" => { i += 1; pool_dir = args[i].clone(); }
            other => { eprintln!("Unknown arg: {}", other); std::process::exit(1); }
        }
        i += 1;
    }
    match mode {
        "direct" => run_direct(&start, threads, secs, &out),
        "c3-orbit" => run_c3_orbit(threads, secs, &out),
        "pool" => run_pool(&start, threads, secs, &out, pool_max, &pool_dir),
        _ => { eprintln!("Unknown mode: {}", mode); std::process::exit(1); }
    }
}
