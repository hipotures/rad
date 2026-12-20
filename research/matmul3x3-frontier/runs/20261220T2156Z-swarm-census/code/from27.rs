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
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::Path;
use std::time::Instant;

const MAX_RANK: usize = 30;
const BFS_CAP: usize = 40_000;

#[derive(Clone, Deserialize)]
struct ClassEntry {
    comp_size: usize,
    f2: F2Model,
}

#[derive(Clone)]
struct FastF2 {
    len: usize,
    d: [[u16; MAX_RANK]; 3],
}

impl FastF2 {
    fn trivial_27() -> Self {
        let mut s = Self {
            len: 27,
            d: [[0; MAX_RANK]; 3],
        };
        let mut t = 0;
        for i in 0..3 {
            for j in 0..3 {
                for k in 0..3 {
                    s.d[0][t] = 1u16 << (3 * i + j);
                    s.d[1][t] = 1u16 << (3 * j + k);
                    s.d[2][t] = 1u16 << (3 * i + k);
                    t += 1;
                }
            }
        }
        assert_eq!(t, 27);
        s
    }

    fn to_dyn(&self) -> [Vec<u16>; 3] {
        [
            self.d[0][..self.len].to_vec(),
            self.d[1][..self.len].to_vec(),
            self.d[2][..self.len].to_vec(),
        ]
    }

    fn to_f2_23(&self) -> F2Model {
        assert_eq!(self.len, 23);
        [
            self.d[0][..23].try_into().unwrap(),
            self.d[1][..23].try_into().unwrap(),
            self.d[2][..23].try_into().unwrap(),
        ]
    }

    fn swap_remove(&mut self, idx: usize) {
        self.len -= 1;
        if idx < self.len {
            for l in 0..3 {
                self.d[l][idx] = self.d[l][self.len];
            }
        }
    }

    /// Merge any pair of terms sharing >= 2 legs until reduced.
    /// Returns true if rank strictly decreased.
    fn reduce(&mut self) -> bool {
        let orig = self.len;
        loop {
            let n = self.len;
            let mut merged = false;
            'outer: for i in 0..n {
                let a0 = self.d[0][i];
                let a1 = self.d[1][i];
                let a2 = self.d[2][i];
                if a0 == 0 || a1 == 0 || a2 == 0 {
                    self.swap_remove(i);
                    merged = true;
                    break 'outer;
                }
                for j in 0..i {
                    let e0 = a0 == self.d[0][j];
                    let e1 = a1 == self.d[1][j];
                    let e2 = a2 == self.d[2][j];
                    let eq = (e0 as usize) + (e1 as usize) + (e2 as usize);
                    if eq >= 2 {
                        if eq == 3 {
                            self.swap_remove(i);
                            self.swap_remove(j);
                        } else {
                            let diff = if !e0 { 0 } else if !e1 { 1 } else { 2 };
                            let nv = self.d[diff][i] ^ self.d[diff][j];
                            if nv == 0 {
                                self.swap_remove(i);
                                self.swap_remove(j);
                            } else {
                                self.d[diff][j] = nv;
                                self.swap_remove(i);
                            }
                        }
                        merged = true;
                        break 'outer;
                    }
                }
            }
            if !merged {
                break;
            }
        }
        self.len < orig
    }

    /// Incremental merge check for indices `i` and `j` after a flip (fast path).
    #[inline]
    fn check_merge_idx(&mut self, idx: usize) -> bool {
        if idx >= self.len {
            return false;
        }
        let a0 = self.d[0][idx];
        let a1 = self.d[1][idx];
        let a2 = self.d[2][idx];
        if a0 == 0 || a1 == 0 || a2 == 0 {
            return self.reduce();
        }
        for k in 0..self.len {
            if k == idx {
                continue;
            }
            let eq = (a0 == self.d[0][k]) as usize
                + (a1 == self.d[1][k]) as usize
                + (a2 == self.d[2][k]) as usize;
            if eq >= 2 {
                return self.reduce();
            }
        }
        false
    }

    #[inline]
    fn flip_fast(&mut self, rng: &mut u64) -> (bool, bool) {
        // Returns (flipped, reduced)
        let n = self.len;
        let mut pairs = [(0u8, 0u8, 0u8); 128];
        let mut np = 0usize;
        for l in 0..3 {
            let row = &self.d[l];
            for i in 0..n {
                let ri = row[i];
                for j in 0..i {
                    if ri == row[j] {
                        if np < pairs.len() {
                            pairs[np] = (l as u8, i as u8, j as u8);
                            np += 1;
                        } else {
                            // reservoir sampling
                            let k = rand_usize(rng, np + 1);
                            if k < pairs.len() {
                                pairs[k] = (l as u8, i as u8, j as u8);
                            }
                            np += 1;
                        }
                    }
                }
            }
        }
        if np == 0 {
            return (false, false);
        }
        let pick_n = np.min(pairs.len());
        let (l, mut i, mut j) = pairs[rand_usize(rng, pick_n)];
        if rand_usize(rng, 2) == 0 {
            std::mem::swap(&mut i, &mut j);
        }
        let l = l as usize;
        let (i, j) = (i as usize, j as usize);
        let (a, b) = ((l + 1) % 3, (l + 2) % 3);
        let na = self.d[a][i] ^ self.d[a][j];
        let nb = self.d[b][j] ^ self.d[b][i];
        self.d[a][i] = na;
        self.d[b][j] = nb;
        let red = self.check_merge_idx(i) || self.check_merge_idx(j);
        (true, red)
    }

    #[inline]
    fn plus_fast(&mut self, rng: &mut u64) -> bool {
        let n = self.len;
        if n < 2 || n >= MAX_RANK {
            return false;
        }
        let i = rand_usize(rng, n);
        let j = (i + 1 + rand_usize(rng, n - 1)) % n;
        let p0 = rand_usize(rng, 3);
        let p1 = (p0 + 1 + rand_usize(rng, 2)) % 3;
        let p2 = 3 - p0 - p1;
        if self.d[p0][i] == self.d[p0][j]
            || self.d[p1][i] == self.d[p1][j]
            || self.d[p2][i] == self.d[p2][j]
        {
            return false;
        }
        let (ai, aj) = (self.d[p0][i], self.d[p0][j]);
        let (bi, bj) = (self.d[p1][i], self.d[p1][j]);
        let (ci, cj) = (self.d[p2][i], self.d[p2][j]);
        self.d[p0][i] = ai;
        self.d[p1][i] = bi;
        self.d[p2][i] = ci ^ cj;
        self.d[p0][j] = ai ^ aj;
        self.d[p1][j] = bj;
        self.d[p2][j] = cj;
        self.d[p0][n] = ai;
        self.d[p1][n] = bi ^ bj;
        self.d[p2][n] = cj;
        self.len = n + 1;
        true
    }
}

#[inline]
fn rand_usize(state: &mut u64, n: usize) -> usize {
    *state = state.wrapping_add(0x9e3779b97f4a7c15);
    let mut z = *state;
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d049bb133111eb);
    ((z ^ (z >> 31)) as usize) % n
}

fn leg_triple_rank_f2(rows: &[u16; 23]) -> (usize, usize) {
    let mut t = rows.to_vec();
    t.sort_unstable();
    t.dedup();
    let mut pivots = [0u32; 32];
    let mut rank = 0usize;
    let d = t.len();
    for i in 0..d {
        for j in 0..i {
            let v = t[i] ^ t[j];
            if v == 0 {
                continue;
            }
            if let Some(k) = t.iter().position(|&x| x == v)
                && k < i
                && k < j
            {
                let mut r = (1u32 << i) | (1u32 << j) | (1u32 << k);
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
        }
    }
    (d, rank)
}

#[derive(Clone)]
struct CompInfo {
    size: usize,
    capped: bool,
    min_d: usize,
    min_d_model: F2Model,
    sum_d_hist: BTreeMap<usize, usize>,
    deg_hist: BTreeMap<usize, usize>,
    sorted_prof_hist: BTreeMap<[u8; 3], usize>,
    has_z0_le61: bool,
    sig: String,
    hashes: HashSet<u64>,
}

fn analyze_component(seed: F2Model, limit: usize) -> CompInfo {
    let mut seen = HashSet::new();
    let mut q = VecDeque::new();
    let mut sum_d_hist: BTreeMap<usize, usize> = BTreeMap::new();
    let mut deg_hist: BTreeMap<usize, usize> = BTreeMap::new();
    let mut sorted_prof_hist: BTreeMap<[u8; 3], usize> = BTreeMap::new();
    let mut min_d = usize::MAX;
    let mut min_d_model = seed;
    let mut has_z0_le61 = false;
    let mut capped = false;

    seen.insert(hash_f2(&seed));
    q.push_back(seed);
    while let Some(m) = q.pop_front() {
        let mut p = leg_counts_f2(&m);
        let sd: usize = p.iter().map(|&x| x as usize).sum();
        if sd < min_d {
            min_d = sd;
            min_d_model = m;
        }
        *sum_d_hist.entry(sd).or_insert(0) += 1;
        p.sort_unstable();
        *sorted_prof_hist.entry(p).or_insert(0) += 1;
        if sd <= 61 && !has_z0_le61 {
            for l in 0..3 {
                let (d, rk) = leg_triple_rank_f2(&m[l]);
                if rk + 9 >= d {
                    has_z0_le61 = true;
                }
            }
        }
        let mut nbs = HashSet::new();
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
                        nbs.insert(h);
                        if seen.insert(h) {
                            if seen.len() >= limit {
                                capped = true;
                                let sig = format!(
                                    "{}|cap|{sum_d_hist:?}|{deg_hist:?}|{sorted_prof_hist:?}",
                                    seen.len()
                                );
                                return CompInfo {
                                    size: seen.len(),
                                    capped,
                                    min_d,
                                    min_d_model,
                                    sum_d_hist,
                                    deg_hist,
                                    sorted_prof_hist,
                                    has_z0_le61,
                                    sig,
                                    hashes: seen,
                                };
                            }
                            q.push_back(nm);
                        }
                    }
                }
            }
        }
        *deg_hist.entry(nbs.len()).or_insert(0) += 1;
    }
    let sig = format!(
        "{}|{sum_d_hist:?}|{deg_hist:?}|{sorted_prof_hist:?}",
        seen.len()
    );
    CompInfo {
        size: seen.len(),
        capped,
        min_d,
        min_d_model,
        sum_d_hist,
        deg_hist,
        sorted_prof_hist,
        has_z0_le61,
        sig,
        hashes: seen,
    }
}

fn append_jsonl(path: &Path, v: &impl serde::Serialize) {
    let mut f = OpenOptions::new().create(true).append(true).open(path).unwrap();
    writeln!(f, "{}", serde_json::to_string(v).unwrap()).unwrap();
}

fn main() {
    let t0 = Instant::now();
    let seconds: u64 = std::env::args()
        .nth(1)
        .map(|s| s.parse().unwrap())
        .unwrap_or(100);
    rayon::ThreadPoolBuilder::new()
        .num_threads(4)
        .build_global()
        .unwrap();

    let out_dir = Path::new("work/swarm-c4096");
    let novel_path = out_dir.join("from27_novel.jsonl");
    let _ = fs::remove_file(&novel_path);

    let start27 = FastF2::trivial_27();
    assert!(valid_dyn_f2(&start27.to_dyn()), "trivial rank-27 invalid!");
    println!("Verified trivial rank-27 T_{{3,3,3}} (729/729 over F_2)");

    // Precompute exact reference invariant signatures for {10560, 13248, 4096, 3072, 2304}
    let flat_f2 = to_f2(&starts(false)[0].model);
    let core_f2 = to_f2(&starts(true)[1].model);
    let classes_text = fs::read_to_string("runs/20261220T2138Z-deep-plus-5m/results/classes.jsonl").unwrap();
    let entries: Vec<ClassEntry> = classes_text
        .lines()
        .filter(|l| !l.trim().is_empty())
        .map(|l| serde_json::from_str(l).unwrap())
        .collect();
    let c4096_f2 = entries.iter().find(|e| e.comp_size == 4096).unwrap().f2;
    let c3072_f2 = entries.iter().find(|e| e.comp_size == 3072).unwrap().f2;
    let c2304_f2 = entries.iter().find(|e| e.comp_size == 2304).unwrap().f2;

    let mut known_sigs: HashMap<String, (&str, usize)> = HashMap::new();
    let mut known_raw_hashes: HashMap<u64, (&str, usize)> = HashMap::new();
    for (name, seed) in [
        ("Class0_10560", flat_f2),
        ("Class1_13248", core_f2),
        ("c4096", c4096_f2),
        ("c3072", c3072_f2),
        ("c2304", c2304_f2),
    ] {
        let info = analyze_component(seed, BFS_CAP);
        assert!(!info.capped);
        println!("  ref {name}: size={}, min_d={}, has_z0_le61={}", info.size, info.min_d, info.has_z0_le61);
        known_sigs.insert(info.sig, (name, info.size));
        for h in info.hashes {
            known_raw_hashes.insert(h, (name, info.size));
        }
    }
    println!("Reference precompute done in {:.2}s. Running {seconds}s from-27 campaign on 4 threads...", t0.elapsed().as_secs_f64());

    let mut walks_total = [0u64; 3];
    let mut hits23_total = [0u64; 3];
    let mut hits_lt23 = 0u64;
    let mut min_rank_seen = 27usize;
    let mut rank_reached_hist: BTreeMap<usize, u64> = BTreeMap::new();
    let mut known_class_hits: BTreeMap<String, u64> = BTreeMap::new();
    let mut comp_size_hist: BTreeMap<usize, u64> = BTreeMap::new();
    let mut novel_comps: HashMap<String, (usize, bool, usize, bool, bool, u64, u64)> = HashMap::new(); // sig -> (size, capped, min_d, lifted, has_z0, count, rep_hash)
    let mut cached_hashes: HashMap<u64, (String, usize)> = HashMap::new(); // hash -> (sig_or_name, size)
    let mut saved_novel = 0usize;

    let run_start = Instant::now();
    let mut last_log = run_start;
    let mut batch_id = 0u64;

    while run_start.elapsed().as_secs() < seconds {
        let batch_n = 128u64;
        let base_id = batch_id;
        batch_id += batch_n;
        let batch: Vec<_> = (base_id..base_id + batch_n)
            .into_par_iter()
            .map(|id| {
                let variant = (id % 3) as usize;
                let mut rng = 0x27_f2_2026u64 ^ id.wrapping_mul(0xbf58476d1ce4e5b9);
                let mut cur = start27.clone();
                let mut best_r = 27usize;
                let (max_steps, plus_denom, plus_max_r) = match variant {
                    0 => (2000usize, 0usize, 0usize),    // pure flip + reduce
                    1 => (3000usize, 128usize, 25usize), // rare plus at rank <= 25
                    _ => (3000usize, 32usize, 26usize),  // frequent plus at rank <= 26 (cap <= 27)
                };
                for step in 0..max_steps {
                    if plus_denom > 0 && cur.len <= plus_max_r && (step % plus_denom == plus_denom - 1) {
                        cur.plus_fast(&mut rng);
                    }
                    let (ok, _) = cur.flip_fast(&mut rng);
                    if !ok {
                        if plus_denom > 0 && cur.len <= plus_max_r {
                            cur.plus_fast(&mut rng);
                        } else {
                            break;
                        }
                    }
                    if cur.len < best_r {
                        best_r = cur.len;
                    }
                    if cur.len <= 23 {
                        return (variant, best_r, Some(cur));
                    }
                }
                (variant, best_r, None)
            })
            .collect();

        for (variant, best_r, hit_opt) in batch {
            walks_total[variant] += 1;
            min_rank_seen = min_rank_seen.min(best_r);
            *rank_reached_hist.entry(best_r).or_insert(0) += 1;
            if let Some(m) = hit_opt {
                if m.len < 23 {
                    hits_lt23 += 1;
                    let dm = m.to_dyn();
                    assert!(valid_dyn_f2(&dm), "rank<23 failed verify!");
                    println!("*** HISTORIC ALERT: FOUND RANK {} < 23 FROM TRIVIAL 27! ***", m.len);
                    fs::write(
                        out_dir.join(format!("RANK_LE_{}.json", m.len)),
                        serde_json::to_string_pretty(&dm).unwrap(),
                    )
                    .unwrap();
                    continue;
                }
                hits23_total[variant] += 1;
                let fm = m.to_f2_23();
                let h = hash_f2(&fm);
                if let Some(&(name, sz)) = known_raw_hashes.get(&h) {
                    *comp_size_hist.entry(sz).or_insert(0) += 1;
                    *known_class_hits.entry(name.to_string()).or_insert(0) += 1;
                    continue;
                }
                if let Some((lbl, sz)) = cached_hashes.get(&h) {
                    *comp_size_hist.entry(*sz).or_insert(0) += 1;
                    if known_sigs.values().any(|&(k, _)| k == lbl) {
                        *known_class_hits.entry(lbl.clone()).or_insert(0) += 1;
                    } else if let Some(slot) = novel_comps.get_mut(lbl) {
                        slot.5 += 1;
                    }
                    continue;
                }
                assert!(valid_f2(&fm), "hit rank-23 failed valid_f2!");
                let info = analyze_component(fm, BFS_CAP);
                *comp_size_hist.entry(info.size).or_insert(0) += 1;
                if let Some(&(kname, _)) = known_sigs.get(&info.sig) {
                    *known_class_hits.entry(kname.to_string()).or_insert(0) += 1;
                    for &hh in &info.hashes {
                        if cached_hashes.len() < 400_000 {
                            cached_hashes.insert(hh, (kname.to_string(), info.size));
                        }
                    }
                } else {
                    let is_big = info.capped || info.size > 13_248;
                    let is_low = info.min_d <= 60;
                    let lifted = if info.size >= 100 || is_low || is_big || info.has_z0_le61 {
                        core_solve::lift_f2(&info.min_d_model).is_ok()
                    } else {
                        false
                    };
                    if let Some(slot) = novel_comps.get_mut(&info.sig) {
                        slot.5 += 1;
                    } else {
                        let rep_h = hash_f2(&info.min_d_model);
                        novel_comps.insert(
                            info.sig.clone(),
                            (info.size, info.capped, info.min_d, lifted, info.has_z0_le61, 1, rep_h),
                        );
                        if is_big || info.min_d <= 59 || (is_low && !matches!(info.size, 10560 | 13248 | 4096)) || info.has_z0_le61 {
                            println!(
                                "*** [FINDING] NOVEL CLASS: size={} capped={} min_d={} lifted={} z0_le61={} variant=V{variant} hash={rep_h} ***",
                                info.size, info.capped, info.min_d, lifted, info.has_z0_le61
                            );
                        }
                        if (info.size >= 4096 || info.min_d <= 60 || (lifted && info.min_d <= 61) || info.has_z0_le61) && saved_novel < 200 {
                            saved_novel += 1;
                            append_jsonl(
                                &novel_path,
                                &json!({
                                    "comp_size": info.size,
                                    "comp_capped": info.capped,
                                    "min_d_f2": info.min_d,
                                    "lifted_min_d": lifted,
                                    "has_z0_le61": info.has_z0_le61,
                                    "variant": variant,
                                    "rep_f2_hash": rep_h,
                                    "sum_d_hist": info.sum_d_hist,
                                    "f2": info.min_d_model,
                                }),
                            );
                        }
                    }
                    for &hh in &info.hashes {
                        if cached_hashes.len() < 400_000 {
                            cached_hashes.insert(hh, (info.sig.clone(), info.size));
                        }
                    }
                }
            }
        }

        if last_log.elapsed().as_secs() >= 15 || hits_lt23 > 0 {
            let tot_w: u64 = walks_total.iter().sum();
            let tot_h: u64 = hits23_total.iter().sum();
            println!(
                "  [{:3}s] walks={tot_w} {walks_total:?} hits23={tot_h} {hits23_total:?} min_r={min_rank_seen} known={known_class_hits:?} novel_classes={} saved={saved_novel}",
                run_start.elapsed().as_secs(),
                novel_comps.len()
            );
            last_log = Instant::now();
            if hits_lt23 > 0 {
                break;
            }
        }
    }

    let mut novel_list: Vec<_> = novel_comps
        .iter()
        .map(|(_, &(sz, cap, md, lift_ok, z0, cnt, rh))| {
            json!({
                "comp_size": sz,
                "capped": cap,
                "min_d_f2": md,
                "lifted_min_d": lift_ok,
                "has_z0_le61": z0,
                "hit_count": cnt,
                "rep_f2_hash": rh,
            })
        })
        .collect();
    novel_list.sort_by_key(|v| (v["min_d_f2"].as_u64().unwrap(), std::cmp::Reverse(v["comp_size"].as_u64().unwrap())));

    let summary = json!({
        "elapsed_s": run_start.elapsed().as_secs_f64(),
        "walks_by_variant": {"V0_pure": walks_total[0], "V1_rare_plus": walks_total[1], "V2_high_plus": walks_total[2]},
        "hits23_by_variant": {"V0_pure": hits23_total[0], "V1_rare_plus": hits23_total[1], "V2_high_plus": hits23_total[2]},
        "hits_lt23": hits_lt23,
        "min_rank_seen": min_rank_seen,
        "rank_reached_hist": rank_reached_hist,
        "known_class_hits": known_class_hits,
        "novel_class_count": novel_comps.len(),
        "saved_novel_jsonl": saved_novel,
        "novel_top30": novel_list.into_iter().take(30).collect::<Vec<_>>(),
        "comp_size_hist": comp_size_hist,
    });
    fs::write(
        out_dir.join("from27_results.json"),
        serde_json::to_string_pretty(&summary).unwrap(),
    )
    .unwrap();
    println!("\n=== FROM-27 DONE ===\n{}", serde_json::to_string_pretty(&summary).unwrap());
}
