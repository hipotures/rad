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
use std::collections::{BTreeMap, HashSet};
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::Instant;

const MAX_RANK: usize = 30;
const SEED_OFFSET: u64 = 0x2424_c409_6202_6122;
const FIND_R24_STEPS: usize = 3_000;
const BURST_STEPS: usize = 1_500;
const BURSTS_PER_R24: usize = 24;
const PLUS_DENOM: usize = 128;
const PLUS_MAX_R: usize = 25;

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

    fn hash_canon(&self) -> u64 {
        let mut terms: [[u16; 3]; MAX_RANK] = [[0; 3]; MAX_RANK];
        for t in 0..self.len {
            terms[t] = [self.d[0][t], self.d[1][t], self.d[2][t]];
        }
        terms[..self.len].sort_unstable();
        let mut h = 0xcbf29ce484222325u64 ^ (self.len as u64);
        for t in 0..self.len {
            for l in 0..3 {
                h ^= terms[t][l] as u64;
                h = h.wrapping_mul(0x100000001b3);
            }
        }
        h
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

fn format_69_line(label: &str, m: &F2Model) -> String {
    // Term-major order (<a0 b0 c0 ... a22 b22 c22>) as required by screen_f2!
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

fn append_jsonl(path: &Path, v: &impl serde::Serialize) {
    let mut f = OpenOptions::new().create(true).append(true).open(path).unwrap();
    writeln!(f, "{}", serde_json::to_string(v).unwrap()).unwrap();
}

fn main() {
    let seconds: u64 = std::env::args().nth(1).map(|s| s.parse().unwrap()).unwrap_or(300);
    rayon::ThreadPoolBuilder::new().num_threads(4).build_global().unwrap();

    let out_dir = Path::new("work/swarm-campaign/c4096");
    let hits_path = Path::new("work/swarm-campaign/hits/c4096_r24.jsonl");
    let screen_out_path = out_dir.join("r24_screened.jsonl");
    fs::create_dir_all(out_dir).unwrap();
    fs::create_dir_all(hits_path.parent().unwrap()).unwrap();
    let _ = fs::remove_file(hits_path);
    let _ = fs::remove_file(&screen_out_path);

    let start27 = FastF2::trivial_27();
    assert!(valid_dyn_f2(&start27.to_dyn()), "trivial rank-27 invalid!");

    // Self-check term-major screen_f2 on c4096!
    let classes_txt = fs::read_to_string("runs/20261220T2138Z-deep-plus-5m/results/classes.jsonl").unwrap();
    let entries: Vec<ClassEntry> = classes_txt.lines().filter(|l| !l.trim().is_empty()).map(|l| serde_json::from_str(l).unwrap()).collect();
    let c4096_f2 = entries.iter().find(|e| e.comp_size == 4096).unwrap().f2;
    let sc_check = screen_one_live("selfcheck_c4096", &c4096_f2).expect("screen_f2 self-check failed");
    assert_eq!(sc_check["comp_size"].as_u64(), Some(4096));
    assert_eq!(sc_check["min_d_f2"].as_u64(), Some(60));
    println!("Self-check PASS: term-major screen_f2 matches c4096 (comp_size=4096, min_d_f2=60, min_std_fl_f2={})", sc_check["min_std_fl_f2"]);

    // Known component sizes seen in #39 + #41 (to highlight any brand-new sizes!)
    let mut prev_sizes: HashSet<usize> = [
        1, 3, 8, 9, 16, 21, 22, 24, 27, 32, 44, 48, 63, 64, 66, 69, 72, 96, 115, 128, 132, 144,
        165, 168, 189, 192, 207, 216, 256, 288, 352, 384, 504, 512, 576, 621, 648, 681, 729, 864,
        1024, 1056, 1485, 1536, 1944, 2043, 2304, 3072, 4096, 10560, 13248,
    ]
    .into_iter()
    .collect();

    let mut walks_27 = 0u64;
    let mut bursts_run = 0u64;
    let mut r24_seen: HashSet<u64> = HashSet::new();
    let mut r23_seen: HashSet<u64> = HashSet::new();
    let mut comp_hashes_seen: HashSet<String> = HashSet::new();
    let mut comp_size_hist: BTreeMap<usize, u64> = BTreeMap::new();
    let mut distinct_comp_size_hist: BTreeMap<usize, u64> = BTreeMap::new();
    let mut new_sizes_seen: Vec<usize> = Vec::new();
    let mut hits23_raw = 0u64;
    let mut hits23_unique_state = 0u64;
    let mut hits_lt23 = 0u64;
    let mut dup_r24 = 0u64;
    let mut alerts: Vec<serde_json::Value> = Vec::new();
    let mut r24_direct_to_23 = 0u64;

    let run_start = Instant::now();
    let mut last_log = run_start;
    let mut base_id = 0u64;

    while run_start.elapsed().as_secs() < seconds {
        let batch_n = 512u64;
        let bid = base_id;
        base_id += batch_n;

        // Phase A: Find fresh r <= 24 states from trivial rank-27
        let found_r24: Vec<(u64, FastF2)> = (bid..bid + batch_n)
            .into_par_iter()
            .filter_map(|id| {
                let mut rng = SEED_OFFSET ^ id.wrapping_mul(0xbf58476d1ce4e5b9);
                let mut cur = start27.clone();
                for step in 0..FIND_R24_STEPS {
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
                    if cur.len <= 24 {
                        return Some((id, cur));
                    }
                }
                None
            })
            .collect();
        walks_27 += batch_n;

        // Deduplicate r=24 states and prepare burst jobs
        let mut burst_seeds: Vec<(u64, FastF2)> = Vec::new();
        let mut direct_hits: Vec<(u64, FastF2)> = Vec::new();
        for (id, st) in found_r24 {
            if st.len <= 23 {
                r24_direct_to_23 += 1;
                direct_hits.push((id, st));
                continue;
            }
            let h24 = st.hash_canon();
            if r24_seen.insert(h24) {
                burst_seeds.push((id, st));
            } else {
                dup_r24 += 1;
            }
        }

        // Phase B: Launch BURSTS_PER_R24 independent 1,500-step bursts from each distinct r=24 state
        let burst_hits: Vec<(u64, FastF2)> = burst_seeds
            .par_iter()
            .flat_map_iter(|(id, st)| {
                (0..BURSTS_PER_R24).filter_map(|b| {
                    let mut rng = SEED_OFFSET
                        ^ id.wrapping_mul(0x94d049bb133111eb)
                        ^ (b as u64).wrapping_mul(0xd1342543de82ef95);
                    let mut cur = st.clone();
                    for step in 0..BURST_STEPS {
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
                        if cur.len <= 23 {
                            return Some((*id * 100 + b as u64, cur));
                        }
                    }
                    None
                }).collect::<Vec<_>>()
            })
            .collect();
        bursts_run += (burst_seeds.len() * BURSTS_PER_R24) as u64;

        for (tag, m) in direct_hits.into_iter().chain(burst_hits.into_iter()) {
            if m.len < 23 {
                hits_lt23 += 1;
                let dm = m.to_dyn();
                assert!(valid_dyn_f2(&dm), "rank < 23 failed 729/729!");
                println!("*** [FINDING] HISTORIC RANK {} < 23! tag={tag} ***", m.len);
                alerts.push(json!({"alert": "RANK_LT_23", "rank": m.len, "tag": tag}));
                fs::write(
                    out_dir.join(format!("RANK_LE_{}.json", m.len)),
                    serde_json::to_string_pretty(&dm).unwrap(),
                )
                .unwrap();
                continue;
            }
            hits23_raw += 1;
            let fm = m.to_f2_23();
            assert!(valid_f2(&fm), "hit failed 729/729!");
            let h23 = hash_f2(&fm);
            if !r23_seen.insert(h23) {
                continue;
            }
            hits23_unique_state += 1;
            let label = format!("c4096_r24_{tag}");
            let Some(v) = screen_one_live(&label, &fm) else { continue };
            append_jsonl(&screen_out_path, &v);
            let csz = v["comp_size"].as_u64().unwrap_or(0) as usize;
            let capped = v["capped"].as_u64().unwrap_or(0) != 0;
            let min_d = v["min_d_f2"].as_u64().unwrap_or(99) as usize;
            let min_fl = v["min_std_fl_f2"].as_u64().unwrap_or(99) as usize;
            let os_lb = v["oneshot_f2_lb"].as_u64().unwrap_or(99) as usize;
            let core_lb = v["core_f2_lb"].as_u64().unwrap_or(99) as usize;
            let ch_str = v["comp_hash"].as_str().unwrap_or("").to_string();
            let d60 = v["d60"].as_u64().unwrap_or(0) as usize;
            let d61 = v["d61"].as_u64().unwrap_or(0) as usize;
            let d61_z0 = v["d61_z0"].as_u64().unwrap_or(0) as usize;

            *comp_size_hist.entry(csz).or_insert(0) += 1;
            let is_new_comp = !ch_str.is_empty() && comp_hashes_seen.insert(ch_str.clone());
            if is_new_comp {
                *distinct_comp_size_hist.entry(csz).or_insert(0) += 1;
                if prev_sizes.insert(csz) {
                    new_sizes_seen.push(csz);
                    println!("  [new size] comp_size={csz} min_d_f2={min_d} min_std_fl_f2={min_fl} os_lb={os_lb} label={label}");
                }
            }
            if capped
                || csz > 13_248
                || min_d <= 59
                || (min_d == 60 && !matches!(csz, 10_560 | 13_248 | 4_096))
                || os_lb <= 54
                || core_lb <= 50
            {
                let a = json!({
                    "label": label, "comp_hash": ch_str, "comp_size": csz, "capped": capped,
                    "min_d_f2": min_d, "min_std_fl_f2": min_fl, "oneshot_f2_lb": os_lb,
                    "core_f2_lb": core_lb, "d60": d60, "d61": d61, "d61_z0": d61_z0,
                });
                println!("*** [FINDING] ALERT: {a} ***");
                alerts.push(a);
            }
            append_jsonl(
                hits_path,
                &json!({
                    "label": label, "rank": 23, "f2_hash": h23, "comp_hash": ch_str,
                    "comp_size": csz, "capped": capped, "min_d_f2": min_d,
                    "min_std_fl_f2": min_fl, "oneshot_f2_lb": os_lb, "core_f2_lb": core_lb,
                    "d60": d60, "d61": d61, "d61_z0": d61_z0, "is_new_comp": is_new_comp,
                    "f2": fm,
                }),
            );
        }

        if last_log.elapsed().as_secs() >= 30 || hits_lt23 > 0 {
            let el = run_start.elapsed().as_secs_f64();
            println!(
                "  [{:3.0}s] w27={walks_27} r24_uniq={} dup={dup_r24} bursts={bursts_run} hits23_raw={hits23_raw} uniq_st={hits23_unique_state} ({:.1}/min) uniq_comp={} ({:.1}/min) new_sz={new_sizes_seen:?} alerts={}",
                el,
                r24_seen.len(),
                hits23_unique_state as f64 * 60.0 / el.max(0.001),
                comp_hashes_seen.len(),
                comp_hashes_seen.len() as f64 * 60.0 / el.max(0.001),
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
        "walks_27": walks_27,
        "r24_unique_reservoir": r24_seen.len(),
        "r24_duplicates_skipped": dup_r24,
        "r24_direct_to_23": r24_direct_to_23,
        "bursts_run": bursts_run,
        "bursts_per_r24": BURSTS_PER_R24,
        "burst_steps": BURST_STEPS,
        "hits23_raw": hits23_raw,
        "hits23_unique_state": hits23_unique_state,
        "hits_per_min": hits23_unique_state as f64 * 60.0 / el.max(0.001),
        "distinct_comp_hashes": comp_hashes_seen.len(),
        "distinct_comp_per_min": comp_hashes_seen.len() as f64 * 60.0 / el.max(0.001),
        "hits_lt23": hits_lt23,
        "new_sizes_outside_prev": new_sizes_seen,
        "comp_size_hist_unique_state": comp_size_hist,
        "distinct_comp_size_hist": distinct_comp_size_hist,
        "alerts_count": alerts.len(),
        "alerts": alerts,
    });
    fs::write(out_dir.join("status_r24.json"), serde_json::to_string_pretty(&status).unwrap()).unwrap();
    println!("\n=== C4096 R=24 RESERVOIR CAMPAIGN DONE ===\n{}", serde_json::to_string_pretty(&status).unwrap());
}
