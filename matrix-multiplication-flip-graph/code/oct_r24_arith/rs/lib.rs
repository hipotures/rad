pub mod m89_local;
pub mod m89_monomial;
pub mod m87;
pub mod m89_audit;
pub mod d8_complete;
pub mod engine_a_sieve;
pub mod engine_b_d8;
pub mod engine_b_manifold;
pub mod engine_c_padic;
pub mod grass_conic;
pub mod grass_crack;
pub mod lean_gen;
pub mod moduli;
pub mod phase0_conics;
pub mod phase0_geom;
pub mod screen_harvested;

use num_bigint::BigInt;
use num_integer::Integer;
use num_rational::BigRational;
use num_traits::{One, Signed, Zero};
use std::fmt;
use std::str::FromStr;

// ============================================================================
// Fast exact i128 rational arithmetic (with checked overflow -> Option)
// ============================================================================

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, Hash)]
pub struct Q {
    pub n: i128,
    pub d: i128, // always > 0
}

#[inline]
pub fn gcd128(mut a: i128, mut b: i128) -> i128 {
    a = a.abs();
    b = b.abs();
    while b != 0 {
        let t = a % b;
        a = b;
        b = t;
    }
    a
}

#[inline]
pub fn lcm128(a: i128, b: i128) -> Option<i128> {
    if a == 0 || b == 0 {
        return Some(0);
    }
    let g = gcd128(a, b);
    (a / g).checked_mul(b)
}

impl Q {
    pub const ZERO: Q = Q { n: 0, d: 1 };
    pub const ONE: Q = Q { n: 1, d: 1 };

    #[inline]
    pub fn new(mut n: i128, mut d: i128) -> Option<Q> {
        if d == 0 {
            return None;
        }
        if n == 0 {
            return Some(Q::ZERO);
        }
        if d < 0 {
            n = n.checked_neg()?;
            d = d.checked_neg()?;
        }
        let g = gcd128(n, d);
        Some(Q { n: n / g, d: d / g })
    }

    #[inline]
    pub fn from_i(n: i128) -> Q {
        Q { n, d: 1 }
    }

    pub fn parse(s: &str) -> Option<Q> {
        let s = s.trim();
        if let Some((a, b)) = s.split_once('/') {
            let n = a.trim().parse::<i128>().ok()?;
            let d = b.trim().parse::<i128>().ok()?;
            Q::new(n, d)
        } else {
            let n = s.parse::<i128>().ok()?;
            Some(Q::from_i(n))
        }
    }

    #[inline]
    pub fn add(self, o: Q) -> Option<Q> {
        if self.n == 0 {
            return Some(o);
        }
        if o.n == 0 {
            return Some(self);
        }
        let g = gcd128(self.d, o.d);
        let a = self.n.checked_mul(o.d / g)?;
        let b = o.n.checked_mul(self.d / g)?;
        let num = a.checked_add(b)?;
        let den = (self.d / g).checked_mul(o.d)?;
        Q::new(num, den)
    }

    #[inline]
    pub fn sub(self, o: Q) -> Option<Q> {
        self.add(Q {
            n: o.n.checked_neg()?,
            d: o.d,
        })
    }

    #[inline]
    pub fn mul(self, o: Q) -> Option<Q> {
        if self.n == 0 || o.n == 0 {
            return Some(Q::ZERO);
        }
        let g1 = gcd128(self.n, o.d);
        let g2 = gcd128(o.n, self.d);
        let num = (self.n / g1).checked_mul(o.n / g2)?;
        let den = (self.d / g2).checked_mul(o.d / g1)?;
        Some(Q { n: num, d: den })
    }

    #[inline]
    pub fn div(self, o: Q) -> Option<Q> {
        if o.n == 0 {
            return None;
        }
        if self.n == 0 {
            return Some(Q::ZERO);
        }
        let inv = if o.n > 0 {
            Q { n: o.d, d: o.n }
        } else {
            Q {
                n: o.d.checked_neg()?,
                d: o.n.checked_neg()?,
            }
        };
        self.mul(inv)
    }

    #[inline]
    pub fn neg(self) -> Option<Q> {
        Some(Q {
            n: self.n.checked_neg()?,
            d: self.d,
        })
    }

    #[inline]
    pub fn abs(self) -> Q {
        Q {
            n: self.n.abs(),
            d: self.d,
        }
    }

    pub fn to_big(self) -> BigRational {
        BigRational::new(BigInt::from(self.n), BigInt::from(self.d))
    }
}

impl fmt::Display for Q {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.d == 1 {
            write!(f, "{}", self.n)
        } else {
            write!(f, "{}/{}", self.n, self.d)
        }
    }
}

pub fn isqrt128(n: i128) -> Option<i128> {
    if n < 0 {
        return None;
    }
    if n == 0 {
        return Some(0);
    }
    let mut x = (n as f64).sqrt() as i128;
    if x <= 0 {
        x = 1;
    }
    loop {
        let nx = (x + n / x) / 2;
        if nx >= x {
            break;
        }
        x = nx;
    }
    while (x + 1).checked_mul(x + 1).map_or(false, |v| v <= n) {
        x += 1;
    }
    while x.checked_mul(x).map_or(true, |v| v > n) {
        x -= 1;
    }
    if x * x == n {
        Some(x)
    } else {
        None
    }
}

pub fn prime_factors(mut n: i128) -> Vec<(i128, u32)> {
    n = n.abs();
    let mut res = Vec::new();
    let mut p: i128 = 2;
    while p * p <= n && p <= 1_000_000 {
        if n % p == 0 {
            let mut e = 0;
            while n % p == 0 {
                n /= p;
                e += 1;
            }
            res.push((p, e));
        }
        p += if p == 2 { 1 } else { 2 };
    }
    if n > 1 {
        res.push((n, 1));
    }
    res
}

pub fn format_factors(n: i128) -> String {
    if n <= 1 {
        return "1".to_string();
    }
    prime_factors(n)
        .into_iter()
        .map(|(p, e)| {
            if e == 1 {
                format!("{}", p)
            } else {
                format!("{}^{}", p, e)
            }
        })
        .collect::<Vec<_>>()
        .join(" * ")
}

pub fn ring_rank(primes: &[i128]) -> (usize, i128) {
    match primes {
        [] => (0, 0),
        [2] => (1, 2),
        [3] => (2, 3),
        [2, 3] => (3, 6),
        [2, 5] => (4, 10),
        [2, 3, 5] => (5, 30),
        _ => (6 + primes.len(), *primes.last().unwrap_or(&0)),
    }
}

pub fn ring_name(primes: &[i128]) -> String {
    if primes.is_empty() {
        return "Z".to_string();
    }
    let prod: i128 = primes.iter().product();
    format!("Z[1/{}]", prod)
}

pub fn is_smooth5(mut n: i128) -> bool {
    n = n.abs();
    if n == 0 {
        return false;
    }
    for &p in &[2, 3, 5] {
        while n % p == 0 {
            n /= p;
        }
    }
    n == 1
}

pub fn thread_cpu_sec() -> f64 {
    #[repr(C)]
    struct Timespec {
        tv_sec: i64,
        tv_nsec: i64,
    }
    extern "C" {
        fn clock_gettime(clk_id: i32, tp: *mut Timespec) -> i32;
    }
    const CLOCK_THREAD_CPUTIME_ID: i32 = 3;
    let mut ts = Timespec {
        tv_sec: 0,
        tv_nsec: 0,
    };
    unsafe {
        clock_gettime(CLOCK_THREAD_CPUTIME_ID, &mut ts);
    }
    (ts.tv_sec as f64) + (ts.tv_nsec as f64) * 1e-9
}

// ============================================================================
// Cayley-Dickson octonion multiplication and Spin(8) / M_{e1} operators
// ============================================================================

pub fn cd_conj(x: &[Q]) -> Vec<Q> {
    if x.len() == 1 {
        return vec![x[0]];
    }
    let h = x.len() / 2;
    let mut out = cd_conj(&x[..h]);
    for &v in &x[h..] {
        out.push(v.neg().unwrap());
    }
    out
}

pub fn cd_mul(x: &[Q], y: &[Q]) -> Vec<Q> {
    if x.len() == 1 {
        return vec![x[0].mul(y[0]).unwrap()];
    }
    let h = x.len() / 2;
    let (a, b, c, d) = (&x[..h], &x[h..], &y[..h], &y[h..]);
    let ac = cd_mul(a, c);
    let dsb = cd_mul(&cd_conj(d), b);
    let da = cd_mul(d, a);
    let bcs = cd_mul(b, &cd_conj(c));
    let mut out = Vec::with_capacity(x.len());
    for i in 0..h {
        out.push(ac[i].sub(dsb[i]).unwrap());
    }
    for i in 0..h {
        out.push(da[i].add(bcs[i]).unwrap());
    }
    out
}

pub fn cd_conj_big(x: &[BigRational]) -> Vec<BigRational> {
    if x.len() == 1 {
        return vec![x[0].clone()];
    }
    let h = x.len() / 2;
    let mut out = cd_conj_big(&x[..h]);
    for v in &x[h..] {
        out.push(-v.clone());
    }
    out
}

pub fn cd_mul_big(x: &[BigRational], y: &[BigRational]) -> Vec<BigRational> {
    if x.len() == 1 {
        return vec![&x[0] * &y[0]];
    }
    let h = x.len() / 2;
    let (a, b, c, d) = (&x[..h], &x[h..], &y[..h], &y[h..]);
    let ac = cd_mul_big(a, c);
    let dsb = cd_mul_big(&cd_conj_big(d), b);
    let da = cd_mul_big(d, a);
    let bcs = cd_mul_big(b, &cd_conj_big(c));
    let mut out = Vec::with_capacity(x.len());
    for i in 0..h {
        out.push(&ac[i] - &dsb[i]);
    }
    for i in 0..h {
        out.push(&da[i] + &bcs[i]);
    }
    out
}

pub struct OctCtx {
    pub tf: [[[Q; 8]; 8]; 8],
    pub l1: [[Q; 8]; 8],
    pub r1: [[Q; 8]; 8],
    pub b1: [[Q; 8]; 8],
    pub j4: [[Q; 8]; 8],
}

impl OctCtx {
    pub fn new() -> Self {
        let mut i8 = [[Q::ZERO; 8]; 8];
        for i in 0..8 {
            i8[i][i] = Q::ONE;
        }
        let mut tf = [[[Q::ZERO; 8]; 8]; 8];
        for a in 0..8 {
            for b in 0..8 {
                let prod = cd_mul(&i8[a], &i8[b]);
                for c in 0..8 {
                    tf[a][b][c] = prod[c];
                }
            }
        }
        let e1 = i8[1];
        let mut l1 = [[Q::ZERO; 8]; 8];
        let mut r1 = [[Q::ZERO; 8]; 8];
        let mut b1 = [[Q::ZERO; 8]; 8];
        let mut j4 = [[Q::ZERO; 8]; 8];
        for j in 0..8 {
            let p1 = cd_mul(&e1, &i8[j]);
            let p2 = cd_mul(&i8[j], &e1);
            let p3 = cd_mul(&e1, &p2);
            for i in 0..8 {
                l1[i][j] = p1[i];
                r1[i][j] = p2[i];
                b1[i][j] = p3[i];
            }
            let conj_lo = cd_conj(&i8[j][..4]);
            for i in 0..4 {
                j4[i][j] = i8[j][i + 4].neg().unwrap();
                j4[i + 4][j] = conj_lo[i];
            }
        }
        OctCtx { tf, l1, r1, b1, j4 }
    }
}

// ============================================================================
// Exact Linear Algebra over Q
// ============================================================================

pub fn mv8(m: &[[Q; 8]; 8], v: &[Q; 8]) -> Option<[Q; 8]> {
    let mut out = [Q::ZERO; 8];
    for i in 0..8 {
        let mut s = Q::ZERO;
        for j in 0..8 {
            s = s.add(m[i][j].mul(v[j])?)?;
        }
        out[i] = s;
    }
    Some(out)
}

pub fn rref(mat: &[Vec<Q>]) -> Option<(Vec<Vec<Q>>, Vec<usize>)> {
    let m = mat.len();
    let n = mat[0].len();
    let mut a: Vec<Vec<Q>> = mat.to_vec();
    let mut pivots = Vec::new();
    let mut r = 0;
    for c in 0..n {
        let mut p = None;
        for i in r..m {
            if a[i][c].n != 0 {
                p = Some(i);
                break;
            }
        }
        let p = match p {
            Some(idx) => idx,
            None => continue,
        };
        a.swap(r, p);
        let inv = Q::ONE.div(a[r][c])?;
        for j in c..n {
            a[r][j] = a[r][j].mul(inv)?;
        }
        for i in 0..m {
            if i != r && a[i][c].n != 0 {
                let fac = a[i][c];
                for j in c..n {
                    let sub = fac.mul(a[r][j])?;
                    a[i][j] = a[i][j].sub(sub)?;
                }
            }
        }
        pivots.push(c);
        r += 1;
    }
    Some((a, pivots))
}

pub fn nullspace(mat: &[Vec<Q>]) -> Option<Vec<Vec<Q>>> {
    let n = mat[0].len();
    let (r, pivs) = rref(mat)?;
    let mut is_piv = vec![false; n];
    for &p in &pivs {
        is_piv[p] = true;
    }
    let mut basis = Vec::new();
    for f in 0..n {
        if !is_piv[f] {
            let mut v = vec![Q::ZERO; n];
            v[f] = Q::ONE;
            for (row_idx, &pcol) in pivs.iter().enumerate() {
                v[pcol] = r[row_idx][f].neg()?;
            }
            basis.push(v);
        }
    }
    Some(basis)
}

pub fn solve_exact(a: &[Vec<Q>], y: &[Q]) -> Option<Vec<Q>> {
    let m = a.len();
    let n = a[0].len();
    let mut aug = Vec::with_capacity(m);
    for i in 0..m {
        let mut row = Vec::with_capacity(n + 1);
        row.extend_from_slice(&a[i]);
        row.push(y[i]);
        aug.push(row);
    }
    let (r, pivs) = rref(&aug)?;
    if pivs.contains(&n) {
        return None;
    }
    let mut sol = vec![Q::ZERO; n];
    for (row_idx, &pcol) in pivs.iter().enumerate() {
        sol[pcol] = r[row_idx][n];
    }
    Some(sol)
}

pub fn inv_mat(a: &[Vec<Q>]) -> Option<Vec<Vec<Q>>> {
    let n = a.len();
    let mut aug = Vec::with_capacity(n);
    for i in 0..n {
        let mut row = Vec::with_capacity(2 * n);
        row.extend_from_slice(&a[i]);
        for j in 0..n {
            row.push(if i == j { Q::ONE } else { Q::ZERO });
        }
        aug.push(row);
    }
    let (r, pivs) = rref(&aug)?;
    if pivs.len() != n {
        return None;
    }
    Some(r.into_iter().map(|row| row[n..].to_vec()).collect())
}

pub fn mm(a: &[Vec<Q>], b: &[Vec<Q>]) -> Option<Vec<Vec<Q>>> {
    let m = a.len();
    let k = b.len();
    let n = b[0].len();
    let mut out = vec![vec![Q::ZERO; n]; m];
    for i in 0..m {
        for j in 0..n {
            let mut s = Q::ZERO;
            for p in 0..k {
                s = s.add(a[i][p].mul(b[p][j])?)?;
            }
            out[i][j] = s;
        }
    }
    Some(out)
}

pub fn mt(a: &[Vec<Q>]) -> Vec<Vec<Q>> {
    let m = a.len();
    let n = a[0].len();
    let mut out = vec![vec![Q::ZERO; m]; n];
    for i in 0..m {
        for j in 0..n {
            out[j][i] = a[i][j];
        }
    }
    out
}

pub fn mv_dyn(m: &[Vec<Q>], v: &[Q]) -> Option<Vec<Q>> {
    let mut out = vec![Q::ZERO; m.len()];
    for i in 0..m.len() {
        let mut s = Q::ZERO;
        for j in 0..v.len() {
            s = s.add(m[i][j].mul(v[j])?)?;
        }
        out[i] = s;
    }
    Some(out)
}

pub fn clear_vec8(v: &[Q; 8]) -> Option<([i128; 8], Q)> {
    let mut d: i128 = 1;
    for &x in v {
        d = lcm128(d, x.d)?;
    }
    let mut ints = [0i128; 8];
    let mut g: i128 = 0;
    for i in 0..8 {
        ints[i] = v[i].n.checked_mul(d / v[i].d)?;
        g = gcd128(g, ints[i]);
    }
    if g == 0 {
        return Some((ints, Q::ZERO));
    }
    for i in 0..8 {
        ints[i] /= g;
    }
    Some((ints, Q::new(g, d)?))
}

pub fn egcd128(x: i128, y: i128) -> (i128, i128, i128) {
    if y == 0 {
        return (x, 1, 0);
    }
    let (g, s, t) = egcd128(y, x % y);
    (g, t, s - (x / y) * t)
}

pub fn primitive_2d_lattice_basis(v1: &[Q], v2: &[Q]) -> Option<([i128; 8], [i128; 8])> {
    let (r, pivs) = rref(&[v1.to_vec(), v2.to_vec()])?;
    if pivs.len() != 2 {
        return None;
    }
    let mut b = [[1i128, 0], [0, 1]];
    for j in 0..8 {
        let d = lcm128(r[0][j].d, r[1][j].d)?;
        if d == 1 {
            continue;
        }
        let a = r[0][j].n * (d / r[0][j].d);
        let bv = r[1][j].n * (d / r[1][j].d);
        let c1 = (a
            .checked_mul(b[0][0])?
            .checked_add(bv.checked_mul(b[1][0])?)?)
        .rem_euclid(d);
        let c2 = (a
            .checked_mul(b[0][1])?
            .checked_add(bv.checked_mul(b[1][1])?)?)
        .rem_euclid(d);
        let (g, u, v) = egcd128(c1, c2);
        if g == 0 {
            continue;
        }
        let gm = gcd128(g, d);
        let step = d / gm;
        let (k1a, k2a) = (-c2 / g, c1 / g);
        let (k1b, k2b) = (step.checked_mul(u)?, step.checked_mul(v)?);
        let nb = [
            [
                b[0][0]
                    .checked_mul(k1a)?
                    .checked_add(b[0][1].checked_mul(k2a)?)?,
                b[0][0]
                    .checked_mul(k1b)?
                    .checked_add(b[0][1].checked_mul(k2b)?)?,
            ],
            [
                b[1][0]
                    .checked_mul(k1a)?
                    .checked_add(b[1][1].checked_mul(k2a)?)?,
                b[1][0]
                    .checked_mul(k1b)?
                    .checked_add(b[1][1].checked_mul(k2b)?)?,
            ],
        ];
        b = nb;
    }
    let mut w1 = [0i128; 8];
    let mut w2 = [0i128; 8];
    for j in 0..8 {
        let q1 = Q::from_i(b[0][0])
            .mul(r[0][j])?
            .add(Q::from_i(b[1][0]).mul(r[1][j])?)?;
        let q2 = Q::from_i(b[0][1])
            .mul(r[0][j])?
            .add(Q::from_i(b[1][1]).mul(r[1][j])?)?;
        if q1.d != 1 || q2.d != 1 {
            return None;
        }
        w1[j] = q1.n;
        w2[j] = q2.n;
    }
    let dot = |x: &[i128; 8], y: &[i128; 8]| -> Option<i128> {
        let mut s: i128 = 0;
        for i in 0..8 {
            s = s.checked_add(x[i].checked_mul(y[i])?)?;
        }
        Some(s)
    };
    for _ in 0..200 {
        let d1 = dot(&w1, &w1)?;
        let d2 = dot(&w2, &w2)?;
        if d2 < d1 {
            std::mem::swap(&mut w1, &mut w2);
        }
        let d1 = dot(&w1, &w1)?;
        if d1 == 0 {
            return None;
        }
        let d12 = dot(&w1, &w2)?;
        let mu = ((d12 as f64) / (d1 as f64)).round() as i128;
        if mu == 0 {
            break;
        }
        for i in 0..8 {
            w2[i] = w2[i].checked_sub(mu.checked_mul(w1[i])?)?;
        }
    }
    Some((w1, w2))
}

// ============================================================================
// Scheme representation, formatting, parsing, and BigRational verification
// ============================================================================

#[derive(Clone, Debug)]
pub struct Scheme {
    pub u: Vec<[Q; 8]>,
    pub v: Vec<[Q; 8]>,
    pub w: Vec<[Q; 8]>,
}

#[derive(Clone, Debug)]
pub struct SchemeStats {
    pub rank: usize,
    pub lcm_den: i128,
    pub max_den: i128,
    pub max_uv: i128,
    pub max_dw: i128,
    pub max_abs: i128,
    pub max_num_w: i128,
    pub nnz: usize,
    pub primes: Vec<i128>,
    pub ring_name: String,
    pub rr: (usize, i128),
}

impl Scheme {
    pub fn stats(&self) -> Option<SchemeStats> {
        let mut lcm_den: i128 = 1;
        let mut max_den: i128 = 1;
        let mut max_num_w: i128 = 0;
        for row in &self.w {
            for &x in row {
                lcm_den = lcm128(lcm_den, x.d)?;
                if x.d > max_den {
                    max_den = x.d;
                }
                if x.n.abs() > max_num_w {
                    max_num_w = x.n.abs();
                }
            }
        }
        let mut max_uv: i128 = 0;
        for row in self.u.iter().chain(self.v.iter()) {
            for &x in row {
                if x.d != 1 {
                    return None;
                }
                if x.n.abs() > max_uv {
                    max_uv = x.n.abs();
                }
            }
        }
        let mut max_dw: i128 = 0;
        for row in &self.w {
            for &x in row {
                let dw = x.n.checked_mul(lcm_den / x.d)?.abs();
                if dw > max_dw {
                    max_dw = dw;
                }
            }
        }
        let nnz = self
            .u
            .iter()
            .chain(self.v.iter())
            .chain(self.w.iter())
            .flat_map(|r| r.iter())
            .filter(|x| x.n != 0)
            .count();
        let primes: Vec<i128> = prime_factors(lcm_den).into_iter().map(|(p, _)| p).collect();
        let rr = ring_rank(&primes);
        let rname = ring_name(&primes);
        Some(SchemeStats {
            rank: self.u.len(),
            lcm_den,
            max_den,
            max_uv,
            max_dw,
            max_abs: max_uv.max(max_dw),
            max_num_w,
            nnz,
            primes,
            ring_name: rname,
            rr,
        })
    }

    pub fn format_text(&self, name: &str, source: &str, symmetry: &str) -> String {
        let st = self.stats().expect("valid integer U,V scheme");
        let mut out = String::new();
        out.push_str(&format!("# name={}\n", name));
        out.push_str(&format!("# rank={}\n", st.rank));
        out.push_str(&format!("# field={}\n", st.ring_name));
        out.push_str(&format!("# source={}\n", source));
        out.push_str(&format!("# symmetry={}\n", symmetry));
        out.push_str(&format!(
            "# nnz={} max_uv={} lcm_den={} primes={:?}\n",
            st.nnz, st.max_uv, st.lcm_den, st.primes
        ));
        out.push_str("shape=oct\n");
        let fmt_vec = |v: &[Q; 8]| -> String {
            v.iter()
                .map(|x| format!("{}", x))
                .collect::<Vec<_>>()
                .join(", ")
        };
        for r in 0..self.u.len() {
            out.push_str(&format!(
                "{}: {} | {} | {}\n",
                r,
                fmt_vec(&self.u[r]),
                fmt_vec(&self.v[r]),
                fmt_vec(&self.w[r])
            ));
        }
        out
    }

    pub fn parse_text(content: &str) -> Result<Scheme, String> {
        let mut u = Vec::new();
        let mut v = Vec::new();
        let mut w = Vec::new();
        for line in content.lines() {
            let l = line.trim();
            if l.is_empty() || l.starts_with('#') || l.starts_with("shape=") {
                continue;
            }
            let (_, rest) = l
                .split_once(':')
                .ok_or_else(|| format!("missing colon: {}", l))?;
            let parts: Vec<&str> = rest.split('|').map(|s| s.trim()).collect();
            if parts.len() != 3 {
                return Err(format!("expected 3 pipe-separated vectors: {}", l));
            }
            let parse_v = |s: &str| -> Result<[Q; 8], String> {
                let items: Vec<&str> = s.split(',').map(|x| x.trim()).collect();
                if items.len() != 8 {
                    return Err(format!("expected 8 entries, got {}: {}", items.len(), s));
                }
                let mut arr = [Q::ZERO; 8];
                for i in 0..8 {
                    arr[i] = Q::parse(items[i])
                        .ok_or_else(|| format!("bad rational: {}", items[i]))?;
                }
                Ok(arr)
            };
            u.push(parse_v(parts[0])?);
            v.push(parse_v(parts[1])?);
            w.push(parse_v(parts[2])?);
        }
        Ok(Scheme { u, v, w })
    }
}

pub fn parse_bigrat(s: &str) -> Result<BigRational, String> {
    let s = s.trim();
    if let Some((a, b)) = s.split_once('/') {
        let n = BigInt::from_str(a.trim()).map_err(|e| e.to_string())?;
        let d = BigInt::from_str(b.trim()).map_err(|e| e.to_string())?;
        if d.is_zero() {
            return Err("zero denominator".to_string());
        }
        Ok(BigRational::new(n, d))
    } else {
        let n = BigInt::from_str(s).map_err(|e| e.to_string())?;
        Ok(BigRational::from_integer(n))
    }
}

#[derive(Debug)]
pub struct VerifyReport {
    pub rank: usize,
    pub mismatches: usize,
    pub norm_ok: bool,
    pub nnz: usize,
    pub lcm_den: BigInt,
    pub max_den: BigInt,
    pub max_uv: BigInt,
    pub max_dw: BigInt,
}

pub fn verify_scheme_file_bigrat(content: &str) -> Result<VerifyReport, String> {
    let mut terms: Vec<([BigRational; 8], [BigRational; 8], [BigRational; 8])> = Vec::new();
    for line in content.lines() {
        let l = line.trim();
        if l.is_empty() || l.starts_with('#') || l.starts_with("shape=") {
            continue;
        }
        let (_, rest) = l
            .split_once(':')
            .ok_or_else(|| format!("missing colon: {}", l))?;
        let parts: Vec<&str> = rest.split('|').map(|s| s.trim()).collect();
        if parts.len() != 3 {
            return Err(format!("expected 3 pipe-separated vectors: {}", l));
        }
        let parse_v = |s: &str| -> Result<[BigRational; 8], String> {
            let items: Vec<&str> = s.split(',').map(|x| x.trim()).collect();
            if items.len() != 8 {
                return Err(format!("expected 8 entries: {}", s));
            }
            let mut vec = Vec::with_capacity(8);
            for it in items {
                vec.push(parse_bigrat(it)?);
            }
            Ok(vec.try_into().unwrap())
        };
        terms.push((parse_v(parts[0])?, parse_v(parts[1])?, parse_v(parts[2])?));
    }

    // Build Cayley-Dickson tensor directly over BigRational
    let mut e = Vec::with_capacity(8);
    for i in 0..8 {
        let mut v = vec![BigRational::zero(); 8];
        v[i] = BigRational::one();
        e.push(v);
    }
    let mut t_cd = vec![vec![vec![BigRational::zero(); 8]; 8]; 8];
    for i in 0..8 {
        for j in 0..8 {
            let p = cd_mul_big(&e[i], &e[j]);
            for k in 0..8 {
                t_cd[i][j][k] = p[k].clone();
            }
        }
    }

    let mut mismatches = 0usize;
    for i in 0..8 {
        for j in 0..8 {
            for k in 0..8 {
                let mut s = BigRational::zero();
                for (a, b, c) in &terms {
                    if !a[i].is_zero() && !b[j].is_zero() && !c[k].is_zero() {
                        s += &a[i] * &b[j] * &c[k];
                    }
                }
                if s != t_cd[i][j][k] {
                    mismatches += 1;
                }
            }
        }
    }

    // Norm multiplicativity test on primes
    let x0: Vec<BigRational> = [2, 3, 5, 7, -11, 13, -17, 19]
        .iter()
        .map(|&v| BigRational::from_integer(BigInt::from(v)))
        .collect();
    let y0: Vec<BigRational> = [-23, 29, 31, -37, 41, -43, 47, 53]
        .iter()
        .map(|&v| BigRational::from_integer(BigInt::from(v)))
        .collect();
    let mut z = vec![BigRational::zero(); 8];
    for (a, b, c) in &terms {
        let mut ax = BigRational::zero();
        let mut by = BigRational::zero();
        for i in 0..8 {
            ax += &a[i] * &x0[i];
            by += &b[i] * &y0[i];
        }
        let prod = ax * by;
        for k in 0..8 {
            z[k] += &prod * &c[k];
        }
    }
    let z_cd = cd_mul_big(&x0, &y0);
    let nx: BigRational = x0.iter().map(|v| v * v).sum();
    let ny: BigRational = y0.iter().map(|v| v * v).sum();
    let nz: BigRational = z.iter().map(|v| v * v).sum();
    let norm_ok = z == z_cd && nz == &nx * &ny;

    let mut lcm_den = BigInt::one();
    let mut max_den = BigInt::one();
    let mut max_uv = BigInt::zero();
    let mut nnz = 0usize;
    for (a, b, c) in &terms {
        for v in a.iter().chain(b.iter()) {
            if !v.is_zero() {
                nnz += 1;
            }
            let av = v.numer().abs();
            if av > max_uv {
                max_uv = av;
            }
            lcm_den = lcm_den.lcm(v.denom());
            if v.denom() > &max_den {
                max_den = v.denom().clone();
            }
        }
        for v in c.iter() {
            if !v.is_zero() {
                nnz += 1;
            }
            lcm_den = lcm_den.lcm(v.denom());
            if v.denom() > &max_den {
                max_den = v.denom().clone();
            }
        }
    }
    let mut max_dw = BigInt::zero();
    for (_, _, c) in &terms {
        for v in c.iter() {
            let scaled = (v.numer() * (&lcm_den / v.denom())).abs();
            if scaled > max_dw {
                max_dw = scaled;
            }
        }
    }

    Ok(VerifyReport {
        rank: terms.len(),
        mismatches,
        norm_ok,
        nnz,
        lcm_den,
        max_den,
        max_uv,
        max_dw,
    })
}

// ============================================================================
// M_89 D16(p, q) + D8(t) Exact Construction
// ============================================================================

#[derive(Clone, Debug)]
pub struct M89Build {
    pub scheme: Scheme,
    pub d16_lcm: i128,
    pub l7: (Q, Q),
    pub m6: (Q, Q),
    pub rot_ab: [(i128, i128); 4],
}

pub fn construct_m89(
    ctx: &OctCtx,
    pf: Q,
    qf: Q,
    tf: Q,
    sgn_x: i128,
    search_rot: i128,
    prio_den: bool,
) -> Option<M89Build> {
    if pf.n == 0 || pf == Q::ONE || pf == Q::from_i(-1) {
        return None;
    }
    let rf = pf.add(Q::ONE)?.div(pf.sub(Q::ONE)?)?;
    let sf = pf.mul(qf)?;
    if sf.n == 0 || sf == Q::ONE || sf == Q::from_i(-1) {
        return None;
    }
    let (a, b, c, d) = (Q::ONE, pf, sf, pf.mul(sf)?);
    let (e, f, g, h) = (Q::ONE, sf, rf, rf.mul(sf)?);
    let raw_u: [[Q; 8]; 8] = [
        [c.neg()?, d, b.neg()?, a, b.neg()?, a.neg()?, c, d.neg()?],
        [e, g.neg()?, f.neg()?, h.neg()?, h, f, g.neg()?, e.neg()?],
        [g.neg()?, e, h, f, f, h, e.neg()?, g.neg()?],
        [c, d, b.neg()?, a.neg()?, b, a.neg()?, c, d],
        [a.neg()?, a, c.neg()?, c.neg()?, d.neg()?, d, b.neg()?, b],
        [d.neg()?, Q::ZERO, Q::ZERO, b.neg()?, a.neg()?, Q::ZERO, Q::ZERO, c],
        [b.neg()?, b, d, d, c, c.neg()?, a.neg()?, a],
        [Q::ZERO, c.neg()?, a.neg()?, Q::ZERO, Q::ZERO, b, d, Q::ZERO],
    ];
    let mut u16 = [[Q::ZERO; 8]; 8];
    let mut u16_i = [[0i128; 8]; 8];
    for k in 0..8 {
        let (ci, _) = clear_vec8(&raw_u[k])?;
        u16_i[k] = ci;
        for j in 0..8 {
            u16[k][j] = Q::from_i(ci[j]);
        }
    }
    let signs16 = [-1i128, 1, -1, 1, 1, 1, 1, 1];
    let mut v16 = [[Q::ZERO; 8]; 8];
    let mut v16_i = [[0i128; 8]; 8];
    for k in 0..8 {
        let j4u = mv8(&ctx.j4, &u16[k])?;
        for j in 0..8 {
            v16[k][j] = j4u[j].mul(Q::from_i(signs16[k]))?;
            v16_i[k][j] = v16[k][j].n;
        }
    }

    let mut m_minus = vec![vec![Q::ZERO; 8]; 64];
    let mut m_plus = vec![vec![Q::ZERO; 8]; 64];
    for k in 0..8 {
        let lu = mv8(&ctx.l1, &u16[k])?;
        let rv = mv8(&ctx.r1, &v16[k])?;
        for i in 0..8 {
            for j in 0..8 {
                let p1 = u16[k][i].mul(v16[k][j])?;
                let p2 = lu[i].mul(rv[j])?;
                m_minus[8 * i + j][k] = p1.sub(p2)?;
                m_plus[8 * i + j][k] = p1.add(p2)?;
            }
        }
    }

    let mut w16_cols: Vec<Vec<Q>> = Vec::with_capacity(5);
    for sl in 0..5 {
        let mut rhs = Vec::with_capacity(64);
        for i in 0..8 {
            for j in 0..8 {
                rhs.push(ctx.tf[i][j][sl]);
            }
        }
        let col = solve_exact(if sl < 2 { &m_minus } else { &m_plus }, &rhs)?;
        w16_cols.push(col);
    }
    let w2 = &w16_cols[2];
    let w4 = &w16_cols[4];
    let w7 = [
        w2[0].neg()?,
        w2[1],
        w2[2],
        w2[3].neg()?,
        Q::ZERO,
        Q::ZERO,
        Q::ZERO,
        Q::ZERO,
    ];
    let va = [
        w2[0],
        w2[1].neg()?,
        w2[2],
        w2[3].neg()?,
        Q::ZERO,
        Q::ZERO,
        Q::ZERO,
        Q::ZERO,
    ];
    let vb = [
        Q::ZERO,
        Q::ZERO,
        Q::ZERO,
        Q::ZERO,
        w4[4].neg()?,
        w4[5],
        w4[6],
        w4[7].neg()?,
    ];

    let lin_comb = |m: &[Vec<Q>], w: &[Q]| -> Option<Vec<Q>> {
        let mut out = vec![Q::ZERO; m.len()];
        for r in 0..m.len() {
            let mut s = Q::ZERO;
            for k in 0..w.len() {
                s = s.add(m[r][k].mul(w[k])?)?;
            }
            out[r] = s;
        }
        Some(out)
    };
    let mat_from_vec = |v: &[Q]| -> Vec<Vec<Q>> {
        (0..8).map(|i| v[8 * i..8 * (i + 1)].to_vec()).collect()
    };

    let pa_v = lin_comb(&m_plus, &va)?;
    let pb_v = lin_comb(&m_plus, &vb)?;
    let sp_v: Vec<Q> = (0..64)
        .map(|r| pa_v[r].add(pb_v[r]))
        .collect::<Option<_>>()?;
    let sm_v: Vec<Q> = (0..64)
        .map(|r| pa_v[r].sub(pb_v[r]))
        .collect::<Option<_>>()?;
    let c1 = sp_v.iter().find(|x| x.n != 0)?.abs();
    let c2 = sm_v.iter().find(|x| x.n != 0)?.abs();
    let mut t6_v = Vec::with_capacity(64);
    for i in 0..8 {
        for j in 0..8 {
            t6_v.push(ctx.tf[i][j][6]);
        }
    }

    let wa_p: Vec<Q> = (0..8).map(|k| va[k].add(vb[k])).collect::<Option<_>>()?;
    let wa_m: Vec<Q> = (0..8).map(|k| va[k].sub(vb[k])).collect::<Option<_>>()?;
    let mut chosen: Option<(Vec<Q>, Vec<Q>)> = None;
    for (v_a, c_a, c_b, w_a, w_b) in [
        (&sp_v, c1, c2, &wa_p, &wa_m),
        (&sm_v, c2, c1, &wa_m, &wa_p),
    ] {
        for sgn in [1i128, -1] {
            let fac = Q::from_i(sgn).div(c_a)?;
            let mut diff = Vec::with_capacity(64);
            for r in 0..64 {
                diff.push(t6_v[r].sub(fac.mul(v_a[r])?)?);
            }
            let a6_t = mat_from_vec(&diff);
            let (_, pivs) = rref(&a6_t)?;
            if pivs.len() == 4 {
                let u_a: Vec<Q> = w_a
                    .iter()
                    .map(|&x| x.mul(Q::from_i(sgn))?.div(c_a))
                    .collect::<Option<_>>()?;
                let u_b: Vec<Q> = w_b.iter().map(|&x| x.div(c_b)).collect::<Option<_>>()?;
                chosen = Some((u_a, u_b));
                break;
            }
        }
        if chosen.is_some() {
            break;
        }
    }
    let (wa_unit, wb_unit) = chosen?;
    let two_t = tf.mul(Q::from_i(2))?;
    let t2 = tf.mul(tf)?;
    let xf = Q::from_i(sgn_x).mul(t2.add(Q::ONE)?)?.div(two_t)?;
    let yf = t2.sub(Q::ONE)?.div(two_t)?;
    let w6: Vec<Q> = (0..8)
        .map(|k| xf.mul(wa_unit[k])?.add(yf.mul(wb_unit[k])?))
        .collect::<Option<_>>()?;

    let mw7 = lin_comb(&m_plus, &w7)?;
    let mw6 = lin_comb(&m_plus, &w6)?;
    let mut a7_v = Vec::with_capacity(64);
    let mut a6_v = Vec::with_capacity(64);
    for i in 0..8 {
        for j in 0..8 {
            a7_v.push(ctx.tf[i][j][7].sub(mw7[8 * i + j])?);
            a6_v.push(ctx.tf[i][j][6].sub(mw6[8 * i + j])?);
        }
    }
    let a7 = mat_from_vec(&a7_v);
    let a6 = mat_from_vec(&a6_v);

    let col_row_bases = |a: &[Vec<Q>]| -> Option<(Vec<Vec<Q>>, Vec<Vec<Q>>, Vec<Vec<Q>>)> {
        let (r_rref, pivs) = rref(a)?;
        if pivs.len() != 4 {
            return None;
        }
        let c: Vec<Vec<Q>> = (0..8)
            .map(|i| pivs.iter().map(|&p| a[i][p]).collect())
            .collect();
        let r = mt(&r_rref[..4]);
        let mut y_cols = Vec::with_capacity(8);
        for j in 0..8 {
            let col: Vec<Q> = (0..8).map(|i| a[i][j]).collect();
            y_cols.push(solve_exact(&c, &col)?);
        }
        let y: Vec<Vec<Q>> = (0..4)
            .map(|i| (0..8).map(|j| y_cols[j][i]).collect())
            .collect();
        let mut ac = Vec::with_capacity(4);
        for i in 0..4 {
            ac.push(solve_exact(&r, &y[i])?);
        }
        Some((c, r, ac))
    };

    let (c7, r7, a7c) = col_row_bases(&a7)?;
    let (c6, r6, a6c) = col_row_bases(&a6)?;

    let inv_basis = |c: &[Vec<Q>], r: &[Vec<Q>]| -> Option<(Vec<Vec<Q>>, Vec<Vec<Vec<Q>>>)> {
        let mut lc = vec![vec![Q::ZERO; 4]; 4];
        let mut rc = vec![vec![Q::ZERO; 4]; 4];
        for k in 0..4 {
            let mut cv = [Q::ZERO; 8];
            let mut rv = [Q::ZERO; 8];
            for i in 0..8 {
                cv[i] = c[i][k];
                rv[i] = r[i][k];
            }
            let lcv = mv8(&ctx.l1, &cv)?;
            let rrv = mv8(&ctx.r1, &rv)?;
            let sl = solve_exact(c, &lcv)?;
            let sr = solve_exact(r, &rrv)?;
            for i in 0..4 {
                lc[i][k] = sl[i];
                rc[i][k] = sr[i];
            }
        }
        let mut km = vec![vec![Q::ZERO; 16]; 16];
        for i in 0..4 {
            for j in 0..4 {
                let row = 4 * i + j;
                for ai in 0..4 {
                    for bi in 0..4 {
                        km[row][4 * ai + bi] = lc[i][ai].mul(rc[j][bi])?;
                    }
                }
                km[row][row] = km[row][row].sub(Q::ONE)?;
            }
        }
        let ns = nullspace(&km)?;
        if ns.len() != 8 {
            return None;
        }
        let mut b_cols = Vec::with_capacity(8);
        let mut mats_c = Vec::with_capacity(8);
        let rt = mt(r);
        for v in ns {
            let mc: Vec<Vec<Q>> = (0..4).map(|i| v[4 * i..4 * (i + 1)].to_vec()).collect();
            let x = mm(&mm(c, &mc)?, &rt)?;
            let mut flat = Vec::with_capacity(64);
            for i in 0..8 {
                for j in 0..8 {
                    flat.push(x[i][j]);
                }
            }
            mats_c.push(mc);
            b_cols.push(flat);
        }
        let b_mat: Vec<Vec<Q>> = (0..64)
            .map(|row| (0..8).map(|k| b_cols[k][row]).collect())
            .collect();
        Some((b_mat, mats_c))
    };

    let (b7, m7c) = inv_basis(&c7, &r7)?;
    let (b6, m6c) = inv_basis(&c6, &r6)?;
    let b_all: Vec<Vec<Q>> = (0..64)
        .map(|row| {
            let mut v = Vec::with_capacity(24);
            v.extend_from_slice(&m_plus[row]);
            v.extend_from_slice(&b7[row]);
            v.extend_from_slice(&b6[row]);
            v
        })
        .collect();
    let mut t5_v = Vec::with_capacity(64);
    for i in 0..8 {
        for j in 0..8 {
            t5_v.push(ctx.tf[i][j][5]);
        }
    }
    let sol5 = solve_exact(&b_all, &t5_v)?;
    let (w5, c7_w, c6_w) = (&sol5[..8], &sol5[8..16], &sol5[16..24]);

    let mut x7c = vec![vec![Q::ZERO; 4]; 4];
    let mut x6c = vec![vec![Q::ZERO; 4]; 4];
    for i in 0..4 {
        for j in 0..4 {
            let mut s7 = Q::ZERO;
            let mut s6 = Q::ZERO;
            for k in 0..8 {
                s7 = s7.add(c7_w[k].mul(m7c[k][i][j])?)?;
                s6 = s6.add(c6_w[k].mul(m6c[k][i][j])?)?;
            }
            x7c[i][j] = s7;
            x6c[i][j] = s6;
        }
    }
    let op7 = mm(&x7c, &inv_mat(&a7c)?)?;
    let op6 = mm(&x6c, &inv_mat(&a6c)?)?;

    let quad_eigs = |op: &[Vec<Q>]| -> Option<(Q, Q)> {
        let mut tr = Q::ZERO;
        for i in 0..4 {
            tr = tr.add(op[i][i])?;
        }
        tr = tr.div(Q::from_i(2))?;
        let op2 = mm(op, op)?;
        let prod = op2[0][0].sub(tr.mul(op[0][0])?)?.neg()?;
        let disc = tr.mul(tr)?.sub(prod.mul(Q::from_i(4))?)?;
        let rn = isqrt128(disc.n)?;
        let rd = isqrt128(disc.d)?;
        let sd = Q::new(rn, rd)?;
        let l1 = tr.add(sd)?.div(Q::from_i(2))?;
        let l2 = tr.sub(sd)?.div(Q::from_i(2))?;
        if l1 == l2 {
            return None;
        }
        Some((l1, l2))
    };

    let (l7a, l7b) = quad_eigs(&op7)?;
    let (m6a, m6b) = quad_eigs(&op6)?;

    let get_es = |op: &[Vec<Q>], lam: Q| -> Option<Vec<Vec<Q>>> {
        let mut m = op.to_vec();
        for i in 0..4 {
            m[i][i] = m[i][i].sub(lam)?;
        }
        let ns = nullspace(&m)?;
        if ns.len() != 2 {
            return None;
        }
        Some(ns)
    };

    let e7a = get_es(&op7, l7a)?;
    let e7b = get_es(&op7, l7b)?;
    let e6a = get_es(&op6, m6a)?;
    let e6b = get_es(&op6, m6b)?;

    let extract = |c: &[Vec<Q>],
                   r: &[Vec<Q>],
                   ac: &[Vec<Q>],
                   ea: &[Vec<Q>],
                   eb: &[Vec<Q>]|
     -> Option<([Q; 8], [Q; 8], [Q; 8], [Q; 8])> {
        let (w1a, _) = primitive_2d_lattice_basis(&mv_dyn(c, &ea[0])?, &mv_dyn(c, &ea[1])?)?;
        let (w1b, _) = primitive_2d_lattice_basis(&mv_dyn(c, &eb[0])?, &mv_dyn(c, &eb[1])?)?;
        let mut ua = [Q::ZERO; 8];
        let mut ub = [Q::ZERO; 8];
        for i in 0..8 {
            ua[i] = Q::from_i(w1a[i]);
            ub[i] = Q::from_i(w1b[i]);
        }
        let lua = mv8(&ctx.l1, &ua)?;
        let lub = mv8(&ctx.l1, &ub)?;
        let sua = solve_exact(c, &ua)?;
        let slua = solve_exact(c, &lua)?;
        let sub_ = solve_exact(c, &ub)?;
        let slub = solve_exact(c, &lub)?;
        let s: Vec<Vec<Q>> = (0..4)
            .map(|i| vec![sua[i], slua[i], sub_[i], slub[i]])
            .collect();
        let sinv = inv_mat(&s)?;
        let mut d1 = vec![vec![Q::ZERO; 4]; 4];
        let mut d2 = vec![vec![Q::ZERO; 4]; 4];
        d1[0][0] = Q::ONE;
        d1[1][1] = Q::ONE;
        d2[2][2] = Q::ONE;
        d2[3][3] = Q::ONE;
        let rt = mt(r);
        let ma = mm(&mm(c, &mm(&mm(&mm(&s, &d1)?, &sinv)?, ac)?)?, &rt)?;
        let mb = mm(&mm(c, &mm(&mm(&mm(&s, &d2)?, &sinv)?, ac)?)?, &rt)?;
        let m_ua: Vec<Vec<Q>> = (0..8).map(|i| vec![ua[i], lua[i]]).collect();
        let m_ub: Vec<Vec<Q>> = (0..8).map(|i| vec![ub[i], lub[i]]).collect();
        let mut va = [Q::ZERO; 8];
        let mut vb = [Q::ZERO; 8];
        for j in 0..8 {
            let ca: Vec<Q> = (0..8).map(|i| ma[i][j]).collect();
            let cb: Vec<Q> = (0..8).map(|i| mb[i][j]).collect();
            va[j] = solve_exact(&m_ua, &ca)?[0];
            vb[j] = solve_exact(&m_ub, &cb)?[0];
        }
        Some((ua, va, ub, vb))
    };

    let (u7a, v7a, u7b, v7b) = extract(&c7, &r7, &a7c, &e7a, &e7b)?;
    let (u6a, v6a, u6b, v6b) = extract(&c6, &r6, &a6c, &e6a, &e6b)?;

    let mut w12 = Vec::with_capacity(12);
    let mut d16_lcm: i128 = 1;
    for k in 0..8 {
        let mut row = [Q::ZERO; 8];
        for sl in 0..5 {
            row[sl] = w16_cols[sl][k];
        }
        row[5] = w5[k];
        row[6] = w6[k];
        row[7] = w7[k];
        for &x in &row {
            d16_lcm = lcm128(d16_lcm, x.d)?;
        }
        w12.push(row);
    }

    let mut u12_i: Vec<[i128; 8]> = u16_i.to_vec();
    let mut v12_i: Vec<[i128; 8]> = v16_i.to_vec();
    let mut rot_ab = [(1i128, 0i128); 4];

    let d8_orbits = [
        (
            u7a,
            v7a,
            [Q::ZERO, Q::ZERO, Q::ZERO, Q::ZERO, Q::ZERO, l7a, Q::ZERO, Q::ONE],
        ),
        (
            u7b,
            v7b,
            [Q::ZERO, Q::ZERO, Q::ZERO, Q::ZERO, Q::ZERO, l7b, Q::ZERO, Q::ONE],
        ),
        (
            u6a,
            v6a,
            [Q::ZERO, Q::ZERO, Q::ZERO, Q::ZERO, Q::ZERO, m6a, Q::ONE, Q::ZERO],
        ),
        (
            u6b,
            v6b,
            [Q::ZERO, Q::ZERO, Q::ZERO, Q::ZERO, Q::ZERO, m6b, Q::ONE, Q::ZERO],
        ),
    ];

    for (idx, (ua, va, wb)) in d8_orbits.iter().enumerate() {
        let lua = mv8(&ctx.l1, ua)?;
        let rva = mv8(&ctx.r1, va)?;
        let mut best: Option<(
            ((usize, i128), i128, i128, i128, usize),
            [i128; 8],
            [i128; 8],
            [Q; 8],
            (i128, i128),
        )> = None;
        for ai in -search_rot..=search_rot {
            for bi in -search_rot..=search_rot {
                if (ai == 0 && bi == 0) || gcd128(ai, bi) != 1 {
                    continue;
                }
                let q_a = Q::from_i(ai);
                let q_b = Q::from_i(bi);
                let norm2 = Q::from_i(ai * ai + bi * bi);
                let mut un = [Q::ZERO; 8];
                let mut vn = [Q::ZERO; 8];
                let mut ok = true;
                for i in 0..8 {
                    match (
                        q_a.mul(ua[i])
                            .and_then(|x| q_b.mul(lua[i]).and_then(|y| x.add(y))),
                        q_a.mul(va[i])
                            .and_then(|x| q_b.mul(rva[i]).and_then(|y| x.sub(y)))
                            .and_then(|z| z.div(norm2)),
                    ) {
                        (Some(u_v), Some(v_v)) => {
                            un[i] = u_v;
                            vn[i] = v_v;
                        }
                        _ => {
                            ok = false;
                            break;
                        }
                    }
                }
                if !ok {
                    continue;
                }
                let (ui, su) = match clear_vec8(&un) {
                    Some(v) => v,
                    None => continue,
                };
                let (vi, sv) = match clear_vec8(&vn) {
                    Some(v) => v,
                    None => continue,
                };
                let scale = match su.mul(sv) {
                    Some(v) => v,
                    None => continue,
                };
                let mut wn = [Q::ZERO; 8];
                let mut dl: i128 = 1;
                for i in 0..8 {
                    wn[i] = match wb[i].mul(scale) {
                        Some(v) => v,
                        None => {
                            ok = false;
                            break;
                        }
                    };
                    dl = match lcm128(dl, wn[i].d) {
                        Some(v) => v,
                        None => {
                            ok = false;
                            break;
                        }
                    };
                }
                if !ok {
                    continue;
                }
                let comb_dl = match lcm128(d16_lcm, dl) {
                    Some(v) => v,
                    None => continue,
                };
                let ps: Vec<i128> = prime_factors(comb_dl).into_iter().map(|(p, _)| p).collect();
                let rr = ring_rank(&ps);
                let mx = ui
                    .iter()
                    .chain(vi.iter())
                    .map(|x| x.abs())
                    .max()
                    .unwrap_or(0);
                let nnz_uv = ui.iter().chain(vi.iter()).filter(|&&x| x != 0).count();
                let score = if prio_den {
                    (rr, comb_dl, dl, mx, nnz_uv)
                } else {
                    (rr, mx, comb_dl, dl, nnz_uv)
                };
                if best.as_ref().map_or(true, |b| score < b.0) {
                    best = Some((score, ui, vi, wn, (ai, bi)));
                }
            }
        }
        let (_, ui, vi, wn, ab) = best?;
        u12_i.push(ui);
        v12_i.push(vi);
        w12.push(wn);
        rot_ab[idx] = ab;
    }

    let mut u24 = Vec::with_capacity(24);
    let mut v24 = Vec::with_capacity(24);
    let mut w24 = Vec::with_capacity(24);
    for k in 0..12 {
        let mut uq = [Q::ZERO; 8];
        let mut vq = [Q::ZERO; 8];
        for i in 0..8 {
            uq[i] = Q::from_i(u12_i[k][i]);
            vq[i] = Q::from_i(v12_i[k][i]);
        }
        u24.push(uq);
        v24.push(vq);
        w24.push(w12[k]);
    }
    for k in 0..12 {
        u24.push(mv8(&ctx.l1, &u24[k])?);
        v24.push(mv8(&ctx.r1, &v24[k])?);
        w24.push(mv8(&ctx.b1, &w24[k])?);
    }

    let scheme = Scheme {
        u: u24,
        v: v24,
        w: w24,
    };
    if !verify_scheme_i128(ctx, &scheme) {
        return None;
    }
    Some(M89Build {
        scheme,
        d16_lcm,
        l7: (l7a, l7b),
        m6: (m6a, m6b),
        rot_ab,
    })
}

pub fn verify_scheme_i128(ctx: &OctCtx, scheme: &Scheme) -> bool {
    let st = match scheme.stats() {
        Some(s) => s,
        None => return false,
    };
    let d = st.lcm_den;
    let r_len = scheme.u.len();
    let mut ui = vec![[0i128; 8]; r_len];
    let mut vi = vec![[0i128; 8]; r_len];
    let mut wi = vec![[0i128; 8]; r_len];
    for r in 0..r_len {
        for i in 0..8 {
            ui[r][i] = scheme.u[r][i].n;
            vi[r][i] = scheme.v[r][i].n;
            wi[r][i] = match scheme.w[r][i].n.checked_mul(d / scheme.w[r][i].d) {
                Some(v) => v,
                None => return false,
            };
        }
    }
    for a in 0..8 {
        for b in 0..8 {
            for c in 0..8 {
                let mut s: i128 = 0;
                for r in 0..r_len {
                    let prod = match ui[r][a]
                        .checked_mul(vi[r][b])
                        .and_then(|x| x.checked_mul(wi[r][c]))
                    {
                        Some(v) => v,
                        None => return false,
                    };
                    s = match s.checked_add(prod) {
                        Some(v) => v,
                        None => return false,
                    };
                }
                let want = match ctx.tf[a][b][c].n.checked_mul(d) {
                    Some(v) => v,
                    None => return false,
                };
                if s != want {
                    return false;
                }
            }
        }
    }
    true
}

// ============================================================================
// Step 2b: Exact per-term diagonal valuation balancing (keeps D fixed,
// minimizes max(|U|, |V|, |D*W|))
// ============================================================================

fn divisors(n: i128) -> Vec<i128> {
    let mut divs = vec![1i128];
    for (p, e) in prime_factors(n) {
        let len = divs.len();
        let mut pe = 1i128;
        for _ in 0..e {
            pe *= p;
            for i in 0..len {
                divs.push(divs[i] * pe);
            }
        }
    }
    divs.sort();
    divs
}

/// Balances each term (u_r, v_r, D*w_r) by factoring g_r = gcd(D * w_r) into a * b * c = g_r
/// and transforming (u_r, v_r, w_r) -> (a * u_r, b * v_r, w_r / (a * b)).
/// Keeps lcm_den(W) <= D (exact same denominator ring & D), while minimizing max(|U|, |V|, |D*W|).
pub fn balance_diagonal_gauge(scheme: &Scheme) -> Scheme {
    let st = scheme.stats().expect("valid scheme");
    let d = st.lcm_den;
    let mut out = scheme.clone();
    for r in 0..out.u.len() {
        // First reduce u_r, v_r to primitive integer vectors, absorbing into w_r
        let (up, su) = clear_vec8(&out.u[r]).unwrap();
        let (vp, sv) = clear_vec8(&out.v[r]).unwrap();
        let scale_uv = su.mul(sv).unwrap();
        let mut wr = [Q::ZERO; 8];
        let mut dwr = [0i128; 8];
        let mut gw: i128 = 0;
        for i in 0..8 {
            wr[i] = out.w[r][i].mul(scale_uv).unwrap();
            // Check if d is still divisible by wr[i].d; if not, keep original
            if d % wr[i].d != 0 {
                gw = 0;
                break;
            }
            dwr[i] = wr[i].n * (d / wr[i].d);
            gw = gcd128(gw, dwr[i]);
        }
        if gw <= 1 {
            continue;
        }
        let max_u = up.iter().map(|x| x.abs()).max().unwrap_or(1).max(1);
        let max_v = vp.iter().map(|x| x.abs()).max().unwrap_or(1).max(1);
        let max_dw = dwr.iter().map(|x| x.abs()).max().unwrap_or(1).max(1);

        let divs = divisors(gw);
        let mut best_score = (max_u.max(max_v).max(max_dw), max_u.max(max_v), max_dw);
        let mut best_ab = (1i128, 1i128);
        for &a in &divs {
            let rem = gw / a;
            for &b in &divisors(rem) {
                let ab = a * b;
                let mu = max_u * a;
                let mv = max_v * b;
                let mw = max_dw / ab;
                let sc = (mu.max(mv).max(mw), mu.max(mv), mw);
                if sc < best_score {
                    best_score = sc;
                    best_ab = (a, b);
                }
            }
        }
        let (a, b) = best_ab;
        let ab_q = Q::from_i(a * b);
        for i in 0..8 {
            out.u[r][i] = Q::from_i(up[i] * a);
            out.v[r][i] = Q::from_i(vp[i] * b);
            out.w[r][i] = wr[i].div(ab_q).unwrap();
        }
    }
    out
}
