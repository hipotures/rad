#[allow(dead_code)]
#[path = "../../code/core_solve.rs"]
mod core_solve;
#[allow(dead_code)]
#[path = "../../code/engine.rs"]
mod engine;
#[allow(dead_code)]
#[path = "../../../i12w219c23fg-ring51/code/ring51/lift.rs"]
mod lift;

use engine::*;
use rayon::prelude::*;
use serde::Deserialize;
use serde_json::json;
use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};
use std::fs;
use std::path::Path;
use std::time::Instant;

#[derive(Clone, Deserialize)]
struct ClassEntry {
    f2_hash: u64,
    comp_size: usize,
    sum_d_f2: usize,
    #[allow(dead_code)]
    f2_profile: [u8; 3],
    lifted: bool,
    f2: F2Model,
}

type Mat3 = [u8; 3];

fn mat3_mul(a: Mat3, b: Mat3) -> Mat3 {
    let mut c = [0u8; 3];
    for i in 0..3 {
        let mut row = 0u8;
        for j in 0..3 {
            if (a[i] >> j) & 1 != 0 {
                row ^= b[j];
            }
        }
        c[i] = row;
    }
    c
}

fn mat3_tr(a: Mat3) -> Mat3 {
    let mut c = [0u8; 3];
    for i in 0..3 {
        for j in 0..3 {
            if (a[i] >> j) & 1 != 0 {
                c[j] |= 1u8 << i;
            }
        }
    }
    c
}

fn mat3_inv(a: Mat3) -> Option<Mat3> {
    let mut aug = [[0u8; 2]; 3];
    for i in 0..3 {
        aug[i][0] = a[i];
        aug[i][1] = 1u8 << i;
    }
    for col in 0..3 {
        let piv = (col..3).find(|&r| (aug[r][0] >> col) & 1 != 0)?;
        aug.swap(col, piv);
        for r in 0..3 {
            if r != col && (aug[r][0] >> col) & 1 != 0 {
                aug[r][0] ^= aug[col][0];
                aug[r][1] ^= aug[col][1];
            }
        }
    }
    Some([aug[0][1], aug[1][1], aug[2][1]])
}

#[inline]
fn u16_to_mat(w: u16) -> Mat3 {
    [(w & 7) as u8, ((w >> 3) & 7) as u8, ((w >> 6) & 7) as u8]
}

#[inline]
fn mat_to_u16(m: Mat3) -> u16 {
    (m[0] as u16) | ((m[1] as u16) << 3) | ((m[2] as u16) << 6)
}

#[inline]
fn transpose_u16(w: u16) -> u16 {
    mat_to_u16(mat3_tr(u16_to_mat(w)))
}

fn mat3_rank(m: Mat3) -> u8 {
    let mut rows = m;
    let mut r = 0u8;
    for col in 0..3 {
        if let Some(p) = (r as usize..3).find(|&i| (rows[i] >> col) & 1 != 0) {
            rows.swap(r as usize, p);
            for i in 0..3 {
                if i != r as usize && (rows[i] >> col) & 1 != 0 {
                    rows[i] ^= rows[r as usize];
                }
            }
            r += 1;
        }
    }
    r
}

fn build_gl3_f2() -> Vec<(Mat3, Mat3)> {
    let mut out = Vec::with_capacity(168);
    for r0 in 1u8..8 {
        for r1 in 1u8..8 {
            if r1 == r0 {
                continue;
            }
            for r2 in 1u8..8 {
                let m = [r0, r1, r2];
                if let Some(inv) = mat3_inv(m) {
                    out.push((m, inv));
                }
            }
        }
    }
    out
}

const SYMS: [([usize; 3], u8); 6] = [
    ([0, 1, 2], 0),
    ([0, 2, 1], 1),
    ([1, 0, 2], 7),
    ([1, 2, 0], 6),
    ([2, 0, 1], 5),
    ([2, 1, 0], 2),
];

fn apply_sym(m: &F2Model, perm: [usize; 3], tmask: u8) -> F2Model {
    std::array::from_fn(|l| {
        let src = perm[l];
        let tr = (tmask >> l) & 1 != 0;
        std::array::from_fn(|t| {
            let w = m[src][t];
            if tr { transpose_u16(w) } else { w }
        })
    })
}

fn precompute_tables(gl: &[(Mat3, Mat3)]) -> (Vec<[u16; 512]>, Vec<[u16; 512]>, Vec<[u16; 512]>, Vec<[u16; 512]>) {
    let left = gl.iter().map(|&(p, _)| std::array::from_fn(|w| mat_to_u16(mat3_mul(p, u16_to_mat(w as u16))))).collect();
    let right = gl.iter().map(|&(_, q)| std::array::from_fn(|w| mat_to_u16(mat3_mul(u16_to_mat(w as u16), q)))).collect();
    let lpt = gl.iter().map(|&(_, p_inv)| {
        let t = mat3_tr(p_inv);
        std::array::from_fn(|w| mat_to_u16(mat3_mul(t, u16_to_mat(w as u16))))
    }).collect();
    let rrt = gl.iter().map(|&(r, _)| {
        let t = mat3_tr(r);
        std::array::from_fn(|w| mat_to_u16(mat3_mul(u16_to_mat(w as u16), t)))
    }).collect();
    (left, right, lpt, rrt)
}

#[inline]
fn transform_f2(
    m: &F2Model,
    left: &[[u16; 512]],
    right: &[[u16; 512]],
    lpt: &[[u16; 512]],
    rrt: &[[u16; 512]],
    pi: usize,
    qi: usize,
    ri: usize,
) -> F2Model {
    [
        std::array::from_fn(|t| right[qi][left[pi][m[0][t] as usize] as usize]),
        std::array::from_fn(|t| right[ri][left[qi][m[1][t] as usize] as usize]),
        std::array::from_fn(|t| rrt[ri][lpt[pi][m[2][t] as usize] as usize]),
    ]
}

fn rank_sig_leg(leg: &[u16; 23], ranks: &[u8; 512]) -> [u8; 3] {
    let mut cnt = [0u8; 3];
    for &w in leg {
        let r = ranks[w as usize];
        if (1..=3).contains(&r) {
            cnt[(r - 1) as usize] += 1;
        }
    }
    cnt
}

fn full_bfs_f2(seed: F2Model, limit: usize) -> (Vec<F2Model>, HashSet<u64>, BTreeMap<usize, usize>) {
    let mut seen = HashSet::new();
    let mut nodes = Vec::new();
    let mut deg_hist = BTreeMap::new();
    let mut q = VecDeque::new();
    seen.insert(hash_f2(&seed));
    nodes.push(seed);
    q.push_back(seed);
    while let Some(m) = q.pop_front() {
        let mut nb_set = HashSet::new();
        for l in 0..3 {
            let (a, b) = ((l + 1) % 3, (l + 2) % 3);
            for i in 0..23 {
                for j in 0..i {
                    if m[l][i] != m[l][j] {
                        continue;
                    }
                    for (x, y) in [(i, j), (j, i)] {
                        let na = m[a][x] ^ m[a][y];
                        let nb = m[b][y] ^ m[b][x];
                        if na == 0 || nb == 0 {
                            continue;
                        }
                        let mut nm = m;
                        nm[a][x] = na;
                        nm[b][y] = nb;
                        let h = hash_f2(&nm);
                        nb_set.insert(h);
                        if seen.insert(h) {
                            if nodes.len() >= limit {
                                return (nodes, seen, deg_hist);
                            }
                            nodes.push(nm);
                            q.push_back(nm);
                        }
                    }
                }
            }
        }
        *deg_hist.entry(nb_set.len()).or_insert(0) += 1;
    }
    (nodes, seen, deg_hist)
}

fn comp_inv_sig(nodes: &[F2Model], deg_hist: &BTreeMap<usize, usize>, ranks: &[u8; 512]) -> String {
    let mut sd = BTreeMap::new();
    let mut sp = BTreeMap::new();
    let mut rh = BTreeMap::new();
    for m in nodes {
        let mut p = leg_counts_f2(m);
        let d: usize = p.iter().map(|&x| x as usize).sum();
        *sd.entry(d).or_insert(0usize) += 1;
        p.sort_unstable();
        *sp.entry(p).or_insert(0usize) += 1;
        let mut rs = [rank_sig_leg(&m[0], ranks), rank_sig_leg(&m[1], ranks), rank_sig_leg(&m[2], ranks)];
        rs.sort_unstable();
        *rh.entry(rs).or_insert(0usize) += 1;
    }
    format!("{}|{sd:?}|{sp:?}|{deg_hist:?}|{rh:?}", nodes.len())
}

fn is_equiv(
    comp_a: &[F2Model],
    comp_b: &[F2Model],
    gl: &[(Mat3, Mat3)],
    left: &[[u16; 512]],
    right: &[[u16; 512]],
    lpt: &[[u16; 512]],
    rrt: &[[u16; 512]],
    ranks: &[u8; 512],
) -> bool {
    let b_hashes: HashSet<u64> = comp_b.iter().map(hash_f2).collect();
    let mut bucket_b: HashMap<(usize, [u8; 3]), Vec<&F2Model>> = HashMap::new();
    for m in comp_b {
        let mut p = leg_counts_f2(m);
        let d: usize = p.iter().map(|&x| x as usize).sum();
        p.sort_unstable();
        bucket_b.entry((d, p)).or_default().push(m);
    }
    let Some((_, seed_a, key)) = comp_a.iter().filter_map(|m| {
        let mut p = leg_counts_f2(m);
        let d: usize = p.iter().map(|&x| x as usize).sum();
        p.sort_unstable();
        bucket_b.get(&(d, p)).map(|v| (v.len(), m, (d, p)))
    }).min_by_key(|&(sz, _, _)| sz) else {
        return false;
    };
    let rs_sorted = |m: &F2Model| -> [[u8; 3]; 3] {
        let mut rs = [rank_sig_leg(&m[0], ranks), rank_sig_leg(&m[1], ranks), rank_sig_leg(&m[2], ranks)];
        rs.sort_unstable();
        rs
    };
    let rsa = rs_sorted(seed_a);
    let filtered: Vec<&F2Model> = bucket_b[&key].iter().copied().filter(|m| rs_sorted(m) == rsa).collect();
    if filtered.is_empty() {
        return false;
    }
    let mut leg0_set: HashSet<[u16; 23]> = HashSet::new();
    for &tm in &filtered {
        let mut l0 = tm[0];
        l0.sort_unstable();
        leg0_set.insert(l0);
    }
    for &(perm, tmask) in &SYMS {
        let sa = apply_sym(seed_a, perm, tmask);
        for pi in 0..gl.len() {
            let pa: [u16; 23] = std::array::from_fn(|t| left[pi][sa[0][t] as usize]);
            for qi in 0..gl.len() {
                let mut a_prime: [u16; 23] = std::array::from_fn(|t| right[qi][pa[t] as usize]);
                a_prime.sort_unstable();
                if leg0_set.contains(&a_prime) {
                    for ri in 0..gl.len() {
                        let cand = transform_f2(&sa, left, right, lpt, rrt, pi, qi, ri);
                        if b_hashes.contains(&hash_f2(&cand)) {
                            return true;
                        }
                    }
                }
            }
        }
    }
    false
}

/// F_2 standard-basis floor lower bound: 14 + sum_l |{unique rows in leg l with popcount > 1}|.
#[inline]
fn floor_std_f2(m: &F2Model) -> usize {
    let mut tot = 14usize;
    for l in 0..3 {
        let mut rows = m[l];
        rows.sort_unstable();
        let mut prev = 0u16;
        for &w in &rows {
            if w != prev {
                prev = w;
                if w.count_ones() > 1 {
                    tot += 1;
                }
            }
        }
    }
    tot
}

/// Elementary de Groote shear over F_2 (18 distinct unsigned shears).
fn shear_f2(m: &F2Model, idx: usize) -> F2Model {
    let axis = idx / 6;
    let rem = idx % 6;
    let u = rem / 2;
    let v = (u + 1 + (rem % 2)) % 3;
    let mut out = *m;
    for t in 0..23 {
        match axis {
            0 => {
                // i: A[u,j] ^= A[v,j], C[v,k] ^= C[u,k]
                let mut a = u16_to_mat(out[0][t]);
                a[u] ^= a[v];
                out[0][t] = mat_to_u16(a);
                let mut c = u16_to_mat(out[2][t]);
                c[v] ^= c[u];
                out[2][t] = mat_to_u16(c);
            }
            1 => {
                // j: A[i,v] ^= A[i,u], B[u,k] ^= B[v,k]
                let mut a = u16_to_mat(out[0][t]);
                for i in 0..3 {
                    if (a[i] >> u) & 1 != 0 {
                        a[i] ^= 1u8 << v;
                    }
                }
                out[0][t] = mat_to_u16(a);
                let mut b = u16_to_mat(out[1][t]);
                b[u] ^= b[v];
                out[1][t] = mat_to_u16(b);
            }
            _ => {
                // k: B[j,v] ^= B[j,u], C[i,u] ^= C[i,v]
                let mut b = u16_to_mat(out[1][t]);
                for j in 0..3 {
                    if (b[j] >> u) & 1 != 0 {
                        b[j] ^= 1u8 << v;
                    }
                }
                out[1][t] = mat_to_u16(b);
                let mut c = u16_to_mat(out[2][t]);
                for i in 0..3 {
                    if (c[i] >> v) & 1 != 0 {
                        c[i] ^= 1u8 << u;
                    }
                }
                out[2][t] = mat_to_u16(c);
            }
        }
    }
    out
}

fn align_f2_greedy(mut m: F2Model, steps: usize) -> (F2Model, usize) {
    let mut cur = floor_std_f2(&m);
    for _ in 0..steps {
        let mut best_n = None;
        let mut best_f = cur;
        for idx in 0..18 {
            let cand = shear_f2(&m, idx);
            let f = floor_std_f2(&cand);
            if f < best_f {
                best_f = f;
                best_n = Some(cand);
            }
        }
        if let Some(n) = best_n {
            m = n;
            cur = best_f;
        } else {
            break;
        }
    }
    (m, cur)
}

fn apply_shear_bound(m: &Model, idx: usize, max_abs: i32) -> Option<Model> {
    let axis = idx / 12;
    let rem = idx % 12;
    let u = rem / 4;
    let v = (u + 1 + (rem % 4) / 2) % 3;
    let s = if rem % 2 == 0 { 1 } else { -1 };
    let mut out = *m;
    for t in 0..23 {
        match axis {
            0 => {
                for j in 0..3 {
                    out[0][t][3 * u + j] += s * out[0][t][3 * v + j];
                }
                for k in 0..3 {
                    out[2][t][3 * v + k] -= s * out[2][t][3 * u + k];
                }
            }
            1 => {
                for i in 0..3 {
                    out[0][t][3 * i + v] -= s * out[0][t][3 * i + u];
                }
                for k in 0..3 {
                    out[1][t][3 * u + k] += s * out[1][t][3 * v + k];
                }
            }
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
    if out.iter().flatten().flatten().any(|&v| v.abs() > max_abs) {
        return None;
    }
    Some(out)
}

fn l1_weight(m: &Model) -> usize {
    m.iter().flatten().flatten().map(|v| v.unsigned_abs() as usize).sum()
}

fn align_std_beam(start: Model, beam_w: usize, depth: usize, inter_max: i32) -> (Model, usize, usize) {
    let mut best_m = start;
    let mut best_f = floor_std(&start);
    let mut best_w = l1_weight(&start);
    let mut beam = vec![(best_f, best_w, hash_z(&start), start)];
    let mut seen = HashSet::from([beam[0].2]);
    for _ in 0..depth {
        let mut next = Vec::new();
        for &(_, _, _, m) in &beam {
            for idx in 0..36 {
                if let Some(cand) = apply_shear_bound(&m, idx, inter_max) {
                    let h = hash_z(&cand);
                    if !seen.insert(h) {
                        continue;
                    }
                    let f = floor_std(&cand);
                    let w = l1_weight(&cand);
                    if cand.iter().flatten().flatten().all(|&v| v.abs() <= 2) && (f, w) < (best_f, best_w) {
                        best_f = f;
                        best_w = w;
                        best_m = cand;
                    }
                    next.push((f, w, h, cand));
                }
            }
        }
        if next.is_empty() {
            break;
        }
        next.sort_unstable_by_key(|&(f, w, h, _)| (f, w, h));
        next.truncate(beam_w);
        beam = next;
    }
    (best_m, best_f, best_w)
}

fn std_close_zero(mut have: Vec<Row>, targets: &[Row]) -> (bool, Vec<Row>, Vec<Step>) {
    let set: HashSet<Row> = have.iter().copied().collect();
    let mut need: Vec<Row> = targets.iter().copied().filter(|x| !set.contains(x)).collect();
    let mut steps = Vec::new();
    let mut i = 0;
    while i < have.len() {
        for j in 0..i {
            for s in [-1, 1] {
                let v = norm(sum(have[i], have[j], s));
                if v == [0; 9] {
                    continue;
                }
                if let Some(pos) = need.iter().position(|&x| x == v) {
                    have.push(need.swap_remove(pos));
                    steps.push((i, j, s));
                    if need.is_empty() {
                        return (true, need, steps);
                    }
                }
            }
        }
        i += 1;
    }
    (need.is_empty(), need, steps)
}

fn std_min_helpers_leg(leg: &[Row; 23], max_h: usize) -> (Option<usize>, Vec<Row>, Option<Vec<Step>>) {
    let b = std_basis();
    let mut t = Vec::new();
    for &x in leg {
        let y = norm(x);
        if !b.contains(&y) && !t.contains(&y) {
            t.push(y);
        }
    }
    let (ok0, rem0, steps0) = std_close_zero(b.to_vec(), &t);
    if ok0 {
        return (Some(0), Vec::new(), Some(steps0));
    }
    if max_h == 0 {
        return (None, rem0, None);
    }
    let mut base_have = b.to_vec();
    for &(i, j, s) in &steps0 {
        base_have.push(norm(sum(base_have[i], base_have[j], s)));
    }
    let base_set: HashSet<Row> = base_have.iter().copied().collect();
    let mut h1_cands: HashMap<Row, Step> = HashMap::new();
    for i in 0..base_have.len() {
        for j in 0..i {
            for s in [-1, 1] {
                let v = norm(sum(base_have[i], base_have[j], s));
                if v != [0; 9] && !base_set.contains(&v) {
                    h1_cands.entry(v).or_insert((i, j, s));
                }
            }
        }
    }
    for (&h1, &st1) in &h1_cands {
        let mut have = base_have.clone();
        have.push(h1);
        let (ok1, _, mut st_rest) = std_close_zero(have, &rem0);
        if ok1 {
            let mut full = steps0.clone();
            full.push(st1);
            full.append(&mut st_rest);
            return (Some(1), rem0, Some(full));
        }
    }
    if max_h == 1 {
        return (None, rem0, None);
    }
    let mut useful: Vec<_> = h1_cands
        .iter()
        .map(|(&h1, &st1)| {
            let mut have = base_have.clone();
            have.push(h1);
            let (_, rem1, _) = std_close_zero(have, &rem0);
            (rem1.len(), h1, st1)
        })
        .collect();
    useful.sort_unstable_by_key(|&(rl, h1, _)| (rl, h1));
    let mut lim = useful.len();
    for (idx, &(rl, _, _)) in useful.iter().enumerate() {
        if rl == rem0.len() && idx >= 48 {
            lim = idx;
            break;
        }
    }
    for &(_, h1, st1) in &useful[..lim] {
        let mut have1 = base_have.clone();
        have1.push(h1);
        let (_, rem1, st1_rest) = std_close_zero(have1.clone(), &rem0);
        for &(i, j, s) in &st1_rest {
            have1.push(norm(sum(have1[i], have1[j], s)));
        }
        let set1: HashSet<Row> = have1.iter().copied().collect();
        let mut h2_seen = HashSet::new();
        for i in 0..have1.len() {
            for j in 0..i {
                for s in [-1, 1] {
                    let h2 = norm(sum(have1[i], have1[j], s));
                    if h2 != [0; 9] && !set1.contains(&h2) && h2_seen.insert(h2) {
                        let mut have2 = have1.clone();
                        have2.push(h2);
                        let (ok2, _, mut st2_rest) = std_close_zero(have2, &rem1);
                        if ok2 {
                            let mut full = steps0.clone();
                            full.push(st1);
                            full.extend(st1_rest);
                            full.push((i, j, s));
                            full.append(&mut st2_rest);
                            return (Some(2), rem0, Some(full));
                        }
                    }
                }
            }
        }
    }
    (None, rem0, None)
}

fn exact_std_cost(m: &Model, max_h: usize) -> (usize, [Option<usize>; 3], [usize; 3], Option<usize>, Option<Hit>) {
    let f = floor_std(m);
    let mut hs = [None; 3];
    let mut rems = [0usize; 3];
    let mut sts: [Option<Vec<Step>>; 3] = [None, None, None];
    for l in 0..3 {
        let (h, r, s) = std_min_helpers_leg(&m[l], max_h);
        hs[l] = h;
        rems[l] = r.len();
        sts[l] = s;
    }
    if let [Some(s0), Some(s1), Some(s2)] = sts {
        let hh = Hit {
            model: *m,
            bases: [std_basis(); 3],
            steps: [s0, s1, s2],
        };
        assert!(hh.check(false));
        let c = hh.cost();
        (f, hs, rems, Some(c), Some(hh))
    } else {
        (f, hs, rems, None, None)
    }
}

fn main() {
    let t_start = Instant::now();
    rayon::ThreadPoolBuilder::new().num_threads(4).build_global().unwrap();
    let out_dir = Path::new("work/swarm-c4096");
    let gl = build_gl3_f2();
    let (left, right, lpt, rrt) = precompute_tables(&gl);
    let ranks: [u8; 512] = std::array::from_fn(|w| mat3_rank(u16_to_mat(w as u16)));

    let text = fs::read_to_string("runs/20261220T2138Z-deep-plus-5m/results/classes.jsonl").unwrap();
    let entries: Vec<ClassEntry> = text.lines().filter(|l| !l.trim().is_empty()).map(|l| serde_json::from_str(l).unwrap()).collect();
    for idx in 0..18 {
        assert!(valid_f2(&shear_f2(&entries[0].f2, idx)), "shear_f2 {idx} invalid");
    }

    // =========================================================================
    // Deduplicate ALL 179 entries into raw F_2 components and exact equiv classes
    // =========================================================================
    let mut raw_comps: Vec<(usize, Vec<F2Model>, HashSet<u64>, BTreeMap<usize, usize>, bool, u64)> = Vec::new();
    for e in &entries {
        let h = hash_f2(&e.f2);
        if let Some(pos) = raw_comps.iter().position(|c| c.2.contains(&h)) {
            raw_comps[pos].4 |= e.lifted;
            continue;
        }
        let (nodes, seen, deg_hist) = full_bfs_f2(e.f2, 10_000);
        assert_eq!(nodes.len(), e.comp_size);
        raw_comps.push((e.comp_size, nodes, seen, deg_hist, e.lifted, e.f2_hash));
    }
    println!("Total raw F_2 comps from {} entries: {}", entries.len(), raw_comps.len());

    // Group by invariant signature, then split if exact equivalence fails.
    let mut sig_groups: HashMap<String, Vec<usize>> = HashMap::new();
    for (ri, c) in raw_comps.iter().enumerate() {
        let sig = comp_inv_sig(&c.1, &c.3, &ranks);
        sig_groups.entry(sig).or_default().push(ri);
    }
    let mut equiv_classes: Vec<Vec<usize>> = Vec::new();
    for (_, group) in sig_groups {
        let mut sub: Vec<Vec<usize>> = Vec::new();
        for ri in group {
            let mut matched = false;
            for sc in &mut sub {
                if is_equiv(&raw_comps[ri].1, &raw_comps[sc[0]].1, &gl, &left, &right, &lpt, &rrt, &ranks) {
                    sc.push(ri);
                    matched = true;
                    break;
                }
            }
            if !matched {
                sub.push(vec![ri]);
            }
        }
        equiv_classes.extend(sub);
    }
    equiv_classes.sort_by_key(|c| (std::cmp::Reverse(raw_comps[c[0]].0), raw_comps[c[0]].5));
    println!("Distinct GL_3(F_2)^3 x S_3 classes across ALL classes.jsonl: {} ({:.2}s)", equiv_classes.len(), t_start.elapsed().as_secs_f64());

    // =========================================================================
    // PART 1a: Exhaustive std_floor-oriented scan of size=3072 (ALL 3,072 nodes!)
    // =========================================================================
    println!("\n=== PART 1a: Full 3,072-node std_floor-oriented scan ===");
    let c3072_ri = raw_comps.iter().position(|c| c.0 == 3072).unwrap();
    let n3072 = &raw_comps[c3072_ri].1;
    let f2_scan_3072: Vec<_> = n3072
        .par_iter()
        .map(|&m| {
            let p = leg_counts_f2(&m);
            let sd: usize = p.iter().map(|&x| x as usize).sum();
            let ml = *p.iter().min().unwrap() as usize;
            let (am, af2) = align_f2_greedy(m, 12);
            let af2_raw = floor_std_f2(&m);
            (sd, ml, af2.min(af2_raw), af2_raw, p, m, am)
        })
        .collect();
    let mut sd_h3072: BTreeMap<usize, usize> = BTreeMap::new();
    let mut ml_h3072: BTreeMap<usize, usize> = BTreeMap::new();
    let mut af2_h3072: BTreeMap<usize, usize> = BTreeMap::new();
    for &(sd, ml, af2, _, _, _, _) in &f2_scan_3072 {
        *sd_h3072.entry(sd).or_insert(0) += 1;
        *ml_h3072.entry(ml).or_insert(0) += 1;
        *af2_h3072.entry(af2).or_insert(0) += 1;
    }
    println!("3072 sum_d hist: {sd_h3072:?}");
    println!("3072 min_leg hist: {ml_h3072:?}");
    println!("3072 greedy-F2 std_floor lower-bound hist: {af2_h3072:?}");

    // Lift ALL nodes with (af2 <= 52) OR (ml <= 18) OR (sd <= 61), plus top 128 ranked by (af2, sd, ml)
    let mut ranked3072: Vec<_> = f2_scan_3072.iter().cloned().collect();
    ranked3072.sort_unstable_by_key(|&(sd, ml, af2, _, _, _, _)| (af2, sd, ml));
    let mut pick_3072 = Vec::new();
    let mut pick_h = HashSet::new();
    for (idx, item) in ranked3072.iter().enumerate() {
        let (sd, ml, af2, _, _, m, am) = *item;
        if idx < 192 || af2 <= 52 || ml <= 18 || sd <= 61 {
            if pick_h.insert(hash_f2(&m)) {
                pick_3072.push((sd, ml, af2, m));
            }
            // Also try lifting the F_2-aligned representative if distinct!
            if pick_h.insert(hash_f2(&am)) && af2 <= 53 {
                pick_3072.push((sd, ml, af2, am));
            }
        }
    }
    println!("3072 lifting {} selected F2 nodes (incl. F2-aligned reps with af2<=53)...", pick_3072.len());
    let z3072_cands: Vec<(usize, usize, Model)> = pick_3072
        .par_iter()
        .flat_map_iter(|&(sd, af2, _, m)| {
            match core_solve::lift_f2(&m) {
                Ok(v) => v.into_iter().filter(|zm| lift::valid(zm)).map(move |zm| (sd, af2, zm)).collect::<Vec<_>>(),
                Err(_) => Vec::new(),
            }
        })
        .collect();
    let mut seen_z = HashSet::new();
    let z3072_uniq: Vec<_> = z3072_cands.into_iter().filter(|&(_, _, zm)| seen_z.insert(hash_z(&zm))).collect();
    println!("3072 selected -> {} unique verified Z models; running beam(8,8,3) alignment...", z3072_uniq.len());

    let mut af_h_z3072: BTreeMap<usize, usize> = BTreeMap::new();
    let mut best_3072_af = 99usize;
    let mut best_3072_cost: Option<usize> = None;
    let mut low_3072: Vec<_> = z3072_uniq
        .par_iter()
        .map(|&(sd, _af2, zm)| {
            let (am, af, aw) = align_std_beam(zm, 8, 8, 3);
            assert!(lift::valid(&am));
            (af, aw, sd, am)
        })
        .collect();
    for &(af, _, _, _) in &low_3072 {
        *af_h_z3072.entry(af).or_insert(0) += 1;
        best_3072_af = best_3072_af.min(af);
    }
    low_3072.sort_unstable_by_key(|&(af, aw, sd, _)| (af, aw, sd));
    low_3072.retain(|&(af, _, _, _)| af <= 54);
    println!("3072 full-scan aligned_floor hist: {af_h_z3072:?} ({} models <= 54)", low_3072.len());
    let mut low_3072_details = Vec::new();
    for (i, &(af, aw, sd, am)) in low_3072.iter().take(64).enumerate() {
        let (am2, af2, aw2) = if af <= 53 {
            align_std_beam(am, 32, 12, 3)
        } else {
            (am, af, aw)
        };
        assert!(lift::valid(&am2));
        let (_, hs, rems, cost, hit_opt) = exact_std_cost(&am2, 2);
        if let Some(c) = cost {
            if best_3072_cost.is_none_or(|o| c < o) {
                best_3072_cost = Some(c);
            }
            if c <= 55 {
                println!("  *** ALERT 3072 ONE-SHOT COST={c} (af={af2})! ***");
                fs::write(out_dir.join(format!("scan3072-oneshot-{c}.json")), serde_json::to_string_pretty(&hit_opt.unwrap()).unwrap()).unwrap();
            }
        }
        if af2 <= 52 {
            println!("  *** ALERT 3072 STD_FLOOR={af2} <= 52! ***");
            fs::write(out_dir.join(format!("scan3072-floor-{af2}.json")), serde_json::to_string_pretty(&am2).unwrap()).unwrap();
        }
        if af2 <= 53 || cost.is_some_and(|c| c <= 57) || i < 6 {
            println!("  3072_scan[{i:2}]: sd_f2={sd} af={af2}(w={aw2}) sprof={:?} h={hs:?} rem={rems:?} cost={cost:?}", std_profile(&am2));
        }
        low_3072_details.push(json!({"sd_f2": sd, "af": af2, "aw": aw2, "sprof": std_profile(&am2), "h": hs, "rem": rems, "cost": cost}));
    }

    // =========================================================================
    // PART 1b & PART 3: Scan ALL distinct classes in classes.jsonl!
    // =========================================================================
    println!("\n=== PART 1b & 3: Scanning ALL {} distinct classes ===", equiv_classes.len());
    let mut class_table = Vec::new();
    let mut unliftable_leads = Vec::new();
    for (ci, members) in equiv_classes.iter().enumerate() {
        let rep_ri = members[0];
        let (csz, ref nodes, _, _, any_lifted_flag, rep_hash) = raw_comps[rep_ri];
        let any_lifted = members.iter().any(|&ri| raw_comps[ri].4);
        let mut min_d = usize::MAX;
        let mut min_leg = 99usize;
        let mut min_leg_prof = [0u8; 3];
        let mut cnt_leg_le19 = 0usize;
        let mut min_af2 = 99usize;
        let mut best_f2_nodes: Vec<(usize, usize, usize, F2Model)> = Vec::new();
        for &m in nodes {
            let p = leg_counts_f2(&m);
            let sd: usize = p.iter().map(|&x| x as usize).sum();
            let ml = *p.iter().min().unwrap() as usize;
            if sd < min_d {
                min_d = sd;
            }
            if ml < min_leg {
                min_leg = ml;
                min_leg_prof = p;
            }
            if ml <= 19 {
                cnt_leg_le19 += 1;
            }
            best_f2_nodes.push((sd, ml, floor_std_f2(&m), m));
        }
        best_f2_nodes.sort_unstable_by_key(|&(sd, ml, af2, _)| (sd, af2, ml));
        // Run greedy F_2 alignment on up to 64 best nodes
        let mut af2_cands: Vec<(usize, usize, F2Model, F2Model)> = Vec::new();
        for &(sd, _ml, _, m) in best_f2_nodes.iter().take(64) {
            let (am, af2) = align_f2_greedy(m, 10);
            min_af2 = min_af2.min(af2);
            af2_cands.push((af2, sd, m, am));
        }
        // Also run greedy F_2 alignment on up to 32 lowest min_leg nodes
        let mut by_leg = best_f2_nodes.clone();
        by_leg.sort_unstable_by_key(|&(sd, ml, af2, _)| (ml, sd, af2));
        for &(sd, _ml, _, m) in by_leg.iter().take(32) {
            let (am, af2) = align_f2_greedy(m, 10);
            min_af2 = min_af2.min(af2);
            af2_cands.push((af2, sd, m, am));
        }
        af2_cands.sort_unstable_by_key(|&(af2, sd, _, _)| (af2, sd));

        // Lift top distinct nodes (dedup) to check real liftability, best_af, and exact one-shot
        let mut lift_ok = 0usize;
        let mut lift_fail = 0usize;
        let mut first_err: Option<String> = None;
        let mut lift_pool = Vec::new();
        let mut lp_seen = HashSet::new();
        for &(sd, _, _, m) in best_f2_nodes.iter().take(16) {
            if lp_seen.insert(hash_f2(&m)) {
                lift_pool.push((sd, m));
            }
        }
        for &(sd, _, _, m) in by_leg.iter().take(8) {
            if lp_seen.insert(hash_f2(&m)) {
                lift_pool.push((sd, m));
            }
        }
        for &(_, sd, _, am) in af2_cands.iter().take(8) {
            if lp_seen.insert(hash_f2(&am)) {
                lift_pool.push((sd, am));
            }
        }
        let mut z_models = Vec::new();
        let mut zm_seen = HashSet::new();
        for (_, fm) in &lift_pool {
            match core_solve::lift_f2(fm) {
                Ok(vs) => {
                    lift_ok += 1;
                    for zm in vs {
                        if lift::valid(&zm) && zm_seen.insert(hash_z(&zm)) {
                            z_models.push(zm);
                        }
                    }
                }
                Err(e) => {
                    lift_fail += 1;
                    if first_err.is_none() {
                        first_err = Some(e);
                    }
                }
            }
        }
        let mut best_af_z: Option<usize> = None;
        let mut best_cost_z: Option<usize> = None;
        if !z_models.is_empty() {
            // Sort by sum_d_z and align up to 48 models (cap for speed across 50 classes)
            z_models.sort_unstable_by_key(|m| (floor_std(m), sum_d_z(m)));
            let take_n = if csz >= 512 || min_leg <= 19 || min_af2 <= 54 { 48 } else { 16 };
            let aligned: Vec<_> = z_models
                .iter()
                .take(take_n)
                .copied()
                .collect::<Vec<_>>()
                .into_par_iter()
                .map(|zm| {
                    let (am, af, aw) = align_std_beam(zm, 6, 8, 3);
                    (af, aw, am)
                })
                .collect();
            let mut min_af = usize::MAX;
            for &(af, _, _) in &aligned {
                min_af = min_af.min(af);
            }
            best_af_z = Some(min_af);
            for &(af, _, am) in &aligned {
                if af <= 54 {
                    let (_, _, _, cost, hit_opt) = exact_std_cost(&am, 2);
                    if let Some(c) = cost && best_cost_z.is_none_or(|o| c < o) {
                        best_cost_z = Some(c);
                    }
                    if af <= 52 {
                        println!("  *** ALERT class {ci} (size={csz}) STD_FLOOR={af} <= 52! ***");
                    }
                    if let Some(c) = cost && c <= 55 {
                        println!("  *** ALERT class {ci} (size={csz}) ONE-SHOT={c} <= 55! ***");
                        fs::write(out_dir.join(format!("class{ci}-sz{csz}-oneshot-{c}.json")), serde_json::to_string_pretty(&hit_opt.unwrap()).unwrap()).unwrap();
                    }
                }
            }
        }
        let _ = any_lifted_flag;
        if (lift_ok == 0 || !any_lifted) && (min_d <= 61 || min_leg <= 19) {
            unliftable_leads.push(json!({
                "class_id": ci,
                "comp_size": csz,
                "rep_f2_hash": rep_hash,
                "jsonl_lifted_flag": any_lifted,
                "lift_ok_in_scan": lift_ok,
                "lift_fail_in_scan": lift_fail,
                "first_err": first_err,
                "min_d_f2": min_d,
                "min_leg_f2": min_leg,
                "min_leg_prof": min_leg_prof,
                "cnt_leg_le19": cnt_leg_le19,
                "min_af2": min_af2,
            }));
        }
        if csz >= 512 || min_leg <= 19 || best_af_z.is_some_and(|a| a <= 55) || !any_lifted {
            println!(
                "  c{ci:2} sz={csz:4} nraw={} lifted={any_lifted}/{lift_ok} min_d={min_d} min_leg={min_leg}({cnt_leg_le19}) min_af2={min_af2} best_af_z={best_af_z:?} best_cost_z={best_cost_z:?}",
                members.len()
            );
        }
        class_table.push(json!({
            "class_id": ci,
            "comp_size": csz,
            "num_raw_comps": members.len(),
            "rep_f2_hash": rep_hash,
            "jsonl_lifted": any_lifted,
            "lift_ok": lift_ok,
            "lift_fail": lift_fail,
            "first_err": first_err,
            "min_d_f2": min_d,
            "min_leg_f2": min_leg,
            "min_leg_prof": min_leg_prof,
            "cnt_leg_le19": cnt_leg_le19,
            "min_af2": min_af2,
            "unique_z_lifted": z_models.len(),
            "best_af_z": best_af_z,
            "best_cost_z": best_cost_z,
        }));
    }

    // =========================================================================
    // PART 2: GL_3(F_2)^3 orbit choice effect on {-1,0,1} lift count & quality
    // =========================================================================
    println!("\n=== PART 2: GL_3(F_2)^3 basis transforms & hidden {{-1,0,1}} lifts ===");
    let targets_p2: Vec<(&str, F2Model)> = vec![
        ("c4096_d60_r2", entries.iter().find(|e| e.comp_size == 4096 && e.sum_d_f2 == 60).unwrap().f2),
        ("sz3072_best_d61", raw_comps[c3072_ri].1.iter().copied().find(|m| hash_f2(m) == 4091655138263436721).unwrap_or(raw_comps[c3072_ri].1[0])),
    ];
    let mut part2_results = Vec::new();
    for (name, base_f2) in targets_p2 {
        let base_lifts = core_solve::lift_f2(&base_f2).map(|v| v.len()).unwrap_or(0);
        let mut rng = Random::new(0x5eed_c4096_2026);
        let mut f2_cands: Vec<(String, F2Model)> = Vec::new();
        // All 18 single F_2 elementary shears
        for idx in 0..18 {
            f2_cands.push((format!("shear_{idx}"), shear_f2(&base_f2, idx)));
        }
        // 200 random GL_3(F_2)^3 transforms (keep only those with moderate support or test all? lift_f2 is sub-ms!)
        let mut r_bytes = 0u64;
        let mut pick_idx = |r: &mut u64| -> usize {
            *r = r.wrapping_add(0x9e3779b97f4a7c15);
            let mut z = *r;
            z = (z ^ (z >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
            z = (z ^ (z >> 27)).wrapping_mul(0x94d049bb133111eb);
            ((z ^ (z >> 31)) as usize) % 168
        };
        let _ = &mut rng;
        for k in 0..200 {
            let pi = pick_idx(&mut r_bytes);
            let qi = pick_idx(&mut r_bytes);
            let ri = pick_idx(&mut r_bytes);
            let tm = transform_f2(&base_f2, &left, &right, &lpt, &rrt, pi, qi, ri);
            f2_cands.push((format!("rand_{k}_{pi}_{qi}_{ri}"), tm));
        }
        let scan: Vec<_> = f2_cands
            .par_iter()
            .filter_map(|(lbl, fm)| {
                let models = core_solve::lift_f2(fm).ok()?;
                if models.is_empty() {
                    return None;
                }
                let n = models.len();
                let mut min_zd = usize::MAX;
                let mut min_af = usize::MAX;
                let mut core_hit = None;
                for zm in models.iter().take(16) {
                    assert!(lift::valid(zm));
                    let zd = sum_d_z(zm);
                    min_zd = min_zd.min(zd);
                    if zd.saturating_sub(13) <= 52 {
                        if let Some(hc) = core_solve::solve_core(zm, 52) {
                            let c = hc.cost();
                            if core_hit.is_none_or(|o| c < o) {
                                core_hit = Some(c);
                            }
                        }
                    }
                    let (_, af, _) = align_std_beam(*zm, 4, 6, 3);
                    min_af = min_af.min(af);
                }
                Some((lbl.clone(), hash_f2(fm), n, min_zd, min_af, core_hit))
            })
            .collect();
        let mut n_hist: BTreeMap<usize, usize> = BTreeMap::new();
        let mut af_hist: BTreeMap<usize, usize> = BTreeMap::new();
        let mut best_core = None;
        let mut best_af = 99usize;
        let mut max_n = base_lifts;
        for &(_, _, n, _, af, ch) in &scan {
            *n_hist.entry(n).or_insert(0) += 1;
            *af_hist.entry(af).or_insert(0) += 1;
            best_af = best_af.min(af);
            max_n = max_n.max(n);
            if let Some(c) = ch && best_core.is_none_or(|o| c < o) {
                best_core = Some(c);
            }
        }
        println!("  P2 {name}: base_lifts={base_lifts}, lifted_transforms={}/{}, lift_cnt_hist={n_hist:?}, af_hist={af_hist:?}, best_af={best_af}, best_core(<=52)={best_core:?}", scan.len(), f2_cands.len());
        part2_results.push(json!({
            "name": name,
            "base_lifts": base_lifts,
            "tested_transforms": f2_cands.len(),
            "lifted_transforms": scan.len(),
            "max_lift_count": max_n,
            "lift_count_hist": n_hist,
            "best_af_hist": af_hist,
            "best_af": best_af,
            "best_core_le52": best_core,
        }));
    }

    let report = json!({
        "elapsed_s": t_start.elapsed().as_secs_f64(),
        "total_entries": entries.len(),
        "total_raw_comps": raw_comps.len(),
        "total_equiv_classes": equiv_classes.len(),
        "scan_3072": {
            "sum_d_hist": sd_h3072,
            "min_leg_hist": ml_h3072,
            "greedy_f2_floor_lb_hist": af2_h3072,
            "lifted_f2_nodes": pick_3072.len(),
            "unique_z_models": z3072_uniq.len(),
            "aligned_floor_hist": af_h_z3072,
            "best_aligned_floor": best_3072_af,
            "best_exact_cost": best_3072_cost,
            "low_details": low_3072_details,
        },
        "unliftable_leads": unliftable_leads,
        "part2_gl3_f2_transforms": part2_results,
        "all_classes": class_table,
    });
    fs::write(out_dir.join("scan_classes_results.json"), serde_json::to_string_pretty(&report).unwrap()).unwrap();
    println!("\nALL DONE in {:.2}s. Saved work/swarm-c4096/scan_classes_results.json", t_start.elapsed().as_secs_f64());
}
