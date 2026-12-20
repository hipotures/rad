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

fn full_bfs_f2(seed: F2Model, limit: usize) -> (Vec<F2Model>, HashSet<u64>) {
    let mut seen = HashSet::new();
    let mut nodes = Vec::new();
    let mut q = VecDeque::new();
    seen.insert(hash_f2(&seed));
    nodes.push(seed);
    q.push_back(seed);
    while let Some(m) = q.pop_front() {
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
                        if seen.insert(hash_f2(&nm)) {
                            if nodes.len() >= limit {
                                return (nodes, seen);
                            }
                            nodes.push(nm);
                            q.push_back(nm);
                        }
                    }
                }
            }
        }
    }
    (nodes, seen)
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

fn std_targets(leg: &[Row; 23]) -> Vec<Row> {
    let b = std_basis();
    let mut t = Vec::new();
    for &x in leg {
        let y = norm(x);
        if !b.contains(&y) && !t.contains(&y) {
            t.push(y);
        }
    }
    t
}

/// Greedy 0-helper closure from `have`: always confluent! Because pairwise sums
/// form a monotone closure operator on the wire set.
fn std_close_zero(mut have: Vec<Row>, targets: &[Row]) -> (bool, Vec<Row>, Vec<Step>) {
    let mut set: HashSet<Row> = have.iter().copied().collect();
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
                    let row = need.swap_remove(pos);
                    set.insert(row);
                    have.push(row);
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

/// Exhaustive 1-helper check for a single leg starting from fixed `std_basis()`:
/// tests EVERY pairwise sum `h = norm(have[i] +- have[j])` reachable from the 0-helper closure!
fn std_min_helpers_leg(leg: &[Row; 23], max_h: usize) -> (Option<usize>, Vec<Row>, Option<Vec<Step>>) {
    let b = std_basis();
    let t = std_targets(leg);
    let (ok0, rem0, steps0) = std_close_zero(b.to_vec(), &t);
    if ok0 {
        return (Some(0), Vec::new(), Some(steps0));
    }
    if max_h == 0 {
        return (None, rem0, None);
    }
    // Build closed wire list after 0-helper greedy closure
    let mut base_have = b.to_vec();
    for &(i, j, s) in &steps0 {
        base_have.push(norm(sum(base_have[i], base_have[j], s)));
    }
    let base_set: HashSet<Row> = base_have.iter().copied().collect();
    // Candidate first helpers: all distinct norms produced by one addition from base_have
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
    // Exact 1-helper check (exhaustive!)
    for (&h1, &st1) in &h1_cands {
        let mut have = base_have.clone();
        have.push(h1);
        let (ok1, _, mut st_rest) = std_close_zero(have, &rem0);
        if ok1 {
            let mut full = steps0.clone();
            full.push(st1);
            // Offset step indices already match `base_have.len() + 1`!
            full.append(&mut st_rest);
            return (Some(1), rem0, Some(full));
        }
    }
    if max_h == 1 {
        return (None, rem0, None);
    }
    // Exact 2-helper check on helpers that unlock at least 1 remaining target (or any top-32)
    let mut useful_h1: Vec<(usize, Row, Step)> = Vec::new();
    for (&h1, &st1) in &h1_cands {
        let mut have = base_have.clone();
        have.push(h1);
        let (_, rem1, st_rest) = std_close_zero(have, &rem0);
        useful_h1.push((rem1.len(), h1, st1));
        let _ = st_rest;
    }
    useful_h1.sort_unstable_by_key(|&(rem_len, h1, _)| (rem_len, h1));
    // Exhaustive over all h1 that strictly shrink rem0, plus up to 64 others
    let mut lim = useful_h1.len();
    for (idx, &(rl, _, _)) in useful_h1.iter().enumerate() {
        if rl == rem0.len() && idx >= 64 {
            lim = idx;
            break;
        }
    }
    for &(_, h1, st1) in &useful_h1[..lim] {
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

fn exact_std_cost(m: &Model, max_h_per_leg: usize) -> (usize, [Option<usize>; 3], [usize; 3], Option<Hit>) {
    let f = floor_std(m);
    let mut hs: [Option<usize>; 3] = [None, None, None];
    let mut rem_lens = [0usize; 3];
    let mut steps: [Option<Vec<Step>>; 3] = [None, None, None];
    for l in 0..3 {
        let (h, rem, st) = std_min_helpers_leg(&m[l], max_h_per_leg);
        hs[l] = h;
        rem_lens[l] = rem.len();
        steps[l] = st;
    }
    let hit = if let [Some(s0), Some(s1), Some(s2)] = steps {
        let hh = Hit {
            model: *m,
            bases: [std_basis(); 3],
            steps: [s0, s1, s2],
        };
        assert!(hh.check(false), "exact_std_cost hit failed check(false)!");
        Some(hh)
    } else {
        None
    };
    (f, hs, rem_lens, hit)
}

fn leg_triple_rank(rows: &[Row; 23]) -> (usize, usize) {
    let mut t: Vec<Row> = rows.iter().copied().map(norm).collect();
    t.sort_unstable();
    t.dedup();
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
    let mut pivots = [0u32; 32];
    let mut rank = 0usize;
    for row in triples {
        let mut r = row;
        while r != 0 {
            let slot = &mut pivots[r.trailing_zeros() as usize];
            if *slot == 0 {
                *slot = r;
                rank += 1;
                break;
            }
            r ^= *slot;
        }
    }
    (t.len(), rank)
}

/// Also perform signed flip + shear local search starting from low-floor models
/// to see if any `floor <= 52` or `one-shot <= 54` is immediately adjacent!
fn local_std_search(seed_models: &[Model], seconds_budget: f64, seed: u64) -> (usize, Option<Hit>, Option<Model>) {
    let start = Instant::now();
    let mut best_f = seed_models.iter().map(floor_std).min().unwrap_or(99);
    let mut best_model: Option<Model> = seed_models.iter().copied().min_by_key(floor_std);
    let mut best_hit: Option<Hit> = None;
    let mut iter = 0u64;
    while start.elapsed().as_secs_f64() < seconds_budget && best_hit.is_none() {
        let batch: Vec<_> = (iter..iter + 16)
            .into_par_iter()
            .map(|id| {
                let mut rng = Random::new(seed.wrapping_add(id.wrapping_mul(0x9e3779b97f4a7c15)));
                let mut m = seed_models[id as usize % seed_models.len()];
                let mut lf = floor_std(&m);
                let mut lm = m;
                let mut lhit = None;
                for step in 0..512usize {
                    let next = if step % 3 == 0 {
                        flip_z(&m, &mut rng)
                    } else {
                        shear_degroote(&m, &mut rng)
                    };
                    let Some(nm) = next else { continue };
                    let nf = floor_std(&nm);
                    if nf <= lf {
                        lf = nf;
                        lm = nm;
                        if nf <= 54 {
                            let (_, _, _, h) = exact_std_cost(&nm, 1);
                            if let Some(hh) = h && hh.cost() <= 54 {
                                lhit = Some(hh);
                                break;
                            }
                        }
                    }
                    if nf <= floor_std(&m) || (step & 15 == 0 && nf <= floor_std(&m) + 2) {
                        m = nm;
                    }
                }
                (lf, lm, lhit)
            })
            .collect();
        iter += 16;
        for (lf, lm, lhit) in batch {
            if lf < best_f {
                best_f = lf;
                best_model = Some(lm);
            }
            if let Some(hh) = lhit {
                best_hit = Some(hh);
            }
        }
    }
    (best_f, best_hit, best_model)
}

fn main() {
    rayon::ThreadPoolBuilder::new().num_threads(4).build_global().unwrap();
    let out_dir = Path::new("work/swarm-c4096");
    let text = fs::read_to_string("runs/20261220T2138Z-deep-plus-5m/results/classes.jsonl").unwrap();
    let entries: Vec<ClassEntry> = text
        .lines()
        .filter(|l| !l.trim().is_empty())
        .map(|l| serde_json::from_str(l).unwrap())
        .collect();

    // =========================================================================
    // 1. Deep inspection of c4096 unique d=60 node (all 16 Z lifts)
    // =========================================================================
    println!("=== PART 1: c4096 unique d=60 node (raw_comp 2 AND raw_comp 0) ===");
    let e4096_d60 = entries.iter().find(|e| e.comp_size == 4096 && e.sum_d_f2 == 60).unwrap();
    let e4096_r0 = entries.iter().find(|e| e.comp_size == 4096 && e.sum_d_f2 == 62).unwrap();
    let (r0_nodes, _) = full_bfs_f2(e4096_r0.f2, 10_000);
    let r0_d60 = r0_nodes.into_iter().find(|m| sum_d_f2(m) == 60).unwrap();
    let z4096 = core_solve::lift_f2(&e4096_d60.f2).unwrap();
    let z4096_r0 = core_solve::lift_f2(&r0_d60).unwrap();
    println!("c4096 raw_comp 0 d=60 (hash={}): {} unique lifted Z models", hash_f2(&r0_d60), z4096_r0.len());
    for (i, zm) in z4096_r0.iter().enumerate() {
        assert!(lift::valid(zm));
        let zd = sum_d_z(zm);
        if zd <= 60 {
            let core_min = (51..=55).find_map(|cap| core_solve::solve_core(zm, cap).map(|h| h.cost()));
            let (am3, af3, aw3) = align_std_beam(*zm, 32, 12, 3);
            let (_, hs, rems, std_hit) = exact_std_cost(&am3, 2);
            println!("  r0_z[{i:2}]: zd={zd} tr={:?} core_min(<=55)={core_min:?} af3={af3}(w={aw3}) std_h={hs:?} std_rem={rems:?} std_cost={:?}",
                (0..3).map(|l| leg_triple_rank(&zm[l])).collect::<Vec<_>>(),
                std_hit.as_ref().map(Hit::cost));
        }
    }
    let r0_only = std::env::args().nth(1).as_deref() == Some("r0");
    println!("c4096 raw_comp 2 d=60 (hash={}): {} unique lifted Z models", hash_f2(&e4096_d60.f2), z4096.len());
    if r0_only {
        let e4096_r1 = entries.iter().find(|e| e.comp_size == 4096 && e.f2_hash == 8475270210033005673).unwrap();
        let (r1_nodes, _) = full_bfs_f2(e4096_r1.f2, 10_000);
        let r1_d60 = r1_nodes.into_iter().find(|m| sum_d_f2(m) == 60).unwrap();
        let z4096_r1 = core_solve::lift_f2(&r1_d60).unwrap();
        println!("c4096 raw_comp 1 d=60 (hash={}): {} unique lifted Z models", hash_f2(&r1_d60), z4096_r1.len());
        let mut r1_zd: BTreeMap<usize, usize> = BTreeMap::new();
        for (i, zm) in z4096_r1.iter().enumerate() {
            assert!(lift::valid(zm));
            let zd = sum_d_z(zm);
            *r1_zd.entry(zd).or_insert(0) += 1;
            if zd <= 60 {
                let core_min = (51..=55).find_map(|cap| core_solve::solve_core(zm, cap).map(|h| h.cost()));
                let (am3, af3, aw3) = align_std_beam(*zm, 32, 12, 3);
                let (_, hs, rems, std_hit) = exact_std_cost(&am3, 2);
                println!("  r1_z[{i:2}]: zd={zd} tr={:?} core_min(<=55)={core_min:?} af3={af3}(w={aw3}) std_h={hs:?} std_rem={rems:?} std_cost={:?}",
                    (0..3).map(|l| leg_triple_rank(&zm[l])).collect::<Vec<_>>(),
                    std_hit.as_ref().map(Hit::cost));
            }
        }
        println!("  r1 z_d hist: {r1_zd:?}");
        return;
    }
    let mut c4096_details = Vec::new();
    for (i, zm) in z4096.iter().enumerate() {
        assert!(lift::valid(zm));
        let zd = sum_d_z(zm);
        let zprof = leg_counts_z(zm);
        let tr: Vec<_> = (0..3).map(|l| leg_triple_rank(&zm[l])).collect();
        let core_min = (51..=55).find_map(|cap| core_solve::solve_core(zm, cap).map(|h| h.cost()));
        let (am3, af3, aw3) = align_std_beam(*zm, 32, 12, 3);
        let (am4, af4, aw4) = align_std_beam(*zm, 16, 8, 4);
        assert!(lift::valid(&am3) && lift::valid(&am4));
        let best_am = if (af4, aw4) < (af3, aw3) { am4 } else { am3 };
        let (_, hs, rems, std_hit) = exact_std_cost(&best_am, 2);
        let std_cost = std_hit.as_ref().map(Hit::cost);
        println!(
            "  z[{i:2}]: zd={zd} prof={zprof:?} triple_rank={tr:?} core_min(<=55)={core_min:?} af3={af3}(w={aw3}) af4={af4}(w={aw4}) std_h={hs:?} std_rem={rems:?} std_cost={std_cost:?}"
        );
        c4096_details.push(json!({
            "idx": i,
            "z_hash": hash_z(zm),
            "sum_d_z": zd,
            "z_profile": zprof,
            "triple_ranks": tr,
            "core_min_le55": core_min,
            "af_beam32_d12_max3": af3,
            "aw_beam32_d12_max3": aw3,
            "af_beam16_d8_max4": af4,
            "aw_beam16_d8_max4": aw4,
            "std_profile": std_profile(&best_am),
            "std_helpers_per_leg": hs,
            "std_rem_after_0h": rems,
            "std_exact_cost": std_cost,
        }));
    }

    // =========================================================================
    // 2. Deep inspection of mid-sz3072 (ALL d=61 nodes -> 600 unique Z models)
    // =========================================================================
    println!("\n=== PART 2: sz=3072 class (best_af=53!) ===");
    let e3072 = entries.iter().find(|e| e.comp_size == 3072 && e.lifted).unwrap();
    let (nodes3072, _) = full_bfs_f2(e3072.f2, 10_000);
    assert_eq!(nodes3072.len(), 3072);
    let min3072: Vec<F2Model> = nodes3072.into_iter().filter(|m| sum_d_f2(m) == 61).collect();
    println!("sz=3072 d=61 count: {}", min3072.len());
    let mut z3072: Vec<(u64, Model)> = Vec::new();
    let mut seen_z = HashSet::new();
    for f2 in &min3072 {
        let fh = hash_f2(f2);
        for zm in core_solve::lift_f2(f2).unwrap() {
            assert!(lift::valid(&zm));
            if seen_z.insert(hash_z(&zm)) {
                z3072.push((fh, zm));
            }
        }
    }
    println!("sz=3072 d=61 unique Z models: {}", z3072.len());

    // Align all 600 with (16, 10, 3) and collect floor <= 54
    let aligned3072: Vec<_> = z3072
        .par_iter()
        .map(|&(fh, zm)| {
            let (am, af, aw) = align_std_beam(zm, 16, 10, 3);
            assert!(lift::valid(&am));
            (af, aw, fh, zm, am)
        })
        .collect();
    let mut af_hist3072: BTreeMap<usize, usize> = BTreeMap::new();
    let mut low3072 = Vec::new();
    for &(af, aw, fh, zm, am) in &aligned3072 {
        *af_hist3072.entry(af).or_insert(0) += 1;
        if af <= 54 {
            low3072.push((af, aw, fh, zm, am));
        }
    }
    low3072.sort_unstable_by_key(|&(af, aw, _, _, _)| (af, aw));
    println!("sz=3072 aligned_floor hist (beam 16, d=10, max=3): {af_hist3072:?}");
    println!("sz=3072 models with aligned_floor <= 54: {}", low3072.len());

    // Deeper align (beam 48, d=14, max=3 AND beam 16, d=10, max=4) + EXACT std cost (0/1/2 helpers!) on all floor <= 54!
    let mut sz3072_low_details = Vec::new();
    let mut best_std_hit: Option<Hit> = None;
    let mut low_models_for_walk = Vec::new();
    let deep3072: Vec<_> = low3072
        .par_iter()
        .map(|&(af0, aw0, fh, zm, am0)| {
            let (am3, af3, aw3) = align_std_beam(am0, 48, 14, 3);
            let (am4, af4, aw4) = align_std_beam(zm, 16, 10, 4);
            assert!(lift::valid(&am3) && lift::valid(&am4));
            let (best_am, best_af, best_aw) = if (af4, aw4) < (af3, aw3) {
                (am4, af4, aw4)
            } else {
                (am3, af3, aw3)
            };
            let (_, hs, rems, std_hit) = exact_std_cost(&best_am, 2);
            let core_min = (51..=53).find_map(|cap| core_solve::solve_core(&zm, cap).map(|h| h.cost()));
            (af0, aw0, fh, hash_z(&zm), sum_d_z(&zm), leg_counts_z(&zm), af3, af4, best_af, best_aw, std_profile(&best_am), hs, rems, std_hit, core_min, best_am)
        })
        .collect();
    for (i, &(af0, _aw0, fh, zh, zd, zprof, af3, af4, best_af, best_aw, sprof, hs, rems, ref std_hit, core_min, best_am)) in deep3072.iter().enumerate() {
        let scost = std_hit.as_ref().map(Hit::cost);
        if best_af <= 53 || scost.is_some_and(|c| c <= 55) || i < 12 {
            println!(
                "  3072[{i:2}]: zd={zd} zprof={zprof:?} af0={af0} af3={af3} af4={af4} best_af={best_af}(w={best_aw}) sprof={sprof:?} h={hs:?} rem={rems:?} std_cost={scost:?} core(<=53)={core_min:?}"
            );
        }
        if best_af <= 54 {
            low_models_for_walk.push(best_am);
        }
        if let Some(hh) = std_hit {
            if hh.cost() <= 54 {
                println!("*** HISTORIC ALERT: sz=3072 ONE-SHOT HIT cost={} ***", hh.cost());
                fs::write(
                    out_dir.join(format!("sz3072-oneshot-cost-{}.json", hh.cost())),
                    serde_json::to_string_pretty(hh).unwrap(),
                ).unwrap();
            }
            if best_std_hit.as_ref().is_none_or(|o| hh.cost() < o.cost()) {
                best_std_hit = Some(hh.clone());
            }
        }
        sz3072_low_details.push(json!({
            "f2_hash": fh,
            "z_hash": zh,
            "sum_d_z": zd,
            "z_profile": zprof,
            "af_init": af0,
            "af_beam48_d14_max3": af3,
            "af_beam16_d10_max4": af4,
            "best_af": best_af,
            "best_aw": best_aw,
            "std_profile": sprof,
            "std_helpers_per_leg": hs,
            "std_rem_after_0h": rems,
            "std_exact_cost": scost,
            "core_min_le53": core_min,
        }));
    }
    println!(
        "sz=3072 best exact one-shot cost: {:?}",
        best_std_hit.as_ref().map(Hit::cost)
    );

    // Quick 10s signed flip+shear local search around the sz=3072 floor <= 54 models
    if !low_models_for_walk.is_empty() {
        let (wf, whit, wmodel) = local_std_search(&low_models_for_walk, 10.0, 20261220);
        println!(
            "sz=3072 10s local signed flip+shear walk: best_floor={wf}, hit_le54={:?}",
            whit.as_ref().map(Hit::cost)
        );
        if let Some(hh) = whit {
            println!("*** HISTORIC ALERT: walk found ONE-SHOT cost={} ***", hh.cost());
            fs::write(
                out_dir.join(format!("walk-oneshot-cost-{}.json", hh.cost())),
                serde_json::to_string_pretty(&hh).unwrap(),
            ).unwrap();
        }
        if wf <= 52 && let Some(wm) = wmodel {
            println!("*** ALERT: walk found floor={wf} <= 52! ***");
            fs::write(
                out_dir.join(format!("walk-floor-{wf}.json")),
                serde_json::to_string_pretty(&wm).unwrap(),
            ).unwrap();
        }
    }

    // Save the best aligned sz=3072 model (for reproducibility / follow-up)
    if let Some(first) = deep3072.first() {
        fs::write(
            out_dir.join("sz3072_best_aligned.json"),
            serde_json::to_string_pretty(&json!({
                "f2_hash": first.2,
                "z_hash": first.3,
                "sum_d_z": first.4,
                "z_profile": first.5,
                "best_af": first.8,
                "std_profile": first.10,
                "model": first.15,
            })).unwrap(),
        ).unwrap();
    }

    let report = json!({
        "c4096_d60_z_models": c4096_details,
        "sz3072_aligned_floor_hist": af_hist3072,
        "sz3072_low_count": deep3072.len(),
        "sz3072_best_std_exact_cost": best_std_hit.as_ref().map(Hit::cost),
        "sz3072_low_details": sz3072_low_details,
    });
    fs::write(
        out_dir.join("deep_check_results.json"),
        serde_json::to_string_pretty(&report).unwrap(),
    ).unwrap();
    println!("Saved work/swarm-c4096/deep_check_results.json");
}
