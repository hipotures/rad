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
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};
use std::fs;
use std::path::Path;
use std::time::Instant;

#[derive(Clone, Deserialize)]
struct ClassEntry {
    f2_hash: u64,
    comp_size: usize,
    comp_capped: bool,
    sum_d_f2: usize,
    f2_profile: [u8; 3],
    lifted: bool,
    min_z_d: Option<usize>,
    best_aligned_floor: Option<usize>,
    f2: F2Model,
}

#[derive(Clone, Serialize)]
struct SavedHit {
    label: String,
    f2_hash: u64,
    z_hash: u64,
    comp_size: usize,
    sum_d_f2: usize,
    sum_d_z: usize,
    cost: usize,
    is_core: bool,
    hit: Hit,
}

// =========================================================================
// Exact GL_3(F_2)^3 x S_3 equivalence checking
// =========================================================================

type Mat3 = [u8; 3]; // 3 rows, each 3 bits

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
    [
        (w & 0x7) as u8,
        ((w >> 3) & 0x7) as u8,
        ((w >> 6) & 0x7) as u8,
    ]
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
    assert_eq!(out.len(), 168);
    out
}

/// The 6 exact discrete symmetries of T_{3,3,3} = sum A[i,j] B[j,k] C[i,k].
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

/// Precompute (L_idx, R_idx) transform table for all 512 3x3 F_2 matrices.
fn precompute_mul_tables(gl: &[(Mat3, Mat3)]) -> (Vec<[u16; 512]>, Vec<[u16; 512]>) {
    let left: Vec<[u16; 512]> = gl
        .iter()
        .map(|&(p, _)| std::array::from_fn(|w| mat_to_u16(mat3_mul(p, u16_to_mat(w as u16)))))
        .collect();
    let right: Vec<[u16; 512]> = gl
        .iter()
        .map(|&(_, q)| std::array::from_fn(|w| mat_to_u16(mat3_mul(u16_to_mat(w as u16), q))))
        .collect();
    (left, right)
}

#[inline]
fn hash_leg_sorted(leg: &[u16; 23]) -> u64 {
    let mut s = *leg;
    s.sort_unstable();
    let mut h = 0xcbf29ce484222325u64;
    for &w in &s {
        h ^= w as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    h
}

#[inline]
fn rank_sig_leg(leg: &[u16; 23], ranks: &[u8; 512]) -> [u8; 3] {
    let mut cnt = [0u8; 3];
    for &w in leg {
        let r = ranks[w as usize];
        if r >= 1 && r <= 3 {
            cnt[(r - 1) as usize] += 1;
        }
    }
    cnt
}

fn transform_f2(
    m: &F2Model,
    left: &[[u16; 512]],
    right: &[[u16; 512]],
    p_idx: usize,
    q_idx: usize,
    r_idx: usize,
    left_pt_inv: &[[u16; 512]],
    right_rt: &[[u16; 512]],
) -> F2Model {
    // A' = P A Q^{-1}, B' = Q B R^{-1}, C' = (P^{-1})^T C R^T
    let lp = &left[p_idx];
    let rq_inv = &right[q_idx]; // right stores multiply by inv
    let lq = &left[q_idx];
    let rr_inv = &right[r_idx];
    let lpt = &left_pt_inv[p_idx];
    let rrt = &right_rt[r_idx];
    [
        std::array::from_fn(|t| rq_inv[lp[m[0][t] as usize] as usize]),
        std::array::from_fn(|t| rr_inv[lq[m[1][t] as usize] as usize]),
        std::array::from_fn(|t| rrt[lpt[m[2][t] as usize] as usize]),
    ]
}

fn precompute_c_tables(gl: &[(Mat3, Mat3)]) -> (Vec<[u16; 512]>, Vec<[u16; 512]>) {
    let left_pt_inv: Vec<[u16; 512]> = gl
        .iter()
        .map(|&(_, p_inv)| {
            let p_inv_t = mat3_tr(p_inv);
            std::array::from_fn(|w| mat_to_u16(mat3_mul(p_inv_t, u16_to_mat(w as u16))))
        })
        .collect();
    let right_rt: Vec<[u16; 512]> = gl
        .iter()
        .map(|&(r, _)| {
            let r_t = mat3_tr(r);
            std::array::from_fn(|w| mat_to_u16(mat3_mul(u16_to_mat(w as u16), r_t)))
        })
        .collect();
    (left_pt_inv, right_rt)
}

/// Exact test whether `a` can be mapped into component `comp_b` under GL_3(F_2)^3 x S_3.
/// Returns Some(witness_description) if equivalent, None if provably inequivalent.
fn find_equiv_witness(
    comp_a: &[F2Model],
    comp_b: &[F2Model],
    gl: &[(Mat3, Mat3)],
    left: &[[u16; 512]],
    right: &[[u16; 512]],
    left_pt_inv: &[[u16; 512]],
    right_rt: &[[u16; 512]],
    ranks: &[u8; 512],
) -> Option<serde_json::Value> {
    let comp_b_hashes: HashSet<u64> = comp_b.iter().map(hash_f2).collect();

    // Pick a node in comp_a from the smallest non-empty (sum_d_f2, sorted_profile) bucket in comp_b.
    let mut bucket_b: HashMap<(usize, [u8; 3]), Vec<&F2Model>> = HashMap::new();
    for m in comp_b {
        let mut prof = leg_counts_f2(m);
        let sd: usize = prof.iter().map(|&x| x as usize).sum();
        prof.sort_unstable();
        bucket_b.entry((sd, prof)).or_default().push(m);
    }

    let mut best_pick: Option<(usize, &F2Model, (usize, [u8; 3]))> = None;
    for m in comp_a {
        let mut prof = leg_counts_f2(m);
        let sd: usize = prof.iter().map(|&x| x as usize).sum();
        prof.sort_unstable();
        let bsz = bucket_b.get(&(sd, prof)).map(|v| v.len()).unwrap_or(0);
        if bsz == 0 {
            return None; // Proof of non-equivalence: bucket absent in comp_b!
        }
        if best_pick.is_none_or(|(old, _, _)| bsz < old) {
            best_pick = Some((bsz, m, (sd, prof)));
        }
    }
    let (bsz, seed_a, key) = best_pick?;
    let targets = &bucket_b[&key];

    // Also filter targets by exact sorted multiset of (rank1, rank2, rank3) across legs!
    let rank_sig_sorted = |m: &F2Model| -> [[u8; 3]; 3] {
        let mut rs = [
            rank_sig_leg(&m[0], ranks),
            rank_sig_leg(&m[1], ranks),
            rank_sig_leg(&m[2], ranks),
        ];
        rs.sort_unstable();
        rs
    };
    let rs_a = rank_sig_sorted(seed_a);
    let filtered_targets: Vec<&F2Model> = targets
        .iter()
        .copied()
        .filter(|m| rank_sig_sorted(m) == rs_a)
        .collect();
    if filtered_targets.is_empty() {
        return None;
    }

    // Index leg-0 sorted multiset of each target node in filtered_targets (and leg-0 exact sorted array to verify zero collision).
    let mut leg0_map: HashMap<[u16; 23], Vec<&F2Model>> = HashMap::new();
    for &tm in &filtered_targets {
        let mut l0 = tm[0];
        l0.sort_unstable();
        leg0_map.entry(l0).or_default().push(tm);
    }

    // Try all 6 S_3 discrete symmetries on seed_a, then all 168*168 (P, Q) pairs.
    for (si, &(perm, tmask)) in SYMS.iter().enumerate() {
        let sa = apply_sym(seed_a, perm, tmask);
        let rs0 = rank_sig_leg(&sa[0], ranks);
        let rs1 = rank_sig_leg(&sa[1], ranks);
        let rs2 = rank_sig_leg(&sa[2], ranks);
        let d0 = leg_counts_f2(&sa)[0];
        // Pre-filter leg0_map by rank sig and distinct count of leg 0
        let has_cand = filtered_targets.iter().any(|tm| {
            rank_sig_leg(&tm[0], ranks) == rs0
                && rank_sig_leg(&tm[1], ranks) == rs1
                && rank_sig_leg(&tm[2], ranks) == rs2
                && leg_counts_f2(tm)[0] == d0
        });
        if !has_cand {
            continue;
        }
        for p_idx in 0..gl.len() {
            let lp = &left[p_idx];
            let pa: [u16; 23] = std::array::from_fn(|t| lp[sa[0][t] as usize]);
            for q_idx in 0..gl.len() {
                let rq_inv = &right[q_idx];
                let mut a_prime: [u16; 23] = std::array::from_fn(|t| rq_inv[pa[t] as usize]);
                a_prime.sort_unstable();
                if let Some(_cands) = leg0_map.get(&a_prime) {
                    // Check all 168 R choices
                    for r_idx in 0..gl.len() {
                        let cand = transform_f2(
                            &sa,
                            left,
                            right,
                            p_idx,
                            q_idx,
                            r_idx,
                            left_pt_inv,
                            right_rt,
                        );
                        let ch = hash_f2(&cand);
                        if comp_b_hashes.contains(&ch) {
                            assert!(valid_f2(&cand));
                            return Some(json!({
                                "sym_idx": si,
                                "perm": perm,
                                "transpose_mask": tmask,
                                "p_idx": p_idx,
                                "q_idx": q_idx,
                                "r_idx": r_idx,
                                "p": gl[p_idx].0,
                                "q": gl[q_idx].0,
                                "r": gl[r_idx].0,
                                "bucket_key": [key.0, key.1],
                                "bucket_size": bsz,
                                "filtered_targets": filtered_targets.len(),
                                "target_hash": ch,
                                "seed_a_hash": hash_f2(seed_a),
                            }));
                        }
                    }
                }
            }
        }
    }
    None
}

// =========================================================================
// Full exact F_2 BFS and component invariants
// =========================================================================

fn full_bfs_f2(seed: F2Model, limit: usize) -> (Vec<F2Model>, HashSet<u64>, BTreeMap<usize, usize>, bool) {
    let mut seen = HashSet::new();
    let mut nodes = Vec::new();
    let mut deg_hist: BTreeMap<usize, usize> = BTreeMap::new();
    let mut q = VecDeque::new();
    let sh = hash_f2(&seed);
    seen.insert(sh);
    nodes.push(seed);
    q.push_back(seed);
    let mut capped = false;
    while let Some(m) = q.pop_front() {
        let mut deg = 0usize;
        let mut neighbors = HashSet::new();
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
                        if neighbors.insert(h) {
                            deg += 1;
                        }
                        if seen.insert(h) {
                            if nodes.len() >= limit {
                                capped = true;
                                return (nodes, seen, deg_hist, capped);
                            }
                            nodes.push(nm);
                            q.push_back(nm);
                        }
                    }
                }
            }
        }
        *deg_hist.entry(deg).or_insert(0) += 1;
    }
    (nodes, seen, deg_hist, capped)
}

fn component_summary(nodes: &[F2Model], deg_hist: &BTreeMap<usize, usize>, ranks: &[u8; 512]) -> serde_json::Value {
    let mut sum_d_hist: BTreeMap<usize, usize> = BTreeMap::new();
    let mut prof_hist: BTreeMap<[u8; 3], usize> = BTreeMap::new();
    let mut sorted_prof_hist: BTreeMap<[u8; 3], usize> = BTreeMap::new();
    let mut rank_hist: BTreeMap<[[u8; 3]; 3], usize> = BTreeMap::new();
    let mut min_d = usize::MAX;
    for m in nodes {
        let p = leg_counts_f2(m);
        let sd: usize = p.iter().map(|&x| x as usize).sum();
        min_d = min_d.min(sd);
        *sum_d_hist.entry(sd).or_insert(0) += 1;
        *prof_hist.entry(p).or_insert(0) += 1;
        let mut sp = p;
        sp.sort_unstable();
        *sorted_prof_hist.entry(sp).or_insert(0) += 1;
        let mut rs = [
            rank_sig_leg(&m[0], ranks),
            rank_sig_leg(&m[1], ranks),
            rank_sig_leg(&m[2], ranks),
        ];
        rs.sort_unstable();
        *rank_hist.entry(rs).or_insert(0) += 1;
    }
    let mut raw_prof_vec: Vec<_> = prof_hist.into_iter().collect();
    raw_prof_vec.sort_by_key(|&(k, _)| k);
    let raw_prof_map: BTreeMap<String, usize> = raw_prof_vec
        .into_iter()
        .map(|(k, c)| (format!("{:?}", k), c))
        .collect();
    json!({
        "size": nodes.len(),
        "min_sum_d_f2": min_d,
        "sum_d_f2_hist": sum_d_hist,
        "sorted_f2_profile_hist": sorted_prof_hist.into_iter().map(|(k, v)| (format!("{:?}", k), v)).collect::<BTreeMap<_, _>>(),
        "raw_f2_profile_hist_top": raw_prof_map,
        "deg_hist": deg_hist,
        "sorted_rank_sig_hist_count": rank_hist.len(),
        "sorted_rank_sig_hist": rank_hist.into_iter().map(|(k, v)| (format!("{:?}", k), v)).collect::<BTreeMap<_, _>>(),
    })
}

// =========================================================================
// Shears, beam alignment, deep std solver, 3-helper core solver
// =========================================================================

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

fn max_abs_entry(m: &Model) -> i32 {
    m.iter().flatten().flatten().map(|v| v.abs()).max().unwrap_or(0)
}

fn align_std_beam(start: Model, beam_w: usize, depth: usize, inter_max: i32) -> (Model, usize, usize) {
    let start_f = floor_std(&start);
    let start_w = l1_weight(&start);
    let mut best_m = start;
    let mut best_f = start_f;
    let mut best_w = start_w;
    let mut beam: Vec<(usize, usize, u64, Model)> = vec![(start_f, start_w, hash_z(&start), start)];
    let mut seen = HashSet::from([beam[0].2]);

    for _ in 0..depth {
        let mut next: Vec<(usize, usize, u64, Model)> = Vec::new();
        for &(_, _, _, m) in &beam {
            for idx in 0..36 {
                if let Some(cand) = apply_shear_bound(&m, idx, inter_max) {
                    let h = hash_z(&cand);
                    if !seen.insert(h) {
                        continue;
                    }
                    let f = floor_std(&cand);
                    let w = l1_weight(&cand);
                    if max_abs_entry(&cand) <= 2 && (f, w) < (best_f, best_w) {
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

fn chain_std(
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
        if let Some(z) = chain_std(a, need.clone(), left - 1, path, fuel) {
            return Some(z);
        }
        if *fuel == 0 {
            break;
        }
    }
    None
}

fn solve_std_deep(m: &Model, cap: usize) -> Option<Hit> {
    let b = [std_basis(); 3];
    let mut slack = cap.checked_sub(floor_std(m))?;
    let mut steps: [Vec<Step>; 3] = std::array::from_fn(|_| Vec::new());
    for l in 0..3 {
        let mut need = Vec::new();
        let have_base: Vec<Row> = b[l].to_vec();
        for &x in &m[l] {
            let y = norm(x);
            if !have_base.contains(&y) && !need.contains(&y) {
                need.push(y);
            }
        }
        let n = need.len();
        let sol = (0..=slack.min(4)).find_map(|k| {
            let mut fuel = 1024usize;
            chain_std(have_base.clone(), need.clone(), k, Vec::new(), &mut fuel)
        })?;
        slack -= sol.len() - n;
        steps[l] = sol;
    }
    let hit = Hit {
        model: *m,
        bases: b,
        steps,
    };
    (hit.cost() <= cap && hit.check(false)).then_some(hit)
}

fn close_u32(mut have: u32, triples: &[u32], edges: &[u32]) -> u32 {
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

fn graph_pairs(t: &[Row]) -> (Vec<u32>, Vec<(Row, Vec<u32>)>) {
    let mut triples = Vec::new();
    let mut pairs: HashMap<Row, Vec<u32>> = HashMap::new();
    for i in 0..t.len() {
        for j in 0..i {
            for s in [-1, 1] {
                let v = norm(sum(t[i], t[j], s));
                if v == [0; 9] {
                    continue;
                }
                let m = (1u32 << i) | (1u32 << j);
                if let Some(k) = t.iter().position(|&x| x == v) {
                    if k < i && k < j {
                        triples.push(m | (1u32 << k));
                    }
                } else {
                    pairs.entry(v).or_default().push(m);
                }
            }
        }
    }
    let mut list: Vec<(Row, Vec<u32>)> = pairs.into_iter().collect();
    list.sort_unstable_by_key(|(v, p)| (std::cmp::Reverse(p.len()), *v));
    (triples, list)
}

fn replay_leg(t: &[Row], basis_mask: u32, helpers: &[Row]) -> (Basis, Vec<Step>) {
    let mut have: Vec<Row> = t
        .iter()
        .enumerate()
        .filter_map(|(i, &r)| (basis_mask >> i & 1 != 0).then_some(r))
        .collect();
    let basis: Basis = have.clone().try_into().expect("9-row basis");
    let mut steps = Vec::new();
    let mut pending = helpers.iter();
    while !t.iter().all(|x| have.contains(x)) {
        let mut choices = HashMap::new();
        for i in 0..have.len() {
            for j in 0..i {
                for s in [-1, 1] {
                    choices.entry(norm(sum(have[i], have[j], s))).or_insert((i, j, s));
                }
            }
        }
        let next = t
            .iter()
            .find(|x| !have.contains(x) && choices.contains_key(*x))
            .or_else(|| pending.next())
            .expect("unreachable target in 3-helper replay");
        steps.push(choices[next]);
        have.push(*next);
    }
    (basis, steps)
}

fn build_orig_states(t: &[Row], triples: &[u32]) -> Vec<(u32, u32)> {
    let d = t.len();
    let mut seen: HashMap<u32, u32> = HashMap::new();
    let mut mask = 511u32;
    let limit = 1u32 << d;
    while mask < limit {
        let closed = close_u32(mask, triples, &[]);
        let slot = seen.entry(closed).or_insert(0);
        if *slot == 0 {
            let b: Vec<Row> = t
                .iter()
                .enumerate()
                .filter_map(|(i, &r)| (mask >> i & 1 != 0).then_some(r))
                .collect();
            if core_solve::unimodular(&b) {
                *slot = mask;
            }
        }
        let low = 1u32 << mask.trailing_zeros();
        let next = mask + low;
        mask = next | (((mask ^ next) >> 2) / low);
    }
    let mut v: Vec<_> = seen.into_iter().filter(|&(_, b)| b != 0).collect();
    v.sort_unstable_by_key(|&(h, b)| (std::cmp::Reverse(h.count_ones()), b));
    v
}

fn solve_leg_with_3_helpers(rows: &[Row]) -> Option<(Basis, Vec<Step>)> {
    let mut t: Vec<Row> = rows.iter().copied().map(norm).collect();
    t.sort_unstable();
    t.dedup();
    let d = t.len();
    if d < 9 || d > 21 {
        return None;
    }
    let done = (1u32 << d) - 1;
    let (triples, h1_all) = graph_pairs(&t);
    let h1_list: Vec<_> = h1_all.into_iter().take(16).collect();
    if h1_list.is_empty() {
        return None;
    }
    let states = build_orig_states(&t, &triples);
    for (h1, h1_pairs) in h1_list {
        let mut ext1 = t.clone();
        ext1.push(h1);
        let (rules1, h2_all) = graph_pairs(&ext1);
        let h2_list: Vec<_> = h2_all.into_iter().take(12).collect();
        let mut seen1 = HashSet::new();
        let mut avail1 = Vec::new();
        for &(m, b) in &states {
            if !h1_pairs.iter().any(|&p| m & p == p) {
                continue;
            }
            let c1 = close_u32(m | (1u32 << d), &rules1, &[]);
            if seen1.insert(c1) {
                avail1.push((c1, b));
            }
        }
        if avail1.is_empty() {
            continue;
        }
        for (h2, h2_pairs) in h2_list {
            let mut ext2 = ext1.clone();
            ext2.push(h2);
            let (rules2, h3_all) = graph_pairs(&ext2);
            let h3_list: Vec<_> = h3_all.into_iter().filter(|(_, p)| p.len() >= 2).collect();
            if h3_list.is_empty() {
                continue;
            }
            let all2 = done | (1u32 << d) | (1u32 << (d + 1));
            let mut seen2 = HashSet::new();
            for &(c1, b) in &avail1 {
                if !h2_pairs.iter().any(|&p| c1 & p == p) {
                    continue;
                }
                let c2 = close_u32(c1 | (1u32 << (d + 1)), &rules2, &[]);
                if !seen2.insert(c2) {
                    continue;
                }
                for (h3, h3_pairs) in &h3_list {
                    if !h3_pairs.iter().any(|&p| c2 & p == p)
                        || !h3_pairs.iter().any(|&p| (c2 & p).count_ones() == 1)
                    {
                        continue;
                    }
                    if close_u32(c2, &rules2, h3_pairs) == all2 {
                        return Some(replay_leg(&t, b, &[h1, h2, *h3]));
                    }
                }
            }
        }
    }
    None
}

fn eval_z_batch(
    label: &str,
    comp_size: usize,
    nodes: &[(usize, F2Model)],
    beam_w: usize,
    depth: usize,
    inter_max: i32,
) -> (serde_json::Value, Vec<SavedHit>) {
    let t0 = Instant::now();
    // Lift all nodes in parallel.
    let lift_res: Vec<_> = nodes
        .par_iter()
        .map(|&(sd_f2, f2)| {
            let h = hash_f2(&f2);
            let res = core_solve::lift_f2(&f2);
            match res {
                Ok(models) => {
                    for zm in &models {
                        assert!(lift::valid(zm), "lift failed exact 729 check!");
                    }
                    (h, sd_f2, f2, Ok(models))
                }
                Err(e) => (h, sd_f2, f2, Err(e)),
            }
        })
        .collect();

    let mut lift_ok_f2 = 0usize;
    let mut lift_fail_f2 = 0usize;
    let mut lift_err_hist: BTreeMap<String, usize> = BTreeMap::new();
    let mut orbit_hist: BTreeMap<usize, usize> = BTreeMap::new();
    let mut z_tasks: Vec<(u64, usize, Model)> = Vec::new();
    let mut seen_z: HashSet<u64> = HashSet::new();
    let mut total_z_raw = 0usize;
    let mut min_z_d = usize::MAX;
    let mut z_d_hist: BTreeMap<usize, usize> = BTreeMap::new();

    for (h, sd_f2, _f2, res) in &lift_res {
        match res {
            Ok(models) => {
                lift_ok_f2 += 1;
                *orbit_hist.entry(models.len()).or_insert(0) += 1;
                total_z_raw += models.len();
                for zm in models {
                    let zd = sum_d_z(zm);
                    min_z_d = min_z_d.min(zd);
                    *z_d_hist.entry(zd).or_insert(0) += 1;
                    let zh = hash_z(zm);
                    if seen_z.insert(zh) {
                        z_tasks.push((*h, *sd_f2, *zm));
                    }
                }
            }
            Err(e) => {
                lift_fail_f2 += 1;
                *lift_err_hist.entry(e.clone()).or_insert(0) += 1;
            }
        }
    }

    // Evaluate core (cap=51 + 3-helper if eligible) and beam alignment on every unique Z model.
    println!(
        "    [{}] lifted {}/{} F2 nodes (fail={}) -> {} raw / {} unique Z models in {:.2}s (min_z_d={})",
        label, lift_ok_f2, nodes.len(), lift_fail_f2, total_z_raw, z_tasks.len(), t0.elapsed().as_secs_f64(),
        if min_z_d == usize::MAX { 999 } else { min_z_d }
    );
    let eval_res: Vec<_> = z_tasks
        .par_iter()
        .map(|&(f2h, sd_f2, zm)| {
            let zh = hash_z(&zm);
            let zd = sum_d_z(&zm);
            let z_prof = leg_counts_z(&zm);
            let mut core_hit: Option<Hit> = None;
            let mut core_3h_eligible = false;
            if zd.saturating_sub(13) <= 51 {
                if let Some(hc) = core_solve::solve_core(&zm, 51) {
                    assert!(hc.check(true), "core hit failed check(true)!");
                    core_hit = Some(hc);
                } else if zd == 60 {
                    let zsols: [Option<(Basis, Vec<Step>)>; 3] =
                        std::array::from_fn(|l| core_solve::try_zero_leg(&zm[l]));
                    if zsols.iter().filter(|z| z.is_some()).count() == 2 {
                        core_3h_eligible = true;
                        let hard = zsols.iter().position(|z| z.is_none()).unwrap();
                        if let Some((bh, sh)) = solve_leg_with_3_helpers(&zm[hard]) {
                            let mut bases_arr = [std_basis(); 3];
                            let mut steps_arr: [Vec<Step>; 3] = std::array::from_fn(|_| Vec::new());
                            for l in 0..3 {
                                if l == hard {
                                    bases_arr[l] = bh;
                                    steps_arr[l] = sh.clone();
                                } else {
                                    let (b, s) = zsols[l].clone().unwrap();
                                    bases_arr[l] = b;
                                    steps_arr[l] = s;
                                }
                            }
                            let hh = Hit {
                                model: zm,
                                bases: bases_arr,
                                steps: steps_arr,
                            };
                            if hh.cost() <= 50 && hh.check(true) {
                                core_hit = Some(hh);
                            }
                        }
                    }
                }
            }
            let (am, af, aw) = align_std_beam(zm, beam_w, depth, inter_max);
            assert!(lift::valid(&am), "aligned model failed 729 check!");
            let mut oneshot_hit: Option<Hit> = None;
            if af <= 54 {
                if let Some(ho) = solve_std_deep(&am, 54) {
                    assert!(ho.check(false), "one-shot hit failed check(false)!");
                    oneshot_hit = Some(ho);
                }
            }
            (f2h, zh, sd_f2, zd, z_prof, af, aw, core_3h_eligible, core_hit, oneshot_hit, am)
        })
        .collect();

    let mut af_hist: BTreeMap<usize, usize> = BTreeMap::new();
    let mut best_af = usize::MAX;
    let mut best_aw = usize::MAX;
    let mut best_af_info: Option<serde_json::Value> = None;
    let mut core_cost_hist: BTreeMap<usize, usize> = BTreeMap::new();
    let mut core_3h_elig_cnt = 0usize;
    let mut oneshot_cnt = 0usize;
    let mut saved_hits: Vec<SavedHit> = Vec::new();
    let mut core_saved = 0usize;
    let mut best_am_model: Option<Model> = None;
    let mut zero_leg_counts: BTreeMap<usize, usize> = BTreeMap::new();

    for &(f2h, zh, sd_f2, zd, z_prof, af, aw, elig3, ref ch, ref oh, ref am) in &eval_res {
        *af_hist.entry(af).or_insert(0) += 1;
        if (af, aw) < (best_af, best_aw) {
            best_af = af;
            best_aw = aw;
            best_am_model = Some(*am);
            best_af_info = Some(json!({
                "f2_hash": f2h,
                "z_hash": zh,
                "sum_d_f2": sd_f2,
                "sum_d_z": zd,
                "z_profile": z_prof,
                "std_profile": std_profile(am),
                "aligned_floor": af,
                "l1_weight": aw,
            }));
        }
        if elig3 {
            core_3h_elig_cnt += 1;
        }
        if let Some(c) = ch {
            let cost = c.cost();
            *core_cost_hist.entry(cost).or_insert(0) += 1;
            if cost <= 50 || (cost <= 51 && core_saved < 5) {
                core_saved += 1;
                saved_hits.push(SavedHit {
                    label: label.to_string(),
                    f2_hash: f2h,
                    z_hash: zh,
                    comp_size,
                    sum_d_f2: sd_f2,
                    sum_d_z: zd,
                    cost,
                    is_core: true,
                    hit: c.clone(),
                });
            }
        }
        if let Some(o) = oh {
            oneshot_cnt += 1;
            saved_hits.push(SavedHit {
                label: label.to_string(),
                f2_hash: f2h,
                z_hash: zh,
                comp_size,
                sum_d_f2: sd_f2,
                sum_d_z: zd,
                cost: o.cost(),
                is_core: false,
                hit: o.clone(),
            });
        }
    }

    // Also count how many legs close with 0 helpers on d_Z <= 60 models (diagnostic!)
    let zl: Vec<usize> = z_tasks
        .par_iter()
        .filter(|&&(_, _, zm)| sum_d_z(&zm) <= 60)
        .map(|&(_, _, zm)| {
            (0..3)
                .filter(|&l| core_solve::try_zero_leg(&zm[l]).is_some())
                .count()
        })
        .collect();
    for k in zl {
        *zero_leg_counts.entry(k).or_insert(0) += 1;
    }

    // If best_af <= 55, also check if any of the 36^2? No, run a wider beam (32, 14, max=3) on the top 16 lowest-floor models!
    let mut top_models: Vec<_> = eval_res
        .iter()
        .map(|&(_, _, _, _, _, af, aw, _, _, _, am)| (af, aw, am))
        .collect();
    top_models.sort_unstable_by_key(|&(af, aw, _)| (af, aw));
    top_models.truncate(16);
    let deep_align: Vec<_> = top_models
        .par_iter()
        .map(|&(af0, aw0, am0)| {
            let (am, af, aw) = align_std_beam(am0, 32, 12, 3);
            assert!(lift::valid(&am));
            let ho = if af <= 54 { solve_std_deep(&am, 54) } else { None };
            (af0, aw0, af, aw, ho, am)
        })
        .collect();
    let mut deep_best_af = best_af;
    let mut deep_best_aw = best_aw;
    let mut deep_af_hist: BTreeMap<usize, usize> = BTreeMap::new();
    for &(af0, _aw0, af, aw, ref ho, ref am) in &deep_align {
        *deep_af_hist.entry(af).or_insert(0) += 1;
        if (af, aw) < (deep_best_af, deep_best_aw) {
            deep_best_af = af;
            deep_best_aw = aw;
            best_am_model = Some(*am);
        }
        if let Some(o) = ho {
            oneshot_cnt += 1;
            saved_hits.push(SavedHit {
                label: format!("{label}-deep-align"),
                f2_hash: 0,
                z_hash: hash_z(am),
                comp_size,
                sum_d_f2: 0,
                sum_d_z: sum_d_z(am),
                cost: o.cost(),
                is_core: false,
                hit: o.clone(),
            });
        }
        let _ = af0;
    }

    let summary = json!({
        "label": label,
        "elapsed_s": t0.elapsed().as_secs_f64(),
        "f2_nodes": nodes.len(),
        "lift_ok_f2": lift_ok_f2,
        "lift_fail_f2": lift_fail_f2,
        "lift_err_hist": lift_err_hist,
        "orbit_hist": orbit_hist,
        "total_z_raw": total_z_raw,
        "unique_z_models": z_tasks.len(),
        "min_z_d": if min_z_d == usize::MAX { None } else { Some(min_z_d) },
        "z_d_hist": z_d_hist,
        "zero_helper_legs_on_d60": zero_leg_counts,
        "core_3h_eligible_cnt": core_3h_elig_cnt,
        "core_cost_hist": core_cost_hist,
        "beam_params": { "beam_w": beam_w, "depth": depth, "inter_max": inter_max },
        "aligned_floor_hist": af_hist,
        "best_aligned_floor": if best_af == usize::MAX { None } else { Some(best_af) },
        "best_aligned_l1": if best_aw == usize::MAX { None } else { Some(best_aw) },
        "best_aligned_info": best_af_info,
        "deep_beam_top16_floor_hist": deep_af_hist,
        "deep_beam_best_floor": if deep_best_af == usize::MAX { None } else { Some(deep_best_af) },
        "deep_beam_best_l1": if deep_best_aw == usize::MAX { None } else { Some(deep_best_aw) },
        "best_aligned_model_present": best_am_model.is_some(),
        "oneshot_le54_hits": oneshot_cnt,
    });
    (summary, saved_hits)
}

fn main() {
    let t_start = Instant::now();
    let threads = 4usize;
    rayon::ThreadPoolBuilder::new()
        .num_threads(threads)
        .build_global()
        .unwrap();

    let out_dir = Path::new("work/swarm-c4096");
    fs::create_dir_all(out_dir).unwrap();

    let classes_text = fs::read_to_string("runs/20261220T2138Z-deep-plus-5m/results/classes.jsonl")
        .expect("read classes.jsonl");
    let entries: Vec<ClassEntry> = classes_text
        .lines()
        .filter(|l| !l.trim().is_empty())
        .map(|l| serde_json::from_str(l).unwrap())
        .collect();
    for e in &entries {
        assert!(valid_f2(&e.f2), "invalid F2 in classes.jsonl hash={}", e.f2_hash);
    }

    // =========================================================================
    // Step 1: Extract all comp_size == 4096 entries & classify exact equivalence
    // =========================================================================
    let e4096: Vec<ClassEntry> = entries
        .iter()
        .filter(|e| e.comp_size == 4096)
        .cloned()
        .collect();
    println!("Found {} comp_size=4096 entries", e4096.len());

    let gl = build_gl3_f2();
    let (left, right) = precompute_mul_tables(&gl);
    let (left_pt_inv, right_rt) = precompute_c_tables(&gl);
    let ranks: [u8; 512] = std::array::from_fn(|w| mat3_rank(u16_to_mat(w as u16)));

    // Self-check SYMS and GL_3(F_2)^3 action preserve T_{3,3,3} identically.
    for &(perm, tmask) in &SYMS {
        assert!(valid_f2(&apply_sym(&e4096[0].f2, perm, tmask)), "sym failed");
    }
    for (p, q, r) in [(1usize, 17usize, 42usize), (100, 3, 167), (73, 120, 55)] {
        assert!(valid_f2(&transform_f2(&e4096[0].f2, &left, &right, p, q, r, &left_pt_inv, &right_rt)), "gl3 action failed");
    }
    println!("Self-check PASS: all 6 S_3 symmetries + sampled GL_3(F_2)^3 actions preserve T_{{3,3,3}}");

    // Exact full BFS on each of the 5 entries
    let mut raw_comps: Vec<(Vec<F2Model>, HashSet<u64>, BTreeMap<usize, usize>, bool)> = Vec::new();
    let mut entry_to_raw: Vec<usize> = Vec::new();
    let mut raw_reps: Vec<usize> = Vec::new();
    for (i, e) in e4096.iter().enumerate() {
        let h = hash_f2(&e.f2);
        if let Some(ri) = raw_comps.iter().position(|(_, s, _, _)| s.contains(&h)) {
            println!("  entry {i} (hash={}) is in SAME raw F_2 component as raw_comp {ri}", e.f2_hash);
            entry_to_raw.push(ri);
        } else {
            let (nodes, seen, deg_hist, capped) = full_bfs_f2(e.f2, 10_000);
            assert!(!capped && nodes.len() == 4096, "expected exact 4096, got {} capped={}", nodes.len(), capped);
            let ri = raw_comps.len();
            println!(
                "  entry {i} (hash={}) -> NEW raw_comp {ri}: exact size={}, sum_d={}",
                e.f2_hash,
                nodes.len(),
                e.sum_d_f2
            );
            raw_comps.push((nodes, seen, deg_hist, capped));
            raw_reps.push(i);
            entry_to_raw.push(ri);
        }
    }
    println!("Distinct raw F_2 components among the 5 entries: {}", raw_comps.len());

    // Exact GL_3(F_2)^3 x S_3 equivalence between distinct raw components
    let mut equiv_class_of_raw: Vec<usize> = Vec::new();
    let mut class_reps_raw: Vec<usize> = Vec::new();
    let mut equiv_witnesses: Vec<serde_json::Value> = Vec::new();
    for ri in 0..raw_comps.len() {
        let mut matched: Option<(usize, serde_json::Value)> = None;
        for (ci, &rep_ri) in class_reps_raw.iter().enumerate() {
            if let Some(w) = find_equiv_witness(
                &raw_comps[ri].0,
                &raw_comps[rep_ri].0,
                &gl,
                &left,
                &right,
                &left_pt_inv,
                &right_rt,
                &ranks,
            ) {
                println!("  raw_comp {ri} IS GL_3(F_2)^3 x S_3 EQUIVALENT to class {ci} (raw_comp {rep_ri})!");
                matched = Some((ci, w));
                break;
            } else {
                println!("  raw_comp {ri} is NOT equivalent to class {ci} (raw_comp {rep_ri})");
            }
        }
        if let Some((ci, w)) = matched {
            equiv_class_of_raw.push(ci);
            equiv_witnesses.push(json!({
                "raw_comp": ri,
                "equiv_to_class": ci,
                "rep_raw_comp": class_reps_raw[ci],
                "witness": w,
            }));
        } else {
            let ci = class_reps_raw.len();
            class_reps_raw.push(ri);
            equiv_class_of_raw.push(ci);
            println!("  raw_comp {ri} -> NEW equivalence class {ci}");
        }
    }
    println!("Distinct GL_3(F_2)^3 x S_3 classes among comp_size=4096: {}", class_reps_raw.len());

    // =========================================================================
    // Step 2, 3, 4: Full BFS stats, lift d<=60 (and check d==61), core + align
    // =========================================================================
    let mut class_reports: Vec<serde_json::Value> = Vec::new();
    let mut all_hits: Vec<SavedHit> = Vec::new();

    for (ci, &rep_ri) in class_reps_raw.iter().enumerate() {
        let (ref nodes, _, ref deg_hist, _) = raw_comps[rep_ri];
        let summary = component_summary(nodes, deg_hist, &ranks);
        println!(
            "Class {ci} (raw_comp {rep_ri}) summary: min_d={}, sum_d_hist={}",
            summary["min_sum_d_f2"], summary["sum_d_f2_hist"]
        );

        let d_le59: Vec<(usize, F2Model)> = nodes
            .iter()
            .filter_map(|&m| {
                let d = sum_d_f2(&m);
                (d <= 59).then_some((d, m))
            })
            .collect();
        let d_le60: Vec<(usize, F2Model)> = nodes
            .iter()
            .filter_map(|&m| {
                let d = sum_d_f2(&m);
                (d <= 60).then_some((d, m))
            })
            .collect();
        let d_eq61_all: Vec<(usize, F2Model)> = nodes
            .iter()
            .filter_map(|&m| {
                let d = sum_d_f2(&m);
                (d == 61).then_some((d, m))
            })
            .collect();
        println!(
            "  Class {ci}: d<=59: {}, d<=60: {}, d==61: {}",
            d_le59.len(),
            d_le60.len(),
            d_eq61_all.len()
        );
        if !d_le59.is_empty() {
            println!("  *** ALERT: d_F2 <= 59 FOUND in Class {ci}: {} nodes! ***", d_le59.len());
        }

        // Lift & evaluate ALL d<=60 nodes
        let (eval60, mut hits60) = eval_z_batch(
            &format!("c4096-class{ci}-d60"),
            4096,
            &d_le60,
            8,
            10,
            3,
        );
        println!("  Class {ci} d<=60 eval: {}", eval60);
        all_hits.append(&mut hits60);

        // Also lift ALL (or up to 128) d==61 nodes just for completeness (check liftability & min_z_d & core/align!)
        let d_eq61_sample: Vec<(usize, F2Model)> = if d_eq61_all.len() <= 128 {
            d_eq61_all.clone()
        } else {
            // deterministic stride sample of 64 nodes
            let step = d_eq61_all.len() / 64;
            (0..64).map(|k| d_eq61_all[k * step]).collect()
        };
        let (eval61, mut hits61) = if !d_eq61_sample.is_empty() {
            let (ev, h) = eval_z_batch(
                &format!("c4096-class{ci}-d61-sample"),
                4096,
                &d_eq61_sample,
                4,
                6,
                3,
            );
            println!("  Class {ci} d==61 ({}/{} nodes) eval: best_af={:?}, core_hist={}",
                d_eq61_sample.len(), d_eq61_all.len(), ev["best_aligned_floor"], ev["core_cost_hist"]);
            (Some(ev), h)
        } else {
            (None, Vec::new())
        };
        all_hits.append(&mut hits61);

        class_reports.push(json!({
            "class_id": ci,
            "rep_raw_comp": rep_ri,
            "rep_entry_f2_hash": e4096[raw_reps[rep_ri]].f2_hash,
            "member_raw_comps": (0..raw_comps.len()).filter(|&r| equiv_class_of_raw[r] == ci).collect::<Vec<_>>(),
            "member_entry_hashes": e4096.iter().enumerate().filter(|&(i, _)| equiv_class_of_raw[entry_to_raw[i]] == ci).map(|(_, e)| e.f2_hash).collect::<Vec<_>>(),
            "component_invariants": summary,
            "d_le59_count": d_le59.len(),
            "d_le60_count": d_le60.len(),
            "d_eq61_total": d_eq61_all.len(),
            "d_le60_eval": eval60,
            "d_eq61_eval": eval61,
        }));
    }

    // Save raw 4096 results
    let out4096 = json!({
        "elapsed_s": t_start.elapsed().as_secs_f64(),
        "num_entries_4096": e4096.len(),
        "entry_hashes": e4096.iter().map(|e| e.f2_hash).collect::<Vec<_>>(),
        "entry_to_raw_comp": entry_to_raw,
        "num_raw_comps": raw_comps.len(),
        "raw_comp_to_equiv_class": equiv_class_of_raw,
        "num_equiv_classes": class_reps_raw.len(),
        "equiv_witnesses": equiv_witnesses,
        "classes": class_reports,
    });
    fs::write(
        out_dir.join("c4096_results.json"),
        serde_json::to_string_pretty(&out4096).unwrap(),
    )
    .unwrap();

    // =========================================================================
    // Step 5: Check lifted classes in classes.jsonl with comp_size in 2000..=3500
    // =========================================================================
    println!("\n=== Step 5: Checking lifted classes with 2000 <= comp_size <= 3500 ===");
    let e_mid: Vec<ClassEntry> = entries
        .iter()
        .filter(|e| e.lifted && (2000..=3500).contains(&e.comp_size))
        .cloned()
        .collect();
    println!("Found {} lifted entries in [2000, 3500]", e_mid.len());

    let mut mid_raw_comps: Vec<(usize, Vec<F2Model>, HashSet<u64>, BTreeMap<usize, usize>)> = Vec::new();
    for e in &e_mid {
        let h = hash_f2(&e.f2);
        if mid_raw_comps.iter().any(|(_, _, s, _)| s.contains(&h)) {
            continue;
        }
        let (nodes, seen, deg_hist, capped) = full_bfs_f2(e.f2, 10_000);
        assert!(!capped && nodes.len() == e.comp_size);
        mid_raw_comps.push((e.comp_size, nodes, seen, deg_hist));
    }
    println!("Distinct raw F_2 components in [2000, 3500]: {}", mid_raw_comps.len());

    // Classify exact equivalence within each component size
    let mut mid_classes: Vec<(usize, usize)> = Vec::new(); // (raw_idx, comp_size)
    let mut mid_class_of: Vec<usize> = Vec::new();
    for ri in 0..mid_raw_comps.len() {
        let csz = mid_raw_comps[ri].0;
        let mut found_ci = None;
        for (ci, &(rep_ri, rep_sz)) in mid_classes.iter().enumerate() {
            if rep_sz != csz {
                continue;
            }
            if find_equiv_witness(
                &mid_raw_comps[ri].1,
                &mid_raw_comps[rep_ri].1,
                &gl,
                &left,
                &right,
                &left_pt_inv,
                &right_rt,
                &ranks,
            )
            .is_some()
            {
                found_ci = Some(ci);
                break;
            }
        }
        if let Some(ci) = found_ci {
            mid_class_of.push(ci);
        } else {
            let ci = mid_classes.len();
            mid_classes.push((ri, csz));
            mid_class_of.push(ci);
        }
    }
    println!("Distinct GL_3(F_2)^3 x S_3 classes in [2000, 3500]: {}", mid_classes.len());

    let mut mid_reports = Vec::new();
    for (ci, &(rep_ri, csz)) in mid_classes.iter().enumerate() {
        let (_, ref nodes, _, ref deg_hist) = mid_raw_comps[rep_ri];
        let mut sd_hist: BTreeMap<usize, usize> = BTreeMap::new();
        let mut min_d = usize::MAX;
        for m in nodes {
            let d = sum_d_f2(m);
            min_d = min_d.min(d);
            *sd_hist.entry(d).or_insert(0) += 1;
        }
        let min_nodes: Vec<(usize, F2Model)> = nodes
            .iter()
            .filter_map(|&m| {
                let d = sum_d_f2(&m);
                (d == min_d).then_some((d, m))
            })
            .take(64)
            .collect();
        let (ev, mut hits) = eval_z_batch(
            &format!("mid-sz{csz}-class{ci}-min{min_d}"),
            csz,
            &min_nodes,
            8,
            10,
            3,
        );
        all_hits.append(&mut hits);
        println!(
            "  Mid class {ci} (size={csz}): min_d_f2={min_d} (count={}), lifted_ok={}, min_z_d={:?}, best_af={:?}, deep_best_af={:?}, core_hist={}",
            sd_hist[&min_d],
            ev["lift_ok_f2"],
            ev["min_z_d"],
            ev["best_aligned_floor"],
            ev["deep_beam_best_floor"],
            ev["core_cost_hist"],
        );
        let _ = deg_hist;
        mid_reports.push(json!({
            "class_id": ci,
            "comp_size": csz,
            "min_d_f2": min_d,
            "sum_d_f2_hist": sd_hist,
            "tested_min_nodes": min_nodes.len(),
            "eval": ev,
        }));
    }

    let out_mid = json!({
        "entries_2000_3500": e_mid.len(),
        "raw_comps": mid_raw_comps.len(),
        "equiv_classes": mid_classes.len(),
        "classes": mid_reports,
    });
    fs::write(
        out_dir.join("mid_2000_3500_results.json"),
        serde_json::to_string_pretty(&out_mid).unwrap(),
    )
    .unwrap();

    // Save any notable hits
    if !all_hits.is_empty() {
        for (idx, h) in all_hits.iter().enumerate() {
            let kind = if h.is_core { "core" } else { "oneshot" };
            let fname = format!("hit-{idx:02}-{kind}-cost-{}.json", h.cost);
            fs::write(
                out_dir.join(&fname),
                serde_json::to_string_pretty(&h.hit).unwrap(),
            )
            .unwrap();
        }
        fs::write(
            out_dir.join("hits_index.json"),
            serde_json::to_string_pretty(&all_hits.iter().map(|h| json!({
                "label": h.label,
                "f2_hash": h.f2_hash,
                "z_hash": h.z_hash,
                "comp_size": h.comp_size,
                "sum_d_f2": h.sum_d_f2,
                "sum_d_z": h.sum_d_z,
                "cost": h.cost,
                "is_core": h.is_core,
            })).collect::<Vec<_>>()).unwrap(),
        )
        .unwrap();
    }

    println!("\nALL DONE in {:.2}s. Saved {} hit files.", t_start.elapsed().as_secs_f64(), all_hits.len());
}
