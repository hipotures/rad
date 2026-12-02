//! 8-thread Rust complex homotopy continuation & monodromy engine for the
//! S3-equivariant rank-24 octonion multiplication variety.
//!
//! System: 108 complex variables x in C^108:
//!   - 88 canonical cubic Brent equations F_0..F_87(x) = 0
//!   - 5 triality signature equations S_0..S_4(x) = s_0..s_4
//!   - 15 linear gauge-fixing equations L x = b (12 scalings + 3 T^3 slices)
//!
//! Modes:
//!   monodromy --cert <path> --threads 8 --loops 2000 --max-roots 4096
//!   targets   --cert <path> --out <json_path> --threads 8

use std::collections::HashMap;
use std::env;
use std::fs;
use std::ops::{Add, AddAssign, Div, Mul, Neg, Sub, SubAssign};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Instant;

// ---------------------------------------------------------------------------
// Minimal C64 (f64 complex)
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, Default)]
struct C64 {
    re: f64,
    im: f64,
}

impl C64 {
    const ZERO: C64 = C64 { re: 0.0, im: 0.0 };
    const ONE: C64 = C64 { re: 1.0, im: 0.0 };

    #[inline]
    fn new(re: f64, im: f64) -> Self {
        Self { re, im }
    }
    #[inline]
    fn from_real(re: f64) -> Self {
        Self { re, im: 0.0 }
    }
    #[inline]
    fn norm_sq(self) -> f64 {
        self.re * self.re + self.im * self.im
    }
    #[inline]
    fn abs(self) -> f64 {
        self.re.hypot(self.im)
    }
    #[inline]
    fn scale(self, s: f64) -> Self {
        Self { re: self.re * s, im: self.im * s }
    }
    #[inline]
    fn is_finite(self) -> bool {
        self.re.is_finite() && self.im.is_finite()
    }
}

impl Add for C64 {
    type Output = Self;
    #[inline]
    fn add(self, o: Self) -> Self {
        Self { re: self.re + o.re, im: self.im + o.im }
    }
}
impl AddAssign for C64 {
    #[inline]
    fn add_assign(&mut self, o: Self) {
        self.re += o.re;
        self.im += o.im;
    }
}
impl Sub for C64 {
    type Output = Self;
    #[inline]
    fn sub(self, o: Self) -> Self {
        Self { re: self.re - o.re, im: self.im - o.im }
    }
}
impl SubAssign for C64 {
    #[inline]
    fn sub_assign(&mut self, o: Self) {
        self.re -= o.re;
        self.im -= o.im;
    }
}
impl Neg for C64 {
    type Output = Self;
    #[inline]
    fn neg(self) -> Self {
        Self { re: -self.re, im: -self.im }
    }
}
impl Mul for C64 {
    type Output = Self;
    #[inline]
    fn mul(self, o: Self) -> Self {
        Self {
            re: self.re * o.re - self.im * o.im,
            im: self.re * o.im + self.im * o.re,
        }
    }
}
impl Div for C64 {
    type Output = Self;
    #[inline]
    fn div(self, o: Self) -> Self {
        let d = o.re * o.re + o.im * o.im;
        Self {
            re: (self.re * o.re + self.im * o.im) / d,
            im: (self.im * o.re - self.re * o.im) / d,
        }
    }
}

// ---------------------------------------------------------------------------
// Deterministic SplitMix64 PRNG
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
    fn next_uniform(&mut self) -> f64 {
        2.0 * self.next_f64() - 1.0
    }
    fn next_c64(&mut self) -> C64 {
        C64::new(self.next_uniform(), self.next_uniform())
    }
}

// ---------------------------------------------------------------------------
// Octonion Cayley-Dickson tensor + S3 ansatz (matching verify_octonion_bounds.py)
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

fn build_oct_table() -> ([[usize; 8]; 8], [[i32; 8]; 8], [[[i32; 8]; 8]; 8]) {
    let mut idx = [[0usize; 8]; 8];
    let mut sgn = [[0i32; 8]; 8];
    let mut t = [[[0i32; 8]; 8]; 8];
    for a in 0..8 {
        let mut ea = [0i32; 8];
        ea[a] = 1;
        for b in 0..8 {
            let mut eb = [0i32; 8];
            eb[b] = 1;
            let p = cd_mul(&ea, &eb);
            for c in 0..8 {
                if p[c] != 0 {
                    idx[a][b] = c;
                    sgn[a][b] = p[c];
                    t[a][b][c] = p[c];
                }
            }
        }
    }
    (idx, sgn, t)
}

fn compose_sp(p1: ([usize; 8], [i32; 8]), p2: ([usize; 8], [i32; 8])) -> ([usize; 8], [i32; 8]) {
    let mut pi = [0usize; 8];
    let mut sg = [0i32; 8];
    for i in 0..8 {
        pi[i] = p1.0[p2.0[i]];
        sg[i] = p2.1[i] * p1.1[p2.0[i]];
    }
    (pi, sg)
}

#[derive(Clone)]
struct TermMap {
    var: [[usize; 8]; 3],
    sgn: [[i32; 8]; 3],
}

#[derive(Clone)]
struct CubicTerm {
    i0: usize,
    i1: usize,
    i2: usize,
    coef: f64,
}

#[derive(Clone)]
struct SystemData {
    terms: Vec<TermMap>,             // 24 terms
    eq_brent: Vec<(f64, Vec<CubicTerm>)>, // 88 eqs: sum coef*x[i0]*x[i1]*x[i2] - rhs = 0
    eq_sig: Vec<Vec<CubicTerm>>,     // 5 signature eqs (rep terms 0, 2, 4, 6, 12)
    gauge_rows: Vec<(Vec<(usize, C64)>, C64)>, // 15 linear eqs: sum c*x[i] - rhs = 0
    x0: [f64; 108],
}

fn parse_int_bracket(line: &str, key: &str) -> Vec<i32> {
    let pat = format!("{}=", key);
    let pos = line.find(&pat).expect("missing key") + pat.len();
    let rest = &line[pos..];
    let start = rest.find('[').unwrap() + 1;
    let end = rest.find(']').unwrap();
    rest[start..end]
        .split(',')
        .map(|s| s.trim().parse::<i32>().unwrap())
        .collect()
}

fn load_system(cert_path: &str, complex_random_gauge: bool, gauge_seed: u64) -> SystemData {
    let text = fs::read_to_string(cert_path).expect("failed to read cert");
    let mut pi3 = [0usize; 8];
    let mut s3 = [0i32; 8];
    let mut pi2 = [0usize; 8];
    let mut s2 = [0i32; 8];
    let mut shift_x: i32 = 0;
    let mut x0 = [0.0f64; 108];

    for line in text.lines() {
        let s = line.trim();
        if s.starts_with('#') {
            if s.contains("PI3=") {
                let p = parse_int_bracket(s, "PI3");
                let sg = parse_int_bracket(s, "S3");
                for i in 0..8 {
                    pi3[i] = p[i] as usize;
                    s3[i] = sg[i];
                }
            } else if s.contains("PI2=") {
                let p = parse_int_bracket(s, "PI2");
                let sg = parse_int_bracket(s, "S2");
                for i in 0..8 {
                    pi2[i] = p[i] as usize;
                    s2[i] = sg[i];
                }
            } else if s.contains("shift_x=") {
                for tok in s[1..].split_whitespace() {
                    if let Some(v) = tok.strip_prefix("shift_x=") {
                        shift_x = v.parse().unwrap();
                    }
                }
            }
        } else if let Some(rest) = s.strip_prefix("X0_NUM:") {
            let vals: Vec<i128> = rest
                .trim()
                .split(',')
                .map(|t| t.trim().parse::<i128>().unwrap())
                .collect();
            assert_eq!(vals.len(), 108);
            let scale = 2.0f64.powi(-shift_x);
            for i in 0..108 {
                x0[i] = (vals[i] as f64) * scale;
            }
        }
    }

    let (idx_tab, sgn_tab, t_ten) = build_oct_table();
    let ident = ([0, 1, 2, 3, 4, 5, 6, 7], [1; 8]);
    let p3 = (pi3, s3);
    let p2 = (pi2, s2);
    let p3_2 = compose_sp(p3, p3);
    let elems = [
        ident,
        p3,
        p3_2,
        p2,
        compose_sp(p2, p3),
        compose_sp(p2, p3_2),
    ];

    let fix_off = [0usize, 1, 2, 3, 2, 3, 2, 3];
    let fix_sgn = [1i32, 1, 1, 1, 1, 1, 1, -1];
    let mut inv_src = [[0usize; 8]; 6];
    let mut inv_sgn = [[0i32; 8]; 6];
    for (g, (pi, sg)) in elems.iter().enumerate() {
        for i in 0..8 {
            inv_src[g][pi[i]] = i;
            inv_sgn[g][pi[i]] = sg[i];
        }
    }

    let mut terms = Vec::with_capacity(24);
    for j in 0..3 {
        let base = j * 12;
        let mut v0 = [[0usize; 8]; 3];
        let mut sg0 = [[0i32; 8]; 3];
        let mut v1 = [[0usize; 8]; 3];
        let mut sg1 = [[0i32; 8]; 3];
        for m in 0..3 {
            for a in 0..8 {
                v0[m][a] = base + m * 4 + fix_off[a];
                sg0[m][a] = fix_sgn[a];
                v1[m][a] = base + m * 4 + fix_off[pi2[a]];
                sg1[m][a] = s2[pi2[a]] * fix_sgn[pi2[a]];
            }
        }
        terms.push(TermMap { var: v0, sgn: sg0 });
        terms.push(TermMap { var: v1, sgn: sg1 });
    }
    for k in 0..3 {
        let base = 36 + k * 24;
        for g in 0..6 {
            let mut v = [[0usize; 8]; 3];
            let mut sg = [[0i32; 8]; 3];
            for m in 0..3 {
                for a in 0..8 {
                    v[m][a] = base + m * 8 + inv_src[g][a];
                    sg[m][a] = inv_sgn[g][a];
                }
            }
            terms.push(TermMap { var: v, sgn: sg });
        }
    }
    assert_eq!(terms.len(), 24);

    // Build 88 canonical reps
    let mut seen = [[[false; 8]; 8]; 8];
    let mut reps = Vec::new();
    for a in 0..8 {
        for b in 0..8 {
            for c in 0..8 {
                if seen[a][b][c] {
                    continue;
                }
                let mut anti = false;
                for (pi, sg) in &elems {
                    let (aa, bb, cc) = (pi[a], pi[b], pi[c]);
                    let ss = sg[a] * sg[b] * sg[c];
                    if aa == a && bb == b && cc == c && ss == -1 {
                        anti = true;
                    }
                    seen[aa][bb][cc] = true;
                }
                if !anti {
                    reps.push((a, b, c, t_ten[a][b][c]));
                }
            }
        }
    }
    assert_eq!(reps.len(), 88);

    // Combine identical sorted monomials in each Brent eq
    let mut eq_brent = Vec::with_capacity(88);
    for (a, b, c, tv) in reps {
        let mut map: HashMap<(usize, usize, usize), i32> = HashMap::new();
        for tm in &terms {
            let mut triple = [tm.var[0][a], tm.var[1][b], tm.var[2][c]];
            triple.sort();
            let s = tm.sgn[0][a] * tm.sgn[1][b] * tm.sgn[2][c];
            *map.entry((triple[0], triple[1], triple[2])).or_insert(0) += s;
        }
        let mut cts = Vec::new();
        for ((i0, i1, i2), coef) in map {
            if coef != 0 {
                cts.push(CubicTerm { i0, i1, i2, coef: coef as f64 });
            }
        }
        eq_brent.push((tv as f64, cts));
    }

    // Build 5 signature eqs (rep terms 0, 2, 4, 6, 12)
    let mut eq_sig = Vec::with_capacity(5);
    for &r in &[0usize, 2, 4, 6, 12] {
        let tm = &terms[r];
        let mut map: HashMap<(usize, usize, usize), i32> = HashMap::new();
        for a in 0..8 {
            let i0 = tm.var[0][a];
            let s0 = tm.sgn[0][a];
            for b in 0..8 {
                let c = idx_tab[a][b];
                let ts = sgn_tab[a][b];
                let i1 = tm.var[1][b];
                let s1 = tm.sgn[1][b];
                let i2 = tm.var[2][c];
                let s2 = tm.sgn[2][c];
                let mut triple = [i0, i1, i2];
                triple.sort();
                let coef = ts * s0 * s1 * s2;
                *map.entry((triple[0], triple[1], triple[2])).or_insert(0) += coef;
            }
        }
        let mut cts = Vec::new();
        for ((i0, i1, i2), coef) in map {
            if coef != 0 {
                cts.push(CubicTerm { i0, i1, i2, coef: coef as f64 });
            }
        }
        eq_sig.push(cts);
    }

    // Build 15 linear gauge equations
    let mut gauge_rows: Vec<(Vec<(usize, C64)>, C64)> = Vec::with_capacity(15);
    if complex_random_gauge {
        let mut rng = Rng(gauge_seed);
        // 12 generic complex scaling equations (one per U_k, V_k across 6 orbits)
        let blocks: Vec<Vec<usize>> = vec![
            (0..4).collect(),
            (4..8).collect(),
            (12..16).collect(),
            (16..20).collect(),
            (24..28).collect(),
            (28..32).collect(),
            (36..44).collect(),
            (44..52).collect(),
            (60..68).collect(),
            (68..76).collect(),
            (84..92).collect(),
            (92..100).collect(),
        ];
        for blk in &blocks {
            let mut row = Vec::with_capacity(blk.len());
            let mut rhs = C64::ZERO;
            for &idx in blk {
                let c = rng.next_c64();
                rhs += c.scale(x0[idx]);
                row.push((idx, c));
            }
            // Normalize so rhs = 1.0
            let inv = C64::ONE / rhs;
            for (_, c) in &mut row {
                *c = *c * inv;
            }
            gauge_rows.push((row, C64::ONE));
        }
        // 3 generic complex torus-slicing equations on U_0(0..4), V_0(4..8), U_1(12..16)
        // Homogeneous or affine? Use affine (rhs = dot with x0) on separate blocks!
        for blk in [&[0usize, 1, 2, 3][..], &[4, 5, 6, 7][..], &[12, 13, 14, 15][..]] {
            let mut row = Vec::with_capacity(blk.len());
            let mut rhs = C64::ZERO;
            for &idx in blk {
                let c = rng.next_c64();
                rhs += c.scale(x0[idx]);
                row.push((idx, c));
            }
            gauge_rows.push((row, rhs));
        }
    } else {
        // Exact coordinate slice (12 scaling vars = 1 + 3 torus vars = x0[i])
        let fixed_vars = [3usize, 7, 13, 18, 24, 31, 42, 51, 60, 70, 84, 95, 0, 4, 2];
        for &idx in &fixed_vars {
            gauge_rows.push((vec![(idx, C64::ONE)], C64::from_real(x0[idx])));
        }
    }

    SystemData {
        terms,
        eq_brent,
        eq_sig,
        gauge_rows,
        x0,
    }
}

// ---------------------------------------------------------------------------
// System evaluation F(x; s) and Jacobian J(x) (108 x 108 complex)
// ---------------------------------------------------------------------------

fn eval_sig_only(sys: &SystemData, x: &[C64; 108]) -> [C64; 5] {
    let mut out = [C64::ZERO; 5];
    for (k, cts) in sys.eq_sig.iter().enumerate() {
        let mut sum = C64::ZERO;
        for ct in cts {
            sum += (x[ct.i0] * x[ct.i1] * x[ct.i2]).scale(ct.coef);
        }
        out[k] = sum;
    }
    out
}

fn eval_f_and_j(
    sys: &SystemData,
    x: &[C64; 108],
    target_s: &[C64; 5],
    f_out: &mut [C64; 108],
    j_out: &mut [C64; 108 * 108],
) {
    for v in j_out.iter_mut() {
        *v = C64::ZERO;
    }
    // 88 Brent eqs
    for (row, (rhs, cts)) in sys.eq_brent.iter().enumerate() {
        let mut val = C64::from_real(-*rhs);
        let rbase = row * 108;
        for ct in cts {
            let x0 = x[ct.i0];
            let x1 = x[ct.i1];
            let x2 = x[ct.i2];
            let c = ct.coef;
            val += (x0 * x1 * x2).scale(c);
            j_out[rbase + ct.i0] += (x1 * x2).scale(c);
            j_out[rbase + ct.i1] += (x0 * x2).scale(c);
            j_out[rbase + ct.i2] += (x0 * x1).scale(c);
        }
        f_out[row] = val;
    }
    // 5 signature eqs
    for (k, cts) in sys.eq_sig.iter().enumerate() {
        let row = 88 + k;
        let mut val = -target_s[k];
        let rbase = row * 108;
        for ct in cts {
            let x0 = x[ct.i0];
            let x1 = x[ct.i1];
            let x2 = x[ct.i2];
            let c = ct.coef;
            val += (x0 * x1 * x2).scale(c);
            j_out[rbase + ct.i0] += (x1 * x2).scale(c);
            j_out[rbase + ct.i1] += (x0 * x2).scale(c);
            j_out[rbase + ct.i2] += (x0 * x1).scale(c);
        }
        f_out[row] = val;
    }
    // 15 linear gauge eqs
    for (k, (entries, rhs)) in sys.gauge_rows.iter().enumerate() {
        let row = 93 + k;
        let rbase = row * 108;
        let mut val = -*rhs;
        for &(col, c) in entries {
            val += c * x[col];
            j_out[rbase + col] += c;
        }
        f_out[row] = val;
    }
}

// ---------------------------------------------------------------------------
// 108x108 Complex LU solve with partial pivoting (in-place)
// ---------------------------------------------------------------------------

fn solve_lu_108(a: &mut [C64; 108 * 108], b: &mut [C64; 108]) -> bool {
    const N: usize = 108;
    for k in 0..N {
        let mut piv = k;
        let mut best = a[k * N + k].norm_sq();
        for i in (k + 1)..N {
            let v = a[i * N + k].norm_sq();
            if v > best {
                best = v;
                piv = i;
            }
        }
        if best < 1e-34 || !best.is_finite() {
            return false;
        }
        if piv != k {
            for j in k..N {
                a.swap(k * N + j, piv * N + j);
            }
            b.swap(k, piv);
        }
        let inv_akk = C64::ONE / a[k * N + k];
        for i in (k + 1)..N {
            let f = a[i * N + k] * inv_akk;
            if f.norm_sq() == 0.0 {
                continue;
            }
            let ib = i * N;
            let kb = k * N;
            for j in (k + 1)..N {
                let prod = f * a[kb + j];
                a[ib + j] -= prod;
            }
            let pb = f * b[k];
            b[i] -= pb;
        }
    }
    for i in (0..N).rev() {
        let mut sum = b[i];
        let ib = i * N;
        for j in (i + 1)..N {
            sum -= a[ib + j] * b[j];
        }
        b[i] = sum / a[ib + i];
        if !b[i].is_finite() {
            return false;
        }
    }
    true
}

fn vec_inf_norm(v: &[C64; 108]) -> f64 {
    let mut m = 0.0f64;
    for &c in v {
        let a = c.abs();
        if a > m {
            m = a;
        }
    }
    m
}

fn newton_polish(
    sys: &SystemData,
    x: &mut [C64; 108],
    target_s: &[C64; 5],
    max_iter: usize,
    tol: f64,
    f_buf: &mut [C64; 108],
    j_buf: &mut [C64; 108 * 108],
) -> Option<f64> {
    for _ in 0..max_iter {
        eval_f_and_j(sys, x, target_s, f_buf, j_buf);
        let res = vec_inf_norm(f_buf);
        if !res.is_finite() {
            return None;
        }
        if res < tol {
            return Some(res);
        }
        let mut rhs = *f_buf;
        if !solve_lu_108(j_buf, &mut rhs) {
            return None;
        }
        let step = vec_inf_norm(&rhs);
        if !step.is_finite() || step > 1e4 {
            return None;
        }
        for i in 0..108 {
            x[i] -= rhs[i];
        }
        if step < tol && res < tol * 100.0 {
            eval_f_and_j(sys, x, target_s, f_buf, j_buf);
            return Some(vec_inf_norm(f_buf));
        }
    }
    eval_f_and_j(sys, x, target_s, f_buf, j_buf);
    let res = vec_inf_norm(f_buf);
    if res < tol * 100.0 {
        Some(res)
    } else {
        None
    }
}

/// Adaptive RK2 (midpoint) predictor + Newton corrector along segment s_from -> s_to.
fn track_segment(
    sys: &SystemData,
    x_start: &[C64; 108],
    s_from: &[C64; 5],
    s_to: &[C64; 5],
    f_buf: &mut [C64; 108],
    j_buf: &mut [C64; 108 * 108],
) -> Option<[C64; 108]> {
    let mut ds = [C64::ZERO; 5];
    for k in 0..5 {
        ds[k] = s_to[k] - s_from[k];
    }
    let mut x = *x_start;
    let mut t = 0.0f64;
    let mut dt = 0.05f64;
    let mut steps = 0usize;

    while t < 1.0 - 1e-14 {
        steps += 1;
        if steps > 4000 {
            return None;
        }
        if t + dt > 1.0 {
            dt = 1.0 - t;
        }
        let mut s_cur = [C64::ZERO; 5];
        let mut s_mid = [C64::ZERO; 5];
        let mut s_nxt = [C64::ZERO; 5];
        for k in 0..5 {
            s_cur[k] = s_from[k] + ds[k].scale(t);
            s_mid[k] = s_from[k] + ds[k].scale(t + 0.5 * dt);
            s_nxt[k] = s_from[k] + ds[k].scale(t + dt);
        }

        // Tangent dx/dt at (x, t): J(x) * dx/dt = -dF/dt = [0..0, ds_0..ds_4, 0..0]
        eval_f_and_j(sys, &x, &s_cur, f_buf, j_buf);
        let mut k1 = [C64::ZERO; 108];
        for k in 0..5 {
            k1[88 + k] = ds[k];
        }
        if !solve_lu_108(j_buf, &mut k1) {
            dt *= 0.5;
            if dt < 1e-6 {
                return None;
            }
            continue;
        }

        // Midpoint x_mid = x + 0.5 * dt * k1
        let mut x_mid = x;
        for i in 0..108 {
            x_mid[i] += k1[i].scale(0.5 * dt);
        }
        eval_f_and_j(sys, &x_mid, &s_mid, f_buf, j_buf);
        let mut k2 = [C64::ZERO; 108];
        for k in 0..5 {
            k2[88 + k] = ds[k];
        }
        let mut x_pred = x;
        if solve_lu_108(j_buf, &mut k2) {
            for i in 0..108 {
                x_pred[i] += k2[i].scale(dt);
            }
        } else {
            for i in 0..108 {
                x_pred[i] += k1[i].scale(dt);
            }
        }

        // Correct with 3 Newton iterations
        let mut ok = false;
        let mut iters_used = 0usize;
        for it in 0..4 {
            iters_used = it + 1;
            eval_f_and_j(sys, &x_pred, &s_nxt, f_buf, j_buf);
            let res = vec_inf_norm(f_buf);
            if !res.is_finite() || res > 1e3 {
                ok = false;
                break;
            }
            if res < 1e-10 {
                ok = true;
                break;
            }
            let mut rhs = *f_buf;
            if !solve_lu_108(j_buf, &mut rhs) {
                ok = false;
                break;
            }
            let step = vec_inf_norm(&rhs);
            if !step.is_finite() || step > 2.0 {
                ok = false;
                break;
            }
            for i in 0..108 {
                x_pred[i] -= rhs[i];
            }
            if step < 1e-10 {
                ok = true;
                break;
            }
        }

        // Reject if norm exploded
        let xnorm = vec_inf_norm(&x_pred);
        if ok && xnorm < 1e4 {
            x = x_pred;
            t += dt;
            if iters_used <= 2 && dt < 0.2 {
                dt = (dt * 1.4).min(0.2);
            }
        } else {
            dt *= 0.4;
            if dt < 1e-6 {
                return None;
            }
        }
    }

    newton_polish(sys, &mut x, s_to, 8, 1e-12, f_buf, j_buf)?;
    Some(x)
}

// ---------------------------------------------------------------------------
// Spin(8, C) x (C*)^12 x (Z2^3 x S3^3) EXACT orbit-invariant fingerprint!
// ---------------------------------------------------------------------------

fn orbit_invariant_fingerprint(sys: &SystemData, x: &[C64; 108]) -> Vec<C64> {
    // Evaluate all 24 U, V, W vectors
    let mut u = [[C64::ZERO; 8]; 24];
    let mut v = [[C64::ZERO; 8]; 24];
    let mut w = [[C64::ZERO; 8]; 24];
    for (r, tm) in sys.terms.iter().enumerate() {
        for a in 0..8 {
            u[r][a] = x[tm.var[0][a]].scale(tm.sgn[0][a] as f64);
            v[r][a] = x[tm.var[1][a]].scale(tm.sgn[1][a] as f64);
            w[r][a] = x[tm.var[2][a]].scale(tm.sgn[2][a] as f64);
        }
    }

    let dot = |a: &[C64; 8], b: &[C64; 8]| -> C64 {
        let mut s = C64::ZERO;
        for i in 0..8 {
            s += a[i] * b[i];
        }
        s
    };

    let orbits: [&[usize]; 6] = [
        &[0, 1],
        &[2, 3],
        &[4, 5],
        &[6, 7, 8, 9, 10, 11],
        &[12, 13, 14, 15, 16, 17],
        &[18, 19, 20, 21, 22, 23],
    ];

    // Power sums (p=1 and p=2) of normalized squared bilinear cosines across orbit pairs
    // for U, V, W. Completely invariant under Spin(8, C), scalings, and orbit relabelings!
    let mut fp = Vec::with_capacity(6 * 6 * 3);
    for mode in [&u, &v, &w] {
        let mut norms = [C64::ZERO; 24];
        for r in 0..24 {
            norms[r] = dot(&mode[r], &mode[r]);
        }
        for oa in 0..6 {
            for ob in oa..6 {
                let mut sum1 = C64::ZERO;
                let mut sum2 = C64::ZERO;
                for &ra in orbits[oa] {
                    for &rb in orbits[ob] {
                        let d = dot(&mode[ra], &mode[rb]);
                        let q = (d * d) / (norms[ra] * norms[rb]);
                        sum1 += q;
                        sum2 += q * q;
                    }
                }
                fp.push(sum1);
                if oa != ob {
                    fp.push(sum2);
                }
            }
        }
    }
    fp
}

fn fp_dist(a: &[C64], b: &[C64]) -> f64 {
    let mut m = 0.0f64;
    for (x, y) in a.iter().zip(b.iter()) {
        let rel = (*x - *y).abs() / (1.0 + x.abs().max(y.abs()));
        if rel > m {
            m = rel;
        }
    }
    m
}

fn root_dist(a: &[C64; 108], b: &[C64; 108]) -> f64 {
    let mut m = 0.0f64;
    for i in 0..108 {
        let d = (a[i] - b[i]).abs();
        if d > m {
            m = d;
        }
    }
    m
}

// ---------------------------------------------------------------------------
// Mode A: 8-thread monodromy
// ---------------------------------------------------------------------------

fn run_monodromy(cert_path: &str, threads: usize, total_loops: usize, max_roots: usize, radius: f64) {
    let t0 = Instant::now();
    let sys = Arc::new(load_system(cert_path, true, 0x20261202_cafe_babe));

    let mut x0_c = [C64::ZERO; 108];
    for i in 0..108 {
        x0_c[i] = C64::from_real(sys.x0[i]);
    }
    let s0 = eval_sig_only(&sys, &x0_c);
    println!("Start signatures at x0:");
    for k in 0..5 {
        println!("  s[{}] = {:.8}", k, s0[k].re);
    }

    // Polish x0 first
    let mut f_buf = [C64::ZERO; 108];
    let mut j_buf = [C64::ZERO; 108 * 108];
    let res0 = newton_polish(&sys, &mut x0_c, &s0, 10, 1e-13, &mut f_buf, &mut j_buf)
        .expect("Failed to polish x0!");
    println!("Polished x0 residual: {:.3e}", res0);

    // Move to a generic complex basepoint s_base near s0
    let mut rng = Rng(0x1337_5e3d_9999);
    let mut s_base = [C64::ZERO; 5];
    for k in 0..5 {
        s_base[k] = s0[k] + C64::new(0.17 * rng.next_uniform(), 0.23 * rng.next_uniform());
    }
    let x_base = track_segment(&sys, &x0_c, &s0, &s_base, &mut f_buf, &mut j_buf)
        .expect("Failed to track x0 -> s_base!");
    println!("Tracked to generic complex basepoint s_base in {:.3}s", t0.elapsed().as_secs_f64());

    let fp_base = orbit_invariant_fingerprint(&sys, &x_base);
    println!("Invariant fingerprint len: {} (first entry: {:.6} + {:.6}i)", fp_base.len(), fp_base[0].re, fp_base[0].im);

    // Shared root table & orbit cluster table
    struct State {
        roots: Vec<[C64; 108]>,
        root_orbit: Vec<usize>,
        orbit_fps: Vec<Vec<C64>>,
        orbit_counts: Vec<usize>,
    }
    let state = Arc::new(Mutex::new(State {
        roots: vec![x_base],
        root_orbit: vec![0],
        orbit_fps: vec![fp_base],
        orbit_counts: vec![1],
    }));

    let loops_done = Arc::new(AtomicUsize::new(0));
    let loops_ok = Arc::new(AtomicUsize::new(0));
    let loops_fail = Arc::new(AtomicUsize::new(0));
    let last_new_loop = Arc::new(AtomicUsize::new(0));

    println!(
        "Launching {} threads for {} monodromy loops (radius={:.2}, max_roots={})...",
        threads, total_loops, radius, max_roots
    );

    thread::scope(|sc| {
        for tid in 0..threads {
            let sys = Arc::clone(&sys);
            let state = Arc::clone(&state);
            let loops_done = Arc::clone(&loops_done);
            let loops_ok = Arc::clone(&loops_ok);
            let loops_fail = Arc::clone(&loops_fail);
            let last_new_loop = Arc::clone(&last_new_loop);
            sc.spawn(move || {
                let mut trng = Rng(0xabc0_0000_0001u64 ^ ((tid as u64 + 1) * 0x9e3779b97f4a7c15));
                let mut fb = [C64::ZERO; 108];
                let mut jb = [C64::ZERO; 108 * 108];

                loop {
                    let lid = loops_done.fetch_add(1, Ordering::Relaxed);
                    if lid >= total_loops {
                        break;
                    }
                    // Pick a known root uniformly at random
                    let x_start = {
                        let st = state.lock().unwrap();
                        if st.roots.len() >= max_roots {
                            break;
                        }
                        let idx = (trng.next_u64() as usize) % st.roots.len();
                        st.roots[idx]
                    };

                    // Random triangular loop s_base -> s1 -> s2 -> s_base with varying radius
                    let r_scale = radius * (0.4 + 1.6 * trng.next_f64());
                    let mut s1 = [C64::ZERO; 5];
                    let mut s2 = [C64::ZERO; 5];
                    for k in 0..5 {
                        s1[k] = s_base[k] + trng.next_c64().scale(r_scale);
                        s2[k] = s_base[k] + trng.next_c64().scale(r_scale);
                    }

                    let res = track_segment(&sys, &x_start, &s_base, &s1, &mut fb, &mut jb)
                        .and_then(|x1| track_segment(&sys, &x1, &s1, &s2, &mut fb, &mut jb))
                        .and_then(|x2| track_segment(&sys, &x2, &s2, &s_base, &mut fb, &mut jb));

                    match res {
                        None => {
                            loops_fail.fetch_add(1, Ordering::Relaxed);
                        }
                        Some(x_end) => {
                            loops_ok.fetch_add(1, Ordering::Relaxed);
                            let mut st = state.lock().unwrap();
                            let mut found_root = false;
                            for r in &st.roots {
                                if root_dist(r, &x_end) < 1e-6 {
                                    found_root = true;
                                    break;
                                }
                            }
                            if !found_root {
                                let fp = orbit_invariant_fingerprint(&sys, &x_end);
                                let mut orb_id = None;
                                for (oi, ofp) in st.orbit_fps.iter().enumerate() {
                                    if fp_dist(ofp, &fp) < 1e-6 {
                                        orb_id = Some(oi);
                                        break;
                                    }
                                }
                                let oi = match orb_id {
                                    Some(i) => {
                                        st.orbit_counts[i] += 1;
                                        i
                                    }
                                    None => {
                                        let i = st.orbit_fps.len();
                                        st.orbit_fps.push(fp);
                                        st.orbit_counts.push(1);
                                        i
                                    }
                                };
                                st.roots.push(x_end);
                                st.root_orbit.push(oi);
                                last_new_loop.store(lid, Ordering::Relaxed);
                                let nr = st.roots.len();
                                let no = st.orbit_fps.len();
                                if nr <= 30 || nr % 25 == 0 || orb_id.is_none() {
                                    println!(
                                        "[{:6.2}s loop {:5}] NEW root #{:4} (orbit #{:3}, total_orbits={:3}, orb_cnt={}) [ok={} fail={}]",
                                        t0.elapsed().as_secs_f64(),
                                        lid,
                                        nr,
                                        oi,
                                        no,
                                        st.orbit_counts[oi],
                                        loops_ok.load(Ordering::Relaxed),
                                        loops_fail.load(Ordering::Relaxed)
                                    );
                                }
                            }
                        }
                    }

                    if (lid + 1) % 500 == 0 {
                        let st = state.lock().unwrap();
                        println!(
                            "[{:6.2}s progress {:5}/{}] roots={} distinct_orbits={} ok={} fail={} last_new={}",
                            t0.elapsed().as_secs_f64(),
                            lid + 1,
                            total_loops,
                            st.roots.len(),
                            st.orbit_fps.len(),
                            loops_ok.load(Ordering::Relaxed),
                            loops_fail.load(Ordering::Relaxed),
                            last_new_loop.load(Ordering::Relaxed),
                        );
                    }
                }
            });
        }
    });

    let st = state.lock().unwrap();
    println!("\n=== MONODROMY SUMMARY ({:.2}s) ===", t0.elapsed().as_secs_f64());
    println!(
        "Loops attempted: {}, succeeded: {}, failed: {}",
        loops_done.load(Ordering::Relaxed).min(total_loops),
        loops_ok.load(Ordering::Relaxed),
        loops_fail.load(Ordering::Relaxed)
    );
    println!("Total raw roots in fiber Phi_L^-1(s_base): {}", st.roots.len());
    println!("Total DISTINCT true moduli orbits (mod Spin(8) x scales x relabelings): {}", st.orbit_fps.len());
    println!("Last new root found at loop: {}", last_new_loop.load(Ordering::Relaxed));
    let mut counts = st.orbit_counts.clone();
    counts.sort();
    counts.reverse();
    println!(
        "Top orbit multiplicities (gauge copies per orbit): {:?}",
        &counts[..counts.len().min(20)]
    );
}

// ---------------------------------------------------------------------------
// Mode B: Track from x0 to a grid of clean rational signatures (8 threads)
// ---------------------------------------------------------------------------

fn run_targets(cert_path: &str, out_path: &str, threads: usize) {
    let t0 = Instant::now();
    // Use exact coordinate gauge slice so Python mpmath can polish with 100% exact integers!
    let sys = Arc::new(load_system(cert_path, false, 0));
    let mut x0_c = [C64::ZERO; 108];
    for i in 0..108 {
        x0_c[i] = C64::from_real(sys.x0[i]);
    }
    let s0 = eval_sig_only(&sys, &x0_c);
    let mut fb = [C64::ZERO; 108];
    let mut jb = [C64::ZERO; 108 * 108];
    newton_polish(&sys, &mut x0_c, &s0, 10, 1e-13, &mut fb, &mut jb).expect("polish x0 failed");

    // Clean rational signatures (s0, s1, s2, s3, s4) -> s5 = (64 - 2*(s0+s1+s2) - 6*(s3+s4)) / 6
    // Remember x0 has s0 ≈ (-0.022, 0.711, 5.292, 4.944, 0.996 | s5 ≈ 2.733)
    let mut targets: Vec<(String, [f64; 5])> = vec![
        ("dr_target_1_0_1_5_5_1".into(), [0.0, 1.0, 5.0, 5.0, 1.0]),         // s5 = 8/3
        ("dr_target_2_0_1_5h_5_1".into(), [0.0, 1.0, 5.5, 5.0, 1.0]),        // s5 = 5/2
        ("dr_target_3_0_h_5h_5_1".into(), [0.0, 0.5, 5.5, 5.0, 1.0]),        // s5 = 8/3
        ("int_0_1_6_5_1".into(), [0.0, 1.0, 6.0, 5.0, 1.0]),                 // s5 = 7/3
        ("int_0_1_4_5_1".into(), [0.0, 1.0, 4.0, 5.0, 1.0]),                 // s5 = 3  <-- ALL INTEGERS!!
        ("int_0_0_5_5_1".into(), [0.0, 0.0, 5.0, 5.0, 1.0]),                 // s5 = 3  <-- ALL INTEGERS!!
        ("int_0_2_5_5_1".into(), [0.0, 2.0, 5.0, 5.0, 1.0]),                 // s5 = 7/3
        ("int_0_2_6_5_1".into(), [0.0, 2.0, 6.0, 5.0, 1.0]),                 // s5 = 2  <-- ALL INTEGERS!!
        ("int_1_1_6_5_1".into(), [1.0, 1.0, 6.0, 5.0, 1.0]),                 // s5 = 2  <-- ALL INTEGERS!!
        ("int_0_1_5_4_1".into(), [0.0, 1.0, 5.0, 4.0, 1.0]),                 // s5 = 11/3
        ("int_0_1_5_5_2".into(), [0.0, 1.0, 5.0, 5.0, 2.0]),                 // s5 = 5/3
        ("int_0_0_6_5_1".into(), [0.0, 0.0, 6.0, 5.0, 1.0]),                 // s5 = 8/3
        ("int_1_1_4_5_1".into(), [1.0, 1.0, 4.0, 5.0, 1.0]),                 // s5 = 8/3
        ("int_0_1_5_6_1".into(), [0.0, 1.0, 5.0, 6.0, 1.0]),                 // s5 = 5/3
        ("int_0_1_5_4_2".into(), [0.0, 1.0, 5.0, 4.0, 2.0]),                 // s5 = 8/3
        ("int_0_0_4_5_1".into(), [0.0, 0.0, 4.0, 5.0, 1.0]),                 // s5 = 10/3
        ("int_0_2_4_5_1".into(), [0.0, 2.0, 4.0, 5.0, 1.0]),                 // s5 = 8/3
        ("int_1_2_5_5_1".into(), [1.0, 2.0, 5.0, 5.0, 1.0]),                 // s5 = 2  <-- ALL INTEGERS!!
        ("int_0_1_7_5_1".into(), [0.0, 1.0, 7.0, 5.0, 1.0]),                 // s5 = 2  <-- ALL INTEGERS!!
        ("int_0_1_4_4_2".into(), [0.0, 1.0, 4.0, 4.0, 2.0]),                 // s5 = 3  <-- ALL INTEGERS!!
        ("int_0_0_5_4_2".into(), [0.0, 0.0, 5.0, 4.0, 2.0]),                 // s5 = 3  <-- ALL INTEGERS!!
        ("int_0_2_6_4_2".into(), [0.0, 2.0, 6.0, 4.0, 2.0]),                 // s5 = 2  <-- ALL INTEGERS!!
        ("int_2_2_4_4_2".into(), [2.0, 2.0, 4.0, 4.0, 2.0]),                 // s5 = 2  <-- ALL INTEGERS!!
        ("int_0_1_4_5_2".into(), [0.0, 1.0, 4.0, 5.0, 2.0]),                 // s5 = 2  <-- ALL INTEGERS!!
        ("int_0_0_5_5_2".into(), [0.0, 0.0, 5.0, 5.0, 2.0]),                 // s5 = 2  <-- ALL INTEGERS!!
        ("int_0_1_4_6_1".into(), [0.0, 1.0, 4.0, 6.0, 1.0]),                 // s5 = 2  <-- ALL INTEGERS!!
        ("int_0_0_5_6_1".into(), [0.0, 0.0, 5.0, 6.0, 1.0]),                 // s5 = 2  <-- ALL INTEGERS!!
        ("int_0_2_5_4_2".into(), [0.0, 2.0, 5.0, 4.0, 2.0]),                 // s5 = 7/3
        ("int_1_1_5_4_2".into(), [1.0, 1.0, 5.0, 4.0, 2.0]),                 // s5 = 7/3
        ("int_0_1_5_3_2".into(), [0.0, 1.0, 5.0, 3.0, 2.0]),                 // s5 = 11/3
        ("sym_2_2_2_3_3".into(), [2.0, 2.0, 2.0, 3.0, 3.0]),                 // s5 = 8/3
        ("sym_0_2_2_4_3".into(), [0.0, 2.0, 2.0, 4.0, 3.0]),                 // s5 = 7/3
    ];
    // Add symmetric integer grid where s0=s1=s2 or s3=s4=s5!
    for &(s0v, s1v, s2v, s3v, s4v) in &[
        (1.0, 1.0, 1.0, 3.0, 3.0), // s5 = 29/9
        (2.0, 2.0, 2.0, 4.0, 2.0), // s5 = 8/3
        (0.0, 0.0, 2.0, 4.0, 3.0), // s5 = 3
        (0.0, 0.0, 2.0, 5.0, 2.0), // s5 = 3
        (0.0, 1.0, 2.0, 5.0, 2.0), // s5 = 8/3
        (0.0, 2.0, 2.0, 5.0, 2.0), // s5 = 7/3
        (1.0, 1.0, 2.0, 5.0, 2.0), // s5 = 7/3
        (0.0, 0.0, 8.0, 4.0, 2.0), // s5 = 2
        (0.0, 2.0, 6.0, 4.0, 1.0), // s5 = 3
        (0.0, 1.0, 4.0, 4.0, 1.0), // s5 = 4  <-- ALL INTEGERS
        (0.0, 0.0, 5.0, 4.0, 1.0), // s5 = 4  <-- ALL INTEGERS
        (0.0, 1.0, 5.0, 5.0, 0.0), // s5 = 11/3
        (0.0, 1.0, 4.0, 5.0, 0.0), // s5 = 4
        (0.0, 0.0, 5.0, 5.0, 0.0), // s5 = 4
        (0.0, 2.0, 6.0, 5.0, 0.0), // s5 = 3
        (0.0, 1.0, 7.0, 5.0, 0.0), // s5 = 3
    ] {
        targets.push((
            format!("grid_{:.0}_{:.0}_{:.0}_{:.0}_{:.0}", s0v, s1v, s2v, s3v, s4v),
            [s0v, s1v, s2v, s3v, s4v],
        ));
    }

    let next_idx = Arc::new(AtomicUsize::new(0));
    let results: Arc<Mutex<Vec<(String, [f64; 5], f64, [f64; 108], f64)>>> =
        Arc::new(Mutex::new(Vec::new()));
    let targets_arc = Arc::new(targets);

    thread::scope(|sc| {
        for _ in 0..threads {
            let sys = Arc::clone(&sys);
            let next_idx = Arc::clone(&next_idx);
            let results = Arc::clone(&results);
            let targets = Arc::clone(&targets_arc);
            sc.spawn(move || {
                let mut fb = [C64::ZERO; 108];
                let mut jb = [C64::ZERO; 108 * 108];
                loop {
                    let i = next_idx.fetch_add(1, Ordering::Relaxed);
                    if i >= targets.len() {
                        break;
                    }
                    let (ref name, s_arr) = targets[i];
                    let s_tgt = [
                        C64::from_real(s_arr[0]),
                        C64::from_real(s_arr[1]),
                        C64::from_real(s_arr[2]),
                        C64::from_real(s_arr[3]),
                        C64::from_real(s_arr[4]),
                    ];
                    let s5 = (64.0 - 2.0 * (s_arr[0] + s_arr[1] + s_arr[2]) - 6.0 * (s_arr[3] + s_arr[4])) / 6.0;
                    if let Some(x_end) = track_segment(&sys, &x0_c, &s0, &s_tgt, &mut fb, &mut jb) {
                        // Verify real!
                        let max_im = x_end.iter().map(|c| c.im.abs()).fold(0.0f64, f64::max);
                        let max_re = x_end.iter().map(|c| c.re.abs()).fold(0.0f64, f64::max);
                        if max_im < 1e-10 {
                            let mut xr = [0.0f64; 108];
                            for j in 0..108 {
                                xr[j] = x_end[j].re;
                            }
                            println!(
                                "  [REAL HIT] {:24} s5={:6.3} max|x|={:6.2} max|im|={:.1e}",
                                name, s5, max_re, max_im
                            );
                            results.lock().unwrap().push((name.clone(), s_arr, s5, xr, max_re));
                        }
                    }
                }
            });
        }
    });

    let res = results.lock().unwrap();
    println!(
        "\nConverged REAL rational-signature points: {}/{} in {:.2}s",
        res.len(),
        targets_arc.len(),
        t0.elapsed().as_secs_f64()
    );

    // Write compact JSON
    let mut json = String::from("[\n");
    for (idx, (name, s_arr, s5, xr, max_re)) in res.iter().enumerate() {
        json.push_str(&format!(
            "  {{\"name\": \"{}\", \"s\": [{}, {}, {}, {}, {}], \"s5\": {:.12}, \"max_abs\": {:.6}, \"x\": [",
            name, s_arr[0], s_arr[1], s_arr[2], s_arr[3], s_arr[4], s5, max_re
        ));
        for (j, v) in xr.iter().enumerate() {
            if j > 0 {
                json.push_str(", ");
            }
            json.push_str(&format!("{:.17e}", v));
        }
        json.push_str("]}");
        if idx + 1 < res.len() {
            json.push(',');
        }
        json.push('\n');
    }
    json.push_str("]\n");
    fs::write(out_path, json).expect("failed to write json");
    println!("Wrote {} solutions to {}", res.len(), out_path);
}

fn main() {
    let args: Vec<String> = env::args().collect();
    if args.len() < 2 {
        eprintln!("Usage: oct_monodromy <monodromy|targets> --cert <path> [--threads 8] [--loops 2000] [--radius 1.0] [--out <path>]");
        std::process::exit(1);
    }
    let mode = args[1].as_str();
    let mut cert = String::from("runs/20261202T0830Z-octonion-r24-real-cert/results/oct_r24_s3_krawczyk.cert.txt");
    let mut threads = 8usize;
    let mut loops = 2000usize;
    let mut max_roots = 4096usize;
    let mut radius = 1.5f64;
    let mut out = String::from("work/tmp/rational_sig_targets.json");

    let mut i = 2;
    while i < args.len() {
        match args[i].as_str() {
            "--cert" => { i += 1; cert = args[i].clone(); }
            "--threads" => { i += 1; threads = args[i].parse().unwrap(); }
            "--loops" => { i += 1; loops = args[i].parse().unwrap(); }
            "--max-roots" => { i += 1; max_roots = args[i].parse().unwrap(); }
            "--radius" => { i += 1; radius = args[i].parse().unwrap(); }
            "--out" => { i += 1; out = args[i].clone(); }
            other => { eprintln!("Unknown arg: {}", other); std::process::exit(1); }
        }
        i += 1;
    }

    match mode {
        "monodromy" => run_monodromy(&cert, threads, loops, max_roots, radius),
        "targets" => run_targets(&cert, &out, threads),
        _ => {
            eprintln!("Unknown mode: {}", mode);
            std::process::exit(1);
        }
    }
}
