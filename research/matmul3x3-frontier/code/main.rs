mod core_solve;
mod engine;
use engine::*;
#[allow(dead_code)]
#[path = "../../i12w219c23fg-ring51/code/ring51/lift.rs"]
mod lift;
mod telemetry;
use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::{collections::HashSet, env, fs, io::Write, path::Path, time::Instant};

const BATCH_SIZE: u64 = 32;
const CHECKPOINT_VERSION: u32 = 3;
const DEFAULT_MAX_STALE_GENS: u64 = 4;

#[derive(Serialize, Deserialize)]
struct State {
    version: u32,
    mode: String,
    target: usize,
    seed: u64,
    walks: u64,
    stats: Stats,
    best: Option<Hit>,
    best_walk: Option<u64>,
    dedup_cap: usize,
    dedup_committed_len: usize,
    #[serde(default)]
    core_stage: CoreStage,
    #[serde(default)]
    stale_gens: u64,
    #[serde(default)]
    prev_global_unique: u64,
    #[serde(default)]
    new_unique_last_gen: u64,
    #[serde(default)]
    exhausted: bool,
    #[serde(default)]
    core_elites: ElitePool<F2Model>,
    #[serde(default)]
    core_pending_elites: Vec<Elite<F2Model>>,
    #[serde(default)]
    core_z_elites: ElitePool<Model>,
    #[serde(default)]
    core_pending_z_elites: Vec<Elite<Model>>,
    #[serde(default)]
    one_shot_elites: ElitePool<Model>,
    #[serde(default)]
    one_shot_pending_elites: Vec<Elite<Model>>,
}

struct PendingHashes {
    list: Vec<u64>,
    set: HashSet<u64>,
}

impl PendingHashes {
    fn new() -> Self {
        Self {
            list: Vec::new(),
            set: HashSet::new(),
        }
    }

    fn save(&self, dir: &Path, name: &str) {
        let tmp = dir.join("pending.tmp");
        let mut f = fs::File::create(&tmp).unwrap();
        let count = self.list.len() as u64;
        f.write_all(&count.to_le_bytes()).unwrap();
        let mut buf = Vec::with_capacity(self.list.len() * 8);
        for &h in &self.list {
            buf.extend_from_slice(&h.to_le_bytes());
        }
        f.write_all(&buf).unwrap();
        f.sync_all().unwrap();
        fs::rename(tmp, dir.join(name)).unwrap();
        fs::File::open(dir).unwrap().sync_all().unwrap();
    }

    fn load(dir: &Path, name: &str) -> Self {
        let p = dir.join(name);
        if !p.exists() {
            return Self::new();
        }
        let bytes = fs::read(p).unwrap();
        assert!(
            bytes.len() >= 8 && (bytes.len() - 8) % 8 == 0,
            "corrupt pending hashes file"
        );
        let count = u64::from_le_bytes(bytes[0..8].try_into().unwrap()) as usize;
        assert_eq!(bytes.len(), 8 + count * 8, "pending hashes size mismatch");
        let mut list = Vec::with_capacity(count);
        let mut set = HashSet::with_capacity(count);
        for i in 0..count {
            let off = 8 + i * 8;
            let h = u64::from_le_bytes(bytes[off..off + 8].try_into().unwrap());
            set.insert(h);
            list.push(h);
        }
        Self { list, set }
    }
}

fn save_json(dir: &Path, name: &str, v: &impl Serialize) {
    let tmp = dir.join("writing.tmp");
    let mut f = fs::File::create(&tmp).unwrap();
    writeln!(f, "{}", serde_json::to_string(v).unwrap()).unwrap();
    f.sync_all().unwrap();
    fs::rename(tmp, dir.join(name)).unwrap();
    fs::File::open(dir).unwrap().sync_all().unwrap();
}

fn persist_all(dir: &Path, st: &State, dedup: &DedupSet, pending: &PendingHashes) {
    dedup.save(dir, "dedup.bin");
    pending.save(dir, "pending.bin");
    save_json(dir, "checkpoint.json", st);
}

fn merge_hash(h: u64, dedup: &DedupSet, pending: &mut PendingHashes, stats: &mut Stats) {
    if dedup.contains(h) || !pending.set.insert(h) {
        stats.global_duplicates += 1;
    } else {
        pending.list.push(h);
        stats.global_unique += 1;
    }
}

fn main() {
    let args: Vec<_> = env::args().skip(1).collect();
    if args.is_empty() || args[0] == "--help" {
        println!(
            "frontier one-shot|core TARGET DIR [--threads N] [--seed N] [--walks N] [--seconds N] [--max-stale-gens N] [--start-stage 0..3]\nfrontier verify one-shot|core FILE\nTARGET 50..55 inclusive. Resume by repeating the command. In core mode, stagnation automatically escalates:\n  0=f2_flips -> 1=f2_plus_reduce -> 2=extra_f2_seeds -> 3=z_nonbinary."
        );
        return;
    }
    if args[0] == "verify" {
        assert_eq!(args.len(), 3);
        assert!(matches!(args[1].as_str(), "one-shot" | "core"));
        let h: Hit = serde_json::from_slice(&fs::read(&args[2]).unwrap()).unwrap();
        assert!(h.check(args[1] == "core"));
        println!(
            "PASS {} {:?} + 14 = {}",
            args[1],
            h.steps.each_ref().map(Vec::len),
            h.cost()
        );
        return;
    }
    assert!(
        args.len() >= 3 && matches!(args[0].as_str(), "one-shot" | "core"),
        "see --help"
    );
    let is_core = args[0] == "core";
    let target: usize = args[1].parse().unwrap();
    assert!((50..=55).contains(&target));
    let dir = Path::new(&args[2]);
    let mut threads = std::thread::available_parallelism().unwrap().get();
    let (mut seed, mut limit, mut seconds) = (1u64, u64::MAX, u64::MAX);
    let mut max_stale_gens = DEFAULT_MAX_STALE_GENS;
    let mut start_stage = CoreStage::F2Flips;
    for pair in args[3..].chunks(2) {
        assert_eq!(pair.len(), 2, "missing option value");
        let n: u64 = pair[1].parse().unwrap();
        match pair[0].as_str() {
            "--threads" => {
                assert!((1..=1024).contains(&n));
                threads = n as usize;
            }
            "--seed" => seed = n,
            "--walks" => limit = n,
            "--seconds" => seconds = n,
            "--max-stale-gens" => {
                assert!(n >= 1);
                max_stale_gens = n;
            }
            "--start-stage" => {
                assert!(n <= 3);
                start_stage = CoreStage::from_id(n as u8);
            }
            _ => panic!("unknown option"),
        }
    }
    rayon::ThreadPoolBuilder::new()
        .num_threads(threads)
        .build_global()
        .unwrap();
    let seeds = starts(is_core);
    let extra_seeds = if is_core {
        extra_f2_seeds()
    } else {
        Vec::new()
    };
    fs::create_dir_all(dir).unwrap();
    let lock = fs::File::open(dir).unwrap();
    lock.try_lock().expect("another writer");
    let path = dir.join("checkpoint.json");
    let (mut st, mut dedup, mut pending) = if path.try_exists().unwrap() {
        let s: State = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
        assert!(
            s.version == CHECKPOINT_VERSION
                && s.mode == args[0]
                && s.target == target
                && s.seed == seed,
            "incompatible checkpoint (expected version {CHECKPOINT_VERSION})"
        );
        assert!(s.best.as_ref().is_none_or(|h| h.check(is_core)));
        let d = DedupSet::load(dir, "dedup.bin");
        assert_eq!(d.len(), s.dedup_committed_len, "dedup checkpoint mismatch");
        let p = PendingHashes::load(dir, "pending.bin");
        (s, d, p)
    } else {
        assert!(
            fs::read_dir(dir).unwrap().next().is_none(),
            "expected empty run directory"
        );
        let d = DedupSet::new(MAX_DEDUP);
        let p = PendingHashes::new();
        let s = State {
            version: CHECKPOINT_VERSION,
            mode: args[0].clone(),
            target,
            seed,
            walks: 0,
            stats: Stats::default(),
            best: None,
            best_walk: None,
            dedup_cap: MAX_DEDUP,
            dedup_committed_len: 0,
            core_stage: start_stage,
            stale_gens: 0,
            prev_global_unique: 0,
            new_unique_last_gen: 0,
            exhausted: false,
            core_elites: ElitePool::default(),
            core_pending_elites: Vec::new(),
            core_z_elites: ElitePool::default(),
            core_pending_z_elites: Vec::new(),
            one_shot_elites: ElitePool::default(),
            one_shot_pending_elites: Vec::new(),
        };
        persist_all(dir, &s, &d, &p);
        (s, d, p)
    };
    let base = baseline(&seeds, is_core);
    assert!(base.check(is_core));
    save_json(dir, "baseline.json", &base);
    println!(
        "{} baseline {} target {} threads {} walk_steps {} dedup_cap {} stage {}({}) max_stale_gens {} extra_seeds {}",
        st.mode,
        base.cost(),
        target,
        threads,
        WALK_STEPS,
        st.dedup_cap,
        st.core_stage.id(),
        st.core_stage.as_str(),
        max_stale_gens,
        extra_seeds.len()
    );
    let title = format!("Rank 23 {} <= {} seed {}", st.mode, target, seed);
    let run = telemetry::Run::with_definition(
        &include_str!("definition.json").replace("SEARCH_TITLE", &title),
    );
    let start = Instant::now();
    let mut last = start;
    let mut previous = st.walks;
    let mut checkpoint = start;
    let mut first = true;
    loop {
        let met = st.best.as_ref().is_some_and(|h| h.cost() <= target);
        let done = met
            || st.exhausted
            || st.walks >= limit
            || start.elapsed().as_secs() >= seconds
            || dir.join("STOP").exists();
        if done {
            st.dedup_committed_len = dedup.len();
            persist_all(dir, &st, &dedup, &pending);
        }
        if first || done || last.elapsed().as_secs() >= 30 {
            let dt = last.elapsed().as_secs_f64();
            let a = &st.stats;
            let best_metric = if is_core {
                a.best_z_d.or(a.best_f2_d)
            } else {
                a.best_floor
            };
            let elites_count = if is_core {
                st.core_elites.len() + st.core_z_elites.len()
            } else {
                st.one_shot_elites.len()
            };
            let row = json!({
                "walks": st.walks,
                "rate": (st.walks - previous) as f64 / dt.max(0.001),
                "proposed": a.proposed,
                "accepted": a.accepted,
                "duplicates": a.duplicates,
                "global_unique": a.global_unique,
                "global_duplicates": a.global_duplicates,
                "new_unique_last_gen": st.new_unique_last_gen,
                "stale_gens": st.stale_gens,
                "core_stage": st.core_stage.id(),
                "stage_transitions": a.stage_transitions,
                "screened": a.screened,
                "evaluated": a.evaluated,
                "solved": a.solved,
                "lifted_ok": a.lifted_ok,
                "lifted_fail": a.lifted_fail,
                "lifted_models": a.lifted_models,
                "plus_attempts": a.plus_attempts,
                "plus_reduced": a.plus_reduced,
                "plus_escaped": a.plus_escaped,
                "z_nonbin_evals": a.z_nonbin_evals,
                "shear_proposed": a.shear_proposed,
                "shear_accepted": a.shear_accepted,
                "elites": elites_count,
                "best_metric": best_metric,
                "best_f2_d": a.best_f2_d,
                "best_z_d": a.best_z_d,
                "best_floor": a.best_floor,
                "best": st.best.as_ref().map(Hit::cost),
                "target": target
            });
            let hist: Vec<_> = a
                .hist
                .iter()
                .enumerate()
                .map(|(i, n)| json!({"cost": i + 50, "count": n}))
                .collect();
            println!("{row} stage={} met={met} exhausted={}", st.core_stage.as_str(), st.exhausted);
            run.emit(
                if done { "completed" } else { "running" },
                json!({"progress": [row], "hist": hist}),
            );
            first = false;
            last = Instant::now();
            previous = st.walks;
            if done {
                break;
            }
        }
        // Align generation boundaries strictly to multiples of BATCH_SIZE so
        // restarting at any walk count with any thread count matches an uninterrupted run.
        let gen_end = ((st.walks / BATCH_SIZE) + 1) * BATCH_SIZE;
        let end = limit.min(gen_end);
        let old_best = st.best_walk;
        let cap = st
            .best
            .as_ref()
            .map_or(target, |h| target.min(h.cost().saturating_sub(1)));
        let active_stage = st.core_stage;

        if is_core {
            let batch: Vec<_> = (st.walks..end)
                .into_par_iter()
                .map(|id| {
                    walk_core_staged(
                        active_stage,
                        id,
                        seed,
                        &seeds,
                        &extra_seeds,
                        &st.core_elites,
                        &st.core_z_elites,
                        &dedup,
                        cap,
                    )
                })
                .collect();
            for out in batch {
                st.stats.merge_local(&out.stats);
                for h in out.new_hashes {
                    merge_hash(h, &dedup, &mut pending, &mut st.stats);
                }
                st.core_pending_elites.extend(out.f2_elites);
                st.core_pending_z_elites.extend(out.z_elites);
                if let Some(h) = out.best
                    && st.best.as_ref().is_none_or(|old| h.cost() < old.cost())
                {
                    println!("walk {} improved to {}", st.walks, h.cost());
                    save_json(dir, &format!("cost-{}.json", h.cost()), &h);
                    st.best = Some(h);
                    st.best_walk = Some(st.walks);
                }
                st.walks += 1;
                if st.walks.is_multiple_of(BATCH_SIZE) {
                    for h in pending.list.drain(..) {
                        dedup.insert(h);
                    }
                    pending.set.clear();
                    for e in st.core_pending_elites.drain(..) {
                        st.core_elites.insert(e);
                    }
                    for e in st.core_pending_z_elites.drain(..) {
                        st.core_z_elites.insert(e);
                    }
                    st.dedup_committed_len = dedup.len();
                    on_generation_end(
                        true,
                        dedup.len(),
                        max_stale_gens,
                        &mut st,
                    );
                }
                if st.best.as_ref().is_some_and(|h| h.cost() <= target) || st.exhausted {
                    break;
                }
            }
        } else {
            let batch: Vec<_> = (st.walks..end)
                .into_par_iter()
                .map(|id| walk_one_shot(id, seed, &seeds, &st.one_shot_elites, &dedup, cap))
                .collect();
            for out in batch {
                st.stats.merge_local(&out.stats);
                for h in out.new_hashes {
                    merge_hash(h, &dedup, &mut pending, &mut st.stats);
                }
                st.one_shot_pending_elites.extend(out.elites);
                if let Some(h) = out.best
                    && st.best.as_ref().is_none_or(|old| h.cost() < old.cost())
                {
                    println!("walk {} improved to {}", st.walks, h.cost());
                    save_json(dir, &format!("cost-{}.json", h.cost()), &h);
                    st.best = Some(h);
                    st.best_walk = Some(st.walks);
                }
                st.walks += 1;
                if st.walks.is_multiple_of(BATCH_SIZE) {
                    for h in pending.list.drain(..) {
                        dedup.insert(h);
                    }
                    pending.set.clear();
                    for e in st.one_shot_pending_elites.drain(..) {
                        st.one_shot_elites.insert(e);
                    }
                    st.dedup_committed_len = dedup.len();
                    on_generation_end(
                        false,
                        dedup.len(),
                        max_stale_gens,
                        &mut st,
                    );
                }
                if st.best.as_ref().is_some_and(|h| h.cost() <= target) {
                    break;
                }
            }
        }

        if checkpoint.elapsed().as_secs() >= 10 || old_best != st.best_walk || st.exhausted {
            st.dedup_committed_len = dedup.len();
            persist_all(dir, &st, &dedup, &pending);
            checkpoint = Instant::now();
        }
    }
}

fn on_generation_end(is_core: bool, dedup_len: usize, max_stale_gens: u64, st: &mut State) {
    let delta = st.stats.global_unique.saturating_sub(st.prev_global_unique);
    st.new_unique_last_gen = delta;
    st.prev_global_unique = st.stats.global_unique;
    if delta == 0 {
        st.stale_gens += 1;
    } else {
        st.stale_gens = 0;
    }
    if is_core && dedup_len < st.dedup_cap && st.stale_gens >= max_stale_gens {
        if let Some(next_stage) = st.core_stage.next() {
            println!(
                "STAGNATION detected at walk {} (stage {}({}) -> {}({}), stale_gens={}, dedup={}/{}, global_unique={})",
                st.walks,
                st.core_stage.id(),
                st.core_stage.as_str(),
                next_stage.id(),
                next_stage.as_str(),
                st.stale_gens,
                dedup_len,
                st.dedup_cap,
                st.stats.global_unique
            );
            st.core_stage = next_stage;
            st.stale_gens = 0;
            st.stats.stage_transitions += 1;
        } else {
            println!(
                "EXHAUSTED all core escalation stages at walk {} (final stage {}({}), stale_gens={}, dedup={}/{}, global_unique={})",
                st.walks,
                st.core_stage.id(),
                st.core_stage.as_str(),
                st.stale_gens,
                dedup_len,
                st.dedup_cap,
                st.stats.global_unique
            );
            st.exhausted = true;
        }
    }
}
