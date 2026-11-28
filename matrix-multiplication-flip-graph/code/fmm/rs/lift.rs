//! Lifting F2 schemes to Z.
//!
//! A scheme with coefficients in {-1,0,1} reduces mod 2 to its support, so an F2 scheme `x0` has a
//! ternary lift iff signs can be chosen for its nonzero entries such that the Brent equations hold
//! exactly over Z. Write each sign as (-1)^e with a bit e. For a tensor position (a,b,c) covered by
//! K terms the equation is  sum_t (-1)^(e_ta + e_tb + e_tc) = T(a,b,c)  with T in {0,1} and
//! K = T (mod 2) because x0 is valid over F2. Mod 4 this is linear over F2:
//!     XOR_t (e_ta ^ e_tb ^ e_tc) = (K - T)/2 (mod 2),
//! and for K <= 2 it is already exact. Positions with K >= 3 need the exact count of negative
//! products, which is checked by enumeration (small solution spaces) or local search.
//! Each term has two rescalings (-u,-v,w) and (-u,v,-w); they are removed by fixing the sign of
//! the first nonzero entry of u and of v.
//!
//! [`general_mod4`] tests the weaker first-order condition for any lift x = x0 + 2d over the 2-adic
//! integers (entries outside the support may become even nonzero): J(x0) d = (T - K)/2 (mod 2).
//! If it fails, x0 has no lift to Z (nor to Q with odd denominators).

use crate::rng::Rng;
use crate::scheme::{Format, Ring, Scheme, zt};
use std::collections::HashMap;

/// Dense F2 linear system with Gaussian elimination; rows are bitsets over `n` unknowns + RHS bit.
struct F2System {
    n: usize,
    words: usize,
    rows: Vec<Vec<u64>>,
    rhs: Vec<bool>,
}

struct Solved {
    consistent: bool,
    /// Pivot column of each reduced row.
    pivots: Vec<usize>,
    free: Vec<usize>,
    rows: Vec<Vec<u64>>,
    rhs: Vec<bool>,
}

impl F2System {
    fn new(n: usize) -> Self {
        F2System { n, words: n.div_ceil(64).max(1), rows: Vec::new(), rhs: Vec::new() }
    }
    fn push(&mut self, vars: &[usize], rhs: bool) {
        let mut r = vec![0u64; self.words];
        for &v in vars {
            r[v / 64] ^= 1 << (v % 64);
        }
        self.rows.push(r);
        self.rhs.push(rhs);
    }
    fn solve(mut self) -> Solved {
        let (mut pivots, mut r) = (Vec::new(), 0);
        for col in 0..self.n {
            let (w, b) = (col / 64, 1u64 << (col % 64));
            let Some(p) = (r..self.rows.len()).find(|&i| self.rows[i][w] & b != 0) else { continue };
            self.rows.swap(r, p);
            self.rhs.swap(r, p);
            let (pr, prhs) = (self.rows[r].clone(), self.rhs[r]);
            for i in 0..self.rows.len() {
                if i != r && self.rows[i][w] & b != 0 {
                    for k in w..self.words {
                        self.rows[i][k] ^= pr[k];
                    }
                    self.rhs[i] ^= prhs;
                }
            }
            pivots.push(col);
            r += 1;
        }
        let consistent = (r..self.rows.len()).all(|i| !self.rhs[i]);
        let mut is_pivot = vec![false; self.n];
        pivots.iter().for_each(|&c| is_pivot[c] = true);
        let free = (0..self.n).filter(|&c| !is_pivot[c]).collect();
        self.rows.truncate(r);
        self.rhs.truncate(r);
        Solved { consistent, pivots, free, rows: self.rows, rhs: self.rhs }
    }
}

impl Solved {
    /// Solution for a choice of free variables (bit i of `f` = value of free[i]).
    fn solution(&self, f: &[bool]) -> Vec<bool> {
        let n = self.pivots.len() + self.free.len();
        let mut x = vec![false; n];
        for (i, &c) in self.free.iter().enumerate() {
            x[c] = f[i];
        }
        for (row, (&pc, &rhs)) in self.rows.iter().zip(self.pivots.iter().zip(&self.rhs)) {
            let mut v = rhs;
            for (i, &c) in self.free.iter().enumerate() {
                if f[i] && row[c / 64] >> (c % 64) & 1 == 1 {
                    v ^= true;
                }
            }
            x[pc] = v;
        }
        x
    }
}

#[derive(Debug, Default, Clone)]
pub struct LiftReport {
    pub vars: usize,
    pub equations: usize,
    /// Mod-4 linear sign system consistent (necessary for a ternary lift).
    pub mod4_consistent: bool,
    /// Dimension of its solution space.
    pub dim: usize,
    /// Positions covered by >= 3 terms (exact conditions beyond mod 4).
    pub hard_positions: usize,
    /// Fewest violated hard positions seen; 0 means a lift was found.
    pub best_violations: usize,
    pub exhaustive: bool,
    pub lifted: Option<Scheme>,
}

/// Search for a ternary lift of an F2 scheme. `budget` bounds the work: exhaustive enumeration is
/// used when 2^dim <= budget, otherwise local search with about `budget` flip evaluations.
pub fn ternary_lift(s: &Scheme, budget: u64, seed: u64) -> LiftReport {
    assert_eq!(s.ring, Ring::F2);
    let fmt = s.fmt;
    let dims = fmt.dims();
    // Variables: sign bit of each nonzero entry, except two gauge-fixed entries per term.
    let mut var: HashMap<(usize, usize, usize), usize> = HashMap::new();
    let mut entries = Vec::new(); // (term, mode, index) per variable
    for (t, term) in s.terms.iter().enumerate() {
        for d in 0..3 {
            let mut first = d < 2;
            for e in 0..dims[d] {
                if term[d] >> e & 1 == 1 {
                    if first {
                        first = false;
                        continue;
                    }
                    var.insert((t, d, e), entries.len());
                    entries.push((t, d, e));
                }
            }
        }
    }
    let n = entries.len();
    // Positions covered by the support of at least one term.
    let mut cover: HashMap<(usize, usize, usize), Vec<usize>> = HashMap::new();
    for (t, term) in s.terms.iter().enumerate() {
        for a in bits(term[0]) {
            for b in bits(term[1]) {
                for c in bits(term[2]) {
                    cover.entry((a, b, c)).or_default().push(t);
                }
            }
        }
    }
    let mut sys = F2System::new(n);
    let mut hard: Vec<((usize, usize, usize), i32)> = Vec::new();
    let mut keys: Vec<_> = cover.keys().copied().collect();
    keys.sort_unstable();
    for &(a, b, c) in &keys {
        let ts = &cover[&(a, b, c)];
        let tgt = target(fmt, a, b, c);
        let k = ts.len() as i32;
        let mut vs = Vec::new();
        for &t in ts {
            for (d, e) in [(0, a), (1, b), (2, c)] {
                if let Some(&v) = var.get(&(t, d, e)) {
                    vs.push(v);
                }
            }
        }
        sys.push(&vs, ((k - tgt) / 2) & 1 == 1);
        if k >= 3 {
            hard.push(((a, b, c), tgt));
        }
    }
    let equations = sys.rows.len();
    let sol = sys.solve();
    let mut rep = LiftReport {
        vars: n,
        equations,
        mod4_consistent: sol.consistent,
        dim: sol.free.len(),
        hard_positions: hard.len(),
        best_violations: usize::MAX,
        ..Default::default()
    };
    if !sol.consistent {
        return rep;
    }
    // Each hard position: list of (term) products; a product's sign bit is the XOR of its entry bits.
    let hard_terms: Vec<(Vec<[Option<usize>; 3]>, i32)> = hard
        .iter()
        .map(|&((a, b, c), tgt)| {
            let prods = cover[&(a, b, c)]
                .iter()
                .map(|&t| [var.get(&(t, 0, a)).copied(), var.get(&(t, 1, b)).copied(), var.get(&(t, 2, c)).copied()])
                .collect();
            (prods, tgt)
        })
        .collect();
    let violations = |x: &[bool]| -> usize {
        hard_terms
            .iter()
            .filter(|(prods, tgt)| {
                let sum: i32 = prods
                    .iter()
                    .map(|p| if p.iter().flatten().fold(false, |acc, &v| acc ^ x[v]) { -1 } else { 1 })
                    .sum();
                sum != *tgt
            })
            .count()
    };
    let dim = sol.free.len();
    let mut best: Option<Vec<bool>> = None;
    if dim < 63 && (1u64 << dim) <= budget.max(1) {
        rep.exhaustive = true;
        let mut f = vec![false; dim];
        for code in 0..(1u64 << dim) {
            for (i, fi) in f.iter_mut().enumerate() {
                *fi = code >> i & 1 == 1;
            }
            let x = sol.solution(&f);
            let v = violations(&x);
            if v < rep.best_violations {
                rep.best_violations = v;
                best = Some(x);
                if v == 0 {
                    break;
                }
            }
        }
    } else {
        // Local search over the free variables: greedy single flips with random-walk noise and restarts.
        let mut rng = Rng::new(seed);
        let mut evals = 0u64;
        'outer: while evals < budget {
            let mut f: Vec<bool> = (0..dim).map(|_| rng.next_u64() & 1 == 1).collect();
            let mut cur = violations(&sol.solution(&f));
            evals += 1;
            let mut stall = 0;
            while evals < budget && stall < 4 * dim + 64 {
                if cur < rep.best_violations {
                    rep.best_violations = cur;
                    best = Some(sol.solution(&f));
                    if cur == 0 {
                        break 'outer;
                    }
                }
                let i = (rng.next_u64() % dim.max(1) as u64) as usize;
                f[i] = !f[i];
                let v = violations(&sol.solution(&f));
                evals += 1;
                if v <= cur || rng.next_u64() % 16 == 0 {
                    stall = if v < cur { 0 } else { stall + 1 };
                    cur = v;
                } else {
                    f[i] = !f[i];
                    stall += 1;
                }
            }
        }
    }
    if rep.best_violations == 0 {
        let x = best.expect("solution recorded");
        let mut terms = Vec::with_capacity(s.rank());
        for (t, term) in s.terms.iter().enumerate() {
            let mut out = [0u64; 3];
            for d in 0..3 {
                let (mut p, mut q) = (0u32, 0u32);
                for e in bits(term[d]) {
                    let neg = var.get(&(t, d, e)).is_some_and(|&v| x[v]);
                    if neg { q |= 1 << e } else { p |= 1 << e }
                }
                out[d] = zt::pack(p, q);
            }
            terms.push(out);
        }
        let z = Scheme { fmt, ring: Ring::ZT, terms };
        assert!(z.verify().is_ok(), "ternary lift failed exact verification");
        rep.lifted = Some(z);
    }
    rep
}

/// First-order 2-adic liftability: is J(x0) d = (T - K)/2 (mod 2) solvable over all entries?
pub fn general_mod4(s: &Scheme) -> bool {
    let fmt = s.fmt;
    let [da, db, dc] = fmt.dims();
    let r = s.rank();
    let off = [0, da, da + db];
    let width = da + db + dc;
    let n = r * width;
    let col = |t: usize, d: usize, e: usize| t * width + off[d] + e;
    let mut sys = F2System::new(n);
    let mut count = vec![0i32; da * db * dc];
    for term in &s.terms {
        for a in bits(term[0]) {
            for b in bits(term[1]) {
                for c in bits(term[2]) {
                    count[(a * db + b) * dc + c] += 1;
                }
            }
        }
    }
    let mut vs = Vec::new();
    for a in 0..da {
        for b in 0..db {
            for c in 0..dc {
                vs.clear();
                for (t, &[u, v, w]) in s.terms.iter().enumerate() {
                    let (ua, vb, wc) = (u >> a & 1 == 1, v >> b & 1 == 1, w >> c & 1 == 1);
                    if vb && wc {
                        vs.push(col(t, 0, a));
                    }
                    if ua && wc {
                        vs.push(col(t, 1, b));
                    }
                    if ua && vb {
                        vs.push(col(t, 2, c));
                    }
                }
                let k = count[(a * db + b) * dc + c];
                let rhs = ((target(fmt, a, b, c) - k) / 2) & 1 == 1;
                if vs.is_empty() {
                    if rhs {
                        return false;
                    }
                    continue;
                }
                sys.push(&vs, rhs);
            }
        }
    }
    sys.solve().consistent
}

fn bits(mut m: u64) -> impl Iterator<Item = usize> {
    std::iter::from_fn(move || {
        (m != 0).then(|| {
            let i = m.trailing_zeros() as usize;
            m &= m - 1;
            i
        })
    })
}

/// Matrix multiplication tensor entry: A index a=(i,j), B index b=(j,k), C index c=(i,k).
fn target(f: Format, a: usize, b: usize, c: usize) -> i32 {
    let (i, j) = (a / f.n, a % f.n);
    let (j2, k) = (b / f.p, b % f.p);
    let (i2, k2) = (c / f.p, c % f.p);
    (i == i2 && j == j2 && k == k2) as i32
}

#[cfg(test)]
mod tests {
    use super::*;

    fn f2_image(z: &Scheme) -> Scheme {
        let terms = z.terms.iter().map(|t| t.map(|u| (zt::pos(u) | zt::neg(u)) as u64)).collect();
        Scheme { fmt: z.fmt, ring: Ring::F2, terms }
    }

    #[test]
    fn naive_lifts() {
        let s = Scheme::naive(Format::new(3, 4, 5).unwrap());
        let r = ternary_lift(&s, 1 << 16, 1);
        assert!(r.mod4_consistent && r.lifted.is_some());
        assert!(general_mod4(&s));
    }

    #[test]
    fn strassen_image_lifts() {
        // F2 image of a ternary Strassen scheme must lift back.
        let zz = |p: &[usize], n: &[usize]| {
            zt::pack(p.iter().fold(0, |a, &i| a | 1 << i), n.iter().fold(0, |a, &i| a | 1 << i))
        };
        let terms = vec![
            [zz(&[0, 3], &[]), zz(&[0, 3], &[]), zz(&[0, 3], &[])],
            [zz(&[2, 3], &[]), zz(&[0], &[]), zz(&[2], &[3])],
            [zz(&[0], &[]), zz(&[1], &[3]), zz(&[1, 3], &[])],
            [zz(&[3], &[]), zz(&[2], &[0]), zz(&[0, 2], &[])],
            [zz(&[0, 1], &[]), zz(&[3], &[]), zz(&[1], &[0])],
            [zz(&[2], &[0]), zz(&[0, 1], &[]), zz(&[3], &[])],
            [zz(&[1], &[3]), zz(&[2, 3], &[]), zz(&[0], &[])],
        ];
        let z = Scheme { fmt: Format::new(2, 2, 2).unwrap(), ring: Ring::ZT, terms };
        z.verify().unwrap();
        let r = ternary_lift(&f2_image(&z), 1 << 16, 1);
        assert!(r.lifted.is_some(), "{r:?}");
        assert!(general_mod4(&f2_image(&z)));
    }
}
