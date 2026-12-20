use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
pub type Row = [i32; 9];
pub type Model = [[Row; 23]; 3];
type Basis = [Row; 9];
type Step = (usize, usize, i32);

#[derive(Clone, Deserialize)]
pub struct Start {
    pub model: Model,
    pub bases: [Basis; 3],
}
pub fn starts(core: bool) -> Vec<Start> {
    let mut seeds: Vec<Start> = [
        include_str!("../fixtures/flat.json"),
        include_str!("../fixtures/core.json"),
        include_str!("../fixtures/alt.json"),
    ]
    .map(|s| serde_json::from_str(s).unwrap())
    .into();
    if !core {
        seeds.truncate(1);
    }
    for seed in &mut seeds {
        assert!(super::lift::valid(&seed.model));
        if !core {
            seed.bases = [std::array::from_fn(|i| std::array::from_fn(|j| (i == j) as i32)); 3];
        }
    }
    seeds
}
fn sign(x: Row) -> i32 {
    if x.into_iter().find(|&v| v != 0).unwrap_or(0) < 0 {
        -1
    } else {
        1
    }
}
fn norm(x: Row) -> Row {
    let s = sign(x);
    x.map(|v| v * s)
}
fn sum(x: Row, y: Row, s: i32) -> Row {
    std::array::from_fn(|i| x[i] + s * y[i])
}
pub fn key(m: &Model) -> [[Row; 3]; 23] {
    let mut terms = std::array::from_fn(|i| {
        let s = sign(m[0][i]) * sign(m[1][i]);
        [norm(m[0][i]), norm(m[1][i]), m[2][i].map(|v| v * s)]
    });
    terms.sort_unstable();
    terms
}
fn targets(leg: &[Row; 23], b: &Basis) -> Vec<Row> {
    let mut t = Vec::new();
    for &x in leg {
        let y = norm(x);
        if !b.contains(&y) && !t.contains(&y) {
            t.push(y)
        }
    }
    t
}
fn floor(m: &Model, b: &[Basis; 3]) -> usize {
    14 + (0..3).map(|i| targets(&m[i], &b[i]).len()).sum::<usize>()
}

// Close all reachable targets first. A helper is tried when it immediately
// unlocks a target. Bound branching to keep walk latency predictable.
fn chain(
    mut have: Vec<Row>,
    mut need: Vec<Row>,
    left: usize,
    mut steps: Vec<Step>,
    fuel: &mut usize,
) -> Option<Vec<Step>> {
    if *fuel == 0 {
        return None;
    }
    *fuel -= 1;
    let mut rules = HashMap::new();
    let mut i = 0;
    while i < have.len() {
        for j in 0..i {
            for s in [-1, 1] {
                let v = norm(sum(have[i], have[j], s));
                if let Some(k) = need.iter().position(|&x| x == v) {
                    have.push(need.swap_remove(k));
                    steps.push((i, j, s));
                    if need.is_empty() {
                        return Some(steps);
                    }
                } else if left > 0 {
                    rules.entry(v).or_insert((i, j, s));
                }
            }
        }
        i += 1;
    }
    if need.is_empty() {
        return Some(steps);
    }
    if left == 0 {
        return None;
    }
    let mut choices = Vec::new();
    for &x in &need {
        for &y in &have {
            for s in [-1, 1] {
                let h = norm(sum(x, y, s));
                if let Some(&step) = rules.get(&h) {
                    choices.push((h, step))
                }
            }
        }
    }
    choices.sort_unstable();
    choices.dedup();
    for (h, step) in choices {
        let mut a = have.clone();
        a.push(h);
        let mut path = steps.clone();
        path.push(step);
        if let Some(z) = chain(a, need.clone(), left - 1, path, fuel) {
            return Some(z);
        }
        if *fuel == 0 {
            break;
        }
    }
    None
}

#[derive(Clone, Serialize, Deserialize, Debug, PartialEq)]
pub struct Hit {
    pub model: Model,
    pub bases: [Basis; 3],
    pub steps: [Vec<Step>; 3],
}
impl Hit {
    pub fn cost(&self) -> usize {
        14 + self.steps.iter().map(Vec::len).sum::<usize>()
    }
    pub fn check(&self, seeds: &[Start]) -> bool {
        if !seeds.iter().any(|s| s.bases == self.bases) || !super::lift::valid(&self.model) {
            return false;
        }
        for l in 0..3 {
            let mut have = self.bases[l].to_vec();
            for &(i, j, s) in &self.steps[l] {
                if i >= have.len() || j >= have.len() || s.abs() != 1 {
                    return false;
                }
                have.push(norm(sum(have[i], have[j], s)));
            }
            if self.model[l].iter().any(|&v| !have.contains(&norm(v))) {
                return false;
            }
        }
        true
    }
}
fn solve(m: &Model, b: &[Basis; 3], cap: usize) -> Option<Hit> {
    let mut slack = cap.checked_sub(floor(m, b))?;
    let mut steps = std::array::from_fn(|_| vec![]);
    for l in 0..3 {
        let t = targets(&m[l], &b[l]);
        let n = t.len();
        steps[l] =
            (0..=slack.min(4)).find_map(|k| chain(b[l].to_vec(), t.clone(), k, vec![], &mut 96))?;
        slack -= steps[l].len() - n;
    }
    Some(Hit {
        model: *m,
        bases: *b,
        steps,
    })
}

struct Random(u64);
impl Random {
    fn pick(&mut self, n: usize) -> usize {
        self.0 = self.0.wrapping_add(0x9e3779b97f4a7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d049bb133111eb);
        ((z ^ (z >> 31)) as usize) % n
    }
}
// For a shared factor x, replace y*z + u*v by
// (y+s*u)*z + u*(v-s*z), absorbing the sign of the shared factor.
fn flip(m: &Model, r: &mut Random) -> Option<Model> {
    let mut pairs = Vec::new();
    for l in 0..3 {
        for i in 0..23 {
            for j in 0..i {
                if norm(m[l][i]) == norm(m[l][j]) {
                    pairs.push((l, i, j))
                }
            }
        }
    }
    if pairs.is_empty() {
        return None;
    }
    let (l, mut i, mut j) = pairs[r.pick(pairs.len())];
    if r.pick(2) == 0 {
        std::mem::swap(&mut i, &mut j)
    }
    let (a, b) = ((l + 1) % 3, (l + 2) % 3);
    let s = 2 * r.pick(2) as i32 - 1;
    let mut out = *m;
    out[a][i] = sum(m[a][i], m[a][j], s);
    out[b][j] = sum(m[b][j], m[b][i], -s * sign(m[l][i]) * sign(m[l][j]));
    for x in [out[a][i], out[b][j]] {
        if x == [0; 9] || x.iter().any(|v| v.abs() > 2) {
            return None;
        }
    }
    Some(out)
}
#[derive(Default, Serialize, Deserialize, Debug, PartialEq)]
pub struct Stats {
    pub proposed: u64,
    pub accepted: u64,
    pub duplicates: u64,
    pub screened: u64,
    pub evaluated: u64,
    pub solved: u64,
    pub hist: [u64; 7],
}
pub fn walk(id: u64, seed: u64, seeds: &[Start]) -> (Stats, Option<Hit>) {
    let mut rng = Random(seed.wrapping_add(id.wrapping_mul(0xd1342543de82ef95)));
    let start = &seeds[id as usize % seeds.len()];
    let mut m = start.model;
    let b = &start.bases;
    let mut score = floor(&m, b);
    let mut seen = HashSet::from([key(&m)]);
    let mut stats = Stats::default();
    let mut best = None;
    for _ in 0..128 {
        stats.proposed += 1;
        let Some(next) = flip(&m, &mut rng) else {
            continue;
        };
        if !seen.insert(key(&next)) {
            stats.duplicates += 1;
            continue;
        }
        let lower = floor(&next, b);
        let cap = if id % 8 == 0 { 56 } else { 55 };
        if lower <= cap {
            stats.evaluated += 1;
            if let Some(hit) = solve(&next, b, cap) {
                assert!(hit.check(seeds));
                stats.solved += 1;
                stats.hist[hit.cost().saturating_sub(50)] += 1;
                if best
                    .as_ref()
                    .is_none_or(|old: &Hit| hit.cost() < old.cost())
                {
                    best = Some(hit)
                }
            }
        } else {
            stats.screened += 1
        }
        if lower <= score || rng.pick(8) == 0 {
            m = next;
            score = lower;
            stats.accepted += 1
        }
    }
    (stats, best)
}
pub fn baseline(seeds: &[Start]) -> Hit {
    seeds
        .iter()
        .filter_map(|s| solve(&s.model, &s.bases, 55))
        .min_by_key(Hit::cost)
        .unwrap()
}
#[test]
fn regression() {
    for (core, expected) in [(true, 51), (false, 55)] {
        let seeds = starts(core);
        let mut h = baseline(&seeds);
        assert!(h.check(&seeds));
        assert_eq!(h.cost(), expected);
        h.steps[0].clear();
        assert!(!h.check(&seeds));
        let mut r = Random(1);
        let mut m = seeds[0].model;
        for _ in 0..100 {
            if let Some(n) = flip(&m, &mut r) {
                assert!(super::lift::valid(&n));
                m = n
            }
        }
        assert_eq!(walk(0, 7, &seeds), walk(0, 7, &seeds));
    }
}
