//! Target bases and at most two non-target helpers. All forms are
//! represented up to sign. A triple x ± y = ± z works in every direction.
use crate::Row;
#[path = "conversion.rs"]
pub mod conversion;
use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};

fn canonical(mut x: Row) -> Row {
    if x.iter().find(|&&v| v != 0).is_some_and(|&v| v < 0) {
        for v in &mut x {
            *v = -*v
        }
    }
    x
}
fn combine(a: Row, b: Row, s: i32) -> Row {
    canonical(std::array::from_fn(|i| a[i] + s * b[i]))
}
fn targets(rows: &[Row]) -> Vec<Row> {
    let mut t: Vec<_> = rows.iter().copied().map(canonical).collect();
    t.sort();
    t.dedup();
    t
}
fn unimodular(b: &[Row]) -> bool {
    let mut a = [[0i64; 9]; 9];
    for (dest, r) in a.iter_mut().zip(b) {
        *dest = r.map(i64::from)
    }
    let mut den = 1;
    for k in 0..9 {
        let Some(p) = (k..9).find(|&i| a[i][k] != 0) else {
            return false;
        };
        a.swap(k, p);
        for i in k + 1..9 {
            for j in k + 1..9 {
                a[i][j] = (a[i][j] * a[k][k] - a[i][k] * a[k][j]) / den;
            }
        }
        den = a[k][k];
    }
    den.abs() == 1
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct Cert {
    pub basis: Vec<Row>,
    pub steps: Vec<(usize, usize, i32)>,
}
impl Cert {
    pub fn check(&self, rows: &[Row], limit: usize, units: bool) -> bool {
        let t = targets(rows);
        if self.basis.len() != 9
            || self.steps.len() > limit
            || !self.basis.iter().all(|x| {
                if units {
                    conversion::allowed(x, &t)
                } else {
                    t.contains(x)
                }
            })
            || self.basis.iter().filter(|x| t.contains(x)).count() < 7
            || !unimodular(&self.basis)
        {
            return false;
        }
        let mut have = self.basis.clone();
        for &(a, b, s) in &self.steps {
            if a >= have.len() || b >= have.len() || !matches!(s, 1 | -1) {
                return false;
            }
            have.push(combine(have[a], have[b], s))
        }
        t.iter().all(|x| have.contains(x))
    }
}

// Pair masks for each non-target sum. Once a helper is available,
// each such pair becomes a bidirectional edge between its endpoints.
#[derive(Clone)]
struct Helper {
    value: Row,
    pairs: Vec<u32>,
}
fn graph(t: &[Row]) -> (Vec<u32>, Vec<Helper>) {
    let mut triples = vec![];
    let mut pairs = BTreeMap::<Row, Vec<u32>>::new();
    for i in 0..t.len() {
        for j in 0..i {
            for s in [-1, 1] {
                let v = combine(t[i], t[j], s);
                let mask = 1 << i | 1 << j;
                if let Some(k) = t.iter().position(|&x| x == v) {
                    if k < i && k < j {
                        triples.push(mask | 1 << k)
                    }
                } else {
                    pairs.entry(v).or_default().push(mask)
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
fn close(mut have: u32, triples: &[u32], edges: &[u32]) -> u32 {
    loop {
        let old = have;
        for &mask in triples {
            if (mask & have).count_ones() >= 2 {
                have |= mask
            }
        }
        for &mask in edges {
            if mask & have != 0 {
                have |= mask
            }
        }
        if old == have {
            return have;
        }
    }
}
fn bases(t: &[Row], triples: &[u32]) -> Vec<(u32, u32)> {
    let mut seen = HashMap::new();
    let mut mask = 511u32;
    while mask < 1 << t.len() {
        let closed = close(mask, triples, &[]);
        // Only one unimodular basis is needed per identical closure.
        let slot = seen.entry(closed).or_insert(0);
        if *slot == 0 && unimodular(&selected(t, mask)) {
            *slot = mask;
        }
        let low = 1u32 << mask.trailing_zeros();
        let next = mask + low;
        mask = next | (((mask ^ next) >> 2) / low);
    }
    let mut v: Vec<_> = seen.into_iter().filter(|&(_, b)| b != 0).collect();
    v.sort_unstable_by_key(|&(h, b)| (std::cmp::Reverse(h.count_ones()), b));
    v
}
fn selected(t: &[Row], mask: u32) -> Vec<Row> {
    t.iter()
        .enumerate()
        .filter_map(|(i, &r)| (mask >> i & 1 != 0).then_some(r))
        .collect()
}

// Reconstruct parents only for the winning state.
fn replay(t: &[Row], basis: u32, helpers: &[Row]) -> Cert {
    let mut have = selected(t, basis);
    let mut cert = Cert {
        basis: have.clone(),
        steps: vec![],
    };
    let mut pending = helpers.iter();
    while !t.iter().all(|x| have.contains(x)) {
        let mut choices = BTreeMap::new();
        for i in 0..have.len() {
            for j in 0..i {
                for s in [-1, 1] {
                    choices.insert(combine(have[i], have[j], s), (i, j, s));
                }
            }
        }
        let next = t
            .iter()
            .find(|x| !have.contains(x) && choices.contains_key(*x))
            .or_else(|| pending.next())
            .expect("unreachable target");
        cert.steps.push(choices[next]);
        have.push(*next);
    }
    cert
}

pub fn solve(rows: &[Row], limit: usize) -> Option<Cert> {
    let t = targets(rows);
    let d = t.len();
    if d < 9 || d > limit + 9 {
        return None;
    }
    let done = (1 << d) - 1;
    let (triples, helpers) = graph(&t);
    let states = bases(&t, &triples);
    if let Some(&(_, b)) = states.iter().find(|&&(h, _)| h == done) {
        return Some(replay(&t, b, &[]));
    }
    if d == limit + 9 {
        return None;
    }
    for h in &helpers {
        if h.pairs.len() < 2 {
            continue;
        }
        for &(m, b) in &states {
            if h.pairs.iter().any(|&p| m & p == p) && close(m, &triples, &h.pairs) == done {
                return Some(replay(&t, b, &[h.value]));
            }
        }
    }
    if d + 2 > limit + 9 {
        return None;
    }
    // Include the first helper as another vertex. This covers both a
    // second helper built from it and a target unlocked by both helpers.
    helpers.par_iter().find_map_any(|h| {
        let mut ext = t.clone();
        ext.push(h.value);
        let (rules, seconds) = graph(&ext);
        let seconds: Vec<_> = seconds.into_iter().filter(|x| x.pairs.len() >= 2).collect();
        let all = done | 1 << d;
        let mut seen = std::collections::HashSet::new();
        for &(m, b) in &states {
            if !h.pairs.iter().any(|&p| m & p == p) {
                continue;
            }
            let have = close(m | 1 << d, &rules, &[]);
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
                    return Some(replay(&t, b, &[h.value, k.value]));
                }
            }
        }
        None
    })
}

// Recover only the basis and the ordered helpers from the historical
// witness. Reconstruct the rest of the circuit using the new code.
#[cfg(test)]
pub fn from_log(rows: &[Row], block: &str) -> Cert {
    let parse = |s: &str| {
        canonical(
            s.split_whitespace()
                .map(|x| x.parse().unwrap())
                .collect::<Vec<_>>()
                .try_into()
                .unwrap(),
        )
    };
    let t = targets(rows);
    let mut mask = 0;
    let mut helpers = vec![];
    for line in block.lines().map(str::trim) {
        if let Some(v) = line.strip_prefix("basis: ") {
            mask |= 1 << t.iter().position(|&x| x == parse(v)).unwrap()
        } else if let Some((_, v)) = line.split_once(" -> [") {
            let r = parse(v.trim_end_matches(']'));
            if !t.contains(&r) {
                helpers.push(r)
            }
        }
    }
    replay(&t, mask, &helpers)
}
