mod engine;
use engine::*;
#[allow(dead_code)]
#[path = "../../i12w219c23fg-ring51/code/ring51/lift.rs"]
mod lift;
mod telemetry;
use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::{env, fs, io::Write, path::Path, time::Instant};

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
}
fn save(dir: &Path, name: &str, v: &impl Serialize) {
    let tmp = dir.join("writing.tmp");
    let mut f = fs::File::create(&tmp).unwrap();
    writeln!(f, "{}", serde_json::to_string(v).unwrap()).unwrap();
    f.sync_all().unwrap();
    fs::rename(tmp, dir.join(name)).unwrap();
    fs::File::open(dir).unwrap().sync_all().unwrap()
}
fn main() {
    let args: Vec<_> = env::args().skip(1).collect();
    if args.is_empty() || args[0] == "--help" {
        println!(
            "frontier one-shot|core TARGET DIR [--threads N] [--seed N] [--walks N] [--seconds N]\nfrontier verify one-shot|core FILE\nTARGET 50..55 inclusive. Resume by repeating the command. Walk limit is cumulative, seconds per invocation. Default runs to first qualifying non-seed circuit."
        );
        return;
    }
    if args[0] == "verify" {
        assert_eq!(args.len(), 3);
        assert!(matches!(args[1].as_str(), "one-shot" | "core"));
        let h: Hit = serde_json::from_slice(&fs::read(&args[2]).unwrap()).unwrap();
        assert!(h.check(&starts(args[1] == "core")));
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
    let target = args[1].parse().unwrap();
    assert!((50..=55).contains(&target));
    let dir = Path::new(&args[2]);
    let mut threads = std::thread::available_parallelism().unwrap().get();
    let (mut seed, mut limit, mut seconds) = (1u64, u64::MAX, u64::MAX);
    for pair in args[3..].chunks(2) {
        assert_eq!(pair.len(), 2, "missing option value");
        let n: u64 = pair[1].parse().unwrap();
        match pair[0].as_str() {
            "--threads" => {
                assert!((1..=1024).contains(&n));
                threads = n as usize
            }
            "--seed" => seed = n,
            "--walks" => limit = n,
            "--seconds" => seconds = n,
            _ => panic!("unknown option"),
        }
    }
    rayon::ThreadPoolBuilder::new()
        .num_threads(threads)
        .build_global()
        .unwrap();
    let seeds = starts(args[0] == "core");
    fs::create_dir_all(dir).unwrap();
    let lock = fs::File::open(dir).unwrap();
    lock.try_lock().expect("another writer");
    let path = dir.join("checkpoint.json");
    let mut st = if path.try_exists().unwrap() {
        let s: State = serde_json::from_slice(&fs::read(path).unwrap()).unwrap();
        assert!(
            s.version == 1 && s.mode == args[0] && s.target == target && s.seed == seed,
            "incompatible checkpoint"
        );
        assert!(s.best.as_ref().is_none_or(|h| h.check(&seeds)));
        s
    } else {
        assert!(
            fs::read_dir(dir).unwrap().next().is_none(),
            "expected empty run directory"
        );
        let s = State {
            version: 1,
            mode: args[0].clone(),
            target,
            seed,
            walks: 0,
            stats: Stats::default(),
            best: None,
            best_walk: None,
        };
        save(dir, "checkpoint.json", &s);
        s
    };
    let base = baseline(&seeds);
    assert!(base.check(&seeds));
    save(dir, "baseline.json", &base);
    println!(
        "{} baseline {} target {} threads {}",
        st.mode,
        base.cost(),
        target,
        threads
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
            || st.walks >= limit
            || start.elapsed().as_secs() >= seconds
            || dir.join("STOP").exists();
        if done {
            save(dir, "checkpoint.json", &st);
        }
        if first || done || last.elapsed().as_secs() >= 30 {
            let dt = last.elapsed().as_secs_f64();
            let a = &st.stats;
            let row = json!({"walks":st.walks,"rate":(st.walks-previous) as f64/dt.max(0.001),"proposed":a.proposed,"accepted":a.accepted,"duplicates":a.duplicates,"screened":a.screened,"evaluated":a.evaluated,"solved":a.solved,"best":st.best.as_ref().map(Hit::cost),"target":target});
            let hist: Vec<_> = a
                .hist
                .iter()
                .enumerate()
                .map(|(i, n)| json!({"cost":i+50,"count":n}))
                .collect();
            println!("{row} met={met}");
            run.emit(
                if done { "completed" } else { "running" },
                json!({"progress":[row],"hist":hist}),
            );
            first = false;
            last = Instant::now();
            previous = st.walks;
            if done {
                break;
            }
        }
        let end = limit.min(st.walks.saturating_add(32));
        let old_best = st.best_walk;
        let batch: Vec<_> = (st.walks..end)
            .into_par_iter()
            .map(|id| walk(id, seed, &seeds))
            .collect();
        for (a, hit) in batch {
            let s = &mut st.stats;
            s.proposed += a.proposed;
            s.accepted += a.accepted;
            s.duplicates += a.duplicates;
            s.evaluated += a.evaluated;
            s.screened += a.screened;
            s.solved += a.solved;
            for (x, y) in s.hist.iter_mut().zip(a.hist) {
                *x += y
            }
            if let Some(h) = hit
                && st.best.as_ref().is_none_or(|old| h.cost() < old.cost())
            {
                println!("walk {} improved to {}", st.walks, h.cost());
                save(dir, &format!("cost-{}.json", h.cost()), &h);
                st.best = Some(h);
                st.best_walk = Some(st.walks);
            }
            st.walks += 1;
            if st.best.as_ref().is_some_and(|h| h.cost() <= target) {
                break;
            }
        }
        if checkpoint.elapsed().as_secs() >= 10 || old_best != st.best_walk {
            save(dir, "checkpoint.json", &st);
            checkpoint = Instant::now();
        }
    }
}
