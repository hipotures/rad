//! Exact Cayley-Dickson octonion tensor T_O, signed-permutation isotopies &
//! mode-triality symmetries in Spin(8) x| S_3^mode, exact rational RREF
//! stabilizer-character solver, ansatz builder, and full-512 verification +
//! Jacobian rank / moduli computation.

use std::collections::{BTreeMap, BTreeSet};

// ---------------------------------------------------------------------------
// 1. Exact Cayley-Dickson Octonion Tensor T_O
// ---------------------------------------------------------------------------

pub(crate) fn cd_conj(x: &[i32]) -> Vec<i32> {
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

pub(crate) fn cd_mul(x: &[i32], y: &[i32]) -> Vec<i32> {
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

pub struct OctTables {
    pub t: [[[i32; 8]; 8]; 8],
    pub idx: [[usize; 8]; 8],
    pub sgn: [[i32; 8]; 8],
}

pub fn build_oct_tables() -> OctTables {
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
    OctTables { t, idx, sgn }
}

// ---------------------------------------------------------------------------
// 2. Signed Permutations & Mode-Permuting Isotopies (Spin(8) x| S_3^mode)
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct SP {
    pub pi: [usize; 8],
    pub s: [i32; 8],
}

impl SP {
    pub const ID: SP = SP {
        pi: [0, 1, 2, 3, 4, 5, 6, 7],
        s: [1; 8],
    };

    pub fn diag(s: [i32; 8]) -> Self {
        Self {
            pi: [0, 1, 2, 3, 4, 5, 6, 7],
            s,
        }
    }

    pub fn mul(self, o: Self) -> Self {
        let mut pi = [0usize; 8];
        let mut s = [0i32; 8];
        for i in 0..8 {
            pi[i] = self.pi[o.pi[i]];
            s[i] = o.s[i] * self.s[o.pi[i]];
        }
        Self { pi, s }
    }
}

pub type CanonKey = ([usize; 3], [usize; 8], [i32; 8], [usize; 8], [i32; 8], [usize; 8], [i32; 8]);

#[derive(Clone, Copy, Debug)]
pub struct SymElem {
    pub m: [SP; 3],
    pub mp: [usize; 3], // output mode k reads from input mode mp[k]
}

impl SymElem {
    pub const ID: SymElem = SymElem {
        m: [SP::ID; 3],
        mp: [0, 1, 2],
    };

    pub fn new(m0: SP, m1: SP, m2: SP, mp: [usize; 3]) -> Self {
        Self {
            m: [m0, m1, m2],
            mp,
        }
    }

    pub fn diag_g2(s: [i32; 8]) -> Self {
        let sp = SP::diag(s);
        Self::new(sp, sp, sp, [0, 1, 2])
    }

    pub fn moufang(k: usize, oct: &OctTables) -> Self {
        let mut l_pi = [0usize; 8];
        let mut l_s = [0i32; 8];
        let mut r_pi = [0usize; 8];
        let mut r_s = [0i32; 8];
        let mut b_pi = [0usize; 8];
        let mut b_s = [0i32; 8];
        for i in 0..8 {
            l_pi[i] = oct.idx[k][i];
            l_s[i] = oct.sgn[k][i];
            r_pi[i] = oct.idx[i][k];
            r_s[i] = oct.sgn[i][k];
            let j = oct.idx[k][i];
            let sj = oct.sgn[k][i];
            b_pi[i] = oct.idx[j][k];
            b_s[i] = sj * oct.sgn[j][k];
        }
        Self::new(
            SP { pi: l_pi, s: l_s },
            SP { pi: r_pi, s: r_s },
            SP { pi: b_pi, s: b_s },
            [0, 1, 2],
        )
    }

    pub fn mul(self, o: Self) -> Self {
        let m0 = self.m[0].mul(o.m[self.mp[0]]);
        let m1 = self.m[1].mul(o.m[self.mp[1]]);
        let m2 = self.m[2].mul(o.m[self.mp[2]]);
        let mp = [o.mp[self.mp[0]], o.mp[self.mp[1]], o.mp[self.mp[2]]];
        Self::new(m0, m1, m2, mp)
    }

    pub fn canon_key(self) -> CanonKey {
        let f0 = self.m[0].s[0];
        let f1 = self.m[1].s[0];
        let f2 = f0 * f1;
        let s0 = std::array::from_fn(|i| self.m[0].s[i] * f0);
        let s1 = std::array::from_fn(|i| self.m[1].s[i] * f1);
        let s2 = std::array::from_fn(|i| self.m[2].s[i] * f2);
        (self.mp, self.m[0].pi, s0, self.m[1].pi, s1, self.m[2].pi, s2)
    }

    pub fn apply_index_triple(self, a: usize, b: usize, c: usize) -> (usize, usize, usize, i32) {
        let inp = [a, b, c];
        let mut out = [0usize; 3];
        let mut sgn = 1i32;
        for k in 0..3 {
            let src = inp[self.mp[k]];
            out[k] = self.m[k].pi[src];
            sgn *= self.m[k].s[src];
        }
        (out[0], out[1], out[2], sgn)
    }

    pub fn is_in_g2(self) -> bool {
        self.mp == [0, 1, 2] && self.m[0] == self.m[1] && self.m[1] == self.m[2]
    }
}

pub fn verify_t_invariance(g: SymElem, oct: &OctTables) -> bool {
    for a in 0..8 {
        for b in 0..8 {
            for c in 0..8 {
                let (na, nb, nc, sgn) = g.apply_index_triple(a, b, c);
                if oct.t[na][nb][nc] != sgn * oct.t[a][b][c] {
                    return false;
                }
            }
        }
    }
    true
}

pub fn close_group(gens: &[SymElem], max_order: usize) -> Option<Vec<SymElem>> {
    let mut elems = vec![SymElem::ID];
    let mut seen = BTreeSet::new();
    seen.insert(SymElem::ID.canon_key());
    let mut i = 0;
    while i < elems.len() {
        let cur = elems[i];
        for &g in gens {
            let nxt = cur.mul(g);
            let k = nxt.canon_key();
            if seen.insert(k) {
                elems.push(nxt);
                if elems.len() > max_order {
                    return None;
                }
            }
        }
        i += 1;
    }
    Some(elems)
}

// ---------------------------------------------------------------------------
// 3. Exact Rational Q & Nullspace (for stabilizer character spaces)
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct Q {
    n: i128,
    d: i128,
}

fn gcd128(mut a: i128, mut b: i128) -> i128 {
    a = a.abs();
    b = b.abs();
    while b != 0 {
        let t = a % b;
        a = b;
        b = t;
    }
    if a == 0 { 1 } else { a }
}

impl Q {
    fn from_i32(v: i32) -> Self {
        Self { n: v as i128, d: 1 }
    }
    fn norm(n: i128, d: i128) -> Self {
        assert!(d != 0);
        if n == 0 {
            return Self { n: 0, d: 1 };
        }
        let s = if d < 0 { -1 } else { 1 };
        let g = gcd128(n, d);
        Self {
            n: s * (n / g),
            d: s * (d / g),
        }
    }
    fn sub(self, o: Self) -> Self {
        Self::norm(self.n * o.d - o.n * self.d, self.d * o.d)
    }
    fn mul(self, o: Self) -> Self {
        Self::norm(self.n * o.n, self.d * o.d)
    }
    fn div(self, o: Self) -> Self {
        Self::norm(self.n * o.d, self.d * o.n)
    }
}

fn rref_nullspace(rows: &[Vec<i32>], n_cols: usize) -> Vec<Vec<i32>> {
    let m = rows.len();
    let mut a: Vec<Vec<Q>> = rows
        .iter()
        .map(|r| r.iter().map(|&v| Q::from_i32(v)).collect())
        .collect();
    let mut pivots = Vec::new();
    let mut r = 0;
    for c in 0..n_cols {
        let mut piv = None;
        for i in r..m {
            if a[i][c].n != 0 {
                piv = Some(i);
                break;
            }
        }
        let Some(p) = piv else { continue };
        a.swap(r, p);
        let pv = a[r][c];
        for j in 0..n_cols {
            a[r][j] = a[r][j].div(pv);
        }
        for i in 0..m {
            if i != r && a[i][c].n != 0 {
                let f = a[i][c];
                for j in 0..n_cols {
                    let sub = f.mul(a[r][j]);
                    a[i][j] = a[i][j].sub(sub);
                }
            }
        }
        pivots.push(c);
        r += 1;
    }
    let piv_set: BTreeSet<usize> = pivots.iter().copied().collect();
    let mut basis = Vec::new();
    for fc in 0..n_cols {
        if piv_set.contains(&fc) {
            continue;
        }
        let mut vec = vec![Q::from_i32(0); n_cols];
        vec[fc] = Q::from_i32(1);
        for (row_idx, &pc) in pivots.iter().enumerate() {
            vec[pc] = Q {
                n: -a[row_idx][fc].n,
                d: a[row_idx][fc].d,
            };
        }
        let mut lcm_d = 1i128;
        for x in &vec {
            let g = gcd128(lcm_d, x.d);
            lcm_d = (lcm_d / g) * x.d;
        }
        let mut iv: Vec<i32> = vec.iter().map(|x| (x.n * (lcm_d / x.d)) as i32).collect();
        let mut g = 0i32;
        for &x in &iv {
            g = gcd128(g as i128, x as i128) as i32;
        }
        if g > 1 {
            for x in &mut iv {
                *x /= g;
            }
        }
        basis.push(iv);
    }
    basis
}

// ---------------------------------------------------------------------------
// 4. Active Equations & Orbit Types
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug)]
pub struct ActiveEq {
    pub a: usize,
    pub b: usize,
    pub c: usize,
    pub rhs: i32,
    pub orbit_size: usize,
}

pub fn compute_active_eqs(g_elems: &[SymElem], oct: &OctTables) -> Vec<ActiveEq> {
    let mut visited = [[[false; 8]; 8]; 8];
    let mut eqs = Vec::new();
    for a in 0..8 {
        for b in 0..8 {
            for c in 0..8 {
                if visited[a][b][c] {
                    continue;
                }
                let mut orbit: BTreeMap<(usize, usize, usize), i32> = BTreeMap::new();
                let mut canceling = false;
                for &g in g_elems {
                    let (na, nb, nc, sgn) = g.apply_index_triple(a, b, c);
                    if let Some(&prev) = orbit.get(&(na, nb, nc)) {
                        if prev != sgn {
                            canceling = true;
                        }
                    } else {
                        orbit.insert((na, nb, nc), sgn);
                    }
                }
                for &(na, nb, nc) in orbit.keys() {
                    visited[na][nb][nc] = true;
                }
                if !canceling {
                    eqs.push(ActiveEq {
                        a,
                        b,
                        c,
                        rhs: oct.t[a][b][c],
                        orbit_size: orbit.len(),
                    });
                } else {
                    assert_eq!(oct.t[a][b][c], 0, "Sign-canceling orbit has nonzero T_O!");
                }
            }
        }
    }
    eqs
}

#[derive(Clone, Debug)]
pub struct OrbitType {
    pub orbit_size: usize,
    pub coset_reps: Vec<SymElem>,
    pub basis: Option<Vec<Vec<i32>>>, // None = free 24-dim
    pub n_vars: usize,
    pub n_gauges: usize,
    pub label: String,
}

fn find_stabilizer_characters(h_sub: &[SymElem]) -> Vec<(Vec<Vec<i32>>, usize, Vec<[i32; 3]>)> {
    let mut gens = Vec::new();
    let mut cur_grp = vec![SymElem::ID];
    let mut cur_keys: BTreeSet<CanonKey> = [SymElem::ID.canon_key()].into_iter().collect();
    for &g in h_sub {
        if !cur_keys.contains(&g.canon_key()) {
            gens.push(g);
            cur_grp = close_group(&gens, h_sub.len()).unwrap();
            cur_keys = cur_grp.iter().map(|e| e.canon_key()).collect();
            if cur_grp.len() == h_sub.len() {
                break;
            }
        }
    }
    if gens.len() > 4 {
        return Vec::new();
    }
    let sign_triples = [[1, 1, 1], [1, -1, -1], [-1, 1, -1], [-1, -1, 1]];
    let n_combos = 1usize << (2 * gens.len());
    let mut valid = Vec::new();
    let mut seen_spaces: BTreeSet<Vec<Vec<i32>>> = BTreeSet::new();

    for mask in 0..n_combos {
        let mut choices = Vec::with_capacity(gens.len());
        let mut rows = Vec::new();
        for (gi, &g) in gens.iter().enumerate() {
            let st = sign_triples[(mask >> (2 * gi)) & 3];
            choices.push(st);
            for m in 0..3 {
                let src_m = g.mp[m];
                let mm = g.m[m];
                let mut inv_pi = [0usize; 8];
                let mut inv_s = [0i32; 8];
                for j in 0..8 {
                    inv_pi[mm.pi[j]] = j;
                    inv_s[mm.pi[j]] = mm.s[j];
                }
                for i in 0..8 {
                    let mut row = vec![0i32; 24];
                    row[src_m * 8 + inv_pi[i]] += inv_s[i];
                    row[m * 8 + i] -= st[m];
                    if row.iter().any(|&v| v != 0) {
                        rows.push(row);
                    }
                }
            }
        }
        let basis = rref_nullspace(&rows, 24);
        if basis.is_empty() {
            continue;
        }
        let has_u = basis.iter().any(|b| b[0..8].iter().any(|&v| v != 0));
        let has_v = basis.iter().any(|b| b[8..16].iter().any(|&v| v != 0));
        let has_w = basis.iter().any(|b| b[16..24].iter().any(|&v| v != 0));
        if !(has_u && has_v && has_w) {
            continue;
        }
        if seen_spaces.contains(&basis) {
            continue;
        }
        // Verify invariance under ALL elements of h_sub on a generic test vector
        let mut tv = [0i128; 24];
        for (bi, b) in basis.iter().enumerate() {
            let w_c = (bi as i128) * 7 + 3;
            for k in 0..24 {
                tv[k] += w_c * (b[k] as i128);
            }
        }
        if tv[0..8].iter().all(|&x| x == 0)
            || tv[8..16].iter().all(|&x| x == 0)
            || tv[16..24].iter().all(|&x| x == 0)
        {
            continue;
        }
        let mut ok_all = true;
        for &g in h_sub {
            let mut out = [[0i128; 8]; 3];
            for m in 0..3 {
                let src_m = g.mp[m];
                let mm = g.m[m];
                for j in 0..8 {
                    out[m][mm.pi[j]] = (mm.s[j] as i128) * tv[src_m * 8 + j];
                }
            }
            let mut ratios = [Q::from_i32(1); 3];
            for m in 0..3 {
                let mut rm = None;
                for i in 0..8 {
                    if tv[m * 8 + i] != 0 {
                        rm = Some(Q::norm(out[m][i], tv[m * 8 + i]));
                        break;
                    }
                }
                let Some(r_val) = rm else {
                    ok_all = false;
                    break;
                };
                for i in 0..8 {
                    let expected = r_val.mul(Q {
                        n: tv[m * 8 + i],
                        d: 1,
                    });
                    if expected.d != 1 || expected.n != out[m][i] {
                        ok_all = false;
                        break;
                    }
                }
                if !ok_all {
                    break;
                }
                ratios[m] = r_val;
            }
            if !ok_all {
                break;
            }
            let prod = ratios[0].mul(ratios[1]).mul(ratios[2]);
            if prod.n != 1 || prod.d != 1 {
                ok_all = false;
                break;
            }
        }
        if !ok_all {
            continue;
        }

        // Count independent mode components for exact scaling gauge DOFs
        let mut adj = [[false; 3]; 3];
        for b in &basis {
            let act: [bool; 3] = [
                b[0..8].iter().any(|&v| v != 0),
                b[8..16].iter().any(|&v| v != 0),
                b[16..24].iter().any(|&v| v != 0),
            ];
            for m1 in 0..3 {
                for m2 in 0..3 {
                    if act[m1] && act[m2] {
                        adj[m1][m2] = true;
                    }
                }
            }
        }
        let mut vis = [false; 3];
        let mut n_comp = 0usize;
        for m in 0..3 {
            if !vis[m] {
                n_comp += 1;
                let mut stack = vec![m];
                while let Some(c) = stack.pop() {
                    if !vis[c] {
                        vis[c] = true;
                        for nxt in 0..3 {
                            if adj[c][nxt] && !vis[nxt] {
                                stack.push(nxt);
                            }
                        }
                    }
                }
            }
        }
        let n_gauges = n_comp - 1;
        seen_spaces.insert(basis.clone());
        valid.push((basis, n_gauges, choices));
    }
    valid
}

pub fn find_orbit_types(g_elems: &[SymElem]) -> Vec<OrbitType> {
    let order = g_elems.len();
    let mut subgroups: BTreeMap<Vec<CanonKey>, Vec<SymElem>> = BTreeMap::new();
    let id_key = vec![SymElem::ID.canon_key()];
    subgroups.insert(id_key.clone(), vec![SymElem::ID]);
    let mut queue = vec![vec![SymElem::ID]];

    while let Some(h) = queue.pop() {
        let h_set: BTreeSet<CanonKey> = h.iter().map(|e| e.canon_key()).collect();
        for &g in g_elems {
            if h_set.contains(&g.canon_key()) {
                continue;
            }
            let mut gens = h.clone();
            gens.push(g);
            if let Some(h2) = close_group(&gens, order) {
                let mut k2: Vec<CanonKey> = h2.iter().map(|e| e.canon_key()).collect();
                k2.sort();
                if !subgroups.contains_key(&k2) {
                    subgroups.insert(k2, h2.clone());
                    queue.push(h2);
                }
            }
        }
    }

    // Precompute inverses in G
    let mut invs = Vec::with_capacity(order);
    let id_ck = SymElem::ID.canon_key();
    for &g in g_elems {
        let inv = g_elems
            .iter()
            .copied()
            .find(|&x| g.mul(x).canon_key() == id_ck)
            .unwrap();
        invs.push(inv);
    }

    let mut items: Vec<(usize, Vec<SymElem>)> = subgroups
        .into_values()
        .map(|h| (h.len(), h))
        .collect();
    items.sort_by(|a, b| b.0.cmp(&a.0));

    let mut otypes = Vec::new();
    let mut seen_sigs: BTreeSet<(Vec<CanonKey>, usize, usize, Vec<[i32; 3]>)> = BTreeSet::new();

    for (h_len, h) in items {
        let orb_size = order / h_len;
        if orb_size == order {
            otypes.push(OrbitType {
                orbit_size: orb_size,
                coset_reps: g_elems.to_vec(),
                basis: None,
                n_vars: 24,
                n_gauges: 2,
                label: format!("free_o{}", orb_size),
            });
            continue;
        }
        let chars = find_stabilizer_characters(&h);
        if chars.is_empty() {
            continue;
        }
        // Left coset reps
        let mut covered = BTreeSet::new();
        let mut coset_reps = Vec::new();
        for &g in g_elems {
            if !covered.contains(&g.canon_key()) {
                coset_reps.push(g);
                for &he in &h {
                    covered.insert(g.mul(he).canon_key());
                }
            }
        }
        assert_eq!(coset_reps.len(), orb_size);

        // Conjugacy class canonical key of H in G
        let mut conj_min: Option<Vec<CanonKey>> = None;
        for (gi, &g) in g_elems.iter().enumerate() {
            let g_inv = invs[gi];
            let mut ck: Vec<CanonKey> = h.iter().map(|&he| g.mul(he).mul(g_inv).canon_key()).collect();
            ck.sort();
            if conj_min.as_ref().map_or(true, |cur| ck < *cur) {
                conj_min = Some(ck);
            }
        }
        let cmin = conj_min.unwrap();

        for (ci, (basis, n_gauges, signs)) in chars.into_iter().enumerate() {
            let nv = basis.len();
            let sig = (cmin.clone(), nv, n_gauges, signs);
            if !seen_sigs.insert(sig) {
                continue;
            }
            otypes.push(OrbitType {
                orbit_size: orb_size,
                coset_reps: coset_reps.clone(),
                basis: Some(basis),
                n_vars: nv,
                n_gauges,
                label: format!("o{}_v{}_g{}_c{}", orb_size, nv, n_gauges, ci),
            });
        }
    }
    otypes
}

// ---------------------------------------------------------------------------
// 5. Ansatz Construction, Equivariance Check, CSR Flattening & Full-512 Eval
// ---------------------------------------------------------------------------

pub type LinVec = [Vec<(usize, f64)>; 8];

#[derive(Clone, Debug)]
pub struct LinTerm {
    pub m: [LinVec; 3],
}

fn apply_sp_lin(sp: SP, v: &LinVec) -> LinVec {
    let mut out: [BTreeMap<usize, f64>; 8] = std::array::from_fn(|_| BTreeMap::new());
    for j in 0..8 {
        let dst = sp.pi[j];
        let sj = sp.s[j] as f64;
        for &(var, coef) in &v[j] {
            *out[dst].entry(var).or_insert(0.0) += sj * coef;
        }
    }
    std::array::from_fn(|i| {
        out[i]
            .iter()
            .filter(|(_, c)| c.abs() > 1e-12)
            .map(|(&var, &c)| (var, c))
            .collect()
    })
}

fn apply_sym_term(g: SymElem, t: &LinTerm) -> LinTerm {
    LinTerm {
        m: [
            apply_sp_lin(g.m[0], &t.m[g.mp[0]]),
            apply_sp_lin(g.m[1], &t.m[g.mp[1]]),
            apply_sp_lin(g.m[2], &t.m[g.mp[2]]),
        ],
    }
}

#[derive(Clone, Debug)]
pub struct Ansatz {
    pub name: String,
    pub group_name: String,
    pub group_order: usize,
    pub rank: usize,
    pub n_vars: usize,
    pub n_gauge_dofs: usize,
    pub expected_dim: i32,
    pub partition_str: String,
    pub terms: Vec<LinTerm>,
    pub active_eqs: Vec<ActiveEq>,
}

#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct CudaEqEntry {
    pub a: i32,
    pub b: i32,
    pub c: i32,
    pub rhs: f32,
    pub weight: f32,
}

pub struct CsrSpec {
    pub eqs: Vec<CudaEqEntry>,
    pub row_ptr: Vec<i32>,
    pub col_var: Vec<i32>,
    pub col_coef: Vec<f32>,
}

impl Ansatz {
    pub fn build(
        name: String,
        group_name: String,
        group_order: usize,
        partition_str: String,
        selection: &[(&OrbitType, usize)],
        g_elems: &[SymElem],
        active_eqs: Vec<ActiveEq>,
    ) -> Option<Self> {
        let mut terms = Vec::new();
        let mut var_off = 0usize;
        let mut n_gauges = 0usize;
        for &(ot, cnt) in selection {
            for _ in 0..cnt {
                n_gauges += ot.n_gauges;
                let base_term = if let Some(ref basis) = ot.basis {
                    let mut m: [LinVec; 3] = std::array::from_fn(|_| std::array::from_fn(|_| Vec::new()));
                    for (bi, b) in basis.iter().enumerate() {
                        for i in 0..8 {
                            if b[i] != 0 {
                                m[0][i].push((var_off + bi, b[i] as f64));
                            }
                            if b[8 + i] != 0 {
                                m[1][i].push((var_off + bi, b[8 + i] as f64));
                            }
                            if b[16 + i] != 0 {
                                m[2][i].push((var_off + bi, b[16 + i] as f64));
                            }
                        }
                    }
                    var_off += basis.len();
                    LinTerm { m }
                } else {
                    let m: [LinVec; 3] = [
                        std::array::from_fn(|i| vec![(var_off + i, 1.0)]),
                        std::array::from_fn(|i| vec![(var_off + 8 + i, 1.0)]),
                        std::array::from_fn(|i| vec![(var_off + 16 + i, 1.0)]),
                    ];
                    var_off += 24;
                    LinTerm { m }
                };
                for &g in &ot.coset_reps {
                    terms.push(apply_sym_term(g, &base_term));
                }
            }
        }
        let n_vars = var_off;
        let rank = terms.len();
        let expected_dim = n_vars as i32 - n_gauges as i32 - active_eqs.len() as i32;

        // Check trivial algebraic contradictions
        for eq in &active_eqs {
            if eq.rhs == 0 {
                continue;
            }
            let can_be_nz = terms.iter().any(|t| {
                !t.m[0][eq.a].is_empty() && !t.m[1][eq.b].is_empty() && !t.m[2][eq.c].is_empty()
            });
            if !can_be_nz {
                return None;
            }
        }

        let ans = Ansatz {
            name,
            group_name,
            group_order,
            rank,
            n_vars,
            n_gauge_dofs: n_gauges,
            expected_dim,
            partition_str,
            terms,
            active_eqs,
        };
        ans.verify_equivariance(g_elems);
        Some(ans)
    }

    pub fn build_unconstrained(rank: usize, oct: &OctTables) -> Self {
        let mut terms = Vec::with_capacity(rank);
        for r in 0..rank {
            let off = r * 24;
            let m: [LinVec; 3] = [
                std::array::from_fn(|i| vec![(off + i, 1.0)]),
                std::array::from_fn(|i| vec![(off + 8 + i, 1.0)]),
                std::array::from_fn(|i| vec![(off + 16 + i, 1.0)]),
            ];
            terms.push(LinTerm { m });
        }
        let mut active_eqs = Vec::with_capacity(512);
        for a in 0..8 {
            for b in 0..8 {
                for c in 0..8 {
                    active_eqs.push(ActiveEq {
                        a,
                        b,
                        c,
                        rhs: oct.t[a][b][c],
                        orbit_size: 1,
                    });
                }
            }
        }
        let n_vars = rank * 24;
        let n_gauge_dofs = rank * 2;
        Ansatz {
            name: format!("UNCONSTRAINED_R{}", rank),
            group_name: "TRIVIAL".into(),
            group_order: 1,
            rank,
            n_vars,
            n_gauge_dofs,
            expected_dim: n_vars as i32 - n_gauge_dofs as i32 - 512,
            partition_str: format!("{}x1", rank),
            terms,
            active_eqs,
        }
    }

    pub fn verify_equivariance(&self, g_elems: &[SymElem]) {
        let x: Vec<f64> = (0..self.n_vars)
            .map(|i| ((i as f64 + 1.0) * 1.234567 + ((i * i) % 97) as f64 * 0.314159).sin())
            .collect();
        let d = self.eval_full_tensor(&x);
        let mut max_err = 0.0f64;
        for &g in g_elems {
            for a in 0..8 {
                for b in 0..8 {
                    for c in 0..8 {
                        let (na, nb, nc, sgn) = g.apply_index_triple(a, b, c);
                        let err = (d[na][nb][nc] - (sgn as f64) * d[a][b][c]).abs();
                        if err > max_err {
                            max_err = err;
                        }
                    }
                }
            }
        }
        assert!(
            max_err < 1e-10,
            "Ansatz {} failed {}-equivariance: max_err={}",
            self.name,
            self.group_name,
            max_err
        );
    }

    pub fn eval_factors(&self, x: &[f64]) -> Vec<[[f64; 8]; 3]> {
        let mut out = Vec::with_capacity(self.rank);
        for t in &self.terms {
            let mut fm = [[0.0f64; 8]; 3];
            for mode in 0..3 {
                for i in 0..8 {
                    let mut s = 0.0;
                    for &(var, c) in &t.m[mode][i] {
                        s += c * x[var];
                    }
                    fm[mode][i] = s;
                }
            }
            out.push(fm);
        }
        out
    }

    pub fn eval_full_tensor(&self, x: &[f64]) -> [[[f64; 8]; 8]; 8] {
        let fac = self.eval_factors(x);
        let mut d = [[[0.0f64; 8]; 8]; 8];
        for f in &fac {
            for a in 0..8 {
                let ua = f[0][a];
                if ua == 0.0 {
                    continue;
                }
                for b in 0..8 {
                    let uv = ua * f[1][b];
                    if uv == 0.0 {
                        continue;
                    }
                    for c in 0..8 {
                        d[a][b][c] += uv * f[2][c];
                    }
                }
            }
        }
        d
    }

    pub fn full_512_metrics(&self, x: &[f64], oct: &OctTables) -> (f64, f64, f64) {
        let fac = self.eval_factors(x);
        let mut d = [[[0.0f64; 8]; 8]; 8];
        let mut max_tn = 0.0f64;
        for f in &fac {
            let nu: f64 = f[0].iter().map(|v| v * v).sum::<f64>().sqrt();
            let nv: f64 = f[1].iter().map(|v| v * v).sum::<f64>().sqrt();
            let nw: f64 = f[2].iter().map(|v| v * v).sum::<f64>().sqrt();
            let tn = (nu * nv * nw).cbrt();
            if tn > max_tn {
                max_tn = tn;
            }
            for a in 0..8 {
                for b in 0..8 {
                    let uv = f[0][a] * f[1][b];
                    for c in 0..8 {
                        d[a][b][c] += uv * f[2][c];
                    }
                }
            }
        }
        let mut ss = 0.0f64;
        let mut linf = 0.0f64;
        for a in 0..8 {
            for b in 0..8 {
                for c in 0..8 {
                    let diff = (d[a][b][c] - oct.t[a][b][c] as f64).abs();
                    ss += diff * diff;
                    if diff > linf {
                        linf = diff;
                    }
                }
            }
        }
        (ss.sqrt(), linf, max_tn)
    }

    pub fn to_csr(&self) -> CsrSpec {
        let eqs: Vec<CudaEqEntry> = self
            .active_eqs
            .iter()
            .map(|e| CudaEqEntry {
                a: e.a as i32,
                b: e.b as i32,
                c: e.c as i32,
                rhs: e.rhs as f32,
                weight: (e.orbit_size as f64).sqrt() as f32,
            })
            .collect();
        let mut row_ptr = Vec::with_capacity(self.rank * 24 + 1);
        let mut col_var = Vec::new();
        let mut col_coef = Vec::new();
        row_ptr.push(0);
        for t in &self.terms {
            for mode in 0..3 {
                for i in 0..8 {
                    for &(var, c) in &t.m[mode][i] {
                        col_var.push(var as i32);
                        col_coef.push(c as f32);
                    }
                    row_ptr.push(col_var.len() as i32);
                }
            }
        }
        CsrSpec {
            eqs,
            row_ptr,
            col_var,
            col_coef,
        }
    }
}

/// Compute numerical rank of the full 512 x (24*R) unconstrained Jacobian at a
/// converged point via column-pivoted Householder QR (pure Rust, exact f64).
/// Returns (j_rk, kernel_dim, moduli_dim = kernel_dim - 2*R - 28).
pub fn full_jacobian_rank(ans: &Ansatz, x: &[f64]) -> (usize, usize, i32) {
    let fac = ans.eval_factors(x);
    let r = ans.rank;
    let ncols = r * 24;
    let nrows = 512usize;
    // Store column-major: col c is jac[c * nrows .. (c+1) * nrows]
    let mut cols: Vec<Vec<f64>> = vec![vec![0.0; nrows]; ncols];
    for ti in 0..r {
        let u = &fac[ti][0];
        let v = &fac[ti][1];
        let w = &fac[ti][2];
        for a in 0..8 {
            for b in 0..8 {
                for c in 0..8 {
                    let row = (a << 6) | (b << 3) | c;
                    cols[ti * 24 + a][row] = v[b] * w[c];
                    cols[ti * 24 + 8 + b][row] = u[a] * w[c];
                    cols[ti * 24 + 16 + c][row] = u[a] * v[b];
                }
            }
        }
    }
    // Modified Gram-Schmidt with column pivoting (fast & accurate for 512 x 576)
    let mut col_norms: Vec<f64> = cols
        .iter()
        .map(|col| col.iter().map(|v| v * v).sum::<f64>())
        .collect();
    let max_norm = col_norms.iter().copied().fold(0.0f64, f64::max).sqrt();
    let tol = (max_norm * 1e-7).max(1e-10);
    let tol2 = tol * tol;

    let mut q_basis: Vec<Vec<f64>> = Vec::with_capacity(nrows);
    let mut used = vec![false; ncols];
    for _step in 0..nrows.min(ncols) {
        let mut best_c = None;
        let mut best_n2 = tol2;
        for c in 0..ncols {
            if !used[c] && col_norms[c] > best_n2 {
                best_n2 = col_norms[c];
                best_c = Some(c);
            }
        }
        let Some(c) = best_c else { break };
        used[c] = true;
        // Re-orthogonalize twice for numerical stability
        let mut v = cols[c].clone();
        for _pass in 0..2 {
            for q in &q_basis {
                let dot: f64 = v.iter().zip(q.iter()).map(|(a, b)| a * b).sum();
                for (vi, &qi) in v.iter_mut().zip(q.iter()) {
                    *vi -= dot * qi;
                }
            }
        }
        let nrm = v.iter().map(|x| x * x).sum::<f64>().sqrt();
        if nrm <= tol {
            continue;
        }
        let inv = 1.0 / nrm;
        for vi in &mut v {
            *vi *= inv;
        }
        // Update remaining column projections
        for j in 0..ncols {
            if !used[j] && col_norms[j] > tol2 {
                let dot: f64 = cols[j].iter().zip(v.iter()).map(|(a, b)| a * b).sum();
                for (cj, &vi) in cols[j].iter_mut().zip(v.iter()) {
                    *cj -= dot * vi;
                }
                col_norms[j] = cols[j].iter().map(|x| x * x).sum::<f64>();
            }
        }
        q_basis.push(v);
    }
    let j_rk = q_basis.len();
    let kernel_dim = ncols - j_rk;
    let moduli = kernel_dim as i32 - (2 * r) as i32 - 28;
    (j_rk, kernel_dim, moduli)
}
