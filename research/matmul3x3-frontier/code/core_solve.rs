//! Deterministic target-basis and chain solver for `core` mode.
//!
//! Basis search and helper closure logic are adapted from
//! `research/i12w219c23fg-ring51/code/ring51/search.rs`, replacing parallel
//! `find_map_any` with deterministic ordered iteration so checkpoint restarts
//! remain byte-for-byte reproducible across thread counts.
//!
//! Added fast exact pruning (F_2 triple-rank bounds, mandatory zero-degree basis
//! vertices, and lazy basis enumeration) to avoid enumerating C(d, 9) subsets on
//! legs that cannot close within the remaining helper budget.
use crate::engine::{Basis, F2Model, Hit, Model, Row, Step, norm, sum};
use std::collections::{BTreeMap, HashMap, HashSet};

/// Exact integer Bareiss determinant check for |det(B)| == 1.
pub fn unimodular(b: &[Row]) -> bool {
    if b.len() != 9 {
        return false;
    }
    let mut a = [[0i128; 9]; 9];
    for (dest, r) in a.iter_mut().zip(b) {
        *dest = r.map(i128::from);
    }
    let mut den = 1i128;
    for k in 0..9 {
        let Some(p) = (k..9).find(|&i| a[i][k] != 0) else {
            return false;
        };
        a.swap(k, p);
        for i in k + 1..9 {
            for j in k + 1..9 {
                let num = a[i][j] * a[k][k] - a[i][k] * a[k][j];
                if num % den != 0 {
                    return false;
                }
                a[i][j] = num / den;
            }
        }
        den = a[k][k];
    }
    den.abs() == 1
}

fn unique_targets(rows: &[Row]) -> Vec<Row> {
    let mut t: Vec<Row> = rows.iter().copied().map(norm).collect();
    t.sort_unstable();
    t.dedup();
    t
}

/// F_2 rank of a slice of u32 incidence masks.
/// Each addition step yields a triple whose production-order row is independent mod 2,
/// so rank < (forms - 9) proves no 9-element basis can close the set with those triples.
fn rank_f2(rows: &[u32]) -> usize {
    let mut pivots = [0u32; 32];
    let mut n = 0;
    for &row in rows {
        let mut r = row;
        while r != 0 {
            let slot = &mut pivots[r.trailing_zeros() as usize];
            if *slot == 0 {
                *slot = r;
                n += 1;
                break;
            }
            r ^= *slot;
        }
    }
    n
}

#[derive(Clone)]
struct Helper {
    value: Row,
    pairs: Vec<u32>,
}

fn triples_only(t: &[Row]) -> Vec<u32> {
    let mut triples = Vec::new();
    for i in 0..t.len() {
        for j in 0..i {
            for s in [-1, 1] {
                let v = norm(sum(t[i], t[j], s));
                if v == [0; 9] {
                    continue;
                }
                if let Some(k) = t.iter().position(|&x| x == v)
                    && k < i
                    && k < j
                {
                    triples.push((1u32 << i) | (1u32 << j) | (1u32 << k));
                }
            }
        }
    }
    triples
}

fn graph(t: &[Row]) -> (Vec<u32>, Vec<Helper>) {
    let mut triples = Vec::new();
    let mut pairs = BTreeMap::<Row, Vec<u32>>::new();
    for i in 0..t.len() {
        for j in 0..i {
            for s in [-1, 1] {
                let v = norm(sum(t[i], t[j], s));
                if v == [0; 9] {
                    continue;
                }
                let mask = (1u32 << i) | (1u32 << j);
                if let Some(k) = t.iter().position(|&x| x == v) {
                    if k < i && k < j {
                        triples.push(mask | (1u32 << k));
                    }
                } else {
                    pairs.entry(v).or_default().push(mask);
                }
            }
        }
    }
    (
        triples,
        pairs
            .into_iter()
            .map(|(value, pairs)| Helper { value, pairs })
            .collect(),
    )
}

#[inline]
fn close(mut have: u32, triples: &[u32], edges: &[u32]) -> u32 {
    loop {
        let old = have;
        for &mask in triples {
            if (mask & have).count_ones() >= 2 {
                have |= mask;
            }
        }
        for &mask in edges {
            if mask & have != 0 {
                have |= mask;
            }
        }
        if old == have {
            return have;
        }
    }
}

fn selected(t: &[Row], mask: u32) -> Vec<Row> {
    t.iter()
        .enumerate()
        .filter_map(|(i, &r)| (mask >> i & 1 != 0).then_some(r))
        .collect()
}

/// Enumerate subsets of size `choose` chosen from the bit positions in `pool`,
/// OR-ing each subset with `fixed`. Returns true if visitor stops early.
fn for_each_basis(pool: u32, choose: usize, fixed: u32, mut visit: impl FnMut(u32) -> bool) {
    let mut bits = [0u32; 32];
    let mut n = 0usize;
    let mut p = pool;
    while p != 0 {
        let b = p.trailing_zeros();
        bits[n] = 1u32 << b;
        n += 1;
        p &= p - 1;
    }
    if choose > n {
        return;
    }
    if choose == 0 {
        let _ = visit(fixed);
        return;
    }
    let mut mask = (1u32 << choose) - 1;
    let limit = 1u32 << n;
    while mask < limit {
        let mut full = fixed;
        let mut m = mask;
        while m != 0 {
            full |= bits[m.trailing_zeros() as usize];
            m &= m - 1;
        }
        if visit(full) {
            return;
        }
        let low = 1u32 << mask.trailing_zeros();
        let next = mask + low;
        mask = next | (((mask ^ next) >> 2) / low);
    }
}

fn replay(t: &[Row], basis_mask: u32, helpers: &[Row]) -> (Basis, Vec<Step>) {
    let mut have = selected(t, basis_mask);
    let basis: Basis = have.clone().try_into().expect("9-row basis");
    let mut steps = Vec::new();
    let mut pending = helpers.iter();
    while !t.iter().all(|x| have.contains(x)) {
        let mut choices = BTreeMap::new();
        for i in 0..have.len() {
            for j in 0..i {
                for s in [-1, 1] {
                    choices.insert(norm(sum(have[i], have[j], s)), (i, j, s));
                }
            }
        }
        let next = t
            .iter()
            .find(|x| !have.contains(x) && choices.contains_key(*x))
            .or_else(|| pending.next())
            .expect("unreachable target");
        steps.push(choices[next]);
        have.push(*next);
    }
    (basis, steps)
}

struct PreparedLeg {
    t: Vec<Row>,
    done: u32,
    triples: Vec<u32>,
    helpers: Option<Vec<Helper>>,
    triple_rank: usize,
    covered_by_triples: u32,
    states: Option<Vec<(u32, u32)>>,
}

impl PreparedLeg {
    fn new(t: Vec<Row>) -> Option<Self> {
        if t.len() < 9 || t.len() >= 32 {
            return None;
        }
        let done = (1u32 << t.len()) - 1;
        let triples = triples_only(&t);
        let triple_rank = rank_f2(&triples);
        let covered_by_triples = triples.iter().fold(0u32, |acc, &m| acc | m);
        Some(Self {
            t,
            done,
            triples,
            helpers: None,
            triple_rank,
            covered_by_triples,
            states: None,
        })
    }

    fn ensure_helpers(&mut self) {
        if self.helpers.is_none() {
            let (_, helpers) = graph(&self.t);
            self.helpers = Some(helpers);
        }
    }

    /// Exact 0-helper check with triple-rank and fixed-vertex pruning.
    /// Does not build the full closure HashMap.
    fn try_zero(&self) -> Option<(Basis, Vec<Step>)> {
        let need = self.t.len() - 9;
        if self.triple_rank < need {
            return None;
        }
        let fixed = self.done & !self.covered_by_triples;
        let fcount = fixed.count_ones() as usize;
        if fcount > 9 {
            return None;
        }
        let choose = 9 - fcount;
        let mut found = None;
        for_each_basis(self.covered_by_triples, choose, fixed, |mask| {
            if close(mask, &self.triples, &[]) == self.done && unimodular(&selected(&self.t, mask))
            {
                found = Some(mask);
                return true;
            }
            false
        });
        found.map(|b| replay(&self.t, b, &[]))
    }

    fn ensure_states(&mut self) -> &[(u32, u32)] {
        if self.states.is_none() {
            let mut seen = HashMap::new();
            let mut mask = 511u32;
            let limit = 1u32 << self.t.len();
            while mask < limit {
                let closed = close(mask, &self.triples, &[]);
                let slot = seen.entry(closed).or_insert(0u32);
                if *slot == 0 && unimodular(&selected(&self.t, mask)) {
                    *slot = mask;
                }
                let low = 1u32 << mask.trailing_zeros();
                let next = mask + low;
                mask = next | (((mask ^ next) >> 2) / low);
            }
            let mut v: Vec<_> = seen.into_iter().filter(|&(_, b)| b != 0).collect();
            v.sort_unstable_by_key(|&(h, b)| (std::cmp::Reverse(h.count_ones()), b));
            self.states = Some(v);
        }
        self.states.as_deref().unwrap()
    }

    fn try_one(&mut self) -> Option<(Basis, Vec<Step>)> {
        self.ensure_helpers();
        let helpers = self.helpers.as_deref().unwrap();
        let d = self.t.len();
        let need_ext = d - 8;
        // Fast necessary check: adding one helper can raise F_2 rank by at most h.pairs.len().
        let max_pairs = helpers
            .iter()
            .filter(|h| h.pairs.len() >= 2)
            .map(|h| h.pairs.len())
            .max()
            .unwrap_or(0);
        if max_pairs < 2 || self.triple_rank + max_pairs < need_ext {
            return None;
        }
        // Check individual helpers with exact F_2 rank in the extended (d + 1) space before enumerating bases.
        let viable: Vec<usize> = helpers
            .iter()
            .enumerate()
            .filter(|(_, h)| {
                if h.pairs.len() < 2 || self.triple_rank + h.pairs.len() < need_ext {
                    return false;
                }
                let mut ext = self.triples.clone();
                let hbit = 1u32 << d;
                for &p in &h.pairs {
                    ext.push(p | hbit);
                }
                rank_f2(&ext) >= need_ext
            })
            .map(|(i, _)| i)
            .collect();
        if viable.is_empty() {
            return None;
        }
        self.ensure_states();
        let states = self.states.as_deref().unwrap();
        let helpers = self.helpers.as_deref().unwrap();
        for hi in viable {
            let h = &helpers[hi];
            for &(m, b) in states {
                if h.pairs.iter().any(|&p| m & p == p)
                    && close(m, &self.triples, &h.pairs) == self.done
                {
                    return Some(replay(&self.t, b, &[h.value]));
                }
            }
        }
        None
    }

    fn try_two(&mut self) -> Option<(Basis, Vec<Step>)> {
        let d = self.t.len();
        if d + 1 >= 32 {
            return None;
        }
        self.ensure_helpers();
        let need_ext2 = d - 7;
        let all = self.done | (1u32 << d);
        let helpers = self.helpers.clone().unwrap();
        let states = self.ensure_states().to_vec();
        for h in &helpers {
            if h.pairs.is_empty() {
                continue;
            }
            let mut ext = self.t.clone();
            ext.push(h.value);
            let (rules, seconds) = graph(&ext);
            let base_rank = rank_f2(&rules);
            let seconds: Vec<_> = seconds
                .into_iter()
                .filter(|x| x.pairs.len() >= 2 && base_rank + x.pairs.len() >= need_ext2)
                .collect();
            if seconds.is_empty() {
                continue;
            }
            let mut seen = HashSet::new();
            for &(m, b) in &states {
                if !h.pairs.iter().any(|&p| m & p == p) {
                    continue;
                }
                let have = close(m | (1u32 << d), &rules, &[]);
                if !seen.insert(have) {
                    continue;
                }
                for k in &seconds {
                    if !k.pairs.iter().any(|&p| have & p == p)
                        || !k.pairs.iter().any(|&p| (have & p).count_ones() == 1)
                    {
                        continue;
                    }
                    if close(have, &rules, &k.pairs) == all {
                        return Some(replay(&self.t, b, &[h.value, k.value]));
                    }
                }
            }
        }
        None
    }
}

/// Fast 0-helper target-basis check for a single leg.
#[allow(dead_code)]
pub fn try_zero_leg(rows: &[Row]) -> Option<(Basis, Vec<Step>)> {
    let prep = PreparedLeg::new(unique_targets(rows))?;
    prep.try_zero()
}

/// Solve a signed model with any unimodular target basis per leg and at most `cap` total additions.
/// Uses exact `d_A + d_B + d_C - 13 <= cap` pruning and staged 0 -> 1 -> 2 helper search.
pub fn solve_core(model: &Model, cap: usize) -> Option<Hit> {
    let target_sets = [
        unique_targets(&model[0]),
        unique_targets(&model[1]),
        unique_targets(&model[2]),
    ];
    if target_sets.iter().any(|t| t.len() < 9) {
        return None;
    }
    let min_cost = target_sets.iter().map(Vec::len).sum::<usize>() - 13;
    if min_cost > cap {
        return None;
    }
    let total_slack = cap - min_cost;

    let mut prepared: [Option<PreparedLeg>; 3] = [None, None, None];
    let mut solved: [Option<(Basis, Vec<Step>)>; 3] = [None, None, None];
    let mut min_slack = [0usize; 3];

    // Stage 0: prepare legs and check 0-helper closures with instant rank/degree pruning.
    let [t0, t1, t2] = target_sets;
    for (l, ts) in [t0, t1, t2].into_iter().enumerate() {
        let prep = PreparedLeg::new(ts)?;
        if let Some(res) = prep.try_zero() {
            solved[l] = Some(res);
        } else {
            min_slack[l] = 1;
            if min_slack.iter().sum::<usize>() > total_slack {
                return None;
            }
        }
        prepared[l] = Some(prep);
    }

    // Stage 1: try 1 helper on unsolved legs; any failure raises that leg's minimum slack to 2.
    for l in 0..3 {
        if solved[l].is_some() {
            continue;
        }
        let prep = prepared[l].as_mut().unwrap();
        if let Some(res) = prep.try_one() {
            solved[l] = Some(res);
        } else {
            min_slack[l] = 2;
            if min_slack.iter().sum::<usize>() > total_slack {
                return None;
            }
        }
    }

    // Stage 2: run deterministic 2-helper search only when the global slack budget still allows it.
    for l in 0..3 {
        if solved[l].is_some() {
            continue;
        }
        let prep = prepared[l].as_mut().unwrap();
        let res = prep.try_two()?;
        solved[l] = Some(res);
    }

    let [Some((b0, s0)), Some((b1, s1)), Some((b2, s2))] = solved else {
        unreachable!();
    };
    let hit = Hit {
        model: *model,
        bases: [b0, b1, b2],
        steps: [s0, s1, s2],
    };
    (hit.cost() <= cap).then_some(hit)
}

/// Format a binary F_2 model as the 621-digit string expected by `ring51/lift.rs`.
pub fn f2_bits(m: &F2Model) -> String {
    let mut s = String::with_capacity(621);
    for leg in m {
        for &row in leg {
            for k in 0..9 {
                s.push(if (row >> k) & 1 != 0 { '1' } else { '0' });
            }
        }
    }
    s
}

/// Lift an F_2 scheme through `ring51/lift.rs` into all valid sign-orbit representatives.
pub fn lift_f2(m: &F2Model) -> Result<Vec<Model>, String> {
    let bits = f2_bits(m);
    let space = crate::lift::Space::new(&bits)?;
    Ok(space.models())
}
