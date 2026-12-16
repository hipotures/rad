use super::{cholesky_solve, gram, Model, NV};
use crate::Q;
use std::ops::{Add, Mul, Neg, Sub};

#[derive(Clone, Copy, Default)]
struct Dd {
    hi: f64,
    lo: f64,
}

impl From<f64> for Dd {
    fn from(hi: f64) -> Self {
        Self { hi, lo: 0.0 }
    }
}

fn two_sum(a: f64, b: f64) -> (f64, f64) {
    let sum = a + b;
    let h = sum - a;
    (sum, (a - (sum - h)) + (b - h))
}

impl Add for Dd {
    type Output = Self;
    fn add(self, b: Self) -> Self {
        let (hi, error) = two_sum(self.hi, b.hi);
        let (hi, lo) = two_sum(hi, error + self.lo + b.lo);
        Self { hi, lo }
    }
}

impl Neg for Dd {
    type Output = Self;
    fn neg(self) -> Self {
        Self {
            hi: -self.hi,
            lo: -self.lo,
        }
    }
}

impl Sub for Dd {
    type Output = Self;
    fn sub(self, other: Self) -> Self {
        self + (-other)
    }
}

impl Mul for Dd {
    type Output = Self;
    fn mul(self, b: Self) -> Self {
        let product = self.hi * b.hi;
        let error = self.hi.mul_add(b.hi, -product) + self.hi * b.lo + self.lo * b.hi;
        let (hi, lo) = two_sum(product, error);
        Self { hi, lo }
    }
}

impl Dd {
    fn rational(n: f64, d: f64) -> Self {
        let hi = n / d;
        let lo = (-hi).mul_add(d, n) / d;
        Self { hi, lo }
    }
}

fn residual(model: &Model, x: &[Dd; NV]) -> Vec<f64> {
    model
        .equations
        .iter()
        .map(|eq| {
            let [a, b, c] = eq.first;
            let [d, e, _] = eq.second;
            let target = Dd::rational(eq.target.n as f64, eq.target.d as f64);
            let sign = Dd::from(eq.sign as f64);
            x.chunks_exact(24)
                .fold(-target, |sum, y| {
                    sum + (y[a] * y[b] + sign * y[d] * y[e]) * y[c]
                })
                .hi
        })
        .collect()
}

// Gauss reduction in dimension two. The second integer coordinate is
// the candidate denominator, and the first coordinate encodes its error.
fn recover(value: Dd, max_denominator: i128) -> Option<Q> {
    let unit = Dd::from(1e-20);
    let mut basis = [(Dd::from(1.0), 0i128, 1i128), (value, 1, 0)];
    let dot = |a: (Dd, i128, i128), b: (Dd, i128, i128)| {
        (a.0 * b.0 + unit * Dd::from(a.1 as f64) * Dd::from(b.1 as f64)).hi
    };
    for _ in 0..64 {
        if dot(basis[1], basis[1]) < dot(basis[0], basis[0]) {
            basis.swap(0, 1);
        }
        let quotient = dot(basis[0], basis[1]) / dot(basis[0], basis[0]);
        if quotient.abs() <= 0.5 + 2.0 * f64::EPSILON {
            let (error, mut d, mut n) = basis[0];
            if d == 0 || d.abs() > max_denominator || error.hi.abs() > 1e-24 {
                return None;
            }
            if d < 0 {
                d = -d;
                n = -n;
            }
            return Q::new(-n, d);
        }
        let m = quotient.round() as i128;
        basis[1] = (
            basis[1].0 - Dd::from(m as f64) * basis[0].0,
            basis[1].1.checked_sub(m.checked_mul(basis[0].1)?)?,
            basis[1].2.checked_sub(m.checked_mul(basis[0].2)?)?,
        );
    }
    None
}

pub struct Refined {
    pub linf: f64,
    pub factors: Option<[Q; NV]>,
}

pub fn refine(model: &Model, point: &[f64; NV], pinned: &[usize], scale: u32) -> Refined {
    let mut x = point.map(Dd::from);
    for &i in pinned {
        x[i] = Dd::rational((point[i] * f64::from(scale)).round(), f64::from(scale));
    }
    let n = model.equations.len();
    let mut jacobian = vec![0.0; n * NV];
    let mut work = vec![0.0; n * n];
    let mut reduced_residual = vec![0.0; n];
    let mut correction = vec![0.0; n];
    for _ in 0..24 {
        let rhs = residual(model, &x);
        let linf = super::infinity(&rhs);
        if linf < 1e-26 {
            let factors: Option<Vec<_>> = x.into_iter().map(|v| recover(v, 512)).collect();
            return Refined {
                linf,
                factors: factors.map(|f| f.try_into().unwrap()),
            };
        }
        model.evaluate(&x.map(|v| v.hi), &mut reduced_residual, Some(&mut jacobian));
        for row in jacobian.chunks_exact_mut(NV) {
            for &i in pinned {
                row[i] = 0.0;
            }
        }
        gram(&jacobian, n, NV, &mut work);
        let regularization = 1e-11;
        if !cholesky_solve(&mut work, &rhs, regularization, &mut correction) {
            break;
        }
        let mut step = [0.0; NV];
        for (row, &mu) in jacobian.chunks_exact(NV).zip(&correction) {
            for (s, &j) in step.iter_mut().zip(row) {
                *s -= mu * j;
            }
        }
        if super::infinity(&step) > 0.05 {
            break;
        }
        for (v, s) in x.iter_mut().zip(step) {
            *v = *v + Dd::from(s);
        }
        if super::infinity(&residual(model, &x)) > linf {
            break;
        }
    }
    Refined {
        linf: super::infinity(&residual(model, &x)),
        factors: None,
    }
}

#[cfg(test)]
mod tests {
    use super::{recover, Dd, Q};

    #[test]
    fn recovers_signed_rationals_after_double_double_division() {
        for (n, d) in [(0, 1), (1, 3), (-7, 12), (512, 511), (3, 2)] {
            let x = Dd::rational(n as f64, d as f64);
            assert_eq!(recover(x, 512), Q::new(n, d));
        }
    }
}
