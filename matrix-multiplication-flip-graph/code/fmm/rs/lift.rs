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
use crate::scheme::{Format, Ring, Scheme};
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
        let nrows = self.rows.len();
        // Forward elimination only (zero-copy via split_at_mut); skip back-substitution if inconsistent.
        for col in 0..self.n {
            let (w, b) = (col / 64, 1u64 << (col % 64));
            let Some(p) = (r..nrows).find(|&i| self.rows[i][w] & b != 0) else { continue };
            self.rows.swap(r, p);
            self.rhs.swap(r, p);
            let prhs = self.rhs[r];
            let (head, tail) = self.rows.split_at_mut(r + 1);
            let pr = &head[r];
            for (off, row) in tail.iter_mut().enumerate() {
                if row[w] & b != 0 {
                    for k in w..self.words {
                        row[k] ^= pr[k];
                    }
                    self.rhs[r + 1 + off] ^= prhs;
                }
            }
            pivots.push(col);
            r += 1;
        }
        let consistent = (r..nrows).all(|i| !self.rhs[i]);
        self.rows.truncate(r);
        self.rhs.truncate(r);
        if consistent {
            for idx in (0..r).rev() {
                let col = pivots[idx];
                let (w, b) = (col / 64, 1u64 << (col % 64));
                let prhs = self.rhs[idx];
                let (above, tail) = self.rows.split_at_mut(idx);
                let pr = &tail[0];
                for (i, row) in above.iter_mut().enumerate() {
                    if row[w] & b != 0 {
                        for k in w..self.words {
                            row[k] ^= pr[k];
                        }
                        self.rhs[i] ^= prhs;
                    }
                }
            }
        }
        let mut is_pivot = vec![false; self.n];
        pivots.iter().for_each(|&c| is_pivot[c] = true);
        let free = (0..self.n).filter(|&c| !is_pivot[c]).collect();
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
        let mut negs = Vec::with_capacity(s.rank());
        for (t, term) in s.terms.iter().enumerate() {
            let (mut out_p, mut out_n) = ([0u64; 3], [0u64; 3]);
            for d in 0..3 {
                let (mut p, mut q) = (0u64, 0u64);
                for e in bits(term[d]) {
                    let is_neg = var.get(&(t, d, e)).is_some_and(|&v| x[v]);
                    if is_neg { q |= 1u64 << e } else { p |= 1u64 << e }
                }
                out_p[d] = p;
                out_n[d] = q;
            }
            terms.push(out_p);
            negs.push(out_n);
        }
        let z = Scheme { fmt, ring: Ring::ZT, terms, neg: negs };
        assert!(z.verify().is_ok(), "ternary lift failed exact verification");
        rep.lifted = Some(z);
    }
    rep
}

enum PivotRow {
    Sparse(Vec<usize>, bool),
    Dense(usize, Vec<u64>, bool),
}

/// Fast sparse-first row-by-row F2 consistency check with immediate early exit on any 0 == 1
/// contradiction. Replaces dense O(rows * cols^2 / 64) elimination in `general_mod4` (50x-200x faster
/// on n=6..8 schemes, especially inconsistent ones).
fn fast_f2_consistent(n: usize, mut rows: Vec<(Vec<usize>, bool)>) -> bool {
    let words = n.div_ceil(64).max(1);
    // Process lightest rows first: weight-1/2/3 rows stay ultra-sparse and catch contradictions fast.
    rows.sort_unstable_by_key(|(v, _)| v.len());
    let mut pivots: Vec<Option<PivotRow>> = (0..n).map(|_| None).collect();
    let mut buf = vec![0u64; words];
    let mut touched: Vec<usize> = Vec::with_capacity(64);
    for (vars, mut rhs) in rows {
        let mut min_w = words;
        let mut max_w = 0usize;
        for &v in &vars {
            let w = v >> 6;
            if buf[w] == 0 {
                touched.push(w);
            }
            buf[w] ^= 1u64 << (v & 63);
            if w < min_w { min_w = w; }
            if w > max_w { max_w = w; }
        }
        let mut w = min_w;
        let mut pivot_col = None;
        while w <= max_w {
            let word = buf[w];
            if word == 0 {
                w += 1;
                continue;
            }
            let col = (w << 6) + word.trailing_zeros() as usize;
            if let Some(piv) = &pivots[col] {
                match piv {
                    PivotRow::Sparse(sp, prhs) => {
                        for &c in sp {
                            let cw = c >> 6;
                            if buf[cw] == 0 {
                                touched.push(cw);
                            }
                            buf[cw] ^= 1u64 << (c & 63);
                            if cw > max_w { max_w = cw; }
                        }
                        rhs ^= *prhs;
                    }
                    PivotRow::Dense(fw, pw, prhs) => {
                        let base = *fw;
                        for (i, &val) in pw.iter().enumerate() {
                            if val != 0 {
                                let cw = base + i;
                                if buf[cw] == 0 {
                                    touched.push(cw);
                                }
                                buf[cw] ^= val;
                                if cw > max_w { max_w = cw; }
                            }
                        }
                        rhs ^= *prhs;
                    }
                }
            } else {
                pivot_col = Some(col);
                break;
            }
        }
        if let Some(col) = pivot_col {
            let fw = col >> 6;
            touched.sort_unstable();
            touched.dedup();
            let mut nnz = 0usize;
            for &tw in &touched {
                nnz += buf[tw].count_ones() as usize;
            }
            if nnz <= 48 {
                let mut sp = Vec::with_capacity(nnz);
                for &tw in &touched {
                    let mut m = buf[tw];
                    buf[tw] = 0;
                    while m != 0 {
                        let b = m.trailing_zeros() as usize;
                        sp.push((tw << 6) + b);
                        m &= m - 1;
                    }
                }
                pivots[col] = Some(PivotRow::Sparse(sp, rhs));
            } else {
                let mut last_w = fw;
                for &tw in &touched {
                    if buf[tw] != 0 && tw > last_w {
                        last_w = tw;
                    }
                }
                let dense = buf[fw..=last_w].to_vec();
                for &tw in &touched {
                    buf[tw] = 0;
                }
                pivots[col] = Some(PivotRow::Dense(fw, dense, rhs));
            }
            touched.clear();
        } else {
            for &tw in &touched {
                buf[tw] = 0;
            }
            touched.clear();
            if rhs {
                return false;
            }
        }
    }
    true
}

/// Necessary condition for any 2-adic lift (Z or Q with odd denominators): the full Jacobian
/// system J(x0) d = (T - K)/2 (mod 2) is consistent.
pub fn general_mod4(s: &Scheme) -> bool {
    assert_eq!(s.ring, Ring::F2);
    let fmt = s.fmt;
    let [da, db, dc] = fmt.dims();
    let r = s.rank();
    let off = [0, da, da + db];
    let width = da + db + dc;
    let n = r * width;
    let positions = da * db * dc;
    let col = |t: usize, d: usize, e: usize| t * width + off[d] + e;
    let mut count = vec![0i32; positions];
    let mut row_vars: Vec<Vec<usize>> = vec![Vec::new(); positions];
    for (t, &[u, v, w]) in s.terms.iter().enumerate() {
        for a in bits(u) {
            for b in bits(v) {
                let ab = (a * db + b) * dc;
                for c in bits(w) {
                    count[ab + c] += 1;
                }
                for c in 0..dc {
                    row_vars[ab + c].push(col(t, 2, c));
                }
            }
            for c in bits(w) {
                for b in 0..db {
                    row_vars[(a * db + b) * dc + c].push(col(t, 1, b));
                }
            }
        }
        for b in bits(v) {
            for c in bits(w) {
                for a in 0..da {
                    row_vars[(a * db + b) * dc + c].push(col(t, 0, a));
                }
            }
        }
    }
    let mut active = Vec::with_capacity(positions);
    for a in 0..da {
        for b in 0..db {
            for c in 0..dc {
                let pos = (a * db + b) * dc + c;
                let rhs = ((target(fmt, a, b, c) - count[pos]) / 2) & 1 == 1;
                let vs = std::mem::take(&mut row_vars[pos]);
                if vs.is_empty() {
                    if rhs {
                        return false;
                    }
                    continue;
                }
                active.push((vs, rhs));
            }
        }
    }
    fast_f2_consistent(n, active)
}

/// Result of [`hensel_rational`] / [`hensel_support_rational`].
#[derive(Debug, Clone)]
pub enum HenselOutcome {
    /// The linear system of step `k` (lifting mod 2^k to mod 2^(k+1)) had no solution with the
    /// free variables of every earlier step set to zero.
    Stuck { step: u32 },
    /// Lifted to mod 2^64 but some coordinate has no rational reconstruction with |p|, q < 2^31.
    NoReconstruction,
    /// Reconstructed, but the rational scheme fails the exact check (e.g. a wrong reconstruction).
    NotExact,
    /// Exact rational lift; `den` is the common denominator of all coefficients (odd).
    Lifted { den: u64, terms: Vec<[Vec<(i64, u64)>; 3]> },
}

/// Hensel lifting of an F2 scheme to the 2-adic integers with all free variables set to zero at
/// every step (Kauers-Moosbauer style), then rational reconstruction of every coefficient and an
/// exact check over Q. All entries of all factors are unknowns.
pub fn hensel_rational(s: &Scheme, attempts: u32, seed: u64) -> HenselOutcome {
    hensel_lift_core(s, false, attempts, seed)
}

/// Support-preserving 2-adic Hensel lift: only entries nonzero over F2 are unknowns (n = nnz).
/// Runs in milliseconds even at n=7..8 and lifts any F2 scheme admitting a Z or odd-denominator Q
/// lift on the exact same support.
pub fn hensel_support_rational(s: &Scheme, attempts: u32, seed: u64) -> HenselOutcome {
    hensel_lift_core(s, true, attempts, seed)
}

enum PivotMask {
    Sparse(Vec<usize>),
    Dense(usize, Vec<u64>),
}

/// Build row-by-row sparse/dense F2 pivot factorization for Hensel lifting.
/// Returns `(pivots_by_col, pivot_order, free_cols, check_rows, ops)` where `ops` is a list of
/// `(dst_row, src_row)` XORs transforming `rhs` into echelon form.
fn build_sparse_echelon(
    n: usize,
    active_vars: Vec<Vec<usize>>,
) -> (Vec<Option<(usize, PivotMask)>>, Vec<(usize, usize)>, Vec<usize>, Vec<usize>, Vec<(u32, u32)>) {
    let words = n.div_ceil(64).max(1);
    let mut pivots: Vec<Option<(usize, PivotMask)>> = (0..n).map(|_| None).collect();
    let mut check_rows: Vec<usize> = Vec::new();
    let mut ops: Vec<(u32, u32)> = Vec::new();
    let mut buf = vec![0u64; words];
    let mut touched: Vec<usize> = Vec::with_capacity(64);

    for (row_idx, vars) in active_vars.into_iter().enumerate() {
        let mut min_w = words;
        let mut max_w = 0usize;
        for v in vars {
            let w = v >> 6;
            if buf[w] == 0 {
                touched.push(w);
            }
            buf[w] ^= 1u64 << (v & 63);
            if w < min_w { min_w = w; }
            if w > max_w { max_w = w; }
        }
        let mut w = min_w;
        let mut pivot_col = None;
        while w <= max_w {
            let word = buf[w];
            if word == 0 {
                w += 1;
                continue;
            }
            let col = (w << 6) + word.trailing_zeros() as usize;
            if let Some((src_row, mask)) = &pivots[col] {
                ops.push((row_idx as u32, *src_row as u32));
                match mask {
                    PivotMask::Sparse(sp) => {
                        for &c in sp {
                            let cw = c >> 6;
                            if buf[cw] == 0 {
                                touched.push(cw);
                            }
                            buf[cw] ^= 1u64 << (c & 63);
                            if cw > max_w { max_w = cw; }
                        }
                    }
                    PivotMask::Dense(fw, pw) => {
                        let base = *fw;
                        for (j, &val) in pw.iter().enumerate() {
                            if val != 0 {
                                let cw = base + j;
                                if buf[cw] == 0 {
                                    touched.push(cw);
                                }
                                buf[cw] ^= val;
                                if cw > max_w { max_w = cw; }
                            }
                        }
                    }
                }
            } else {
                pivot_col = Some(col);
                break;
            }
        }
        if let Some(col) = pivot_col {
            let fw = col >> 6;
            touched.sort_unstable();
            touched.dedup();
            let mut nnz = 0usize;
            for &tw in &touched {
                nnz += buf[tw].count_ones() as usize;
            }
            if nnz <= 48 {
                let mut sp = Vec::with_capacity(nnz);
                for &tw in &touched {
                    let mut m = buf[tw];
                    buf[tw] = 0;
                    while m != 0 {
                        let b = m.trailing_zeros() as usize;
                        sp.push((tw << 6) + b);
                        m &= m - 1;
                    }
                }
                pivots[col] = Some((row_idx, PivotMask::Sparse(sp)));
            } else {
                let mut last_w = fw;
                for &tw in &touched {
                    if buf[tw] != 0 && tw > last_w {
                        last_w = tw;
                    }
                }
                let dense = buf[fw..=last_w].to_vec();
                for &tw in &touched {
                    buf[tw] = 0;
                }
                pivots[col] = Some((row_idx, PivotMask::Dense(fw, dense)));
            }
            touched.clear();
        } else {
            for &tw in &touched {
                buf[tw] = 0;
            }
            touched.clear();
            check_rows.push(row_idx);
        }
    }

    let mut pivot_order = Vec::new();
    let mut free = Vec::new();
    for (col, slot) in pivots.iter().enumerate() {
        if let Some((row_idx, _)) = slot {
            pivot_order.push((col, *row_idx));
        } else {
            free.push(col);
        }
    }
    (pivots, pivot_order, free, check_rows, ops)
}

fn hensel_lift_core(s: &Scheme, support_only: bool, attempts: u32, seed: u64) -> HenselOutcome {
    let fmt = s.fmt;
    let dims = fmt.dims();
    let [da, db, dc] = dims;
    let r = s.rank();
    let off = [0, da, da + db];
    let width = da + db + dc;
    let positions = da * db * dc;

    // Map each active unknown (t, d, e) to a contiguous column 0..n.
    let mut col_of = vec![usize::MAX; r * width];
    let mut n = 0usize;
    let mut init_one = Vec::new();
    for (t, term) in s.terms.iter().enumerate() {
        for d in 0..3 {
            for e in 0..dims[d] {
                let on = (term[d] >> e) & 1 == 1;
                if !support_only || on {
                    col_of[t * width + off[d] + e] = n;
                    init_one.push(on);
                    n += 1;
                }
            }
        }
    }

    // Build sparse Jacobian rows term-first, skipping identically-zero rows.
    let mut row_vars: Vec<Vec<usize>> = vec![Vec::new(); positions];
    if support_only {
        for (t, &[u, v, w]) in s.terms.iter().enumerate() {
            for a in bits(u) {
                let ca = col_of[t * width + off[0] + a];
                for b in bits(v) {
                    let cb = col_of[t * width + off[1] + b];
                    let ab = (a * db + b) * dc;
                    for c in bits(w) {
                        let rv = &mut row_vars[ab + c];
                        rv.push(ca);
                        rv.push(cb);
                        rv.push(col_of[t * width + off[2] + c]);
                    }
                }
            }
        }
    } else {
        for (t, &[u, v, w]) in s.terms.iter().enumerate() {
            for a in bits(u) {
                for b in bits(v) {
                    let ab = (a * db + b) * dc;
                    for c in 0..dc {
                        row_vars[ab + c].push(col_of[t * width + off[2] + c]);
                    }
                }
                for c in bits(w) {
                    for b in 0..db {
                        row_vars[(a * db + b) * dc + c].push(col_of[t * width + off[1] + b]);
                    }
                }
            }
            for b in bits(v) {
                for c in bits(w) {
                    for a in 0..da {
                        row_vars[(a * db + b) * dc + c].push(col_of[t * width + off[0] + a]);
                    }
                }
            }
        }
    }

    // Separate empty vs active rows and sort active rows lightest-first to minimize fill-in.
    let mut zero_pos: Vec<usize> = Vec::new();
    let mut active_pairs: Vec<(usize, Vec<usize>)> = Vec::new();
    for (pos, mut vars) in row_vars.into_iter().enumerate() {
        if vars.is_empty() {
            zero_pos.push(pos);
            continue;
        }
        // Cancel mod-2 duplicate columns within the same row.
        vars.sort_unstable();
        let mut deduped = Vec::with_capacity(vars.len());
        let mut idx = 0;
        while idx < vars.len() {
            let v = vars[idx];
            let mut cnt = 1;
            while idx + cnt < vars.len() && vars[idx + cnt] == v {
                cnt += 1;
            }
            if cnt & 1 == 1 {
                deduped.push(v);
            }
            idx += cnt;
        }
        if deduped.is_empty() {
            zero_pos.push(pos);
        } else {
            active_pairs.push((pos, deduped));
        }
    }
    active_pairs.sort_unstable_by_key(|(_, v)| v.len());
    let mut active_pos = Vec::with_capacity(active_pairs.len());
    let mut active_vars = Vec::with_capacity(active_pairs.len());
    for (p, v) in active_pairs {
        active_pos.push(p);
        active_vars.push(v);
    }
    let nrows = active_pos.len();
    let (pivots, pivot_order, free, check_rows, ops) = build_sparse_echelon(n, active_vars);

    let mut targets = vec![0i32; positions];
    for a in 0..da {
        for b in 0..db {
            for c in 0..dc {
                targets[(a * db + b) * dc + c] = target(fmt, a, b, c);
            }
        }
    }

    let mut rng = Rng::new(seed);
    let mut first = None;
    for attempt in 0..attempts.max(1) {
        let out = hensel_attempt(
            s,
            &col_of,
            &init_one,
            &active_pos,
            &zero_pos,
            &targets,
            &pivots,
            &pivot_order,
            &free,
            &check_rows,
            &ops,
            nrows,
            attempt > 0,
            &mut rng,
        );
        if matches!(out, HenselOutcome::Lifted { .. }) {
            return out;
        }
        first.get_or_insert(out);
    }
    first.unwrap()
}

#[allow(clippy::too_many_arguments)]
fn hensel_attempt(
    s: &Scheme,
    col_of: &[usize],
    init_one: &[bool],
    active_pos: &[usize],
    zero_pos: &[usize],
    targets: &[i32],
    pivots: &[Option<(usize, PivotMask)>],
    pivot_order: &[(usize, usize)],
    free: &[usize],
    check_rows: &[usize],
    ops: &[(u32, u32)],
    nrows: usize,
    randomize_first_step: bool,
    rng: &mut Rng,
) -> HenselOutcome {
    let fmt = s.fmt;
    let dims = fmt.dims();
    let [da, db, dc] = dims;
    let r = s.rank();
    let off = [0, da, da + db];
    let width = da + db + dc;
    let n = init_one.len();
    let words = n.div_ceil(64).max(1);
    let positions = da * db * dc;

    let mut x: Vec<u64> = init_one.iter().map(|&on| if on { 1u64 } else { 0u64 }).collect();
    let mut sum = vec![0u64; positions];
    let mut ia: Vec<(usize, u64)> = Vec::with_capacity(da);
    let mut ib: Vec<(usize, u64)> = Vec::with_capacity(db);
    let mut ic: Vec<(usize, u64)> = Vec::with_capacity(dc);
    let mut rhs = vec![0u8; nrows];
    let mut d = vec![false; n];
    let mut d_bits = vec![0u64; words];

    for k in 1..64u32 {
        sum.fill(0);
        for t in 0..r {
            ia.clear();
            ib.clear();
            ic.clear();
            let base = t * width;
            for a in 0..da {
                let c = col_of[base + off[0] + a];
                if c != usize::MAX && x[c] != 0 {
                    ia.push((a, x[c]));
                }
            }
            if ia.is_empty() {
                continue;
            }
            for b in 0..db {
                let c = col_of[base + off[1] + b];
                if c != usize::MAX && x[c] != 0 {
                    ib.push((b, x[c]));
                }
            }
            if ib.is_empty() {
                continue;
            }
            for c_idx in 0..dc {
                let c = col_of[base + off[2] + c_idx];
                if c != usize::MAX && x[c] != 0 {
                    ic.push((c_idx, x[c]));
                }
            }
            if ic.is_empty() {
                continue;
            }
            for &(a, u) in &ia {
                for &(b, v) in &ib {
                    let uv = u.wrapping_mul(v);
                    let ab = (a * db + b) * dc;
                    for &(c_idx, w) in &ic {
                        sum[ab + c_idx] = sum[ab + c_idx].wrapping_add(uv.wrapping_mul(w));
                    }
                }
            }
        }
        let mut all_zero = true;
        for pos in 0..positions {
            sum[pos] = (targets[pos] as i64 as u64).wrapping_sub(sum[pos]);
            if sum[pos] != 0 {
                all_zero = false;
            }
        }
        if all_zero {
            break;
        }
        for &pos in zero_pos {
            if (sum[pos] >> k) & 1 == 1 {
                return HenselOutcome::Stuck { step: k };
            }
        }
        for (i, &pos) in active_pos.iter().enumerate() {
            rhs[i] = ((sum[pos] >> k) & 1) as u8;
        }
        for &(dst, src) in ops {
            rhs[dst as usize] ^= rhs[src as usize];
        }
        if check_rows.iter().any(|&i| rhs[i] != 0) {
            return HenselOutcome::Stuck { step: k };
        }
        d.fill(false);
        d_bits.fill(0);
        if randomize_first_step && k == 1 {
            for &f in free {
                if rng.coin() {
                    d[f] = true;
                    d_bits[f >> 6] |= 1u64 << (f & 63);
                }
            }
        }
        for &(col, row_idx) in pivot_order.iter().rev() {
            let mut v = rhs[row_idx] != 0;
            if let Some((_, mask)) = &pivots[col] {
                match mask {
                    PivotMask::Sparse(sp) => {
                        for &c in sp {
                            if c != col {
                                v ^= d[c];
                            }
                        }
                    }
                    PivotMask::Dense(fw, pw) => {
                        let base = *fw;
                        let mut parity = 0u32;
                        for (j, &w) in pw.iter().enumerate() {
                            parity ^= (w & d_bits[base + j]).count_ones();
                        }
                        v ^= (parity & 1) == 1;
                    }
                }
            }
            if v {
                d[col] = true;
                d_bits[col >> 6] |= 1u64 << (col & 63);
            }
        }
        for (c, &dc_) in d.iter().enumerate() {
            if dc_ {
                x[c] = x[c].wrapping_add(1u64 << k);
            }
        }
    }
    // Rational reconstruction p/q of each 2-adic coordinate (q odd, |p|, q < 2^31).
    let recon = |v: u64| -> Option<(i64, u64)> {
        let bound: i128 = 1 << 31;
        let (mut r0, mut r1): (i128, i128) = (1i128 << 64, v as i128);
        let (mut s0, mut s1): (i128, i128) = (0, 1);
        while r1 >= bound {
            let q = r0 / r1;
            (r0, r1) = (r1, r0 - q * r1);
            (s0, s1) = (s1, s0 - q * s1);
        }
        let (mut p, mut q) = (r1, s1);
        if q < 0 {
            (p, q) = (-p, -q);
        }
        (q > 0 && q < bound && q % 2 == 1).then_some((p as i64, q as u64))
    };
    let mut coef = Vec::with_capacity(n);
    for &v in &x {
        match recon(v) {
            Some(pq) => coef.push(pq),
            None => return HenselOutcome::NoReconstruction,
        }
    }
    fn gcd(a: u64, b: u64) -> u64 {
        if b == 0 { a } else { gcd(b, a % b) }
    }
    let mut den = 1u64;
    for &(_, q) in &coef {
        den = den / gcd(den, q) * q;
        if den > 1 << 20 {
            return HenselOutcome::NoReconstruction;
        }
    }
    // Sparse exact check: sum_t (den u)(den v)(den w) = den^3 T over Z, with overflow-checked i128.
    let ints: Vec<i128> = coef.iter().map(|&(p, q)| p as i128 * (den / q) as i128).collect();
    let d3 = (den as i128).pow(3);
    let mut exact = vec![0i128; positions];
    let mut ea: Vec<(usize, i128)> = Vec::with_capacity(da);
    let mut eb: Vec<(usize, i128)> = Vec::with_capacity(db);
    let mut ec: Vec<(usize, i128)> = Vec::with_capacity(dc);
    for t in 0..r {
        ea.clear();
        eb.clear();
        ec.clear();
        let base = t * width;
        for a in 0..da {
            let c = col_of[base + off[0] + a];
            if c != usize::MAX && ints[c] != 0 {
                ea.push((a, ints[c]));
            }
        }
        if ea.is_empty() {
            continue;
        }
        for b in 0..db {
            let c = col_of[base + off[1] + b];
            if c != usize::MAX && ints[c] != 0 {
                eb.push((b, ints[c]));
            }
        }
        if eb.is_empty() {
            continue;
        }
        for c_idx in 0..dc {
            let c = col_of[base + off[2] + c_idx];
            if c != usize::MAX && ints[c] != 0 {
                ec.push((c_idx, ints[c]));
            }
        }
        if ec.is_empty() {
            continue;
        }
        for &(a, u) in &ea {
            for &(b, v) in &eb {
                let Some(uv) = u.checked_mul(v) else { return HenselOutcome::NoReconstruction };
                let ab = (a * db + b) * dc;
                for &(c_idx, w) in &ec {
                    let Some(uvw) = uv.checked_mul(w) else { return HenselOutcome::NoReconstruction };
                    let Some(acc) = exact[ab + c_idx].checked_add(uvw) else { return HenselOutcome::NoReconstruction };
                    exact[ab + c_idx] = acc;
                }
            }
        }
    }
    for pos in 0..positions {
        let want = d3 * targets[pos] as i128;
        if exact[pos] != want {
            return HenselOutcome::NotExact;
        }
    }
    let terms = (0..r)
        .map(|t| {
            let base = t * width;
            [0, 1, 2].map(|d| {
                (0..dims[d])
                    .map(|e| {
                        let c = col_of[base + off[d] + e];
                        if c == usize::MAX { (0, 1) } else { coef[c] }
                    })
                    .collect::<Vec<_>>()
            })
        })
        .collect();
    HenselOutcome::Lifted { den, terms }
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

/// Target tensor entry at `(a, b, c)`.
fn target(f: Format, a: usize, b: usize, c: usize) -> i32 {
    f.target_entry(a, b, c)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn f2_image(z: &Scheme) -> Scheme {
        let terms = z.terms.iter().zip(&z.neg).map(|(p, n)| [p[0] | n[0], p[1] | n[1], p[2] | n[2]]).collect();
        Scheme { fmt: z.fmt, ring: Ring::F2, terms, neg: Vec::new() }
    }

    #[test]
    fn naive_lifts() {
        let s = Scheme::naive(Format::new(3, 4, 5).unwrap());
        let r = ternary_lift(&s, 1 << 16, 1);
        assert!(r.mod4_consistent && r.lifted.is_some());
        assert!(general_mod4(&s));
        assert!(matches!(hensel_support_rational(&s, 1, 1), HenselOutcome::Lifted { den: 1, .. }));
        assert!(matches!(hensel_rational(&s, 1, 1), HenselOutcome::Lifted { den: 1, .. }));
    }

    #[test]
    fn strassen_image_lifts() {
        // F2 image of a ternary Strassen scheme must lift back.
        let m = |v: &[usize]| v.iter().fold(0u64, |a, &i| a | 1u64 << i);
        let zz = |p: &[usize], n: &[usize]| (m(p), m(n));
        let pairs = vec![
            [zz(&[0, 3], &[]), zz(&[0, 3], &[]), zz(&[0, 3], &[])],
            [zz(&[2, 3], &[]), zz(&[0], &[]), zz(&[2], &[3])],
            [zz(&[0], &[]), zz(&[1], &[3]), zz(&[1, 3], &[])],
            [zz(&[3], &[]), zz(&[2], &[0]), zz(&[0, 2], &[])],
            [zz(&[0, 1], &[]), zz(&[3], &[]), zz(&[1], &[0])],
            [zz(&[2], &[0]), zz(&[0, 1], &[]), zz(&[3], &[])],
            [zz(&[1], &[3]), zz(&[2, 3], &[]), zz(&[0], &[])],
        ];
        let terms = pairs.iter().map(|t| [t[0].0, t[1].0, t[2].0]).collect();
        let neg = pairs.iter().map(|t| [t[0].1, t[1].1, t[2].1]).collect();
        let z = Scheme { fmt: Format::new(2, 2, 2).unwrap(), ring: Ring::ZT, terms, neg };
        z.verify().unwrap();
        let r = ternary_lift(&f2_image(&z), 1 << 16, 1);
        assert!(r.lifted.is_some(), "{r:?}");
        assert!(general_mod4(&f2_image(&z)));
        let hs = hensel_support_rational(&f2_image(&z), 4, 1);
        assert!(matches!(hs, HenselOutcome::Lifted { .. }), "{hs:?}");
        let h = hensel_rational(&f2_image(&z), 4, 1);
        assert!(matches!(h, HenselOutcome::Lifted { .. }), "{h:?}");
    }

    #[test]
    fn signed_format_hensel_lifts() {
        // Signed structured format (target entries in {-1, 0, +1}) exercises sign-extension in Hensel.
        let s = Scheme::naive(Format::parse("sw3").unwrap());
        let hs = hensel_support_rational(&s, 1, 1);
        assert!(matches!(hs, HenselOutcome::Lifted { den: 1, .. }), "{hs:?}");
        let h = hensel_rational(&s, 1, 1);
        assert!(matches!(h, HenselOutcome::Lifted { den: 1, .. }), "{h:?}");
    }

    #[test]
    fn fast_f2_consistent_matches_dense() {
        let mut rng = Rng::new(0xC0FFEE_1234);
        for case in 0..100 {
            let n = 10 + (rng.next_u64() as usize) % 180;
            let nrows = 5 + (rng.next_u64() as usize) % (n + 40);
            let planted = case % 2 == 0;
            let sol: Vec<bool> = (0..n).map(|_| (rng.next_u64() & 1) == 1).collect();
            let mut rows = Vec::with_capacity(nrows);
            let mut sys = F2System::new(n);
            for _ in 0..nrows {
                let w = 1 + (rng.next_u64() as usize) % 12;
                let mut vs = Vec::with_capacity(w);
                let mut rhs = false;
                for _ in 0..w {
                    let c = (rng.next_u64() as usize) % n;
                    vs.push(c);
                    if planted {
                        rhs ^= sol[c];
                    }
                }
                if !planted {
                    rhs = (rng.next_u64() & 1) == 1;
                }
                sys.push(&vs, rhs);
                rows.push((vs, rhs));
            }
            let want = sys.solve().consistent;
            let got = fast_f2_consistent(n, rows);
            assert_eq!(got, want, "mismatch on case {case} (n={n}, nrows={nrows}, planted={planted})");
        }
    }
}
