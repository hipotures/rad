//! `fmm` command line.
//!
//!   fmm verify FILE...                      check F2 schemes (artifact text format)
//!   fmm naive MxNxP [OUT]                   write the standard algorithm
//!   fmm walk  --start FILE|MxNxP [options]  multi-threaded CPU flip-graph search
//!   fmm bench --format MxNxP [options]      flips/s of the CPU walker on the naive scheme
//!   fmm gpu   --start FILE|MxNxP [options]  CUDA warp-per-walk search (feature `gpu`)
//!
//! walk/bench options: --threads N (default 4) --seconds S --target R --probes K
//!   --plateau L --slack S --seed X --out DIR (walk/gpu: improvements are written there)
//! gpu options: --walks W (default 4096) --plus-denom N (0 = off) --launch-steps N (steps per
//!   walk per kernel launch, default 200000); --plateau 0 disables plateau-triggered plus;
//!   --ring F2|ZT (naive start in that ring; a start file carries its own field=);
//!   --flags F: bit 0 full settle after every move (default 1), bit 1 group reductions;
//!   --pool-delta D (0 = off): every --pool-every launches, walks whose best rank exceeds the
//!   global best by more than D restart from the best scheme of a random walk at the global best.

use fmm::scheme::{Format, Ring, Scheme, Term};
use fmm::walk::{WalkParams, WalkStats, Walker};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Instant;

fn die(msg: impl AsRef<str>) -> ! {
    eprintln!("error: {}", msg.as_ref());
    std::process::exit(2)
}

struct Opts {
    threads: usize,
    seconds: f64,
    target: usize,
    params: WalkParams,
    seed: u64,
    out: Option<std::path::PathBuf>,
    start: Option<String>,
    format: Option<Format>,
    chunk: u64,
    walks: u32,
    plus_denom: u32,
    launch_steps: u64,
    flags: u32,
    pool_delta: usize,
    pool_every: u64,
    ring: Ring,
}

fn parse_opts(args: &[String]) -> Opts {
    let mut o = Opts {
        threads: 4,
        seconds: 10.0,
        target: 0,
        params: WalkParams::default(),
        seed: 1,
        out: None,
        start: None,
        format: None,
        chunk: 20_000,
        walks: 4096,
        plus_denom: 0,
        launch_steps: 200_000,
        flags: 1,
        pool_delta: 0,
        pool_every: 1,
        ring: Ring::F2,
    };
    let mut it = args.iter();
    while let Some(a) = it.next() {
        let mut val = || it.next().unwrap_or_else(|| die(format!("{a} needs a value"))).clone();
        let num = |s: String| -> u64 {
            let s = s.replace('_', "");
            if let Some(h) = s.strip_prefix("0x") { u64::from_str_radix(h, 16) } else { s.parse() }
                .unwrap_or_else(|e| die(format!("{a}: {e}")))
        };
        match a.as_str() {
            "--threads" => o.threads = num(val()) as usize,
            "--seconds" => o.seconds = val().parse().unwrap_or_else(|e| die(format!("--seconds: {e}"))),
            "--target" => o.target = num(val()) as usize,
            "--probes" => o.params.probes = num(val()) as u32,
            "--plateau" => o.params.plateau = num(val()),
            "--slack" => o.params.slack = num(val()) as usize,
            "--seed" => o.seed = num(val()),
            "--chunk" => o.chunk = num(val()),
            "--walks" => o.walks = num(val()) as u32,
            "--plus-denom" => o.plus_denom = num(val()) as u32,
            "--launch-steps" => o.launch_steps = num(val()),
            "--flags" => o.flags = num(val()) as u32,
            "--pool-delta" => o.pool_delta = num(val()) as usize,
            "--pool-every" => o.pool_every = num(val()),
            "--ring" => o.ring = Ring::parse(&val()).unwrap_or_else(|e| die(e)),
            "--out" => o.out = Some(val().into()),
            "--start" => o.start = Some(val()),
            "--format" => o.format = Some(Format::parse(&val()).unwrap_or_else(|e| die(e))),
            _ => die(format!("unknown option {a}")),
        }
    }
    o
}

fn load_start(spec: &str, ring: Ring) -> Scheme {
    if let Ok(f) = Format::parse(spec) {
        return Scheme::naive_in(f, ring);
    }
    let text = std::fs::read_to_string(spec).unwrap_or_else(|e| die(format!("{spec}: {e}")));
    let s = Scheme::parse(&text).unwrap_or_else(|e| die(format!("{spec}: {e}")));
    s.verify().unwrap_or_else(|e| die(format!("{spec}: start scheme invalid: {e}")));
    s
}

/// Shared search: `threads` independent walkers from `start`, until `seconds` or `target`.
fn search(start: &Scheme, o: &Opts, record: bool) -> (usize, WalkStats, f64) {
    let fmt = start.fmt;
    let global_best = Arc::new(AtomicUsize::new(start.rank()));
    let best_scheme: Arc<Mutex<Vec<Term>>> = Arc::new(Mutex::new(start.terms.clone()));
    let stop = Arc::new(AtomicBool::new(false));
    let t0 = Instant::now();
    let mut handles = Vec::new();
    for th in 0..o.threads {
        let (start, gb, bs, stop) = (start.clone(), global_best.clone(), best_scheme.clone(), stop.clone());
        let (params, target, chunk, seconds) = (o.params, o.target, o.chunk, o.seconds);
        let seed = o.seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ (th as u64 + 1);
        let out = o.out.clone();
        handles.push(std::thread::spawn(move || {
            let mut w = Walker::new(&start, seed);
            let mut best = w.terms.clone();
            while !stop.load(Ordering::Relaxed) {
                w.run(chunk, &params, &mut best, target, |terms| {
                    if !record {
                        return;
                    }
                    let r = terms.len();
                    if gb.fetch_min(r, Ordering::AcqRel) > r {
                        let s = Scheme { fmt, ring: start.ring, terms: terms.to_vec() };
                        if let Err(e) = s.verify() {
                            eprintln!("BUG: walker produced invalid scheme: {e}");
                            std::process::exit(3);
                        }
                        let el = t0.elapsed().as_secs_f64();
                        eprintln!("[{el:9.3}s] thread {th}: rank {r}");
                        *bs.lock().unwrap() = terms.to_vec();
                        if let Some(dir) = &out {
                            let name = format!("{fmt}_r{r}_{:016x}", s.fingerprint());
                            let src = format!("fmm walk seed={seed:#x} thread={th} t={el:.3}s");
                            let _ = std::fs::write(dir.join(format!("{name}.scheme.txt")), s.to_text(&name, &src));
                        }
                    }
                });
                if w.rank() <= target || best.len() <= target {
                    stop.store(true, Ordering::Relaxed);
                }
                if t0.elapsed().as_secs_f64() >= seconds {
                    stop.store(true, Ordering::Relaxed);
                }
            }
            w.stats
        }));
    }
    let mut total = WalkStats::default();
    for h in handles {
        let s = h.join().unwrap();
        total.flips += s.flips;
        total.probe_misses += s.probe_misses;
        total.reductions += s.reductions;
        total.plus += s.plus;
        total.resets += s.resets;
    }
    (global_best.load(Ordering::Acquire), total, t0.elapsed().as_secs_f64())
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let cmd = args.get(1).map(String::as_str).unwrap_or("");
    match cmd {
        "verify" => {
            let mut bad = 0;
            for f in &args[2..] {
                let text = std::fs::read_to_string(f).unwrap_or_else(|e| die(format!("{f}: {e}")));
                match Scheme::parse(&text).and_then(|s| s.verify().map(|_| s)) {
                    Ok(s) => println!("OK   {f}: rank {} {} over F2", s.rank(), s.fmt),
                    Err(e) => {
                        println!("FAIL {f}: {e}");
                        bad += 1;
                    }
                }
            }
            std::process::exit(if bad > 0 { 1 } else { 0 });
        }
        "naive" => {
            let f = Format::parse(args.get(2).unwrap_or_else(|| die("naive MxNxP [OUT]"))).unwrap_or_else(|e| die(e));
            let s = Scheme::naive(f);
            let text = s.to_text(&format!("naive_{f}"), "standard algorithm");
            match args.get(3) {
                Some(p) => std::fs::write(p, text).unwrap_or_else(|e| die(e.to_string())),
                None => print!("{text}"),
            }
        }
        "walk" | "bench" => {
            let o = parse_opts(&args[2..]);
            let start = match (&o.start, o.format) {
                (Some(s), _) => load_start(s, o.ring),
                (None, Some(f)) => Scheme::naive_in(f, o.ring),
                _ => die("need --start FILE|MxNxP or --format MxNxP"),
            };
            if start.ring != Ring::F2 {
                die("the CPU walker supports F2 only (use `fmm gpu --ring zt`)");
            }
            if let Some(d) = &o.out {
                std::fs::create_dir_all(d).unwrap_or_else(|e| die(e.to_string()));
            }
            let record = cmd == "walk";
            eprintln!(
                "{cmd}: format {} start rank {} threads {} target {} probes {} plateau {} slack {} seed {:#x}",
                start.fmt, start.rank(), o.threads, o.target, o.params.probes, o.params.plateau, o.params.slack, o.seed
            );
            let (best, st, el) = search(&start, &o, record);
            let fps = st.flips as f64 / el;
            println!(
                "{{\"cmd\":\"{cmd}\",\"format\":\"{}\",\"start_rank\":{},\"best_rank\":{},\"threads\":{},\"seconds\":{:.3},\
\"flips\":{},\"flips_per_s\":{:.0},\"flips_per_s_per_thread\":{:.0},\"probe_misses\":{},\"reductions\":{},\"plus\":{},\"resets\":{}}}",
                start.fmt, start.rank(), best, o.threads, el, st.flips, fps, fps / o.threads as f64,
                st.probe_misses, st.reductions, st.plus, st.resets
            );
        }
        #[cfg(feature = "gpu")]
        "gpu" => gpu_main(&args[2..]),
        _ => die("usage: fmm verify|naive|walk|bench|gpu ... (see source header)"),
    }
}

#[cfg(feature = "gpu")]
fn gpu_main(args: &[String]) {
    use fmm::gpu::{GpuParams, GpuSearch};
    let o = parse_opts(args);
    let start = match (&o.start, o.format) {
        (Some(s), _) => load_start(s, o.ring),
        (None, Some(f)) => Scheme::naive_in(f, o.ring),
        _ => die("need --start FILE|MxNxP or --format MxNxP"),
    };
    if let Some(d) = &o.out {
        std::fs::create_dir_all(d).unwrap_or_else(|e| die(e.to_string()));
    }
    let p = GpuParams {
        walks: o.walks,
        wide: 0,
        probes: o.params.probes,
        slack: o.params.slack as u32,
        target: o.target as u32,
        plus_denom: o.plus_denom,
        flags: o.flags,
        ring: 0,
        plateau: o.params.plateau,
        seed: o.seed,
    };
    let mut g = GpuSearch::new(&start, p).unwrap_or_else(|e| die(format!("gpu init: {e}")));
    eprintln!(
        "gpu: ring {} format {} start rank {} walks {} slots {} probes {} plateau {} plus-denom {} slack {} flags {} target {} seed {:#x}",
        start.ring.name(), start.fmt, start.rank(), o.walks, g.slots, p.probes, p.plateau, p.plus_denom, p.slack, p.flags, p.target, p.seed
    );
    let t0 = Instant::now();
    let mut best = start.rank();
    let mut kernel_ms = 0f64;
    let mut last: fmm::gpu::GpuCounters;
    let mut launches = 0u64;
    let mut time_to_target = None;
    let mut pool_rng = fmm::rng::Rng::new(o.seed ^ 0x9001);
    let mut pool_copies = 0u64;
    loop {
        let r = g.step(o.launch_steps).unwrap_or_else(|e| die(format!("gpu step: {e}")));
        launches += 1;
        if o.pool_delta > 0 && launches % o.pool_every == 0 {
            let br = g.best_ranks().unwrap_or_else(|e| die(e));
            let gmin = *br.iter().min().unwrap();
            let elites: Vec<i32> = (0..br.len() as i32).filter(|&w| br[w as usize] == gmin).collect();
            let pairs: Vec<(i32, i32)> = (0..br.len() as i32)
                .filter(|&w| br[w as usize] as usize > gmin as usize + o.pool_delta)
                .map(|w| (w, elites[pool_rng.below(elites.len())]))
                .collect();
            pool_copies += pairs.len() as u64;
            g.copy_walks(&pairs).unwrap_or_else(|e| die(e));
        }
        kernel_ms += r.kernel_ms as f64;
        last = r.counters;
        if r.best_rank < best {
            let s = g.best_scheme(r.best_walk).unwrap_or_else(|e| die(e));
            if s.rank() != r.best_rank {
                die(format!("BUG: walk {} reports rank {} but holds {} terms", r.best_walk, r.best_rank, s.rank()));
            }
            if let Err(e) = s.verify() {
                die(format!("BUG: GPU produced an invalid scheme (walk {}): {e}", r.best_walk));
            }
            best = r.best_rank;
            let el = t0.elapsed().as_secs_f64();
            eprintln!("[{el:9.3}s] walk {}: rank {best} (verified)", r.best_walk);
            if let Some(dir) = &o.out {
                let name = format!("{}_r{best}_{:016x}", s.fmt, s.fingerprint());
                let src = format!("fmm gpu seed={:#x} walk={} t={el:.3}s", o.seed, r.best_walk);
                std::fs::write(dir.join(format!("{name}.scheme.txt")), s.to_text(&name, &src))
                    .unwrap_or_else(|e| die(e.to_string()));
            }
            if best <= o.target {
                time_to_target = Some(el);
                break;
            }
        }
        if t0.elapsed().as_secs_f64() >= o.seconds {
            break;
        }
    }
    let el = t0.elapsed().as_secs_f64();
    let c = last;
    let ks = kernel_ms / 1e3;
    println!(
        "{{\"cmd\":\"gpu\",\"ring\":\"{}\",\"format\":\"{}\",\"start_rank\":{},\"best_rank\":{},\"target\":{},\"time_to_target_s\":{},\"seconds\":{:.3},\
\"kernel_seconds\":{:.3},\"launches\":{},\"walks\":{},\"slots\":{},\"probes\":{},\"plateau\":{},\"plus_denom\":{},\"slack\":{},\"flags\":{},\"pool_delta\":{},\"pool_every\":{},\"pool_copies\":{},\"seed\":{},\
\"flips\":{},\"misses\":{},\"plus\":{},\"resets\":{},\"reductions\":{},\"groups\":{},\"flips_per_s\":{:.0},\"steps_per_s\":{:.0}}}",
        start.ring.name(), start.fmt, start.rank(), best, o.target,
        time_to_target.map_or("null".to_string(), |t| format!("{t:.3}")),
        el, ks, launches, o.walks, g.slots, p.probes, p.plateau, p.plus_denom, p.slack, p.flags, o.pool_delta, o.pool_every, pool_copies, o.seed,
        c.flips, c.misses, c.plus, c.resets, c.reductions, c.groups,
        c.flips as f64 / ks, (c.flips + c.misses) as f64 / ks
    );
}
