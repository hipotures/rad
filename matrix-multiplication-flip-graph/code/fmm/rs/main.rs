//! `fmm` command line.
//!
//!   fmm verify FILE...                      check F2 schemes (artifact text format)
//!   fmm naive MxNxP [OUT]                   write the standard algorithm
//!   fmm walk  --start FILE|MxNxP [options]  multi-threaded CPU flip-graph search
//!   fmm bench --format MxNxP [options]      flips/s of the CPU walker on the naive scheme
//!
//! walk/bench options: --threads N (default 4) --seconds S --target R --probes K
//!   --plateau L --slack S --seed X --out DIR (walk: improvements are written there) --nice

use fmm::scheme::{Format, Scheme, Term};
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
            "--out" => o.out = Some(val().into()),
            "--start" => o.start = Some(val()),
            "--format" => o.format = Some(Format::parse(&val()).unwrap_or_else(|e| die(e))),
            _ => die(format!("unknown option {a}")),
        }
    }
    o
}

fn load_start(spec: &str) -> Scheme {
    if let Ok(f) = Format::parse(spec) {
        return Scheme::naive(f);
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
                        let s = Scheme { fmt, terms: terms.to_vec() };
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
                (Some(s), _) => load_start(s),
                (None, Some(f)) => Scheme::naive(f),
                _ => die("need --start FILE|MxNxP or --format MxNxP"),
            };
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
        _ => die("usage: fmm verify|naive|walk|bench ... (see source header)"),
    }
}
