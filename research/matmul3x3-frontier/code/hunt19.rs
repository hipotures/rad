//! Focused 3-lane explorer around the newly discovered (19, 20, 21) F_2 family:
//!   - `f2-hunt`:    Kauers-Moosbauer F_2 flip + plus/reduce hunt targeting sum_d <= 59 and
//!                   liftable unbalanced profiles (min_leg <= 19).
//!   - `oneshot-19`: Lifts (19, 20, 21) F_2 schemes, greedily aligns them with GL_3(Z)^3
//!                   de Groote shears toward the standard basis, and searches one-shot <= 54.
//!   - `core-deep`:  Checks target-basis core solutions including 3-helper single-leg budgets
//!                   (3, 0, 0) missed by `core_solve.rs`, and records any new cost-51 or <=50 hits.
#[allow(dead_code)]
mod core_solve;
#[allow(dead_code)]
mod engine;
#[allow(dead_code)]
#[path = "../../i12w219c23fg-ring51/code/ring51/lift.rs"]
mod lift;

use engine::*;
use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::collections::{HashMap, HashSet};
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::Path;
use std::time::Instant;

#[derive(Clone, Deserialize)]
struct SeedEntry {
    #[allow(dead_code)]
    profile: [u8; 3],
    #[allow(dead_code)]
    score: usize,
    #[allow(dead_code)]
    free: usize,
    f2: F2Model,
}

#[derive(Clone, Serialize, Deserialize)]
struct FoundF2 {
    hash: u64,
    sum_d: usize,
    profile: [u8; 3],
    min_z_d: usize,
    orbits: usize,
    f2: F2Model,
}

fn load_f2_seeds(path: &str) -> Vec<F2Model> {
    let text = fs::read_to_string(path).unwrap();
    let entries: Vec<SeedEntry> = serde_json::from_str(&text).unwrap();
    for e in &entries {
        assert!(valid_f2(&e.f2), "invalid F_2 seed in {path}");
    }
    entries.into_iter().map(|e| e.f2).collect()
}

fn save_json(dir: &Path, name: &str, v: &impl Serialize) {
    let tmp = dir.join(format!("{name}.tmp"));
    let mut f = fs::File::create(&tmp).unwrap();
    writeln!(f, "{}", serde_json::to_string(v).unwrap()).unwrap();
    f.sync_all().unwrap();
    fs::rename(tmp, dir.join(name)).unwrap();
}

fn append_jsonl(path: &Path, v: &impl Serialize) {
    let mut f = OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
        .unwrap();
    writeln!(f, "{}", serde_json::to_string(v).unwrap()).unwrap();
}

/// Apply a deterministic elementary de Groote shear indexed by `idx in 0..36`,
/// allowing entries in `[-max_abs, max_abs]`.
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

fn apply_shear_idx(m: &Model, idx: usize) -> Option<Model> {
    apply_shear_bound(m, idx, 2)
}

fn l1_weight(m: &Model) -> usize {
    m.iter().flatten().flatten().map(|v| v.unsigned_abs() as usize).sum()
}

fn max_abs_entry(m: &Model) -> i32 {
    m.iter().flatten().flatten().map(|v| v.abs()).max().unwrap_or(0)
}

/// Beam search over elementary GL_3(Z) de Groote shears allowing temporary `[-3, 3]` intermediates,
/// minimizing `(floor_std, l1_weight)`. Returns the best `[-2, 2]` alignment found.
fn align_std_beam(start: Model, beam_w: usize, depth: usize) -> (Model, usize, usize) {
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
                if let Some(cand) = apply_shear_bound(&m, idx, 3) {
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

fn load_found_jsonl(path: &str) -> Vec<F2Model> {
    let text = fs::read_to_string(path).unwrap();
    let mut out = Vec::new();
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        let item: FoundF2 = serde_json::from_str(line).unwrap();
        assert!(valid_f2(&item.f2), "invalid F_2 entry in {path}");
        out.push(item.f2);
    }
    out
}

/// Deeper Kauers-Moosbauer `plus` jump: lifts rank 23 -> 24 -> 25 (or 26 when `depth == 3`),
/// runs warmup flips at elevated rank, then reduces back to <= 23.
fn deep_plus_jump_f2(m: &F2Model, r: &mut Random, target_rank: usize, warmup: usize) -> Option<Result<F2Model, usize>> {
    let mut cur: [Vec<u16>; 3] = [m[0].to_vec(), m[1].to_vec(), m[2].to_vec()];
    while cur[0].len() < target_rank {
        let next = plus_f2(&cur, r)?;
        cur = next;
        for _ in 0..8 {
            flip_dyn_f2(&mut cur, r);
        }
    }
    for _ in 0..warmup {
        flip_dyn_f2(&mut cur, r);
    }
    reduce_f2(&mut cur);
    for _ in 0..240 {
        if cur[0].len() <= 23 {
            break;
        }
        flip_dyn_f2(&mut cur, r);
        reduce_f2(&mut cur);
    }
    let rank = cur[0].len();
    if rank < 23 {
        eprintln!("HISTORIC ALERT: F_2 deep-plus dropped rank to {rank} (< 23)!");
        return Some(Err(rank));
    }
    if rank == 23 {
        let [c0, c1, c2] = cur;
        Some(Ok([
            c0.try_into().unwrap(),
            c1.try_into().unwrap(),
            c2.try_into().unwrap(),
        ]))
    } else {
        None
    }
}

/// Exact F_2 flip-graph component size via BFS capped at `limit` nodes.
fn f2_component_size(seed: F2Model, limit: usize) -> (usize, bool) {
    let s = f2_component_hashes(seed, limit);
    let len = s.len();
    (len, len >= limit)
}

#[derive(Serialize)]
struct DeepPlusDiscovery {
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

/// Lane D: deep `plus` (23 -> 25/26 -> 23) escape search looking for genuinely new
/// F_2 flip-graph components (size outside {10560, 13248}), `sum_d_f2 <= 59`,
/// `aligned_floor <= 52`, `core <= 50` (and logging `core = 51` outside known classes),
/// or `one-shot <= 54`.
fn run_deep_plus(seconds: u64, threads: usize, seed: u64, out_dir: &Path, jsonl_path: &str) {
    fs::create_dir_all(out_dir).unwrap();
    let flat_f2 = to_f2(&starts(false)[0].model);
    let core_f2 = to_f2(&starts(true)[1].model);
    let mut seeds: Vec<F2Model> = load_found_jsonl(jsonl_path);
    seeds.extend(extra_f2_seeds());
    seeds.push(flat_f2);
    seeds.push(core_f2);
    let mut seen_s = HashSet::new();
    seeds.retain(|m| seen_s.insert(hash_f2(m)));
    println!(
        "deep-plus: {} seeds, target_rank=25/26, bfs_cap=20000, threads={}, seconds={}, seed={}",
        seeds.len(),
        threads,
        seconds,
        seed
    );

    let mut known_hashes = f2_component_hashes(flat_f2, 20_000);
    known_hashes.extend(f2_component_hashes(core_f2, 20_000));
    let mut dedup = DedupSet::new(MAX_DEDUP);
    let mut class_counts: HashMap<(usize, bool, bool), usize> = HashMap::new();
    let mut saved_classes = 0usize;
    let mut saved_d59 = HashSet::new();
    let mut saved_f52 = HashSet::new();
    let mut saved_51 = 0usize;
    let mut comp_size_hist: std::collections::BTreeMap<usize, u64> = std::collections::BTreeMap::new();
    let mut elites = seeds.clone();
    let mut walks = 0u64;
    let mut attempts = 0u64;
    let mut reduced = 0u64;
    let mut new_states = 0u64;
    let mut novel_size_count = 0u64;
    let mut d59_count = 0u64;
    let mut min_f2_d = usize::MAX;
    let mut best_aligned_floor = usize::MAX;
    let mut core_evals = 0u64;
    let mut best_core: Option<Hit> = None;
    let mut best_oneshot: Option<Hit> = None;
    let classes_path = out_dir.join("classes.jsonl");
    let d59_path = out_dir.join("d59.jsonl");
    let f52_path = out_dir.join("floor52.jsonl");

    let start = Instant::now();
    let mut last_log = start;
    while start.elapsed().as_secs() < seconds && !out_dir.join("STOP").exists() {
        let batch_n = 64u64;
        let batch: Vec<_> = (walks..walks + batch_n)
            .into_par_iter()
            .map(|id| {
                let mut rng = Random::new(seed.wrapping_add(id.wrapping_mul(0xbf58476d1ce4e5b9)));
                let base = if id % 3 == 0 {
                    seeds[id as usize % seeds.len()]
                } else {
                    elites[(id as usize * 13 + seed as usize) % elites.len()]
                };
                let mut att = 0u64;
                let mut red = 0u64;
                let mut nst = 0u64;
                let mut wc = 0u64;
                let mut d59 = 0u64;
                let mut lf2 = usize::MAX;
                let mut baf = usize::MAX;
                let mut ce = 0u64;
                let mut hc: Option<Hit> = None;
                let mut h51_list: Vec<Hit> = Vec::new();
                let mut ho: Option<Hit> = None;
                let mut nh = Vec::new();
                let mut disks = Vec::new();
                let mut cs_local: HashMap<usize, u64> = HashMap::new();
                let mut celites = Vec::new();

                for k in 0..8usize {
                    att += 1;
                    let tr = if (id as usize + k) % 4 == 0 { 26 } else { 25 };
                    let wu = if tr == 26 { 48 } else { 36 };
                    let Some(res) = deep_plus_jump_f2(&base, &mut rng, tr, wu) else {
                        continue;
                    };
                    let Ok(mut m) = res else {
                        eprintln!("FOUND RANK < 23 — stopping worker!");
                        break;
                    };
                    red += 1;
                    // Run 32 quick downhill F_2 flips after jumping.
                    let mut cur_d = sum_d_f2(&m);
                    for _ in 0..32 {
                        if let Some(n) = flip_f2(&m, &mut rng) {
                            let nd = sum_d_f2(&n);
                            if nd <= cur_d {
                                m = n;
                                cur_d = nd;
                            }
                        }
                    }
                    let h = hash_f2(&m);
                    lf2 = lf2.min(cur_d);
                    if !dedup.contains(h) && !known_hashes.contains(&h) {
                        nst += 1;
                        nh.push(h);
                        let (csz, capped) = f2_component_size(m, 20_000);
                        *cs_local.entry(csz).or_insert(0) += 1;
                        let is_novel_size = capped || (csz != 10_560 && csz != 13_248);
                        if is_novel_size {
                            wc += 1;
                        }
                        if cur_d <= 59 {
                            d59 += 1;
                        }
                        if is_novel_size || cur_d <= 59 || cur_d == 60 {
                            let (lifted, min_zd, best_af) = match core_solve::lift_f2(&m) {
                                Ok(models) => {
                                    let mut mzd = usize::MAX;
                                    let mut maf = usize::MAX;
                                    for zm in models.into_iter().take(12) {
                                        let zd = sum_d_z(&zm);
                                        mzd = mzd.min(zd);
                                        if zd.saturating_sub(13) <= 50 {
                                            ce += 1;
                                            if let Some(c) = core_solve::solve_core(&zm, 50) {
                                                assert!(c.check(true));
                                                hc = Some(c);
                                            }
                                        }
                                        if is_novel_size && h51_list.is_empty() && zd.saturating_sub(13) <= 51 {
                                            if let Some(c) = core_solve::solve_core(&zm, 51) {
                                                assert!(c.check(true));
                                                h51_list.push(c);
                                            }
                                        }
                                        let (am, af, _) = align_std_beam(zm, 4, 6);
                                        maf = maf.min(af);
                                        if af <= 53 && let Some(c) = solve_std_deep(&am, 54) {
                                            ho = Some(c);
                                        }
                                    }
                                    (true, (mzd != usize::MAX).then_some(mzd), (maf != usize::MAX).then_some(maf))
                                }
                                Err(_) => (false, None, None),
                            };
                            if let Some(af) = best_af {
                                baf = baf.min(af);
                            }
                            if is_novel_size || cur_d <= 59 || best_af.is_some_and(|a| a <= 52) {
                                disks.push(DeepPlusDiscovery {
                                    f2_hash: h,
                                    comp_size: csz,
                                    comp_capped: capped,
                                    sum_d_f2: cur_d,
                                    f2_profile: leg_counts_f2(&m),
                                    lifted,
                                    min_z_d: min_zd,
                                    best_aligned_floor: best_af,
                                    f2: m,
                                });
                            }
                        }
                        if (is_novel_size || cur_d <= 61) && celites.len() < 2 {
                            celites.push(m);
                        }
                    }
                }
                (att, red, nst, wc, d59, lf2, baf, ce, hc, h51_list, ho, nh, disks, cs_local, celites)
            })
            .collect();

        walks += batch_n;
        for (att, red, nst, wc, d59, lf2, baf, ce, hc, h51s, ho, nh, disks, csl, celites) in batch {
            attempts += att;
            reduced += red;
            new_states += nst;
            novel_size_count += wc;
            d59_count += d59;
            min_f2_d = min_f2_d.min(lf2);
            best_aligned_floor = best_aligned_floor.min(baf);
            core_evals += ce;
            for (k, v) in csl {
                *comp_size_hist.entry(k).or_insert(0) += v;
            }
            for h in nh {
                dedup.insert(h);
            }
            for em in celites {
                if elites.len() < 256 {
                    elites.push(em);
                } else {
                    let idx = (walks as usize) % elites.len();
                    elites[idx] = em;
                }
            }
            for d in disks {
                if d.sum_d_f2 <= 59 && saved_d59.insert(d.f2_hash) && saved_d59.len() <= 500 {
                    append_jsonl(&d59_path, &d);
                }
                if d.best_aligned_floor.is_some_and(|a| a <= 52)
                    && saved_f52.insert(d.f2_hash)
                    && saved_f52.len() <= 500
                {
                    append_jsonl(&f52_path, &d);
                }
                let is_novel = d.comp_capped || (d.comp_size != 10_560 && d.comp_size != 13_248);
                if is_novel {
                    let slot = class_counts
                        .entry((d.comp_size, d.comp_capped, d.lifted))
                        .or_insert(0);
                    let cap_per_bucket = if d.lifted { 5 } else { 1 };
                    if *slot < cap_per_bucket {
                        *slot += 1;
                        saved_classes += 1;
                        append_jsonl(&classes_path, &d);
                    }
                }
            }
            for h51 in h51s {
                if saved_51 < 20 {
                    saved_51 += 1;
                    save_json(out_dir, &format!("novel-core51-{saved_51:02}.json"), &h51);
                }
            }
            if let Some(c) = hc
                && best_core.as_ref().is_none_or(|o| c.cost() < o.cost())
            {
                println!("CORE HIT <= 50! cost={}", c.cost());
                save_json(out_dir, &format!("core-cost-{}.json", c.cost()), &c);
                best_core = Some(c);
            }
            if let Some(c) = ho
                && best_oneshot.as_ref().is_none_or(|o| c.cost() < o.cost())
            {
                println!("ONE-SHOT HIT <= 54! cost={}", c.cost());
                save_json(out_dir, &format!("oneshot-cost-{}.json", c.cost()), &c);
                best_oneshot = Some(c);
            }
        }
        if last_log.elapsed().as_secs() >= 15 || best_core.is_some() || best_oneshot.is_some() {
            let row = json!({
                "lane": "deep-plus",
                "elapsed_s": start.elapsed().as_secs(),
                "walks": walks,
                "attempts": attempts,
                "reduced": reduced,
                "new_states": new_states,
                "novel_size_count": novel_size_count,
                "comp_size_hist": comp_size_hist,
                "d59_count": d59_count,
                "min_f2_d": if min_f2_d == usize::MAX { None } else { Some(min_f2_d) },
                "best_aligned_floor": if best_aligned_floor == usize::MAX { None } else { Some(best_aligned_floor) },
                "core_evals": core_evals,
                "saved_classes": saved_classes,
                "saved_d59": saved_d59.len(),
                "saved_floor52": saved_f52.len(),
                "saved_novel_core51": saved_51,
                "best_core": best_core.as_ref().map(Hit::cost),
                "best_oneshot": best_oneshot.as_ref().map(Hit::cost),
            });
            println!("{row}");
            save_json(out_dir, "status.json", &row);
            last_log = Instant::now();
            if best_core.is_some() || best_oneshot.is_some() {
                break;
            }
        }
    }
    let final_row = json!({
        "lane": "deep-plus",
        "done": true,
        "elapsed_s": start.elapsed().as_secs(),
        "walks": walks,
        "attempts": attempts,
        "reduced": reduced,
        "new_states": new_states,
        "novel_size_count": novel_size_count,
        "comp_size_hist": comp_size_hist,
        "d59_count": d59_count,
        "min_f2_d": if min_f2_d == usize::MAX { None } else { Some(min_f2_d) },
        "best_aligned_floor": if best_aligned_floor == usize::MAX { None } else { Some(best_aligned_floor) },
        "core_evals": core_evals,
        "saved_classes": saved_classes,
        "saved_d59": saved_d59.len(),
        "saved_floor52": saved_f52.len(),
        "saved_novel_core51": saved_51,
        "best_core": best_core.as_ref().map(Hit::cost),
        "best_oneshot": best_oneshot.as_ref().map(Hit::cost),
    });
    println!("{final_row}");
    save_json(out_dir, "status.json", &final_row);
}

/// Exact BFS of all F_2 hashes reachable by pure flips from `seed` (capped at `limit`).
fn f2_component_hashes(seed: F2Model, limit: usize) -> HashSet<u64> {
    let mut seen = HashSet::new();
    let mut q = std::collections::VecDeque::new();
    let sh = hash_f2(&seed);
    seen.insert(sh);
    q.push_back(seed);
    while let Some(m) = q.pop_front() {
        if seen.len() >= limit {
            break;
        }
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
                        if seen.insert(h) {
                            q.push_back(nm);
                            if seen.len() >= limit {
                                return seen;
                            }
                        }
                    }
                }
            }
        }
    }
    seen
}

/// Fast one-shot solver against I_9 with configurable depth/fuel for `floor <= 53` hits.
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
            let mut fuel = 512usize;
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

#[derive(Serialize)]
struct Floor53Hit {
    f2_hash: u64,
    z_hash: u64,
    aligned_floor: usize,
    l1_weight: usize,
    outside_flat_comp: bool,
    f2_profile: [u8; 3],
    model: Model,
}

/// Pair F_2 `plus/reduce` jumps directly with beam GL_3(Z)^3 alignment targeting
/// `std_floor <= 53` outside `component(flat)` (giving slack >= 1 for `one-shot <= 54`).
fn run_hunt_floor53(seconds: u64, threads: usize, seed: u64, out_dir: &Path, jsonl_path: &str) {
    fs::create_dir_all(out_dir).unwrap();
    let flat_f2 = to_f2(&starts(false)[0].model);
    let flat_comp = f2_component_hashes(flat_f2, 20_000);
    let core_f2 = to_f2(&starts(true)[1].model);
    let core_comp = f2_component_hashes(core_f2, 20_000);
    let mut seeds: Vec<F2Model> = load_found_jsonl(jsonl_path);
    seeds.extend(extra_f2_seeds());
    seeds.push(flat_f2);
    seeds.push(core_f2);
    let mut seen_s = HashSet::new();
    seeds.retain(|m| seen_s.insert(hash_f2(m)));
    println!(
        "hunt-floor53: {} seeds, flat_comp={}, core_comp={}, threads={}, seconds={}, seed={}",
        seeds.len(),
        flat_comp.len(),
        core_comp.len(),
        threads,
        seconds,
        seed
    );

    let mut dedup = DedupSet::new(MAX_DEDUP);
    let mut saved_z = HashSet::new();
    let mut elites = seeds.clone();
    let mut walks = 0u64;
    let mut total_props = 0u64;
    let mut total_plus = 0u64;
    let mut lifted_ok = 0u64;
    let mut lifted_fail = 0u64;
    let mut aligned_models = 0u64;
    let mut outside_aligned = 0u64;
    let mut floor_le53_any = 0u64;
    let mut floor_le53_outside = 0u64;
    let mut floor_le52_outside = 0u64;
    let mut best_floor_any = usize::MAX;
    let mut best_floor_outside = usize::MAX;
    let mut best_hist: std::collections::BTreeMap<usize, u64> = std::collections::BTreeMap::new();
    let mut best_hit: Option<Hit> = None;
    let floor53_path = out_dir.join("floor53.jsonl");

    let start = Instant::now();
    let mut last_log = start;
    while start.elapsed().as_secs() < seconds && !out_dir.join("STOP").exists() {
        let batch_n = 64u64;
        let batch: Vec<_> = (walks..walks + batch_n)
            .into_par_iter()
            .map(|id| {
                let mut rng = Random::new(seed.wrapping_add(id.wrapping_mul(0x9e3779b97f4a7c15)));
                let mut m = if id % 4 == 0 {
                    seeds[id as usize % seeds.len()]
                } else {
                    elites[(id as usize * 11 + seed as usize) % elites.len()]
                };
                let mut plus_cnt = 0u64;
                if id % 3 != 0 {
                    plus_cnt += 1;
                    if let Some(j) = plus_jump_f2(&m, &mut rng) {
                        m = j;
                    }
                }
                let mut cur_d = sum_d_f2(&m);
                let mut local_seen = HashSet::new();
                let mut props = 0u64;
                let mut lok = 0u64;
                let mut lfail = 0u64;
                let mut amod = 0u64;
                let mut omod = 0u64;
                let mut f53_any = 0u64;
                let mut f53_out = 0u64;
                let mut f52_out = 0u64;
                let mut b_any = usize::MAX;
                let mut b_out = usize::MAX;
                let mut lhist: HashMap<usize, u64> = HashMap::new();
                let mut hit: Option<Hit> = None;
                let mut saved_hits: Vec<Floor53Hit> = Vec::new();
                let mut nh = Vec::new();
                let mut celites = Vec::new();
                let mut stagnant = 0usize;

                for step in 0..384usize {
                    props += 1;
                    let next = if (step > 0 && step % 64 == 0) || stagnant >= 32 {
                        plus_cnt += 1;
                        stagnant = 0;
                        if let Some(j) = plus_jump_f2(&m, &mut rng) {
                            j
                        } else if let Some(n) = flip_f2(&m, &mut rng) {
                            n
                        } else {
                            continue;
                        }
                    } else if let Some(n) = flip_f2(&m, &mut rng) {
                        n
                    } else {
                        plus_cnt += 1;
                        match plus_jump_f2(&m, &mut rng) {
                            Some(j) => j,
                            None => continue,
                        }
                    };
                    let nd = sum_d_f2(&next);
                    let h = hash_f2(&next);
                    if local_seen.insert(h) && !dedup.contains(h) {
                        nh.push(h);
                        let is_out = !flat_comp.contains(&h);
                        // Lift and align novel schemes with sum_d_f2 <= 60 (highest yield of low floors).
                        if nd <= 60 && (is_out || id % 8 == 0) {
                            match core_solve::lift_f2(&next) {
                                Ok(models) => {
                                    lok += 1;
                                    // Bound per-scheme alignment to keep throughput high across components.
                                    for zm in models.into_iter().take(16) {
                                        let (am, af, aw) = align_std_beam(zm, 4, 8);
                                        amod += 1;
                                        if is_out {
                                            omod += 1;
                                        }
                                        *lhist.entry(af).or_insert(0) += 1;
                                        b_any = b_any.min(af);
                                        if is_out {
                                            b_out = b_out.min(af);
                                        }
                                        if af <= 54 && celites.len() < 4 {
                                            celites.push(next);
                                        }
                                        if af <= 53 {
                                            f53_any += 1;
                                            if is_out {
                                                f53_out += 1;
                                                if af <= 52 {
                                                    f52_out += 1;
                                                }
                                            }
                                            if saved_hits.len() < 4 {
                                                saved_hits.push(Floor53Hit {
                                                    f2_hash: h,
                                                    z_hash: hash_z(&am),
                                                    aligned_floor: af,
                                                    l1_weight: aw,
                                                    outside_flat_comp: is_out,
                                                    f2_profile: leg_counts_f2(&next),
                                                    model: am,
                                                });
                                            }
                                            if let Some(c) = solve_std_deep(&am, 54) {
                                                hit = Some(c);
                                                break;
                                            }
                                        } else if af == 54 && is_out {
                                            if let Some(c) = solve_std_deep(&am, 54) {
                                                hit = Some(c);
                                                break;
                                            }
                                        }
                                    }
                                }
                                Err(_) => {
                                    lfail += 1;
                                }
                            }
                        }
                    }
                    if nd <= cur_d || (nd <= cur_d + 1 && (step & 3) == 0) || (nd <= cur_d + 2 && (step & 15) == 0) {
                        if nd < cur_d {
                            stagnant = 0;
                        } else {
                            stagnant += 1;
                        }
                        m = next;
                        cur_d = nd;
                    } else {
                        stagnant += 1;
                    }
                    if hit.is_some() {
                        break;
                    }
                }
                (
                    props, plus_cnt, lok, lfail, amod, omod, f53_any, f53_out, f52_out, b_any,
                    b_out, lhist, hit, saved_hits, nh, celites,
                )
            })
            .collect();

        walks += batch_n;
        for (
            props, plus_cnt, lok, lfail, amod, omod, f53a, f53o, f52o, ba, bo, lhist, hit,
            shits, nh, celites,
        ) in batch
        {
            total_props += props;
            total_plus += plus_cnt;
            lifted_ok += lok;
            lifted_fail += lfail;
            aligned_models += amod;
            outside_aligned += omod;
            floor_le53_any += f53a;
            floor_le53_outside += f53o;
            floor_le52_outside += f52o;
            best_floor_any = best_floor_any.min(ba);
            best_floor_outside = best_floor_outside.min(bo);
            for (k, v) in lhist {
                *best_hist.entry(k).or_insert(0) += v;
            }
            for h in nh {
                dedup.insert(h);
            }
            for em in celites {
                if elites.len() < 256 {
                    elites.push(em);
                } else {
                    let idx = (walks as usize) % elites.len();
                    elites[idx] = em;
                }
            }
            for sh in shits {
                if saved_z.insert(sh.z_hash) && saved_z.len() <= 200 {
                    append_jsonl(&floor53_path, &sh);
                }
            }
            if let Some(c) = hit
                && best_hit.as_ref().is_none_or(|o| c.cost() < o.cost())
            {
                println!("ONE-SHOT HIT <= 54! cost={}", c.cost());
                save_json(out_dir, &format!("oneshot-cost-{}.json", c.cost()), &c);
                best_hit = Some(c);
            }
        }
        if last_log.elapsed().as_secs() >= 10 || best_hit.is_some() {
            let row = json!({
                "lane": "hunt-floor53",
                "elapsed_s": start.elapsed().as_secs(),
                "walks": walks,
                "proposals": total_props,
                "plus_jumps": total_plus,
                "dedup_len": dedup.len(),
                "lifted_ok": lifted_ok,
                "lifted_fail": lifted_fail,
                "aligned_models": aligned_models,
                "outside_flat_aligned": outside_aligned,
                "best_floor_any": if best_floor_any == usize::MAX { None } else { Some(best_floor_any) },
                "best_floor_outside_flat": if best_floor_outside == usize::MAX { None } else { Some(best_floor_outside) },
                "floor_le53_any": floor_le53_any,
                "floor_le53_outside_flat": floor_le53_outside,
                "floor_le52_outside_flat": floor_le52_outside,
                "saved_floor53": saved_z.len(),
                "floor_hist": best_hist,
                "best_oneshot": best_hit.as_ref().map(Hit::cost),
            });
            println!("{row}");
            save_json(out_dir, "status.json", &row);
            last_log = Instant::now();
            if best_hit.is_some() {
                break;
            }
        }
    }
    let final_row = json!({
        "lane": "hunt-floor53",
        "done": true,
        "elapsed_s": start.elapsed().as_secs(),
        "walks": walks,
        "proposals": total_props,
        "plus_jumps": total_plus,
        "dedup_len": dedup.len(),
        "lifted_ok": lifted_ok,
        "lifted_fail": lifted_fail,
        "aligned_models": aligned_models,
        "outside_flat_aligned": outside_aligned,
        "best_floor_any": if best_floor_any == usize::MAX { None } else { Some(best_floor_any) },
        "best_floor_outside_flat": if best_floor_outside == usize::MAX { None } else { Some(best_floor_outside) },
        "floor_le53_any": floor_le53_any,
        "floor_le53_outside_flat": floor_le53_outside,
        "floor_le52_outside_flat": floor_le52_outside,
        "saved_floor53": saved_z.len(),
        "floor_hist": best_hist,
        "best_oneshot": best_hit.as_ref().map(Hit::cost),
    });
    println!("{final_row}");
    save_json(out_dir, "status.json", &final_row);
}

/// Also apply the 3-way permutation of standard-basis-aligned coordinates via exact
/// tensor symmetries: checking all `[-2, 2]` aligned models in `oneshot-163`.
fn run_oneshot_163(seconds: u64, _threads: usize, seed: u64, out_dir: &Path, jsonl_path: &str) {
    fs::create_dir_all(out_dir).unwrap();
    let f2_seeds = load_found_jsonl(jsonl_path);
    let t0 = Instant::now();
    // Lift all 163 F_2 schemes into distinct signed Z models.
    let mut lifted: Vec<Model> = Vec::new();
    let mut seen_z = HashSet::new();
    for f2 in &f2_seeds {
        if let Ok(models) = core_solve::lift_f2(f2) {
            for zm in models {
                if seen_z.insert(hash_z(&zm)) {
                    lifted.push(zm);
                }
            }
        }
    }
    println!(
        "oneshot-163 lifted {} unique signed Z models from {} F_2 schemes; running beam GL_3(Z) alignment (max_abs<=3 intermediates, width=8, depth=10)...",
        lifted.len(),
        f2_seeds.len()
    );
    let mut aligned: Vec<(usize, usize, Model)> = lifted
        .par_iter()
        .map(|&m| {
            let (am, f, w) = align_std_beam(m, 8, 10);
            assert!(lift::valid(&am));
            (f, w, am)
        })
        .collect();
    aligned.sort_unstable_by_key(|&(f, w, _)| (f, w));
    let mut hist: std::collections::BTreeMap<usize, usize> = std::collections::BTreeMap::new();
    for &(f, _, _) in &aligned {
        *hist.entry(f).or_insert(0) += 1;
    }
    let init_best_floor = aligned.first().map(|&(f, _, _)| f).unwrap_or(99);
    let align_s = t0.elapsed().as_secs_f64();
    println!(
        "oneshot-163 alignment done in {:.2}s: best std_floor={}, histogram={:?}",
        align_s, init_best_floor, hist
    );
    let align_summary = json!({
        "f2_schemes": f2_seeds.len(),
        "lifted_z_models": lifted.len(),
        "align_seconds": align_s,
        "best_aligned_floor": init_best_floor,
        "floor_histogram": hist,
    });
    save_json(out_dir, "alignment.json", &align_summary);

    // Keep top 128 best-aligned models as starting seeds for one-shot <= 54 flip+shear search.
    // Also evaluate initial aligned models with floor <= 54 immediately (and <= 55 diagnostic).
    aligned.truncate(128);
    let seed_models: Vec<Model> = aligned.iter().map(|&(_, _, m)| m).collect();
    let mut elites = ElitePool::<Model>::default();
    let mut dedup = DedupSet::new(MAX_DEDUP);
    let dummy_starts: Vec<Start> = seed_models
        .iter()
        .map(|&m| Start {
            model: m,
            bases: [std_basis(); 3],
        })
        .collect();

    let mut walks = 0u64;
    let mut total_props = 0u64;
    let mut total_eval = 0u64;
    let mut total_shears = 0u64;
    let mut best_floor = init_best_floor;
    let mut best_hit: Option<Hit> = None;
    let start = Instant::now();
    let mut last_log = start;
    while start.elapsed().as_secs() < seconds && !out_dir.join("STOP").exists() {
        let batch_n = 64u64;
        let batch: Vec<_> = (walks..walks + batch_n)
            .into_par_iter()
            .map(|id| walk_one_shot(id, seed, &dummy_starts, &elites, &dedup, 54))
            .collect();
        walks += batch_n;
        for out in batch {
            total_props += out.stats.proposed;
            total_eval += out.stats.evaluated;
            total_shears += out.stats.shear_accepted;
            if let Some(bf) = out.stats.best_floor {
                best_floor = best_floor.min(bf);
            }
            for h in out.new_hashes {
                dedup.insert(h);
            }
            for e in out.elites {
                elites.insert(e);
            }
            if let Some(h) = out.best
                && best_hit.as_ref().is_none_or(|o| h.cost() < o.cost())
            {
                println!("ONE-SHOT HIT <= 54! cost={}", h.cost());
                save_json(out_dir, &format!("oneshot-cost-{}.json", h.cost()), &h);
                best_hit = Some(h);
            }
        }
        if last_log.elapsed().as_secs() >= 10 || best_hit.is_some() {
            let row = json!({
                "lane": "oneshot-163",
                "elapsed_s": start.elapsed().as_secs(),
                "walks": walks,
                "proposals": total_props,
                "shears_accepted": total_shears,
                "dedup_len": dedup.len(),
                "init_best_floor": init_best_floor,
                "best_floor": best_floor,
                "elites": elites.len(),
                "evaluated": total_eval,
                "best_oneshot": best_hit.as_ref().map(Hit::cost),
            });
            println!("{row}");
            save_json(out_dir, "status.json", &row);
            last_log = Instant::now();
            if best_hit.is_some() {
                break;
            }
        }
    }
    let final_row = json!({
        "lane": "oneshot-163",
        "done": true,
        "elapsed_s": start.elapsed().as_secs(),
        "walks": walks,
        "proposals": total_props,
        "shears_accepted": total_shears,
        "dedup_len": dedup.len(),
        "init_best_floor": init_best_floor,
        "best_floor": best_floor,
        "elites": elites.len(),
        "evaluated": total_eval,
        "best_oneshot": best_hit.as_ref().map(Hit::cost),
    });
    println!("{final_row}");
    save_json(out_dir, "status.json", &final_row);
}

/// Greedy descent over all 36 elementary GL_3(Z) de Groote shears minimizing `floor_std`.
fn align_std_greedy(mut m: Model) -> (Model, usize) {
    let mut cur = floor_std(&m);
    for _ in 0..32 {
        let mut best_next = None;
        let mut best_score = cur;
        for idx in 0..36 {
            if let Some(cand) = apply_shear_idx(&m, idx) {
                let sc = floor_std(&cand);
                if sc < best_score {
                    best_score = sc;
                    best_next = Some(cand);
                }
            }
        }
        if let Some(n) = best_next {
            m = n;
            cur = best_score;
        } else {
            break;
        }
    }
    (m, cur)
}

/// Lane A: hunt F_2 components for sum_d <= 59 and liftable unbalanced profiles (min_leg <= 19).
fn run_f2_hunt(seconds: u64, threads: usize, seed: u64, out_dir: &Path, seeds_json: Option<&str>) {
    fs::create_dir_all(out_dir).unwrap();
    let mut base_seeds: Vec<F2Model> = starts(true).into_iter().map(|s| to_f2(&s.model)).collect();
    base_seeds.extend(extra_f2_seeds());
    if let Some(p) = seeds_json {
        base_seeds.extend(load_f2_seeds(p));
    }
    // Deduplicate starting pool.
    let mut seen_start = HashSet::new();
    base_seeds.retain(|m| seen_start.insert(hash_f2(m)));
    println!(
        "f2-hunt starting with {} unique F_2 seeds, threads={}, seconds={}, seed={}",
        base_seeds.len(),
        threads,
        seconds,
        seed
    );

    let mut dedup = DedupSet::new(MAX_DEDUP);
    let mut saved_hashes = HashSet::new();
    let mut elites: Vec<F2Model> = base_seeds.clone();
    let mut walks = 0u64;
    let mut total_props = 0u64;
    let mut total_plus = 0u64;
    let mut total_lifted_ok = 0u64;
    let mut total_lifted_fail = 0u64;
    let mut total_eval = 0u64;
    let mut d59_unique = 0u64;
    let mut d59_liftable = 0u64;
    let mut p19_liftable = 0u64;
    let mut min_f2_d = usize::MAX;
    let mut min_leg_d = usize::MAX;
    let mut min_z_d = usize::MAX;
    let mut best_hit: Option<Hit> = None;
    let found_path = out_dir.join("found.jsonl");

    let start = Instant::now();
    let mut last_log = start;
    while start.elapsed().as_secs() < seconds && !out_dir.join("STOP").exists() {
        let batch_n = 64u64;
        let batch: Vec<_> = (walks..walks + batch_n)
            .into_par_iter()
            .map(|id| {
                let mut rng = Random::new(seed.wrapping_add(id.wrapping_mul(0x9e3779b97f4a7c15)));
                let mut m = if id % 4 == 0 || elites.is_empty() {
                    base_seeds[id as usize % base_seeds.len()]
                } else {
                    elites[(id as usize * 7 + (seed as usize)) % elites.len()]
                };
                // Force a plus+reduce jump on 3/4 of walks to constantly enter fresh components.
                let mut plus_cnt = 0u64;
                if id % 4 != 0 {
                    plus_cnt += 1;
                    if let Some(j) = plus_jump_f2(&m, &mut rng) {
                        m = j;
                    }
                }
                let cur_prof = leg_counts_f2(&m);
                let mut cur_d: usize = cur_prof.iter().map(|&x| x as usize).sum();
                let mut cur_min_l = *cur_prof.iter().min().unwrap() as usize;
                let mut local_seen = HashSet::new();
                let mut props = 0u64;
                let mut lifted_ok = 0u64;
                let mut lifted_fail = 0u64;
                let mut eval = 0u64;
                let mut d59_u = 0u64;
                let mut d59_l = 0u64;
                let mut p19_l = 0u64;
                let mut lmin_f2 = cur_d;
                let mut lmin_l = cur_min_l;
                let mut lmin_z = usize::MAX;
                let mut hit: Option<Hit> = None;
                let mut found: Vec<FoundF2> = Vec::new();
                let mut new_hashes = Vec::new();
                let mut cand_elites = Vec::new();
                let mut stagnant = 0usize;

                for step in 0..512usize {
                    props += 1;
                    let next = if (step > 0 && step % 96 == 0) || stagnant >= 48 {
                        plus_cnt += 1;
                        stagnant = 0;
                        if let Some(j) = plus_jump_f2(&m, &mut rng) {
                            j
                        } else if let Some(n) = flip_f2(&m, &mut rng) {
                            n
                        } else {
                            continue;
                        }
                    } else if let Some(n) = flip_f2(&m, &mut rng) {
                        n
                    } else {
                        plus_cnt += 1;
                        match plus_jump_f2(&m, &mut rng) {
                            Some(j) => j,
                            None => continue,
                        }
                    };
                    let prof = leg_counts_f2(&next);
                    let nd: usize = prof.iter().map(|&x| x as usize).sum();
                    let nl = *prof.iter().min().unwrap() as usize;
                    let h = hash_f2(&next);
                    if nd < lmin_f2 {
                        lmin_f2 = nd;
                    }
                    if nl < lmin_l {
                        lmin_l = nl;
                    }
                    if local_seen.insert(h) && !dedup.contains(h) {
                        new_hashes.push(h);
                        if nd <= 59 {
                            d59_u += 1;
                        }
                        if nd <= 59 || (nd == 60 && nl <= 19) {
                            match core_solve::lift_f2(&next) {
                                Ok(models) => {
                                    lifted_ok += 1;
                                    let mut best_zd = usize::MAX;
                                    for zm in &models {
                                        let zd = sum_d_z(zm);
                                        if zd < best_zd {
                                            best_zd = zd;
                                        }
                                        if zd < lmin_z {
                                            lmin_z = zd;
                                        }
                                        if zd.saturating_sub(13) <= 50 {
                                            eval += 1;
                                            if let Some(c) = core_solve::solve_core(zm, 50) {
                                                assert!(c.check(true));
                                                if hit.as_ref().is_none_or(|o| c.cost() < o.cost()) {
                                                    hit = Some(c);
                                                }
                                            }
                                        }
                                    }
                                    if nd <= 59 {
                                        d59_l += 1;
                                    } else {
                                        p19_l += 1;
                                    }
                                    if found.len() < 8 {
                                        found.push(FoundF2 {
                                            hash: h,
                                            sum_d: nd,
                                            profile: prof,
                                            min_z_d: best_zd,
                                            orbits: models.len(),
                                            f2: next,
                                        });
                                    }
                                    if cand_elites.len() < 4 {
                                        cand_elites.push((nd, nl, h, next));
                                    }
                                }
                                Err(_) => {
                                    lifted_fail += 1;
                                }
                            }
                        }
                    }
                    // Objective prioritizes lower sum_d first, then lower minimum leg count.
                    let cur_obj = cur_d * 10 + cur_min_l;
                    let next_obj = nd * 10 + nl;
                    let accept = next_obj <= cur_obj
                        || (nd <= cur_d + 1 && stagnant >= 16 && (step & 3) == 0)
                        || (nd <= cur_d + 2 && (step & 15) == 0);
                    if accept {
                        if next_obj < cur_obj {
                            stagnant = 0;
                        } else {
                            stagnant += 1;
                        }
                        m = next;
                        cur_d = nd;
                        cur_min_l = nl;
                    } else {
                        stagnant += 1;
                    }
                    if hit.as_ref().is_some_and(|c| c.cost() <= 50) {
                        break;
                    }
                }
                (
                    props,
                    plus_cnt,
                    lifted_ok,
                    lifted_fail,
                    eval,
                    d59_u,
                    d59_l,
                    p19_l,
                    lmin_f2,
                    lmin_l,
                    lmin_z,
                    hit,
                    found,
                    new_hashes,
                    cand_elites,
                )
            })
            .collect();

        walks += batch_n;
        for (
            props,
            plus_cnt,
            lok,
            lfail,
            eval,
            d59u,
            d59l,
            p19l,
            lf2,
            ll,
            lz,
            hit,
            found,
            nh,
            celites,
        ) in batch
        {
            total_props += props;
            total_plus += plus_cnt;
            total_lifted_ok += lok;
            total_lifted_fail += lfail;
            total_eval += eval;
            d59_unique += d59u;
            d59_liftable += d59l;
            p19_liftable += p19l;
            min_f2_d = min_f2_d.min(lf2);
            min_leg_d = min_leg_d.min(ll);
            min_z_d = min_z_d.min(lz);
            for h in nh {
                dedup.insert(h);
            }
            for item in found {
                if saved_hashes.insert(item.hash) && saved_hashes.len() <= 2000 {
                    append_jsonl(&found_path, &item);
                }
            }
            for (_, _, _, em) in celites {
                if elites.len() < 256 {
                    elites.push(em);
                } else {
                    let idx = (walks as usize) % elites.len();
                    elites[idx] = em;
                }
            }
            if let Some(h) = hit
                && best_hit.as_ref().is_none_or(|o| h.cost() < o.cost())
            {
                println!("CORE HIT <= 50! cost={}", h.cost());
                save_json(out_dir, &format!("core-cost-{}.json", h.cost()), &h);
                best_hit = Some(h);
            }
        }
        if last_log.elapsed().as_secs() >= 10 || best_hit.is_some() {
            let row = json!({
                "lane": "f2-hunt",
                "elapsed_s": start.elapsed().as_secs(),
                "walks": walks,
                "proposals": total_props,
                "plus_jumps": total_plus,
                "dedup_len": dedup.len(),
                "min_f2_d": min_f2_d,
                "min_leg_d": min_leg_d,
                "min_z_d": if min_z_d == usize::MAX { None } else { Some(min_z_d) },
                "d59_unique": d59_unique,
                "d59_liftable": d59_liftable,
                "p19_liftable": p19_liftable,
                "saved_found": saved_hashes.len(),
                "lifted_ok": total_lifted_ok,
                "lifted_fail": total_lifted_fail,
                "core_evals": total_eval,
                "best_core": best_hit.as_ref().map(Hit::cost),
            });
            println!("{row}");
            save_json(out_dir, "status.json", &row);
            last_log = Instant::now();
            if best_hit.is_some() {
                break;
            }
        }
    }
    let final_row = json!({
        "lane": "f2-hunt",
        "done": true,
        "elapsed_s": start.elapsed().as_secs(),
        "walks": walks,
        "proposals": total_props,
        "plus_jumps": total_plus,
        "dedup_len": dedup.len(),
        "min_f2_d": min_f2_d,
        "min_leg_d": min_leg_d,
        "min_z_d": if min_z_d == usize::MAX { None } else { Some(min_z_d) },
        "d59_unique": d59_unique,
        "d59_liftable": d59_liftable,
        "p19_liftable": p19_liftable,
        "saved_found": saved_hashes.len(),
        "lifted_ok": total_lifted_ok,
        "lifted_fail": total_lifted_fail,
        "core_evals": total_eval,
        "best_core": best_hit.as_ref().map(Hit::cost),
    });
    println!("{final_row}");
    save_json(out_dir, "status.json", &final_row);
}

/// Lane B: lift (19, 20, 21) F_2 seeds, greedily align to I_9 via GL_3(Z)^3 shears,
/// and search one-shot <= 54 with signed flips + de Groote shears.
fn run_oneshot_19(seconds: u64, threads: usize, seed: u64, out_dir: &Path, seeds_json: &str) {
    fs::create_dir_all(out_dir).unwrap();
    let f2_seeds = load_f2_seeds(seeds_json);
    let mut aligned: Vec<(usize, Model)> = Vec::new();
    let mut seen_z = HashSet::new();
    for f2 in &f2_seeds {
        if let Ok(models) = core_solve::lift_f2(f2) {
            for zm in models {
                if !seen_z.insert(hash_z(&zm)) {
                    continue;
                }
                let (am, sc) = align_std_greedy(zm);
                aligned.push((sc, am));
            }
        }
    }
    aligned.sort_unstable_by_key(|(sc, _)| *sc);
    aligned.truncate(64);
    let init_best_floor = aligned.first().map(|(s, _)| *s).unwrap_or(99);
    println!(
        "oneshot-19 aligned {} lifted (19,20,21) models, best initial aligned std_floor={}, threads={}, seconds={}",
        aligned.len(),
        init_best_floor,
        threads,
        seconds
    );
    let seed_models: Vec<Model> = aligned.into_iter().map(|(_, m)| m).collect();
    let mut elites = ElitePool::<Model>::default();
    let mut dedup = DedupSet::new(MAX_DEDUP);
    let mut dummy_starts: Vec<Start> = seed_models
        .iter()
        .map(|&m| Start {
            model: m,
            bases: [std_basis(); 3],
        })
        .collect();
    if dummy_starts.is_empty() {
        dummy_starts = starts(false);
    }

    let mut walks = 0u64;
    let mut total_props = 0u64;
    let mut total_eval = 0u64;
    let mut total_shears = 0u64;
    let mut best_floor = init_best_floor;
    let mut best_hit: Option<Hit> = None;
    let start = Instant::now();
    let mut last_log = start;

    while start.elapsed().as_secs() < seconds && !out_dir.join("STOP").exists() {
        let batch_n = 64u64;
        let batch: Vec<_> = (walks..walks + batch_n)
            .into_par_iter()
            .map(|id| walk_one_shot(id, seed, &dummy_starts, &elites, &dedup, 54))
            .collect();
        walks += batch_n;
        for out in batch {
            total_props += out.stats.proposed;
            total_eval += out.stats.evaluated;
            total_shears += out.stats.shear_accepted;
            if let Some(bf) = out.stats.best_floor {
                best_floor = best_floor.min(bf);
            }
            for h in out.new_hashes {
                dedup.insert(h);
            }
            for e in out.elites {
                elites.insert(e);
            }
            if let Some(h) = out.best
                && best_hit.as_ref().is_none_or(|o| h.cost() < o.cost())
            {
                println!("ONE-SHOT HIT <= 54! cost={}", h.cost());
                save_json(out_dir, &format!("oneshot-cost-{}.json", h.cost()), &h);
                best_hit = Some(h);
            }
        }
        if last_log.elapsed().as_secs() >= 10 || best_hit.is_some() {
            let row = json!({
                "lane": "oneshot-19",
                "elapsed_s": start.elapsed().as_secs(),
                "walks": walks,
                "proposals": total_props,
                "shears_accepted": total_shears,
                "dedup_len": dedup.len(),
                "init_best_floor": init_best_floor,
                "best_floor": best_floor,
                "elites": elites.len(),
                "evaluated": total_eval,
                "best_oneshot": best_hit.as_ref().map(Hit::cost),
            });
            println!("{row}");
            save_json(out_dir, "status.json", &row);
            last_log = Instant::now();
            if best_hit.is_some() {
                break;
            }
        }
    }
    let final_row = json!({
        "lane": "oneshot-19",
        "done": true,
        "elapsed_s": start.elapsed().as_secs(),
        "walks": walks,
        "proposals": total_props,
        "shears_accepted": total_shears,
        "dedup_len": dedup.len(),
        "init_best_floor": init_best_floor,
        "best_floor": best_floor,
        "elites": elites.len(),
        "evaluated": total_eval,
        "best_oneshot": best_hit.as_ref().map(Hit::cost),
    });
    println!("{final_row}");
    save_json(out_dir, "status.json", &final_row);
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

/// Bounded exact 3-helper target-basis solver for a single leg (called only when the other
/// two legs already closed with 0 helpers and `d_Z == 60, cap == 50`).
/// Tries top 12 first helpers x top 8 second helpers x all viable third helpers (>= 2 pairs).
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
    let h1_list: Vec<_> = h1_all.into_iter().take(12).collect();
    if h1_list.is_empty() {
        return None;
    }
    let states = build_orig_states(&t, &triples);
    for (h1, h1_pairs) in h1_list {
        let mut ext1 = t.clone();
        ext1.push(h1);
        let (rules1, h2_all) = graph_pairs(&ext1);
        let h2_list: Vec<_> = h2_all.into_iter().take(8).collect();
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

/// Check a lifted Z model for:
///  (a) `core <= 50` via `core_solve::solve_core(m, 50)`,
///  (b) `core == 51` (brand-new 51 witnesses from the (19, 20, 21) family!),
///  (c) bounded exact `(3, 0, 0)`-style 3-helper single-leg check when 2 legs close with 0 helpers!
fn check_deep_z(zm: &Model) -> (Option<Hit>, Option<Hit>, bool) {
    let counts = leg_counts_z(zm);
    let sd: usize = counts.iter().map(|&x| x as usize).sum();
    if sd > 63 {
        return (None, None, false);
    }
    if let Some(h50) = core_solve::solve_core(zm, 50) {
        return (Some(h50), None, false);
    }
    let h51 = core_solve::solve_core(zm, 51);
    let mut eligible_3h = false;
    if sd == 60 {
        let mut zero_sols: [Option<(Basis, Vec<Step>)>; 3] = [None, None, None];
        for l in 0..3 {
            zero_sols[l] = core_solve::try_zero_leg(&zm[l]);
        }
        if zero_sols.iter().filter(|z| z.is_some()).count() == 2 {
            eligible_3h = true;
            let hard = zero_sols.iter().position(|z| z.is_none()).unwrap();
            if let Some((b_hard, s_hard)) = solve_leg_with_3_helpers(&zm[hard]) {
                let mut bases_arr = [std_basis(); 3];
                let mut steps_arr: [Vec<Step>; 3] = std::array::from_fn(|_| Vec::new());
                for l in 0..3 {
                    if l == hard {
                        bases_arr[l] = b_hard;
                        steps_arr[l] = s_hard.clone();
                    } else {
                        let (b, s) = zero_sols[l].clone().unwrap();
                        bases_arr[l] = b;
                        steps_arr[l] = s;
                    }
                }
                let h = Hit {
                    model: *zm,
                    bases: bases_arr,
                    steps: steps_arr,
                };
                if h.cost() <= 50 && h.check(true) {
                    return (Some(h), h51, true);
                }
            }
        }
    }
    (None, h51, eligible_3h)
}

/// Lane C: deep solver check on (19, 20, 21) lifted orbits + fresh plus/reduce discovery of
/// new d_Z == 60 schemes with 0-helper legs (and new cost-51 witnesses).
fn run_core_deep(seconds: u64, threads: usize, seed: u64, out_dir: &Path, seeds_json: &str) {
    fs::create_dir_all(out_dir).unwrap();
    let f2_seeds = load_f2_seeds(seeds_json);
    println!(
        "core-deep starting on {} (19,20,21) seeds, threads={}, seconds={}, seed={}",
        f2_seeds.len(),
        threads,
        seconds,
        seed
    );

    let mut seen_f2 = HashSet::new();
    let mut new51_hashes = HashSet::new();
    let mut found_50: Option<Hit> = None;
    let mut checked_z = 0u64;
    let mut count_51 = 0u64;
    let mut count_two_zero_legs = 0u64;
    let mut best_leg_slack_sum = usize::MAX;
    let mut walks = 0u64;

    // Pass 1: exhaustive check of all lifted orbits of the initial (19, 20, 21) seeds.
    for f2 in &f2_seeds {
        seen_f2.insert(hash_f2(f2));
        if let Ok(models) = core_solve::lift_f2(f2) {
            let results: Vec<_> = models
                .par_iter()
                .map(|zm| (zm, check_deep_z(zm)))
                .collect();
            for (zm, (h50, h51, elig3)) in results {
                checked_z += 1;
                if elig3 {
                    count_two_zero_legs += 1;
                }
                if let Some(h) = h50 {
                    assert!(h.check(true));
                    println!("CORE HIT <= 50 in pass 1! cost={}", h.cost());
                    save_json(out_dir, &format!("core-cost-{}.json", h.cost()), &h);
                    found_50 = Some(h);
                }
                if let Some(h) = h51 {
                    assert!(h.check(true));
                    let sd = sum_d_z(zm);
                    best_leg_slack_sum = best_leg_slack_sum.min(h.cost() - (sd - 13));
                    if new51_hashes.insert(hash_z(zm)) {
                        count_51 += 1;
                        if count_51 <= 20 {
                            save_json(out_dir, &format!("new51-{count_51:03}.json"), &h);
                        }
                    }
                }
            }
        }
    }
    println!(
        "core-deep pass 1 complete: checked_z={checked_z}, new51={count_51}, two_zero_leg_d60={count_two_zero_legs}, best_50={:?}",
        found_50.as_ref().map(Hit::cost)
    );

    // Pass 2: expand from the (19, 20, 21) seeds with F_2 flips + plus/reduce for `seconds`.
    let start = Instant::now();
    let mut last_log = start;
    let mut elites = f2_seeds.clone();
    while found_50.is_none() && start.elapsed().as_secs() < seconds && !out_dir.join("STOP").exists() {
        let batch_n = 32u64;
        let batch: Vec<_> = (walks..walks + batch_n)
            .into_par_iter()
            .map(|id| {
                let mut rng = Random::new(seed.wrapping_add(id.wrapping_mul(0xd1342543de82ef95)));
                let mut m = elites[(id as usize) % elites.len()];
                if id % 2 == 1
                    && let Some(j) = plus_jump_f2(&m, &mut rng)
                {
                    m = j;
                }
                let mut cz = 0u64;
                let mut c51 = Vec::new();
                let mut c2z = 0u64;
                let mut h50_opt: Option<Hit> = None;
                let mut nh = Vec::new();
                let mut celites = Vec::new();
                let mut local_seen = HashSet::new();
                let mut cur_d = sum_d_f2(&m);
                for step in 0..256usize {
                    let next = if step > 0 && step % 64 == 0 {
                        match plus_jump_f2(&m, &mut rng) {
                            Some(j) => j,
                            None => continue,
                        }
                    } else if let Some(n) = flip_f2(&m, &mut rng) {
                        n
                    } else {
                        match plus_jump_f2(&m, &mut rng) {
                            Some(j) => j,
                            None => continue,
                        }
                    };
                    let nd = sum_d_f2(&next);
                    let h = hash_f2(&next);
                    if local_seen.insert(h) && !seen_f2.contains(&h) && nd <= 61 {
                        nh.push(h);
                        if let Ok(models) = core_solve::lift_f2(&next) {
                            let prof = leg_counts_f2(&next);
                            if prof.iter().any(|&x| x <= 19) && celites.len() < 2 {
                                celites.push(next);
                            }
                            for zm in &models {
                                if sum_d_z(zm) > 61 {
                                    continue;
                                }
                                let (h50, h51, elig3) = check_deep_z(zm);
                                cz += 1;
                                if elig3 {
                                    c2z += 1;
                                }
                                if let Some(hit) = h50 {
                                    assert!(hit.check(true));
                                    h50_opt = Some(hit);
                                    break;
                                }
                                if let Some(hit) = h51
                                    && c51.len() < 4
                                {
                                    c51.push((hash_z(zm), hit));
                                }
                            }
                        }
                    }
                    if nd <= cur_d || (nd <= cur_d + 1 && (step & 7) == 0) {
                        m = next;
                        cur_d = nd;
                    }
                    if h50_opt.is_some() {
                        break;
                    }
                }
                (cz, c51, c2z, h50_opt, nh, celites)
            })
            .collect();
        walks += batch_n;
        for (cz, c51, c2z, h50, nh, celites) in batch {
            checked_z += cz;
            count_two_zero_legs += c2z;
            for h in nh {
                if seen_f2.len() < 500_000 {
                    seen_f2.insert(h);
                }
            }
            for em in celites {
                if elites.len() < 256 {
                    elites.push(em);
                }
            }
            for (zh, hit) in c51 {
                if new51_hashes.insert(zh) {
                    count_51 += 1;
                    if count_51 <= 20 {
                        save_json(out_dir, &format!("new51-{count_51:03}.json"), &hit);
                    }
                }
            }
            if let Some(hit) = h50 {
                println!("CORE HIT <= 50 in pass 2! cost={}", hit.cost());
                save_json(out_dir, &format!("core-cost-{}.json", hit.cost()), &hit);
                found_50 = Some(hit);
            }
        }
        if last_log.elapsed().as_secs() >= 10 || found_50.is_some() {
            let row = json!({
                "lane": "core-deep",
                "elapsed_s": start.elapsed().as_secs(),
                "walks": walks,
                "seen_f2": seen_f2.len(),
                "elites": elites.len(),
                "checked_z_le61": checked_z,
                "new51_unique": count_51,
                "two_zero_leg_d60": count_two_zero_legs,
                "best_core": found_50.as_ref().map(Hit::cost),
            });
            println!("{row}");
            save_json(out_dir, "status.json", &row);
            last_log = Instant::now();
        }
    }
    let final_row = json!({
        "lane": "core-deep",
        "done": true,
        "elapsed_s": start.elapsed().as_secs(),
        "walks": walks,
        "seen_f2": seen_f2.len(),
        "elites": elites.len(),
        "checked_z_le61": checked_z,
        "new51_unique": count_51,
        "two_zero_leg_d60": count_two_zero_legs,
        "best_core": found_50.as_ref().map(Hit::cost),
    });
    println!("{final_row}");
    save_json(out_dir, "status.json", &final_row);
}

fn main() {
    let args: Vec<_> = std::env::args().skip(1).collect();
    assert!(args.len() >= 5, "Usage: hunt19 f2-hunt|oneshot-19|core-deep SECONDS THREADS SEED OUT_DIR [SEEDS_JSON]");
    let lane = args[0].as_str();
    let seconds: u64 = args[1].parse().unwrap();
    let threads: usize = args[2].parse().unwrap();
    let seed: u64 = args[3].parse().unwrap();
    let out_dir = Path::new(&args[4]);
    let seeds_json = args.get(5).map(String::as_str);
    rayon::ThreadPoolBuilder::new()
        .num_threads(threads)
        .build_global()
        .unwrap();
    match lane {
        "f2-hunt" => run_f2_hunt(seconds, threads, seed, out_dir, seeds_json),
        "oneshot-19" => run_oneshot_19(seconds, threads, seed, out_dir, seeds_json.expect("SEEDS_JSON required")),
        "oneshot-163" => run_oneshot_163(seconds, threads, seed, out_dir, seeds_json.expect("FOUND_JSONL required")),
        "hunt-floor53" => run_hunt_floor53(seconds, threads, seed, out_dir, seeds_json.expect("FOUND_JSONL required")),
        "deep-plus" => run_deep_plus(seconds, threads, seed, out_dir, seeds_json.expect("FOUND_JSONL required")),
        "core-deep" => run_core_deep(seconds, threads, seed, out_dir, seeds_json.expect("SEEDS_JSON required")),
        _ => panic!("unknown lane {lane}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shear_idx_matches_all_36_tensor_identities() {
        let m = starts(false)[0].model;
        for idx in 0..36 {
            if let Some(y) = apply_shear_idx(&m, idx) {
                assert!(lift::valid(&y), "shear {idx} broke tensor identity");
            }
        }
    }
}
