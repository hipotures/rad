//! Pure-Rust multi-precision fixed-point arithmetic (~154 decimal digits,
//! 512 fractional bits, 128 integer bits, zero heap allocation) + high-precision
//! Gaussian elimination + LLL/PSLQ minimal polynomial finder.

use std::cmp::Ordering;
use std::fmt;
use std::ops::{Add, AddAssign, Div, Mul, Neg, Sub, SubAssign};

pub const LIMBS: usize = 10; // 640 bits total
pub const FRAC_LIMBS: usize = 8; // 512 fractional bits (~154.1 decimal digits)

/// Signed fixed-point number: value = (-1)^neg * (mag / 2^512).
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Fp {
    pub neg: bool,
    pub mag: [u64; LIMBS],
}

impl Fp {
    pub const ZERO: Fp = Fp {
        neg: false,
        mag: [0; LIMBS],
    };

    pub const ONE: Fp = Fp {
        neg: false,
        mag: [0, 0, 0, 0, 0, 0, 0, 0, 1, 0],
    };

    #[inline]
    pub fn is_zero(&self) -> bool {
        self.mag.iter().all(|&x| x == 0)
    }

    #[inline]
    pub fn abs(mut self) -> Self {
        self.neg = false;
        self
    }

    pub fn from_i64(v: i64) -> Self {
        if v == 0 {
            return Self::ZERO;
        }
        let neg = v < 0;
        let av = v.unsigned_abs();
        let mut mag = [0u64; LIMBS];
        mag[FRAC_LIMBS] = av;
        Fp { neg, mag }
    }

    pub fn from_i128(v: i128) -> Self {
        if v == 0 {
            return Self::ZERO;
        }
        let neg = v < 0;
        let av = v.unsigned_abs();
        let mut mag = [0u64; LIMBS];
        mag[FRAC_LIMBS] = av as u64;
        mag[FRAC_LIMBS + 1] = (av >> 64) as u64;
        Fp { neg, mag }
    }

    pub fn from_f64(x: f64) -> Self {
        assert!(x.is_finite(), "Fp::from_f64 non-finite");
        if x == 0.0 {
            return Self::ZERO;
        }
        let bits = x.to_bits();
        let neg = (bits >> 63) != 0;
        let exp_raw = ((bits >> 52) & 0x7ff) as i32;
        let frac = bits & ((1u64 << 52) - 1);
        let (mant, exp) = if exp_raw == 0 {
            (frac, 1 - 1023 - 52)
        } else {
            (frac | (1u64 << 52), exp_raw - 1023 - 52)
        };
        // Value = mant * 2^exp. In fixed-point units (2^-512), shift = exp + 512.
        let shift = exp + (FRAC_LIMBS as i32) * 64;
        let mut mag = [0u64; LIMBS];
        if shift >= 0 {
            let s = shift as usize;
            let limb = s / 64;
            let bit = s % 64;
            if limb < LIMBS {
                mag[limb] |= mant << bit;
            }
            if bit > 0 && limb + 1 < LIMBS {
                mag[limb + 1] |= mant >> (64 - bit);
            }
        } else {
            let r = (-shift) as usize;
            if r < 64 {
                mag[0] = mant >> r;
            }
        }
        let mut out = Fp { neg, mag };
        if out.is_zero() {
            out.neg = false;
        }
        out
    }

    pub fn to_f64(self) -> f64 {
        if self.is_zero() {
            return 0.0;
        }
        // Find highest non-zero limb
        let mut top = LIMBS - 1;
        while top > 0 && self.mag[top] == 0 {
            top -= 1;
        }
        let lz = self.mag[top].leading_zeros() as i32;
        let bit_pos = (top as i32) * 64 + (63 - lz);
        let exp = bit_pos - (FRAC_LIMBS as i32) * 64;
        // Extract top 64 bits
        let shift_hi = lz as u32;
        let mut top64 = self.mag[top] << shift_hi;
        if top > 0 && shift_hi > 0 {
            top64 |= self.mag[top - 1] >> (64 - shift_hi);
        }
        let val = (top64 as f64) * 2.0f64.powi(exp - 63);
        if self.neg { -val } else { val }
    }

    /// Round to nearest i128 (panics if out of range).
    pub fn round_i128(self) -> i128 {
        let half = Fp {
            neg: false,
            mag: [0, 0, 0, 0, 0, 0, 0, 1u64 << 63, 0, 0],
        };
        let shifted = self.abs() + half;
        let lo = shifted.mag[FRAC_LIMBS] as u128;
        let hi = shifted.mag[FRAC_LIMBS + 1] as u128;
        let u = lo | (hi << 64);
        let s = u as i128;
        if self.neg { -s } else { s }
    }

    /// Shift left by `bits` (positive) or right by `-bits` (negative).
    pub fn shl(self, bits: i32) -> Self {
        if self.is_zero() || bits == 0 {
            return self;
        }
        let mut mag = [0u64; LIMBS];
        if bits > 0 {
            let b = bits as usize;
            let lw = b / 64;
            let sb = b % 64;
            for i in 0..LIMBS {
                if i + lw < LIMBS {
                    mag[i + lw] |= self.mag[i] << sb;
                }
                if sb > 0 && i + lw + 1 < LIMBS {
                    mag[i + lw + 1] |= self.mag[i] >> (64 - sb);
                }
            }
        } else {
            let b = (-bits) as usize;
            let lw = b / 64;
            let sb = b % 64;
            for i in lw..LIMBS {
                mag[i - lw] |= self.mag[i] >> sb;
                if sb > 0 && i + 1 < LIMBS {
                    mag[i - lw] |= self.mag[i + 1] << (64 - sb);
                }
            }
        }
        let mut out = Fp { neg: self.neg, mag };
        if out.is_zero() {
            out.neg = false;
        }
        out
    }

    /// Decimal string with `digits` fractional digits.
    pub fn to_dec_string(self, digits: usize) -> String {
        if self.is_zero() {
            return format!("0.{}", "0".repeat(digits.min(8)));
        }
        let mut s = String::new();
        if self.neg {
            s.push('-');
        }
        // Integer part (up to 128 bits)
        let int_u128 = (self.mag[FRAC_LIMBS] as u128) | ((self.mag[FRAC_LIMBS + 1] as u128) << 64);
        s.push_str(&int_u128.to_string());
        s.push('.');
        let mut frac = [0u64; FRAC_LIMBS];
        frac.copy_from_slice(&self.mag[..FRAC_LIMBS]);
        for _ in 0..digits {
            let mut carry: u128 = 0;
            for i in 0..FRAC_LIMBS {
                let prod = (frac[i] as u128) * 10 + carry;
                frac[i] = prod as u64;
                carry = prod >> 64;
            }
            s.push((b'0' + (carry as u8)) as char);
        }
        s
    }

    /// Approximate log10(|self|), or -999.0 if zero.
    pub fn log10_abs(self) -> f64 {
        if self.is_zero() {
            return -999.0;
        }
        let mut top = LIMBS - 1;
        while top > 0 && self.mag[top] == 0 {
            top -= 1;
        }
        let lz = self.mag[top].leading_zeros() as i32;
        let bit_pos = (top as i32) * 64 + (63 - lz);
        let exp = bit_pos - (FRAC_LIMBS as i32) * 64;
        let shift_hi = lz as u32;
        let mut top64 = self.mag[top] << shift_hi;
        if top > 0 && shift_hi > 0 {
            top64 |= self.mag[top - 1] >> (64 - shift_hi);
        }
        let mant = (top64 as f64) / (2.0f64.powi(63)); // in [1, 2)
        ((exp as f64) + mant.log2()) * std::f64::consts::LOG10_2
    }

    /// Multiplicative inverse 1/self via Newton-Raphson initialized from f64.
    pub fn recip(self) -> Self {
        assert!(!self.is_zero(), "Fp::recip division by zero");
        let neg = self.neg;
        let a = self.abs();
        // Normalize a into [0.5, 1.0) so f64 init never overflows/underflows
        let mut top = LIMBS - 1;
        while top > 0 && a.mag[top] == 0 {
            top -= 1;
        }
        let lz = a.mag[top].leading_zeros() as i32;
        let bit_pos = (top as i32) * 64 + (63 - lz);
        let exp = bit_pos - (FRAC_LIMBS as i32) * 64; // a in [2^exp, 2^{exp+1})
        let a_norm = a.shl(-(exp + 1)); // in [0.5, 1.0)
        let mut y = Fp::from_f64(1.0 / a_norm.to_f64());
        let two = Fp::from_i64(2);
        for _ in 0..5 {
            let ay = a_norm * y;
            y = y * (two - ay);
        }
        let mut out = y.shl(-(exp + 1));
        out.neg = neg;
        out
    }

    pub fn sqrt(self) -> Self {
        assert!(!self.neg, "Fp::sqrt of negative number");
        if self.is_zero() {
            return Self::ZERO;
        }
        let mut top = LIMBS - 1;
        while top > 0 && self.mag[top] == 0 {
            top -= 1;
        }
        let lz = self.mag[top].leading_zeros() as i32;
        let bit_pos = (top as i32) * 64 + (63 - lz);
        let exp = bit_pos - (FRAC_LIMBS as i32) * 64;
        // Shift by even integer 2k so a_norm in [0.5, 2.0)
        let k = exp.div_euclid(2);
        let a_norm = self.shl(-2 * k);
        let mut y = Fp::from_f64(1.0 / a_norm.to_f64().sqrt()); // inv sqrt
        let three = Fp::from_i64(3);
        for _ in 0..5 {
            let yy = y * y;
            y = (y * (three - a_norm * yy)).shl(-1);
        }
        (a_norm * y).shl(k)
    }

    /// Integer power self^e (e >= 0).
    pub fn powi(self, mut e: u32) -> Self {
        let mut base = self;
        let mut acc = Fp::ONE;
        while e > 0 {
            if e & 1 == 1 {
                acc = acc * base;
            }
            e >>= 1;
            if e > 0 {
                base = base * base;
            }
        }
        acc
    }
}

fn cmp_mag(a: &[u64; LIMBS], b: &[u64; LIMBS]) -> Ordering {
    for i in (0..LIMBS).rev() {
        if a[i] != b[i] {
            return a[i].cmp(&b[i]);
        }
    }
    Ordering::Equal
}

fn add_mag(a: &[u64; LIMBS], b: &[u64; LIMBS]) -> [u64; LIMBS] {
    let mut out = [0u64; LIMBS];
    let mut carry = 0u128;
    for i in 0..LIMBS {
        let s = (a[i] as u128) + (b[i] as u128) + carry;
        out[i] = s as u64;
        carry = s >> 64;
    }
    out
}

fn sub_mag(a: &[u64; LIMBS], b: &[u64; LIMBS]) -> [u64; LIMBS] {
    // Assumes a >= b
    let mut out = [0u64; LIMBS];
    let mut borrow = 0i128;
    for i in 0..LIMBS {
        let d = (a[i] as i128) - (b[i] as i128) - borrow;
        if d < 0 {
            out[i] = (d + (1i128 << 64)) as u64;
            borrow = 1;
        } else {
            out[i] = d as u64;
            borrow = 0;
        }
    }
    out
}

impl Ord for Fp {
    fn cmp(&self, other: &Self) -> Ordering {
        if self.is_zero() && other.is_zero() {
            return Ordering::Equal;
        }
        match (self.neg, other.neg) {
            (true, false) => Ordering::Less,
            (false, true) => Ordering::Greater,
            (false, false) => cmp_mag(&self.mag, &other.mag),
            (true, true) => cmp_mag(&other.mag, &self.mag),
        }
    }
}

impl PartialOrd for Fp {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Neg for Fp {
    type Output = Fp;
    fn neg(mut self) -> Fp {
        if !self.is_zero() {
            self.neg = !self.neg;
        }
        self
    }
}

impl Add for Fp {
    type Output = Fp;
    fn add(self, rhs: Fp) -> Fp {
        if self.neg == rhs.neg {
            let mag = add_mag(&self.mag, &rhs.mag);
            let neg = if mag.iter().all(|&x| x == 0) { false } else { self.neg };
            Fp { neg, mag }
        } else {
            match cmp_mag(&self.mag, &rhs.mag) {
                Ordering::Equal => Fp::ZERO,
                Ordering::Greater => Fp {
                    neg: self.neg,
                    mag: sub_mag(&self.mag, &rhs.mag),
                },
                Ordering::Less => Fp {
                    neg: rhs.neg,
                    mag: sub_mag(&rhs.mag, &self.mag),
                },
            }
        }
    }
}

impl AddAssign for Fp {
    fn add_assign(&mut self, rhs: Fp) {
        *self = *self + rhs;
    }
}

impl Sub for Fp {
    type Output = Fp;
    fn sub(self, rhs: Fp) -> Fp {
        self + (-rhs)
    }
}

impl SubAssign for Fp {
    fn sub_assign(&mut self, rhs: Fp) {
        *self = *self - rhs;
    }
}

impl Mul for Fp {
    type Output = Fp;
    fn mul(self, rhs: Fp) -> Fp {
        if self.is_zero() || rhs.is_zero() {
            return Fp::ZERO;
        }
        let mut prod = [0u64; 2 * LIMBS];
        for i in 0..LIMBS {
            let ai = self.mag[i] as u128;
            if ai == 0 {
                continue;
            }
            let mut carry = 0u128;
            for j in 0..LIMBS {
                let cur = (prod[i + j] as u128) + ai * (rhs.mag[j] as u128) + carry;
                prod[i + j] = cur as u64;
                carry = cur >> 64;
            }
            prod[i + LIMBS] = (prod[i + LIMBS] as u128 + carry) as u64;
        }
        let mut mag = [0u64; LIMBS];
        mag.copy_from_slice(&prod[FRAC_LIMBS..FRAC_LIMBS + LIMBS]);
        // Round to nearest
        if (prod[FRAC_LIMBS - 1] >> 63) != 0 {
            let mut c = 1u64;
            for m in &mut mag {
                let (v, ov) = m.overflowing_add(c);
                *m = v;
                c = if ov { 1 } else { 0 };
                if c == 0 {
                    break;
                }
            }
        }
        let mut out = Fp {
            neg: self.neg ^ rhs.neg,
            mag,
        };
        if out.is_zero() {
            out.neg = false;
        }
        out
    }
}

impl Div for Fp {
    type Output = Fp;
    fn div(self, rhs: Fp) -> Fp {
        assert!(!rhs.is_zero(), "Fp::div division by zero");
        if self.is_zero() {
            return Fp::ZERO;
        }
        let neg = self.neg ^ rhs.neg;
        let a = self.abs();
        let b = rhs.abs();
        let mut top = LIMBS - 1;
        while top > 0 && b.mag[top] == 0 {
            top -= 1;
        }
        let lz = b.mag[top].leading_zeros() as i32;
        let bit_pos = (top as i32) * 64 + (63 - lz);
        let exp_b = bit_pos - (FRAC_LIMBS as i32) * 64;
        // Shift both a and b by -(exp_b + 1) so b_norm in [0.5, 1.0) and b_norm.recip() in (1.0, 2.0]
        let shift = -(exp_b + 1);
        let b_norm = b.shl(shift);
        let a_norm = a.shl(shift);
        let mut y = Fp::from_f64(1.0 / b_norm.to_f64());
        let two = Fp::from_i64(2);
        for _ in 0..5 {
            let by = b_norm * y;
            y = y * (two - by);
        }
        let mut out = a_norm * y;
        out.neg = if out.is_zero() { false } else { neg };
        out
    }
}

impl fmt::Debug for Fp {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.to_dec_string(24))
    }
}

/// Solve dense square linear system A * x = b in Fp via partial-pivoted Gaussian elimination.
pub fn solve_linear_fp(mut a: Vec<Vec<Fp>>, mut b: Vec<Fp>) -> Option<Vec<Fp>> {
    let n = b.len();
    for k in 0..n {
        let mut piv = k;
        let mut best = a[k][k].abs();
        for i in (k + 1)..n {
            let v = a[i][k].abs();
            if v > best {
                best = v;
                piv = i;
            }
        }
        if best.is_zero() {
            return None;
        }
        if piv != k {
            a.swap(k, piv);
            b.swap(k, piv);
        }
        let inv = a[k][k].recip();
        for i in (k + 1)..n {
            let f = a[i][k] * inv;
            if f.is_zero() {
                continue;
            }
            a[i][k] = Fp::ZERO;
            for j in (k + 1)..n {
                let v = a[k][j];
                a[i][j] -= f * v;
            }
            let bk = b[k];
            b[i] -= f * bk;
        }
    }
    let mut x = vec![Fp::ZERO; n];
    for i in (0..n).rev() {
        let mut s = b[i];
        for j in (i + 1)..n {
            s -= a[i][j] * x[j];
        }
        x[i] = s / a[i][i];
    }
    Some(x)
}

/// True Ferguson-Bailey PSLQ integer relation finder in 154-digit `Fp`.
/// Finds a non-trivial integer vector `c` (`sum c_i * vals[i] ≈ 0`) with
/// `max |c_i| <= max_coeff` and relative residual `< 10^{-80}`.
pub fn find_integer_relation_lll(
    vals: &[Fp],
    _scale_bits: i32,
    max_coeff: i128,
) -> Option<(Vec<i128>, f64)> {
    let n = vals.len();
    if n < 2 {
        return None;
    }
    // Normalize x so ||x||_2 = 1
    let mut s_sq = vec![Fp::ZERO; n];
    let mut acc = Fp::ZERO;
    for k in (0..n).rev() {
        acc += vals[k] * vals[k];
        s_sq[k] = acc;
    }
    if s_sq[0].is_zero() {
        return None;
    }
    let norm_x = s_sq[0].sqrt();
    let x: Vec<Fp> = vals.iter().map(|&v| v / norm_x).collect();

    // Partial tail norms s[k] = sqrt(sum_{j=k}^{n-1} x[j]^2)
    let mut s = vec![Fp::ZERO; n];
    let mut acc2 = Fp::ZERO;
    for k in (0..n).rev() {
        acc2 += x[k] * x[k];
        s[k] = acc2.sqrt();
    }
    for k in 0..n {
        if s[k].is_zero() {
            // One of the trailing entries is zero -> trivial relation
            let mut c = vec![0i128; n];
            c[k] = 1;
            return Some((c, -999.0));
        }
    }

    // Initialize y = x, H (n x (n-1) lower trapezoidal), A = I, B = I
    let mut y = x.clone();
    let mut h = vec![vec![Fp::ZERO; n - 1]; n];
    for i in 0..n {
        if i < n - 1 {
            h[i][i] = s[i + 1] / s[i];
        }
        for j in 0..i.min(n - 1) {
            h[i][j] = -(y[i] * y[j]) / (s[j] * s[j + 1]);
        }
    }
    // B tracks the integer relation candidates in its columns (stored as B[row][col])
    let mut b_mat: Vec<Vec<i128>> = vec![vec![0; n]; n];
    for i in 0..n {
        b_mat[i][i] = 1;
    }

    let gamma = (Fp::from_i64(4) / Fp::from_i64(3)).sqrt(); // sqrt(4/3) > 2/sqrt(3)
    let mut gamma_pows = vec![Fp::ONE; n];
    for i in 1..n {
        gamma_pows[i] = gamma_pows[i - 1] * gamma;
    }

    // Initial Hermite reduction of H
    for i in 1..n {
        for j in (0..i.min(n - 1)).rev() {
            if h[j][j].is_zero() {
                continue;
            }
            let t_fp = h[i][j] / h[j][j];
            let t = t_fp.round_i128();
            if t != 0 {
                let tf = Fp::from_i128(t);
                let yi = y[i];
                y[j] += tf * yi;
                for k in 0..=j {
                    let hjk = h[j][k];
                    h[i][k] -= tf * hjk;
                }
                for k in 0..n {
                    b_mat[k][j] = b_mat[k][j].saturating_add(t.saturating_mul(b_mat[k][i]));
                }
            }
        }
    }

    let check_cols = |b_mat: &[Vec<i128>]| -> Option<(Vec<i128>, f64)> {
        let mut best: Option<(Vec<i128>, f64)> = None;
        for col in 0..n {
            let mut max_c = 0i128;
            let mut sum = Fp::ZERO;
            for r in 0..n {
                let c = b_mat[r][col];
                max_c = max_c.max(c.abs());
                if c != 0 {
                    sum += Fp::from_i128(c) * x[r];
                }
            }
            if max_c == 0 || max_c > max_coeff {
                continue;
            }
            let log_r = sum.log10_abs();
            let pigeonhole = (n as f64) * (max_c as f64).max(1.0).log10();
            if log_r < -120.0 && (-log_r) > pigeonhole + 30.0 {
                if best.as_ref().map_or(true, |prev| log_r < prev.1) {
                    let mut v: Vec<i128> = (0..n).map(|r| b_mat[r][col]).collect();
                    if let Some(&lead) = v.iter().rev().find(|&&c| c != 0) {
                        if lead < 0 {
                            for c in &mut v {
                                *c = -*c;
                            }
                        }
                    }
                    best = Some((v, log_r));
                }
            }
        }
        best
    };

    if let Some(ans) = check_cols(&b_mat) {
        return Some(ans);
    }

    let max_iters = 4000usize;
    for iter in 0..max_iters {
        // Step 1: choose m maximizing gamma^(i+1) * |H[i][i]|
        let mut m = 0usize;
        let mut best_val = Fp::ZERO;
        for i in 0..(n - 1) {
            let v = gamma_pows[i + 1] * h[i][i].abs();
            if v > best_val {
                best_val = v;
                m = i;
            }
        }

        // Step 2: swap rows m and m+1 of y and H, and cols m and m+1 of B
        y.swap(m, m + 1);
        h.swap(m, m + 1);
        for r in 0..n {
            b_mat[r].swap(m, m + 1);
        }

        // Step 3: corner Givens rotation if m < n - 2
        if m < n - 2 {
            let t0 = (h[m][m] * h[m][m] + h[m][m + 1] * h[m][m + 1]).sqrt();
            if !t0.is_zero() {
                let t1 = h[m][m] / t0;
                let t2 = h[m][m + 1] / t0;
                for i in m..n {
                    let t3 = h[i][m];
                    let t4 = h[i][m + 1];
                    h[i][m] = t1 * t3 + t2 * t4;
                    h[i][m + 1] = -t2 * t3 + t1 * t4;
                }
            }
        }

        // Step 4: Hermite reduction
        for i in (m + 1)..n {
            for j in (0..i.min(m + 2).min(n - 1)).rev() {
                if h[j][j].is_zero() {
                    continue;
                }
                let t_fp = h[i][j] / h[j][j];
                let t = t_fp.round_i128();
                if t != 0 {
                    let tf = Fp::from_i128(t);
                    let yi = y[i];
                    y[j] += tf * yi;
                    for k in 0..=j {
                        let hjk = h[j][k];
                        h[i][k] -= tf * hjk;
                    }
                    for k in 0..n {
                        b_mat[k][j] = b_mat[k][j].saturating_add(t.saturating_mul(b_mat[k][i]));
                    }
                }
            }
        }

        // Check for tiny y[j] or converged relation
        let mut min_y = Fp::ONE;
        for &yi in &y {
            let ay = yi.abs();
            if ay < min_y {
                min_y = ay;
            }
        }
        if min_y.log10_abs() < -75.0 || iter % 50 == 49 {
            if let Some(ans) = check_cols(&b_mat) {
                return Some(ans);
            }
            // Early exit if norm bound exceeds max_coeff (no relation of size <= max_coeff exists!)
            let mut max_diag = Fp::ZERO;
            for i in 0..(n - 1) {
                let a = h[i][i].abs();
                if a > max_diag {
                    max_diag = a;
                }
            }
            if !max_diag.is_zero() {
                // Lower bound on Euclidean norm of any relation is 1 / max_i |H[i][i]|
                if -max_diag.log10_abs() > (max_coeff as f64).log10() + 2.0 {
                    return None;
                }
            }
        }
    }
    check_cols(&b_mat)
}

/// Find minimal polynomial of `alpha` up to `max_deg` using 154-digit PSLQ.
/// Returns `(deg, coeffs_c0_to_cd, residual_log10)` where `sum_{k=0}^deg c_k alpha^k = 0`.
pub fn find_minpoly_lll(alpha: Fp, max_deg: usize, max_coeff: i128) -> Option<(usize, Vec<i128>, f64)> {
    // Scale alpha by 2^-k so |alpha_s| in [0.5, 1.0) to avoid huge powers alpha^12
    let shift = if alpha.is_zero() {
        0
    } else {
        (alpha.log10_abs() / std::f64::consts::LOG10_2).ceil() as i32
    };
    let alpha_s = alpha.shl(-shift);
    let mut pows = Vec::with_capacity(max_deg + 1);
    pows.push(Fp::ONE);
    for _ in 1..=max_deg {
        pows.push(*pows.last().unwrap() * alpha_s);
    }
    for deg in 1..=max_deg {
        if let Some((coeffs_s, log_r)) = find_integer_relation_lll(&pows[..=deg], 0, max_coeff) {
            if coeffs_s[deg] != 0 && log_r < -120.0 {
                // Convert relation on alpha_s = alpha * 2^-shift back to alpha:
                // sum c_k (alpha * 2^-shift)^k = 0
                // If shift >= 0: multiply by 2^(shift * deg) -> c_k * 2^(shift * (deg - k))
                // If shift < 0: multiply by 2^(-shift * k)
                let mut coeffs = vec![0i128; deg + 1];
                let mut ok = true;
                for k in 0..=deg {
                    let sh = if shift >= 0 {
                        (shift as usize) * (deg - k)
                    } else {
                        ((-shift) as usize) * k
                    };
                    if sh >= 120 {
                        ok = false;
                        break;
                    }
                    if let Some(v) = coeffs_s[k].checked_mul(1i128 << sh) {
                        coeffs[k] = v;
                    } else {
                        ok = false;
                        break;
                    }
                }
                if ok {
                    // Divide out GCD of all coefficients
                    let mut g = 0i128;
                    for &c in &coeffs {
                        let mut a = g.abs();
                        let mut b = c.abs();
                        while b != 0 {
                            let t = a % b;
                            a = b;
                            b = t;
                        }
                        g = a;
                    }
                    if g > 1 {
                        for c in &mut coeffs {
                            *c /= g;
                        }
                    }
                    return Some((deg, coeffs, log_r));
                } else {
                    return Some((deg, coeffs_s, log_r));
                }
            }
        }
    }
    None
}
