#[allow(dead_code)]
#[path = "../../../code/core_solve.rs"]
mod core_solve;
#[allow(dead_code)]
#[path = "../../../code/engine.rs"]
mod engine;
#[allow(dead_code)]
#[path = "../../../../i12w219c23fg-ring51/code/ring51/lift.rs"]
mod lift;

use engine::*;
use rayon::prelude::*;
use serde::Deserialize;
use serde_json::json;
use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::Instant;

const MAX_RANK: usize = 30;
const BFS_CAP: usize = 45_000;
const SEED_OFFSET: u64 = 0x55a5_c409_6000_2026;
const MAX_STEPS: usize = 3_000;
const PLUS_DENOM: usize = 128;
const PLUS_MAX_R: usize = 25;

#[derive(Clone, Deserialize)]
struct ClassEntry {
    comp_size: usize,
    f2: F2Model,
}

#[derive(Clone, Deserialize)]
struct Found19 {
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

    #[inline]
    fn swap_remove(&mut self, idx: usize) {
        self.len -= 1;
        if idx < self.len {
            self.d[0][idx] = self.d[0][self.len];
            self.d[1][idx] = self.d[1][self.len];
            self.d[2][idx] = self.d[2][self.len];
        }
    }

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
        let d0 = &self.d[0][..self.len];
        let d1 = &self.d[1][..self.len];
        let d2 = &self.d[2][..self.len];
        for k in 0..self.len {
            if k == idx {
                continue;
            }
            let eq = (a0 == d0[k]) as usize + (a1 == d1[k]) as usize + (a2 == d2[k]) as usize;
            if eq >= 2 {
                return self.reduce();
            }
        }
        false
    }

    #[inline]
    fn flip_fast(&mut self, rng: &mut u64) -> bool {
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
            return false;
        }
        let pick_n = np.min(pairs.len());
        let (l, mut i, mut j) = pairs[rand_usize(rng, pick_n)];
        if next_u64(rng) & 1 == 0 {
            std::mem::swap(&mut i, &mut j);
        }
        let l = l as usize;
        let (i, j) = (i as usize, j as usize);
        let (a, b) = ((l + 1) % 3, (l + 2) % 3);
        let na = self.d[a][i] ^ self.d[a][j];
        let nb = self.d[b][j] ^ self.d[b][i];
        self.d[a][i] = na;
        self.d[b][j] = nb;
        let _ = self.check_merge_idx(i) || self.check_merge_idx(j);
        true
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
        let p1 = (p0 + 1 + (next_u64(rng) & 1) as usize) % 3;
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
fn next_u64(state: &mut u64) -> u64 {
    *state = state.wrapping_add(0x9e3779b97f4a7c15);
    let mut z = *state;
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d049bb133111eb);
    z ^ (z >> 31)
}

#[inline]
fn rand_usize(state: &mut u64, n: usize) -> usize {
    (next_u64(state) as usize) % n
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

fn format_69_line(label: &str, m: &F2Model) -> String {
    // Term-major order (<a0 b0 c0 ... a22 b22 c22>) as required by work/swarm-oneshot54/screen_f2!
    let mut s = String::with_capacity(label.len() + 4 * 69 + 4);
    s.push_str(label);
    for t in 0..23 {
        for l in 0..3 {
            s.push(' ');
            s.push_str(&m[l][t].to_string());
        }
    }
    s
}

fn screen_one_live(label: &str, m: &F2Model) -> Option<serde_json::Value> {
    let line = format_69_line(label, m);
    let mut child = Command::new("work/swarm-oneshot54/screen_f2")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    if let Some(mut stdin) = child.stdin.take() {
        let _ = writeln!(stdin, "{line}");
    }
    let out = child.wait_with_output().ok()?;
    let txt = String::from_utf8_lossy(&out.stdout);
    let first = txt.lines().find(|l| l.trim().starts_with('{'))?;
    serde_json::from_str(first).ok()
}

struct CompQuick {
    size: usize,
    capped: bool,
    min_d: usize,
    d60: usize,
    d61: usize,
    z0_le61: bool,
    sig: String,
    hashes: HashSet<u64>,
}

fn bfs_quick(seed: F2Model, limit: usize) -> CompQuick {
    let mut seen = HashSet::new();
    let mut q = VecDeque::new();
    let mut sum_d_hist: BTreeMap<usize, usize> = BTreeMap::new();
    let mut deg_hist: BTreeMap<usize, usize> = BTreeMap::new();
    let mut min_d = usize::MAX;
    let mut z0_le61 = false;
    let mut capped = false;
    seen.insert(hash_f2(&seed));
    q.push_back(seed);
    while let Some(m) = q.pop_front() {
        let sd = sum_d_f2(&m);
        min_d = min_d.min(sd);
        *sum_d_hist.entry(sd).or_insert(0) += 1;
        if sd <= 61 && !z0_le61 {
            for l in 0..3 {
                let (d, rk) = leg_triple_rank_f2(&m[l]);
                if rk + 9 >= d {
                    z0_le61 = true;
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
                                let d60 = *sum_d_hist.get(&60).unwrap_or(&0);
                                let d61 = *sum_d_hist.get(&61).unwrap_or(&0);
                                return CompQuick {
                                    size: seen.len(),
                                    capped,
                                    min_d,
                                    d60,
                                    d61,
                                    z0_le61,
                                    sig: format!("{}|cap|{sum_d_hist:?}", seen.len()),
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
    let d60 = *sum_d_hist.get(&60).unwrap_or(&0);
    let d61 = *sum_d_hist.get(&61).unwrap_or(&0);
    CompQuick {
        size: seen.len(),
        capped,
        min_d,
        d60,
        d61,
        z0_le61,
        sig: format!("{}|{sum_d_hist:?}|{deg_hist:?}", seen.len()),
        hashes: seen,
    }
}

fn append_jsonl(path: &Path, v: &impl serde::Serialize) {
    let mut f = OpenOptions::new().create(true).append(true).open(path).unwrap();
    writeln!(f, "{}", serde_json::to_string(v).unwrap()).unwrap();
}

fn main() {
    let t0 = Instant::now();
    let seconds: u64 = std::env::args().nth(1).map(|s| s.parse().unwrap()).unwrap_or(300);
    rayon::ThreadPoolBuilder::new().num_threads(4).build_global().unwrap();

    let out_dir = Path::new("work/swarm-campaign/c4096");
    let hits_path = Path::new("work/swarm-campaign/hits/c4096.jsonl");
    let screen_in_path = out_dir.join("hits_69.txt");
    let screen_out_path = out_dir.join("hits_screened.jsonl");
    fs::create_dir_all(out_dir).unwrap();
    fs::create_dir_all(hits_path.parent().unwrap()).unwrap();
    let _ = fs::remove_file(hits_path);
    let _ = fs::remove_file(&screen_in_path);
    let _ = fs::remove_file(&screen_out_path);

    let start27 = FastF2::trivial_27();
    assert!(valid_dyn_f2(&start27.to_dyn()), "trivial rank-27 invalid!");

    // Load exact reference seeds (fixed Class 1 bug!).
    let flat_f2 = to_f2(&starts(false)[0].model);
    let found19_txt = fs::read_to_string("runs/20261220T2116Z-hunt19-pilot/results/found-19-20-21.jsonl").unwrap();
    let c1_f2: F2Model = serde_json::from_str::<Found19>(found19_txt.lines().next().unwrap()).unwrap().f2;
    let classes_txt = fs::read_to_string("runs/20261220T2138Z-deep-plus-5m/results/classes.jsonl").unwrap();
    let entries: Vec<ClassEntry> = classes_txt.lines().filter(|l| !l.trim().is_empty()).map(|l| serde_json::from_str(l).unwrap()).collect();
    let c4096_f2 = entries.iter().find(|e| e.comp_size == 4096).unwrap().f2;

    let mut known_sigs: HashMap<String, (&str, usize)> = HashMap::new();
    let mut cached_hash_to_comp: HashMap<u64, (usize, usize, String)> = HashMap::new(); // hash -> (size, min_d, label)
    for (name, seed) in [("Class0_10560", flat_f2), ("Class1_13248", c1_f2), ("c4096", c4096_f2)] {
        let info = bfs_quick(seed, BFS_CAP);
        assert!(!info.capped);
        println!("  ref {name}: size={}, min_d={}, d60={}, d61={}, z0_le61={}", info.size, info.min_d, info.d60, info.d61, info.z0_le61);
        known_sigs.insert(info.sig.clone(), (name, info.size));
        for h in info.hashes {
            cached_hash_to_comp.insert(h, (info.size, info.min_d, name.to_string()));
        }
    }

    // Load the 188 seen census comp_hashes for exact novelty tracking.
    let census_txt = fs::read_to_string("runs/20261220T2156Z-swarm-census/results/oneshot54/screen_all_results.jsonl").unwrap();
    let mut census_hashes: HashSet<String> = HashSet::new();
    let mut census_sizes: HashSet<usize> = HashSet::new();
    for line in census_txt.lines() {
        if line.trim().is_empty() {
            continue;
        }
        let v: serde_json::Value = serde_json::from_str(line).unwrap();
        if let Some(ch) = v["comp_hash"].as_str() {
            census_hashes.insert(ch.to_string());
        }
        if let Some(sz) = v["comp_size"].as_u64() {
            census_sizes.insert(sz as usize);
        }
    }
    println!(
        "Loaded {} census comp_hashes ({} distinct sizes). Launching {seconds}s V1_rare_plus campaign (4 threads, seed_offset={SEED_OFFSET:#x})...",
        census_hashes.len(),
        census_sizes.len()
    );

    let mut walks_total = 0u64;
    let mut hits23_total = 0u64;
    let mut hits_lt23 = 0u64;
    let mut min_rank_seen = 27usize;
    let mut rank_reached_hist: BTreeMap<usize, u64> = BTreeMap::new();
    let mut comp_size_hist: BTreeMap<usize, u64> = BTreeMap::new();
    let mut novel_outside_188: Vec<serde_json::Value> = Vec::new();
    let mut alerts: Vec<serde_json::Value> = Vec::new();
    let mut seen_novel_ch: HashSet<String> = HashSet::new();

    // Self-check term-major pipe format against screen_f2 at startup!
    let sc_check = screen_one_live("selfcheck_c4096", &c4096_f2)
        .expect("screen_f2 self-check failed");
    assert_eq!(sc_check["comp_size"].as_u64(), Some(4096), "screen_f2 term-major self-check mismatch: {sc_check}");
    assert_eq!(sc_check["min_d_f2"].as_u64(), Some(60), "screen_f2 min_d self-check mismatch: {sc_check}");
    println!("Self-check PASS: term-major screen_f2 matches c4096 (comp_size=4096, min_d_f2=60, min_std_fl_f2={})", sc_check["min_std_fl_f2"]);
    let mut verified_pipe = false;
    let _ = verified_pipe;
    let run_start = Instant::now();
    let mut last_log = run_start;
    let mut batch_id = 0u64;

    while run_start.elapsed().as_secs() < seconds {
        let batch_n = 256u64;
        let base_id = batch_id;
        batch_id += batch_n;
        let batch: Vec<_> = (base_id..base_id + batch_n)
            .into_par_iter()
            .map(|id| {
                let mut rng = SEED_OFFSET ^ id.wrapping_mul(0xbf58476d1ce4e5b9);
                let mut cur = start27.clone();
                let mut best_r = 27usize;
                for step in 0..MAX_STEPS {
                    if cur.len <= PLUS_MAX_R && (step % PLUS_DENOM == PLUS_DENOM - 1) {
                        cur.plus_fast(&mut rng);
                    }
                    if !cur.flip_fast(&mut rng) {
                        if cur.len <= PLUS_MAX_R {
                            cur.plus_fast(&mut rng);
                        } else {
                            break;
                        }
                    }
                    if cur.len < best_r {
                        best_r = cur.len;
                    }
                    if cur.len <= 23 {
                        return (id, best_r, Some(cur));
                    }
                }
                (id, best_r, None)
            })
            .collect();

        for (id, best_r, hit_opt) in batch {
            walks_total += 1;
            min_rank_seen = min_rank_seen.min(best_r);
            *rank_reached_hist.entry(best_r).or_insert(0) += 1;
            let Some(m) = hit_opt else { continue };

            if m.len < 23 {
                hits_lt23 += 1;
                let dm = m.to_dyn();
                assert!(valid_dyn_f2(&dm), "rank < 23 failed 729/729!");
                let alert = json!({"alert": "RANK_LT_23", "rank": m.len, "walk_id": id});
                println!("*** [FINDING] HISTORIC RANK {} < 23! walk_id={id} ***", m.len);
                alerts.push(alert);
                fs::write(
                    out_dir.join(format!("RANK_LE_{}.json", m.len)),
                    serde_json::to_string_pretty(&dm).unwrap(),
                )
                .unwrap();
                append_jsonl(hits_path, &json!({"label": format!("c4096_r{}_{id}", m.len), "rank": m.len, "walk_id": id, "dyn_f2": dm}));
                continue;
            }

            hits23_total += 1;
            let fm = m.to_f2_23();
            assert!(valid_f2(&fm), "rank-23 hit failed valid_f2!");
            let h = hash_f2(&fm);
            let label = format!("c4096_w{id}");

            // Write 69-int line for batch record & live screen_f2
            {
                let mut f = OpenOptions::new().create(true).append(true).open(&screen_in_path).unwrap();
                writeln!(f, "{}", format_69_line(&label, &fm)).unwrap();
            }

            // Screen live through screen_f2 to get exact comp_hash, oneshot_f2_lb, core_f2_lb
            let sc = screen_one_live(&label, &fm);
            let (csz, capped, min_d, min_fl, os_lb, core_lb, ch_str, d60, d61, d61_z0) = if let Some(ref v) = sc {
                append_jsonl(&screen_out_path, v);
                (
                    v["comp_size"].as_u64().unwrap_or(0) as usize,
                    v["capped"].as_u64().unwrap_or(0) != 0,
                    v["min_d_f2"].as_u64().unwrap_or(99) as usize,
                    v["min_std_fl_f2"].as_u64().unwrap_or(99) as usize,
                    v["oneshot_f2_lb"].as_u64().unwrap_or(99) as usize,
                    v["core_f2_lb"].as_u64().unwrap_or(99) as usize,
                    v["comp_hash"].as_str().unwrap_or("").to_string(),
                    v["d60"].as_u64().unwrap_or(0) as usize,
                    v["d61"].as_u64().unwrap_or(0) as usize,
                    v["d61_z0"].as_u64().unwrap_or(0) as usize,
                )
            } else {
                let q = bfs_quick(fm, BFS_CAP);
                (q.size, q.capped, q.min_d, 99, 99, 99, String::new(), q.d60, q.d61, usize::from(q.z0_le61))
            };
            *comp_size_hist.entry(csz).or_insert(0) += 1;

            let is_novel_188 = !ch_str.is_empty() && !census_hashes.contains(&ch_str);
            if is_novel_188 && seen_novel_ch.insert(ch_str.clone()) {
                novel_outside_188.push(json!({
                    "label": label,
                    "comp_hash": ch_str,
                    "comp_size": csz,
                    "capped": capped,
                    "min_d_f2": min_d,
                    "min_std_fl_f2": min_fl,
                    "oneshot_f2_lb": os_lb,
                    "core_f2_lb": core_lb,
                    "d60": d60,
                    "d61": d61,
                    "d61_z0": d61_z0,
                    "size_seen_in_188": census_sizes.contains(&csz),
                }));
            }

            let trigger_alert = capped
                || csz > 13_248
                || min_d <= 59
                || (min_d == 60 && !matches!(csz, 10_560 | 13_248 | 4_096))
                || os_lb <= 54
                || core_lb <= 50;
            if trigger_alert {
                let a = json!({
                    "label": label,
                    "comp_hash": ch_str,
                    "comp_size": csz,
                    "capped": capped,
                    "min_d_f2": min_d,
                    "min_std_fl_f2": min_fl,
                    "oneshot_f2_lb": os_lb,
                    "core_f2_lb": core_lb,
                    "d60": d60,
                    "d61": d61,
                    "d61_z0": d61_z0,
                });
                println!("*** [FINDING] ALERT: {a} ***");
                alerts.push(a);
            }

            append_jsonl(
                hits_path,
                &json!({
                    "label": label,
                    "walk_id": id,
                    "rank": 23,
                    "f2_hash": h,
                    "comp_hash": ch_str,
                    "comp_size": csz,
                    "capped": capped,
                    "min_d_f2": min_d,
                    "min_std_fl_f2": min_fl,
                    "oneshot_f2_lb": os_lb,
                    "core_f2_lb": core_lb,
                    "d60": d60,
                    "d61": d61,
                    "d61_z0": d61_z0,
                    "novel_outside_188": is_novel_188,
                    "f2": fm,
                }),
            );
            let _ = &cached_hash_to_comp;
            let _ = &known_sigs;
        }

        if last_log.elapsed().as_secs() >= 30 || hits_lt23 > 0 {
            let el = run_start.elapsed().as_secs_f64();
            println!(
                "  [{:3.0}s] walks={walks_total} ({:.0}/s) hits23={hits23_total} ({:.2}/min) min_r={min_rank_seen} novel_outside_188={} alerts={}",
                el,
                walks_total as f64 / el.max(0.001),
                hits23_total as f64 * 60.0 / el.max(0.001),
                novel_outside_188.len(),
                alerts.len()
            );
            last_log = Instant::now();
            if hits_lt23 > 0 {
                break;
            }
        }
    }

    let el = run_start.elapsed().as_secs_f64();
    let status = json!({
        "elapsed_s": el,
        "seed_offset": format!("{SEED_OFFSET:#x}"),
        "walks": walks_total,
        "walks_per_sec": walks_total as f64 / el.max(0.001),
        "hits23": hits23_total,
        "hits_per_min": hits23_total as f64 * 60.0 / el.max(0.001),
        "hit_rate_pct": hits23_total as f64 * 100.0 / walks_total.max(1) as f64,
        "hits_lt23": hits_lt23,
        "min_rank_seen": min_rank_seen,
        "rank_reached_hist": rank_reached_hist,
        "comp_size_hist": comp_size_hist,
        "novel_outside_188_count": novel_outside_188.len(),
        "novel_outside_188": novel_outside_188,
        "alerts_count": alerts.len(),
        "alerts": alerts,
    });
    fs::write(out_dir.join("status.json"), serde_json::to_string_pretty(&status).unwrap()).unwrap();
    println!("\n=== C4096 5-MIN CAMPAIGN DONE ===\n{}", serde_json::to_string_pretty(&status).unwrap());
}
