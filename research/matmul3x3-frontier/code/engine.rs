use crate::core_solve;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::fs;
use std::io::{Read, Write};
use std::path::Path;

pub type Row = [i32; 9];
pub type Model = [[Row; 23]; 3];
pub type Basis = [Row; 9];
pub type F2Model = [[u16; 23]; 3];
pub type Step = (usize, usize, i32);

pub const WALK_STEPS: usize = 1024;
pub const MAX_DEDUP: usize = 1_000_000;
pub const MAX_ELITES: usize = 128;
pub const MAX_PER_PROFILE: usize = 16;
const MAX_LOCAL_ELITES: usize = 4;

#[derive(Clone, Deserialize)]
pub struct Start {
    pub model: Model,
    pub bases: [Basis; 3],
}

pub fn std_basis() -> Basis {
    std::array::from_fn(|i| std::array::from_fn(|j| (i == j) as i32))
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
            seed.bases = [std_basis(); 3];
        }
    }
    seeds
}

pub fn sign(x: Row) -> i32 {
    if x.into_iter().find(|&v| v != 0).unwrap_or(0) < 0 {
        -1
    } else {
        1
    }
}

pub fn norm(x: Row) -> Row {
    let s = sign(x);
    x.map(|v| v * s)
}

pub fn sum(x: Row, y: Row, s: i32) -> Row {
    std::array::from_fn(|i| x[i] + s * y[i])
}

/// Canonical signed decomposition key (invariant to term permutation and paired sign flips).
pub fn key_z(m: &Model) -> [[Row; 3]; 23] {
    let mut terms = std::array::from_fn(|i| {
        let s = sign(m[0][i]) * sign(m[1][i]);
        [norm(m[0][i]), norm(m[1][i]), m[2][i].map(|v| v * s)]
    });
    terms.sort_unstable();
    terms
}

/// Deterministic FNV-1a + finalizer hash of a canonical signed decomposition.
pub fn hash_z(m: &Model) -> u64 {
    let k = key_z(m);
    let mut h = 0xcbf29ce484222325u64;
    for term in &k {
        for leg in term {
            for &v in leg {
                h ^= v as u64;
                h = h.wrapping_mul(0x100000001b3);
            }
        }
    }
    mix64(h)
}

pub fn to_f2(m: &Model) -> F2Model {
    std::array::from_fn(|l| {
        std::array::from_fn(|t| {
            let mut bits = 0u16;
            for (k, &v) in m[l][t].iter().enumerate() {
                if v & 1 != 0 {
                    bits |= 1u16 << k;
                }
            }
            bits
        })
    })
}

/// Canonical binary F_2 decomposition key (invariant to term permutation).
pub fn key_f2(m: &F2Model) -> [[u16; 3]; 23] {
    let mut terms = std::array::from_fn(|i| [m[0][i], m[1][i], m[2][i]]);
    terms.sort_unstable();
    terms
}

/// Deterministic FNV-1a + finalizer hash of a canonical F_2 decomposition.
pub fn hash_f2(m: &F2Model) -> u64 {
    let k = key_f2(m);
    let mut h = 0xcbf29ce484222325u64;
    for term in &k {
        for &w in term {
            h ^= w as u64;
            h = h.wrapping_mul(0x100000001b3);
        }
    }
    mix64(h)
}

#[inline]
fn mix64(mut z: u64) -> u64 {
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d049bb133111eb);
    z ^ (z >> 31)
}

pub fn leg_counts_z(m: &Model) -> [u8; 3] {
    std::array::from_fn(|l| {
        let mut rows: [Row; 23] = std::array::from_fn(|i| norm(m[l][i]));
        rows.sort_unstable();
        let mut count = 1u8;
        for i in 1..23 {
            if rows[i] != rows[i - 1] {
                count += 1;
            }
        }
        count
    })
}

pub fn sum_d_z(m: &Model) -> usize {
    leg_counts_z(m).iter().map(|&x| x as usize).sum()
}

pub fn leg_counts_f2(m: &F2Model) -> [u8; 3] {
    std::array::from_fn(|l| {
        let mut rows = m[l];
        rows.sort_unstable();
        let mut count = 1u8;
        for i in 1..23 {
            if rows[i] != rows[i - 1] {
                count += 1;
            }
        }
        count
    })
}

pub fn sum_d_f2(m: &F2Model) -> usize {
    leg_counts_f2(m).iter().map(|&x| x as usize).sum()
}

fn targets(leg: &[Row; 23], b: &Basis) -> Vec<Row> {
    let mut t = Vec::new();
    for &x in leg {
        let y = norm(x);
        if !b.contains(&y) && !t.contains(&y) {
            t.push(y);
        }
    }
    t
}

pub fn floor(m: &Model, b: &[Basis; 3]) -> usize {
    14 + (0..3).map(|i| targets(&m[i], &b[i]).len()).sum::<usize>()
}

pub fn std_profile(m: &Model) -> [u8; 3] {
    let b = std_basis();
    std::array::from_fn(|i| targets(&m[i], &b).len() as u8)
}

pub fn floor_std(m: &Model) -> usize {
    14 + std_profile(m).iter().map(|&x| x as usize).sum::<usize>()
}

/// Bounded deterministic FIFO deduplication table of canonical 64-bit hashes.
/// Never iterates over the internal HashSet, keeping behavior reproducible across runs.
pub struct DedupSet {
    cap: usize,
    cursor: usize,
    ring: Vec<u64>,
    set: HashSet<u64>,
}

impl DedupSet {
    pub fn new(cap: usize) -> Self {
        Self {
            cap: cap.max(1),
            cursor: 0,
            ring: Vec::new(),
            set: HashSet::new(),
        }
    }

    pub fn len(&self) -> usize {
        self.ring.len()
    }

    pub fn contains(&self, h: u64) -> bool {
        self.set.contains(&h)
    }

    pub fn insert(&mut self, h: u64) -> bool {
        if self.set.contains(&h) {
            return false;
        }
        if self.ring.len() < self.cap {
            self.ring.push(h);
        } else {
            let old = self.ring[self.cursor];
            self.set.remove(&old);
            self.ring[self.cursor] = h;
            self.cursor = (self.cursor + 1) % self.cap;
        }
        self.set.insert(h);
        true
    }

    pub fn save(&self, dir: &Path, name: &str) {
        let tmp = dir.join("dedup.tmp");
        let mut f = fs::File::create(&tmp).unwrap();
        let header = [self.cap as u64, self.cursor as u64, self.ring.len() as u64];
        for v in header {
            f.write_all(&v.to_le_bytes()).unwrap();
        }
        let mut buf = Vec::with_capacity(self.ring.len() * 8);
        for &h in &self.ring {
            buf.extend_from_slice(&h.to_le_bytes());
        }
        f.write_all(&buf).unwrap();
        f.sync_all().unwrap();
        fs::rename(tmp, dir.join(name)).unwrap();
        fs::File::open(dir).unwrap().sync_all().unwrap();
    }

    pub fn load(dir: &Path, name: &str) -> Self {
        let mut bytes = Vec::new();
        fs::File::open(dir.join(name))
            .unwrap()
            .read_to_end(&mut bytes)
            .unwrap();
        assert!(bytes.len() >= 24 && (bytes.len() - 24) % 8 == 0, "corrupt dedup file");
        let read_u64 = |off: usize| -> u64 {
            u64::from_le_bytes(bytes[off..off + 8].try_into().unwrap())
        };
        let cap = read_u64(0) as usize;
        let cursor = read_u64(8) as usize;
        let count = read_u64(16) as usize;
        assert_eq!(bytes.len(), 24 + count * 8, "dedup size mismatch");
        assert!(cap >= 1 && count <= cap && (count < cap || cursor < cap));
        let mut ring = Vec::with_capacity(count);
        let mut set = HashSet::with_capacity(count);
        for i in 0..count {
            let h = read_u64(24 + i * 8);
            assert!(set.insert(h), "duplicate hash in dedup file");
            ring.push(h);
        }
        Self {
            cap,
            cursor,
            ring,
            set,
        }
    }
}

#[derive(Clone, Serialize, Deserialize, Debug, PartialEq)]
pub struct Elite<T> {
    pub score: usize,
    pub profile: [u8; 3],
    pub hash: u64,
    pub state: T,
}

#[derive(Clone, Serialize, Deserialize, Debug, PartialEq)]
pub struct ElitePool<T> {
    pub entries: Vec<Elite<T>>,
}

impl<T: Clone> Default for ElitePool<T> {
    fn default() -> Self {
        Self {
            entries: Vec::new(),
        }
    }
}

impl<T: Clone> ElitePool<T> {
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Insert a diverse, low-score candidate deterministically.
    pub fn insert(&mut self, item: Elite<T>) -> bool {
        if self.entries.iter().any(|e| e.hash == item.hash) {
            return false;
        }
        let prof_count = self
            .entries
            .iter()
            .filter(|e| e.profile == item.profile)
            .count();
        if prof_count >= MAX_PER_PROFILE {
            let (worst_idx, worst) = self
                .entries
                .iter()
                .enumerate()
                .filter(|(_, e)| e.profile == item.profile)
                .max_by_key(|(_, e)| (e.score, e.hash))
                .unwrap();
            if (item.score, item.hash) >= (worst.score, worst.hash) {
                return false;
            }
            self.entries[worst_idx] = item;
        } else if self.entries.len() >= MAX_ELITES {
            let (worst_idx, worst) = self
                .entries
                .iter()
                .enumerate()
                .max_by_key(|(_, e)| (e.score, e.hash))
                .unwrap();
            if (item.score, item.hash) >= (worst.score, worst.hash) {
                return false;
            }
            self.entries[worst_idx] = item;
        } else {
            self.entries.push(item);
        }
        self.entries.sort_unstable_by_key(|e| (e.score, e.hash));
        true
    }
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
                    choices.push((h, step));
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

    /// Verify tensor equations, basis unimodularity (|det(B)| == 1; identity only for one-shot),
    /// and forward replay of all signed addition steps.
    pub fn check(&self, core: bool) -> bool {
        if !super::lift::valid(&self.model) {
            return false;
        }
        let identity = std_basis();
        for l in 0..3 {
            if !core && self.bases[l] != identity {
                return false;
            }
            if !core_solve::unimodular(&self.bases[l]) {
                return false;
            }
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

fn solve_fixed(m: &Model, b: &[Basis; 3], cap: usize, fuel: usize) -> Option<Hit> {
    let mut slack = cap.checked_sub(floor(m, b))?;
    let mut steps = std::array::from_fn(|_| vec![]);
    for l in 0..3 {
        let t = targets(&m[l], &b[l]);
        let n = t.len();
        steps[l] =
            (0..=slack.min(4)).find_map(|k| chain(b[l].to_vec(), t.clone(), k, vec![], &mut { fuel }))?;
        slack -= steps[l].len() - n;
    }
    let hit = Hit {
        model: *m,
        bases: *b,
        steps,
    };
    (hit.cost() <= cap).then_some(hit)
}

pub struct Random(u64);
impl Random {
    pub fn new(seed: u64) -> Self {
        Self(seed)
    }
    fn pick(&mut self, n: usize) -> usize {
        self.0 = self.0.wrapping_add(0x9e3779b97f4a7c15);
        (mix64(self.0) as usize) % n
    }
}

// For a shared factor x, replace y*z + u*v by
// (y+s*u)*z + u*(v-s*z), absorbing the sign of the shared factor.
pub fn flip_z(m: &Model, r: &mut Random) -> Option<Model> {
    let mut pairs = Vec::new();
    for l in 0..3 {
        for i in 0..23 {
            for j in 0..i {
                if norm(m[l][i]) == norm(m[l][j]) {
                    pairs.push((l, i, j));
                }
            }
        }
    }
    if pairs.is_empty() {
        return None;
    }
    let (l, mut i, mut j) = pairs[r.pick(pairs.len())];
    if r.pick(2) == 0 {
        std::mem::swap(&mut i, &mut j);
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

/// Apply one of the 36 elementary de Groote shears in GL_3(Z) on index space P, Q, or R.
/// Preserves T_{3,3,3} = sum_{i,j,k} A[i,j] B[j,k] C[i,k] identically while rotating
/// coordinates relative to the fixed standard basis. Rejects moves leaving [-2, 2].
pub fn shear_degroote(m: &Model, r: &mut Random) -> Option<Model> {
    let axis = r.pick(3);
    let u = r.pick(3);
    let v = (u + 1 + r.pick(2)) % 3;
    let s = 2 * r.pick(2) as i32 - 1;
    let mut out = *m;
    for t in 0..23 {
        match axis {
            // Index i: A[u,j] += s*A[v,j], C[v,k] -= s*C[u,k]
            0 => {
                for j in 0..3 {
                    out[0][t][3 * u + j] += s * out[0][t][3 * v + j];
                }
                for k in 0..3 {
                    out[2][t][3 * v + k] -= s * out[2][t][3 * u + k];
                }
            }
            // Index j: A[i,v] -= s*A[i,u], B[u,k] += s*B[v,k]
            1 => {
                for i in 0..3 {
                    out[0][t][3 * i + v] -= s * out[0][t][3 * i + u];
                }
                for k in 0..3 {
                    out[1][t][3 * u + k] += s * out[1][t][3 * v + k];
                }
            }
            // Index k: B[j,v] -= s*B[j,u], C[i,u] += s*C[i,v]
            _ => {
                for j in 0..3 {
                    out[1][t][3 * j + v] -= s * out[1][t][3 * j + u];
                }
                for i in 0..3 {
                    out[2][t][3 * i + u] += s * out[2][t][3 * i + v];
                }
            }
        }
    }
    if out
        .iter()
        .flatten()
        .flatten()
        .any(|&v| v.abs() > 2)
    {
        return None;
    }
    Some(out)
}

/// Binary flip move on the F_2 flip graph. Rejects zero rows.
pub fn flip_f2(m: &F2Model, r: &mut Random) -> Option<F2Model> {
    let mut pairs = Vec::new();
    for l in 0..3 {
        for i in 0..23 {
            for j in 0..i {
                if m[l][i] == m[l][j] {
                    pairs.push((l, i, j));
                }
            }
        }
    }
    if pairs.is_empty() {
        return None;
    }
    let (l, mut i, mut j) = pairs[r.pick(pairs.len())];
    if r.pick(2) == 0 {
        std::mem::swap(&mut i, &mut j);
    }
    let (a, b) = ((l + 1) % 3, (l + 2) % 3);
    let na = m[a][i] ^ m[a][j];
    let nb = m[b][j] ^ m[b][i];
    if na == 0 || nb == 0 {
        return None;
    }
    let mut out = *m;
    out[a][i] = na;
    out[b][j] = nb;
    Some(out)
}

#[derive(Default, Clone, Serialize, Deserialize, Debug, PartialEq)]
pub struct Stats {
    pub proposed: u64,
    pub accepted: u64,
    pub duplicates: u64,
    pub screened: u64,
    pub evaluated: u64,
    pub solved: u64,
    pub global_unique: u64,
    pub global_duplicates: u64,
    pub lifted_ok: u64,
    pub lifted_fail: u64,
    pub lifted_models: u64,
    pub shear_proposed: u64,
    pub shear_accepted: u64,
    pub best_f2_d: Option<usize>,
    pub best_z_d: Option<usize>,
    pub best_floor: Option<usize>,
    pub hist: [u64; 7],
}

impl Stats {
    pub fn merge_local(&mut self, other: &Stats) {
        self.proposed += other.proposed;
        self.accepted += other.accepted;
        self.duplicates += other.duplicates;
        self.screened += other.screened;
        self.evaluated += other.evaluated;
        self.solved += other.solved;
        self.lifted_ok += other.lifted_ok;
        self.lifted_fail += other.lifted_fail;
        self.lifted_models += other.lifted_models;
        self.shear_proposed += other.shear_proposed;
        self.shear_accepted += other.shear_accepted;
        update_min(&mut self.best_f2_d, other.best_f2_d);
        update_min(&mut self.best_z_d, other.best_z_d);
        update_min(&mut self.best_floor, other.best_floor);
        for (x, y) in self.hist.iter_mut().zip(other.hist) {
            *x += y;
        }
    }
}

fn update_min(slot: &mut Option<usize>, v: Option<usize>) {
    if let Some(x) = v {
        *slot = Some(slot.map_or(x, |old| old.min(x)));
    }
}

fn accept_uphill(delta: usize, stagnant: usize, rng: &mut Random) -> bool {
    if stagnant >= 256 && stagnant % 128 == 0 {
        return true;
    }
    let heated = stagnant >= 128;
    let denom = match (heated, delta) {
        (false, 1) => 8,
        (false, 2) => 32,
        (false, _) => return false,
        (true, 1) => 2,
        (true, 2) => 6,
        (true, _) => 32,
    };
    rng.pick(denom) == 0
}

fn push_local_elite<T: Clone>(pool: &mut Vec<Elite<T>>, item: Elite<T>) {
    if pool.iter().any(|e| e.hash == item.hash) {
        return;
    }
    if pool.len() < MAX_LOCAL_ELITES {
        pool.push(item);
        pool.sort_unstable_by_key(|e| (e.score, e.hash));
    } else if let Some(last) = pool.last()
        && (item.score, item.hash) < (last.score, last.hash)
    {
        *pool.last_mut().unwrap() = item;
        pool.sort_unstable_by_key(|e| (e.score, e.hash));
    }
}

pub struct WalkOut<T> {
    pub stats: Stats,
    pub best: Option<Hit>,
    pub new_hashes: Vec<u64>,
    pub elites: Vec<Elite<T>>,
}

/// Core-mode walk on the denser F_2 flip graph. Only globally novel states meeting
/// the basis-independent lower bound `d_A + d_B + d_C - 13 <= cap` are lifted via
/// `ring51/lift.rs` and passed to the deterministic unimodular target-basis solver.
pub fn walk_core(
    id: u64,
    seed: u64,
    seeds: &[Start],
    elites: &ElitePool<F2Model>,
    global_dedup: &DedupSet,
    cap: usize,
) -> WalkOut<F2Model> {
    let mut rng = Random::new(seed.wrapping_add(id.wrapping_mul(0xd1342543de82ef95)));
    let mut m = if !elites.is_empty() && rng.pick(4) != 0 {
        elites.entries[rng.pick(elites.len())].state
    } else {
        to_f2(&seeds[id as usize % seeds.len()].model)
    };
    let mut cur_d = sum_d_f2(&m);
    let mut walk_best_d = cur_d;
    let mut stagnant = 0usize;

    let mut stats = Stats::default();
    let mut best: Option<Hit> = None;
    let mut local_seen = HashSet::new();
    let mut new_hashes = Vec::new();
    let mut local_elites = Vec::new();

    // Evaluate starting state once if globally unseen.
    let start_h = hash_f2(&m);
    local_seen.insert(start_h);
    stats.best_f2_d = Some(cur_d);
    if !global_dedup.contains(start_h) {
        new_hashes.push(start_h);
        push_local_elite(
            &mut local_elites,
            Elite {
                score: cur_d,
                profile: leg_counts_f2(&m),
                hash: start_h,
                state: m,
            },
        );
        if cur_d.saturating_sub(13) <= cap {
            eval_f2_candidate(&m, cap, &mut stats, &mut best);
        } else {
            stats.screened += 1;
        }
    }

    for _ in 0..WALK_STEPS {
        if best.as_ref().is_some_and(|h| h.cost() <= cap) {
            break;
        }
        stats.proposed += 1;
        let Some(next) = flip_f2(&m, &mut rng) else {
            break;
        };
        let nd = sum_d_f2(&next);
        let h = hash_f2(&next);
        let is_local_new = local_seen.insert(h);
        if !is_local_new {
            stats.duplicates += 1;
        } else if !global_dedup.contains(h) {
            new_hashes.push(h);
            update_min(&mut stats.best_f2_d, Some(nd));
            push_local_elite(
                &mut local_elites,
                Elite {
                    score: nd,
                    profile: leg_counts_f2(&next),
                    hash: h,
                    state: next,
                },
            );
            if nd.saturating_sub(13) <= cap {
                eval_f2_candidate(&next, cap, &mut stats, &mut best);
            } else {
                stats.screened += 1;
            }
        }
        let accept = nd <= cur_d || accept_uphill(nd - cur_d, stagnant, &mut rng);
        if accept {
            m = next;
            cur_d = nd;
            stats.accepted += 1;
            if cur_d < walk_best_d {
                walk_best_d = cur_d;
                stagnant = 0;
            } else {
                stagnant += 1;
            }
        } else {
            stagnant += 1;
        }
    }

    WalkOut {
        stats,
        best,
        new_hashes,
        elites: local_elites,
    }
}

fn eval_f2_candidate(m: &F2Model, cap: usize, stats: &mut Stats, best: &mut Option<Hit>) {
    let Ok(models) = core_solve::lift_f2(m) else {
        stats.lifted_fail += 1;
        return;
    };
    stats.lifted_ok += 1;
    stats.lifted_models += models.len() as u64;
    let mut seen_z = HashSet::new();
    for zm in models {
        let zh = hash_z(&zm);
        if !seen_z.insert(zh) {
            continue;
        }
        let zd = sum_d_z(&zm);
        update_min(&mut stats.best_z_d, Some(zd));
        if zd.saturating_sub(13) > cap {
            continue;
        }
        stats.evaluated += 1;
        if let Some(hit) = core_solve::solve_core(&zm, cap) {
            assert!(hit.check(true));
            stats.solved += 1;
            stats.hist[hit.cost().saturating_sub(50).min(6)] += 1;
            if best
                .as_ref()
                .is_none_or(|old: &Hit| hit.cost() < old.cost())
            {
                *best = Some(hit);
            }
            if best.as_ref().is_some_and(|h| h.cost() <= cap) {
                break;
            }
        }
    }
}

/// One-shot walk on the signed Z flip graph with fixed standard basis I_9
/// and occasional elementary de Groote shears in GL_3(Z).
pub fn walk_one_shot(
    id: u64,
    seed: u64,
    seeds: &[Start],
    elites: &ElitePool<Model>,
    global_dedup: &DedupSet,
    cap: usize,
) -> WalkOut<Model> {
    let mut rng = Random::new(seed.wrapping_add(id.wrapping_mul(0xd1342543de82ef95)));
    let mut m = if !elites.is_empty() && rng.pick(4) != 0 {
        elites.entries[rng.pick(elites.len())].state
    } else {
        seeds[id as usize % seeds.len()].model
    };
    let std_bases = [std_basis(); 3];
    let mut cur_floor = floor_std(&m);
    let mut walk_best = cur_floor;
    let mut stagnant = 0usize;

    let mut stats = Stats::default();
    let mut best: Option<Hit> = None;
    let mut local_seen = HashSet::new();
    let mut new_hashes = Vec::new();
    let mut local_elites = Vec::new();

    let start_h = hash_z(&m);
    local_seen.insert(start_h);
    stats.best_floor = Some(cur_floor);
    if !global_dedup.contains(start_h) {
        new_hashes.push(start_h);
        push_local_elite(
            &mut local_elites,
            Elite {
                score: cur_floor,
                profile: std_profile(&m),
                hash: start_h,
                state: m,
            },
        );
        if cur_floor <= cap {
            stats.evaluated += 1;
            if let Some(hit) = solve_fixed(&m, &std_bases, cap, 192) {
                assert!(hit.check(false));
                stats.solved += 1;
                stats.hist[hit.cost().saturating_sub(50).min(6)] += 1;
                best = Some(hit);
            }
        } else {
            stats.screened += 1;
        }
    }

    for _ in 0..WALK_STEPS {
        if best.as_ref().is_some_and(|h| h.cost() <= cap) {
            break;
        }
        stats.proposed += 1;
        let shear_denom = if stagnant >= 128 { 8 } else { 16 };
        let is_shear = rng.pick(shear_denom) == 0;
        let next = if is_shear {
            stats.shear_proposed += 1;
            let Some(n) = shear_degroote(&m, &mut rng) else {
                stagnant += 1;
                continue;
            };
            n
        } else {
            let Some(n) = flip_z(&m, &mut rng) else {
                stagnant += 1;
                continue;
            };
            n
        };
        let lower = floor_std(&next);
        let h = hash_z(&next);
        let is_local_new = local_seen.insert(h);
        if !is_local_new {
            stats.duplicates += 1;
        } else if !global_dedup.contains(h) {
            new_hashes.push(h);
            update_min(&mut stats.best_floor, Some(lower));
            push_local_elite(
                &mut local_elites,
                Elite {
                    score: lower,
                    profile: std_profile(&next),
                    hash: h,
                    state: next,
                },
            );
            if lower <= cap {
                stats.evaluated += 1;
                if let Some(hit) = solve_fixed(&next, &std_bases, cap, 192) {
                    assert!(hit.check(false));
                    stats.solved += 1;
                    stats.hist[hit.cost().saturating_sub(50).min(6)] += 1;
                    if best
                        .as_ref()
                        .is_none_or(|old: &Hit| hit.cost() < old.cost())
                    {
                        best = Some(hit);
                    }
                }
            } else {
                stats.screened += 1;
            }
        }
        let accept = lower <= cur_floor || accept_uphill(lower - cur_floor, stagnant, &mut rng);
        if accept {
            m = next;
            cur_floor = lower;
            stats.accepted += 1;
            if is_shear {
                stats.shear_accepted += 1;
            }
            if cur_floor < walk_best {
                walk_best = cur_floor;
                stagnant = 0;
            } else {
                stagnant += 1;
            }
        } else {
            stagnant += 1;
        }
    }

    WalkOut {
        stats,
        best,
        new_hashes,
        elites: local_elites,
    }
}

pub fn baseline(seeds: &[Start], core: bool) -> Hit {
    if core {
        seeds
            .iter()
            .filter_map(|s| core_solve::solve_core(&s.model, 55))
            .min_by_key(Hit::cost)
            .unwrap()
    } else {
        seeds
            .iter()
            .filter_map(|s| solve_fixed(&s.model, &s.bases, 55, 96))
            .min_by_key(Hit::cost)
            .unwrap()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn regression_baselines_and_determinism() {
        for (core, expected) in [(true, 51), (false, 55)] {
            let seeds = starts(core);
            let mut h = baseline(&seeds, core);
            assert!(h.check(core));
            assert_eq!(h.cost(), expected);
            h.steps[0].clear();
            assert!(!h.check(core));
            let dedup = DedupSet::new(1024);
            if core {
                let pool = ElitePool::<F2Model>::default();
                let a = walk_core(0, 7, &seeds, &pool, &dedup, 50);
                let b = walk_core(0, 7, &seeds, &pool, &dedup, 50);
                assert_eq!(a.stats, b.stats);
                assert_eq!(a.best, b.best);
                assert_eq!(a.new_hashes, b.new_hashes);
            } else {
                let pool = ElitePool::<Model>::default();
                let a = walk_one_shot(0, 7, &seeds, &pool, &dedup, 54);
                let b = walk_one_shot(0, 7, &seeds, &pool, &dedup, 54);
                assert_eq!(a.stats, b.stats);
                assert_eq!(a.best, b.best);
                assert_eq!(a.new_hashes, b.new_hashes);
            }
        }
    }

    #[test]
    fn core_accepts_new_unimodular_basis_and_rejects_non_unimodular() {
        let seeds = starts(true);
        let base = baseline(&seeds, true);
        assert!(base.check(true));
        // Confirm the solver is not restricted to seed bases by applying an elementary unimodular
        // change of basis to leg 0 (replacing b0 <- b0 + b1, preserving |det| == 1 and re-checking).
        let mut h = base.clone();
        // Verify a hit with a completely different unimodular basis than any seed passes check(true).
        assert!(seeds.iter().all(|s| s.bases != h.bases) || {
            // Apply a unimodular basis transform b[0] += b[1] and prepend its inverse step.
            let mut b0 = h.bases[0];
            b0[0] = sum(b0[0], b0[1], 1);
            assert!(core_solve::unimodular(&b0));
            let mut have_old: Vec<Row> = h.bases[0].iter().copied().map(norm).collect();
            let mut have_new: Vec<Row> = b0.iter().copied().map(norm).collect();
            let mut remapped = vec![(0usize, 1usize, -1i32)];
            have_new.push(norm(sum(have_new[0], have_new[1], -1)));
            for &(i, j, s) in &h.steps[0] {
                let target_v = norm(sum(have_old[i], have_old[j], s));
                let vi = have_old[i];
                let vj = have_old[j];
                let ni = have_new.iter().position(|&r| r == vi).unwrap();
                let nj = have_new.iter().position(|&r| r == vj).unwrap();
                let ns = if norm(sum(have_new[ni], have_new[nj], 1)) == target_v {
                    1
                } else {
                    -1
                };
                remapped.push((ni, nj, ns));
                have_old.push(target_v);
                have_new.push(target_v);
            }
            h.bases[0] = b0;
            h.steps[0] = remapped;
            let ok_new_basis = seeds.iter().all(|s| s.bases != h.bases) && h.check(true);
            assert!(!h.check(false));
            ok_new_basis
        });

        // A basis with |det(B)| != 1 must be rejected.
        let mut bad = base;
        bad.bases[0][0] = bad.bases[0][0].map(|v| v * 2);
        assert!(!core_solve::unimodular(&bad.bases[0]));
        assert!(!bad.check(true));
    }

    #[test]
    fn degroote_shears_preserve_tensor() {
        let seeds = starts(false);
        let mut m = seeds[0].model;
        let mut r = Random::new(12345);
        let mut applied = 0;
        for _ in 0..200 {
            if let Some(n) = shear_degroote(&m, &mut r) {
                assert!(super::super::lift::valid(&n));
                m = n;
                applied += 1;
            }
        }
        assert!(applied > 0);
    }

    #[test]
    fn core_solver_respects_target_cap() {
        let seeds = starts(true);
        // Baseline cost is 51, so solving any seed with cap=50 must return None.
        for s in &seeds {
            assert!(core_solve::solve_core(&s.model, 50).is_none());
        }
        // Solving with cap=51 must succeed with cost <= 51.
        let h = core_solve::solve_core(&seeds[1].model, 51).unwrap();
        assert!(h.cost() <= 51);
        assert!(h.check(true));
    }

    #[test]
    fn dedup_fifo_and_persistence() {
        let mut d = DedupSet::new(3);
        assert!(d.insert(10));
        assert!(d.insert(20));
        assert!(d.insert(30));
        assert!(!d.insert(20));
        assert!(d.insert(40)); // evicts 10
        assert!(!d.contains(10));
        assert!(d.contains(20) && d.contains(30) && d.contains(40));
        let tmp = std::env::temp_dir().join("frontier_dedup_unit_test");
        let _ = fs::remove_dir_all(&tmp);
        fs::create_dir_all(&tmp).unwrap();
        d.save(&tmp, "dedup.bin");
        let loaded = DedupSet::load(&tmp, "dedup.bin");
        assert_eq!(loaded.len(), 3);
        assert!(!loaded.contains(10));
        assert!(loaded.contains(40));
        let _ = fs::remove_dir_all(&tmp);
    }

    #[test]
    fn f2_lift_matches_seed_models() {
        let seeds = starts(true);
        for s in &seeds {
            let f2 = to_f2(&s.model);
            let lifted = core_solve::lift_f2(&f2).unwrap();
            assert!(!lifted.is_empty());
            assert!(lifted.iter().all(super::super::lift::valid));
        }
    }
}
