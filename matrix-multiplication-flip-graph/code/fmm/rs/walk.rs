//! Reference CPU flip-graph walker over F2 (Kauers & Moosbauer, arXiv:2212.01175).
//!
//! Moves on a scheme `sum_t a_t (x) b_t (x) c_t`:
//! * **flip** on two terms sharing the factor in mode `d` (say `x = (a,b,c)`, `y = (a,b',c')`):
//!   `x <- (a, b+b', c)`, `y <- (a, b', c'+c)`; the orientation (which of the two other modes is
//!   added into which term) is chosen at random. Rank is unchanged.
//! * **reduction**: two terms that agree in two modes merge, `(a,b,c)+(a,b,c') = (a,b,c+c')`;
//!   a term with a zero factor is dropped. Rank decreases.
//! * **plus transition**: `(a,b,c)+(a',b',c') = (a+a',b,c) + (a',b+b',c) + (a',b',c+c')`
//!   (modes randomly permuted). Rank increases by one; used to leave plateaus.
//!
//! Flip candidates are found by random probing, like the "probe rounds" of the ALENEX GPU
//! kernels: pick a random term `x` and mode `d`; if another term shares `x`'s mode-`d` factor,
//! flip with a uniformly random such partner. The invariant maintained after every move is that
//! no two terms agree in two modes and no factor is zero (fully reduced scheme).

use crate::rng::Rng;
use crate::scheme::{Scheme, Term};
use std::collections::HashMap;
use std::hash::{BuildHasherDefault, Hasher};

/// Multiplicative hasher for u64 keys (factors are already well mixed bitmasks only after
/// scrambling, so we scramble here).
#[derive(Default)]
pub struct U64Hasher(u64);
impl Hasher for U64Hasher {
    fn finish(&self) -> u64 {
        self.0
    }
    fn write(&mut self, _: &[u8]) {
        unreachable!("only u64 keys are hashed")
    }
    #[inline]
    fn write_u64(&mut self, x: u64) {
        let z = (x ^ (x >> 29)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        self.0 = z ^ (z >> 32);
    }
}
type Index = HashMap<u64, Vec<u32>, BuildHasherDefault<U64Hasher>>;

#[derive(Clone, Copy, Debug)]
pub struct WalkParams {
    /// Probe attempts per step before the step counts as "no flip found".
    pub probes: u32,
    /// Flips without a reduction before a plus transition is applied.
    pub plateau: u64,
    /// Never let the rank exceed `best + slack` (otherwise reset to the walker's best scheme).
    pub slack: usize,
}

impl Default for WalkParams {
    fn default() -> Self {
        WalkParams { probes: 16, plateau: 100_000, slack: 2 }
    }
}

#[derive(Clone, Debug, Default)]
pub struct WalkStats {
    pub flips: u64,
    pub probe_misses: u64,
    pub reductions: u64,
    pub plus: u64,
    pub resets: u64,
}

pub struct Walker {
    pub terms: Vec<Term>,
    idx: [Index; 3],
    pub rng: Rng,
    pub stats: WalkStats,
    since_reduction: u64,
    /// worklist of term indices whose reducibility must be checked (kept consistent on removal)
    work: Vec<u32>,
}

impl Walker {
    pub fn new(scheme: &Scheme, seed: u64) -> Self {
        let mut w = Walker {
            terms: Vec::with_capacity(scheme.rank() + 16),
            idx: Default::default(),
            rng: Rng::new(seed),
            stats: WalkStats::default(),
            since_reduction: 0,
            work: Vec::new(),
        };
        w.load(&scheme.terms);
        w
    }

    pub fn load(&mut self, terms: &[Term]) {
        self.terms.clear();
        self.idx.iter_mut().for_each(|m| m.clear());
        for &t in terms {
            let i = self.terms.len() as u32;
            self.terms.push(t);
            for d in 0..3 {
                self.idx[d].entry(t[d]).or_default().push(i);
            }
        }
        // bring an arbitrary input into the reduced invariant
        self.work.extend(0..self.terms.len() as u32);
        self.drain_reductions();
        self.since_reduction = 0;
    }

    pub fn rank(&self) -> usize {
        self.terms.len()
    }

    #[inline]
    fn idx_remove(&mut self, d: usize, key: u64, i: u32) {
        let v = self.idx[d].get_mut(&key).expect("index out of sync");
        let pos = v.iter().position(|&x| x == i).expect("index out of sync");
        v.swap_remove(pos);
        if v.is_empty() {
            self.idx[d].remove(&key);
        }
    }

    #[inline]
    fn idx_rename(&mut self, d: usize, key: u64, from: u32, to: u32) {
        let v = self.idx[d].get_mut(&key).expect("index out of sync");
        let pos = v.iter().position(|&x| x == from).expect("index out of sync");
        v[pos] = to;
    }

    #[inline]
    fn set_factor(&mut self, i: u32, d: usize, new: u64) {
        let old = self.terms[i as usize][d];
        self.idx_remove(d, old, i);
        self.terms[i as usize][d] = new;
        self.idx[d].entry(new).or_default().push(i);
    }

    fn remove_term(&mut self, i: u32) {
        let t = self.terms[i as usize];
        for d in 0..3 {
            self.idx_remove(d, t[d], i);
        }
        let last = (self.terms.len() - 1) as u32;
        if i != last {
            let lt = self.terms[last as usize];
            for d in 0..3 {
                self.idx_rename(d, lt[d], last, i);
            }
            self.terms[i as usize] = lt;
        }
        self.terms.pop();
        // keep the worklist consistent: drop i, rename last -> i
        self.work.retain(|&x| x != i);
        for x in self.work.iter_mut() {
            if *x == last {
                *x = i;
            }
        }
    }

    fn add_term(&mut self, t: Term) -> u32 {
        let i = self.terms.len() as u32;
        self.terms.push(t);
        for d in 0..3 {
            self.idx[d].entry(t[d]).or_default().push(i);
        }
        i
    }

    /// Find a term `u != x` agreeing with `x` in two modes; returns (u, differing mode).
    fn find_partner(&self, x: u32) -> Option<(u32, usize)> {
        let t = self.terms[x as usize];
        for d in 0..3 {
            if let Some(v) = self.idx[d].get(&t[d]) {
                if v.len() < 2 {
                    continue;
                }
                let (e, f) = ((d + 1) % 3, (d + 2) % 3);
                for &u in v {
                    if u == x {
                        continue;
                    }
                    let tu = self.terms[u as usize];
                    if tu[e] == t[e] {
                        return Some((u, f));
                    }
                    if tu[f] == t[f] {
                        return Some((u, e));
                    }
                }
            }
        }
        None
    }

    /// Process the worklist until the scheme is fully reduced. Returns the number of rank drops.
    fn drain_reductions(&mut self) -> u64 {
        let mut drops = 0;
        while let Some(x) = self.work.pop() {
            if x as usize >= self.terms.len() {
                continue;
            }
            let t = self.terms[x as usize];
            if t.iter().any(|&f| f == 0) {
                self.remove_term(x);
                drops += 1;
                continue;
            }
            if let Some((u, g)) = self.find_partner(x) {
                // x + u merge into u (mode g summed); x disappears
                let new = self.terms[u as usize][g] ^ t[g];
                let last = (self.terms.len() - 1) as u32;
                self.remove_term(x);
                let u = if u == last { x } else { u };
                self.set_factor(u, g, new);
                self.work.push(u);
                drops += 1;
            }
        }
        drops
    }

    /// One probe: attempts a random flip. Returns true if a flip was applied.
    #[inline]
    fn probe_flip(&mut self) -> bool {
        let r = self.terms.len();
        let x = self.rng.below(r) as u32;
        let d = self.rng.below(3);
        let key = self.terms[x as usize][d];
        let v = &self.idx[d][&key];
        let len = v.len();
        if len < 2 {
            return false;
        }
        let mut j = self.rng.below(len - 1);
        if v[j] == x {
            j = len - 1;
        }
        let y = v[j];
        let (e, f) = if self.rng.coin() { ((d + 1) % 3, (d + 2) % 3) } else { ((d + 2) % 3, (d + 1) % 3) };
        let tx = self.terms[x as usize];
        let ty = self.terms[y as usize];
        self.set_factor(x, e, tx[e] ^ ty[e]);
        self.set_factor(y, f, ty[f] ^ tx[f]);
        self.work.push(x);
        self.work.push(y);
        true
    }

    /// Plus transition on two random terms differing in all modes. Returns false if none found quickly.
    fn plus(&mut self) -> bool {
        let r = self.terms.len();
        if r < 2 {
            return false;
        }
        for _ in 0..64 {
            let x = self.rng.below(r);
            let y = self.rng.below(r);
            let (tx, ty) = (self.terms[x], self.terms[y]);
            if x == y || (0..3).any(|d| tx[d] == ty[d]) {
                continue;
            }
            // random cyclic rotation of modes: (p,q,s)
            let rot = self.rng.below(3);
            let (p, q, s) = (rot, (rot + 1) % 3, (rot + 2) % 3);
            // x:(a,b,c), y:(a',b',c') -> (a+a',b,c) + (a',b+b',c) + (a',b',c+c')
            let (x32, y32) = (x as u32, y as u32);
            self.set_factor(x32, p, tx[p] ^ ty[p]);
            let mut mid = ty;
            mid[q] = tx[q] ^ ty[q];
            mid[s] = tx[s];
            self.set_factor(y32, s, tx[s] ^ ty[s]);
            let z = self.add_term(mid);
            self.work.extend([x32, y32, z]);
            self.drain_reductions();
            return true;
        }
        false
    }

    /// Run `steps` steps (a step = up to `probes` probe attempts ending in a flip, or a miss).
    /// Calls `on_improve(rank, terms)` whenever the walker's rank drops below `best`.
    /// Returns early when `target` is reached.
    pub fn run(
        &mut self,
        steps: u64,
        p: &WalkParams,
        best: &mut Vec<Term>,
        target: usize,
        mut on_improve: impl FnMut(&[Term]),
    ) {
        for _ in 0..steps {
            let mut flipped = false;
            for _ in 0..p.probes {
                if self.probe_flip() {
                    flipped = true;
                    break;
                }
            }
            if flipped {
                self.stats.flips += 1;
                let drops = self.drain_reductions();
                if drops > 0 {
                    self.stats.reductions += drops;
                    self.since_reduction = 0;
                    if self.rank() < best.len() {
                        best.clear();
                        best.extend_from_slice(&self.terms);
                        on_improve(&self.terms);
                        if self.rank() <= target {
                            return;
                        }
                    }
                } else {
                    self.since_reduction += 1;
                }
            } else {
                self.stats.probe_misses += 1;
                self.since_reduction += 1;
            }
            if self.since_reduction >= p.plateau {
                self.since_reduction = 0;
                if self.rank() + 1 > best.len() + p.slack {
                    let b = best.clone();
                    self.load(&b);
                    self.stats.resets += 1;
                } else if self.plus() {
                    self.stats.plus += 1;
                }
            }
        }
    }

    pub fn scheme(&self, fmt: crate::scheme::Format) -> Scheme {
        Scheme { fmt, ring: crate::scheme::Ring::F2, terms: self.terms.clone() }
    }

    /// Debug check: index consistency + reduced invariant.
    pub fn check_invariants(&self) -> Result<(), String> {
        for d in 0..3 {
            let n: usize = self.idx[d].values().map(|v| v.len()).sum();
            if n != self.terms.len() {
                return Err(format!("mode {d}: index holds {n} entries, {} terms", self.terms.len()));
            }
            for (k, v) in &self.idx[d] {
                for &i in v {
                    if self.terms[i as usize][d] != *k {
                        return Err(format!("mode {d}: index entry {i} stale"));
                    }
                }
            }
        }
        for x in 0..self.terms.len() as u32 {
            if self.terms[x as usize].iter().any(|&f| f == 0) {
                return Err(format!("term {x} has a zero factor"));
            }
            if let Some((u, _)) = self.find_partner(x) {
                return Err(format!("terms {x} and {u} agree in two modes"));
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scheme::Format;

    #[test]
    fn walk_preserves_validity() {
        for (m, n, p) in [(2, 2, 2), (3, 3, 3), (2, 3, 4), (4, 4, 4)] {
            let fmt = Format::new(m, n, p).unwrap();
            let start = Scheme::naive(fmt);
            let mut w = Walker::new(&start, 42 + m as u64);
            let params = WalkParams { probes: 8, plateau: 500, slack: 3 };
            let mut best = start.terms.clone();
            for _ in 0..20 {
                w.run(2_000, &params, &mut best, 0, |_| {});
                w.check_invariants().unwrap();
                w.scheme(fmt).verify().unwrap();
                Scheme { fmt, ring: crate::scheme::Ring::F2, terms: best.clone() }.verify().unwrap();
            }
        }
    }

    #[test]
    fn finds_strassen_rank() {
        let fmt = Format::new(2, 2, 2).unwrap();
        let start = Scheme::naive(fmt);
        let mut w = Walker::new(&start, 7);
        let mut best = start.terms.clone();
        w.run(2_000_000, &WalkParams { probes: 8, plateau: 2_000, slack: 2 }, &mut best, 7, |_| {});
        assert_eq!(best.len(), 7);
        Scheme { fmt, ring: crate::scheme::Ring::F2, terms: best }.verify().unwrap();
    }
}
