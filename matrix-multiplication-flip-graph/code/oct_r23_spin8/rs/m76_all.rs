//! Wave 08 representative recovery and 512-bit follow-up.
use crate::{
    build_all_catalog, census, m76,
    oct::{Ansatz, OctTables},
};
use std::fmt::Write as _;
use std::fs;

const WORK: &str = "work/oct-4090/m76-all41";
#[cfg(feature = "gpu")]
const CENSUS: &str =
    "runs/20261216-octonion-m76-census-border/results/census_r24_wave08_deep_r24.json";
#[cfg(feature = "gpu")]
const RAW: &str = "work/oct-4090/oct-geometry-campaign/census_hits_wave08_deep_r24.jsonl";
const NAMES: [&str; 2] = ["V4_N1_S123_R24_6xfree_o4", "V4_N1_P2_R24_6xfree_o4"];

fn field<'a>(line: &'a str, key: &str) -> &'a str {
    let value = line
        .split_once(&format!("\"{key}\":"))
        .unwrap()
        .1
        .trim_start();
    if let Some(value) = value.strip_prefix('"') {
        return value.split_once('"').unwrap().0;
    }
    value.split([',', '}']).next().unwrap()
}

fn coordinates(line: &str) -> Vec<f64> {
    line.split_once("\"x\":[")
        .unwrap()
        .1
        .split_once(']')
        .unwrap()
        .0
        .split(',')
        .map(|s| s.trim().parse().unwrap())
        .collect()
}

fn number(line: &str, key: &str) -> f64 {
    field(line, key).parse().unwrap()
}

struct Representative {
    id: String,
    group: usize,
    min_tn: f64,
    census_fp: [f64; 3],
    x: Vec<f64>,
    source: String,
    err: f64,
}

#[cfg(feature = "gpu")]
fn consider(rep: &mut Representative, ans: &Ansatz, x: &[f64], err: f64, source: String) {
    if rep.id == "M_76a" || rep.id == "M_76b" || err >= rep.err {
        return;
    }
    let fp = census::compute_fingerprint_f64(&ans.eval_factors(x));
    let values = [fp.lambda_sq[0], *fp.lambda_sq.last().unwrap(), fp.tr_gu2];
    if values
        .iter()
        .zip(rep.census_fp)
        .all(|(a, b)| (a - b).abs() < 1e-5)
    {
        rep.x = x.to_vec();
        rep.source = source;
        rep.err = err;
    }
}

#[cfg(feature = "gpu")]
pub fn harvest(oct: &OctTables, replay: bool) {
    let (_, _, _, catalog) = build_all_catalog(oct);
    let ans = NAMES.map(|name| catalog.iter().find(|a| a.name == name).unwrap());
    let mut reps: Vec<_> = fs::read_to_string(CENSUS)
        .unwrap()
        .lines()
        .filter(|line| line.contains("\"kern\":76") && line.contains("\"moduli\":0"))
        .map(|line| {
            let id = field(line, "id").to_string();
            let mut group = NAMES
                .iter()
                .position(|&n| n == field(line, "sample_ansatz"))
                .unwrap();
            let mut source = String::new();
            let mut x = Vec::new();
            if id == "M_76a" || id == "M_76b" {
                group = usize::from(id == "M_76b");
                source = format!(
                    "runs/20261216-octonion-r23-spin8-sweep/results/{}_hit.json",
                    NAMES[group]
                );
                x = m76::load_hit_x_from_json(&source);
            }
            Representative {
                id,
                group,
                x,
                source,
                err: f64::INFINITY,
                min_tn: number(line, "min_max_tn"),
                census_fp: ["lam_min", "lam_max", "tr_gu2"].map(|key| number(line, key)),
            }
        })
        .collect();
    assert_eq!(reps.len(), 41);
    if let Ok(raw) = fs::read_to_string(RAW) {
        for (index, line) in raw.lines().enumerate() {
            if field(line, "kern") != "76" || field(line, "moduli") != "0" {
                continue;
            }
            let Some(group) = NAMES.iter().position(|&n| n == field(line, "ansatz")) else {
                continue;
            };
            let x = coordinates(line);
            for rep in reps.iter_mut().filter(|r| r.group == group) {
                consider(
                    rep,
                    ans[group],
                    &x,
                    number(line, "res_linf"),
                    format!("{RAW}:{}", index + 1),
                );
            }
        }
    }
    for group in 0..2 {
        let missing = reps
            .iter()
            .filter(|r| r.group == group && r.x.is_empty())
            .count();
        eprintln!(
            "{}: {missing} missing from local census cache",
            NAMES[group]
        );
        if !replay && missing == 0 {
            continue;
        }
        for chunk in 0..16 {
            let seed = 450000 + group as u64 * 1000000 + chunk * 10000;
            let scale = if chunk % 2 == 0 { 0.7 } else { 1.05 };
            let (survivors, _) = crate::run_gpu_batch_survivors(
                ans[group], 4096, 320, 384, 700, 15.0, 1e-5, scale, seed,
            );
            let (hits, _, _) = census::analyze_candidates_parallel(ans[group], oct, &survivors);
            for (index, hit) in hits
                .iter()
                .enumerate()
                .filter(|(_, h)| h.kern == 76 && h.moduli == 0)
            {
                for rep in reps.iter_mut().filter(|r| r.group == group) {
                    consider(
                        rep,
                        ans[group],
                        &hit.x,
                        hit.res_linf,
                        format!("wave08 seed {seed}, hit {index}"),
                    );
                }
            }
            let missing = reps
                .iter()
                .filter(|r| r.group == group && r.x.is_empty())
                .count();
            eprintln!("{} seed {seed}: {missing} missing", NAMES[group]);
            if missing == 0 && !replay {
                break;
            }
        }
    }
    let mut output = String::new();
    for r in &reps {
        if r.x.is_empty() {
            eprintln!("Missing {}", r.id);
            continue;
        }
        writeln!(
            output,
            "{{\"id\":\"{}\",\"group\":{},\"min_tn\":{},\"source\":\"{}\",\"x\":{:?}}}",
            r.id, r.group, r.min_tn, r.source, r.x
        )
        .unwrap();
    }
    fs::create_dir_all(WORK).unwrap();
    fs::write(format!("{WORK}/representatives.jsonl"), output).unwrap();
    assert!(reps.iter().all(|r| !r.x.is_empty()));
}

use crate::mp::{Fp, Pslq, pslq_power};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::{
    Barrier, OnceLock,
    atomic::{AtomicUsize, Ordering},
};
use std::time::Instant;

const RUN: &str = "runs/20261216-octonion-m76-all41-polish";
const WORKERS: usize = 16;

fn sum(values: impl IntoIterator<Item = Fp>) -> Fp {
    values.into_iter().fold(Fp::ZERO, |a, b| a + b)
}

fn dot(a: &[Fp; 8], b: &[Fp; 8]) -> Fp {
    sum((0..8).map(|i| a[i] * b[i]))
}

/// The first eight power sums encode the spectrum of the 8x8 normalized
/// frame operator (and hence the nonzero spectrum of the 24x24 cosine Gram).
pub(crate) fn gram_power_sums(fac: &[[[Fp; 8]; 3]], mode: usize) -> Vec<Fp> {
    let mut gram = [[Fp::ZERO; 8]; 8];
    for term in fac {
        let v = term[mode];
        let norm = dot(&v, &v);
        for i in 0..8 {
            for j in i..8 {
                gram[i][j] += (v[i] * v[j]) / norm;
                gram[j][i] = gram[i][j];
            }
        }
    }
    let mut power = gram;
    let mut traces = Vec::new();
    for k in 1..=8 {
        traces.push(sum((0..8).map(|i| power[i][i])));
        if k != 8 {
            power = std::array::from_fn(|i| {
                std::array::from_fn(|j| sum((0..8).map(|a| power[i][a] * gram[a][j])))
            });
        }
    }
    traces
}

struct Invariants {
    fp: m76::InvariantFingerprint,
    spectra: [Vec<Fp>; 3],
    weight_sum: Fp,
    weight_sq_sum: Fp,
}

impl Invariants {
    fn new(fac: &[[[Fp; 8]; 3]]) -> Self {
        let fp = m76::compute_fingerprint_fp(fac);
        let weight_sum = sum(fp.lambda_sq.iter().copied());
        let weight_sq_sum = sum(fp.lambda_sq.iter().map(|&x| x * x));
        Self {
            fp,
            spectra: std::array::from_fn(|m| gram_power_sums(fac, m)),
            weight_sum,
            weight_sq_sum,
        }
    }

    fn modes(&self) -> [&[Fp]; 3] {
        [&self.fp.gram_u_sq, &self.fp.gram_v_sq, &self.fp.gram_w_sq]
    }

    fn log_distance(&self, other: &Self, perm: [usize; 3]) -> f64 {
        let distance = m76::max_diff_log10;
        let mut d = distance(&self.fp.lambda_sq, &other.fp.lambda_sq)
            .max((self.weight_sum - other.weight_sum).log10_abs())
            .max((self.weight_sq_sum - other.weight_sq_sum).log10_abs());
        for (i, j) in perm.into_iter().enumerate() {
            d = d
                .max(distance(self.modes()[i], other.modes()[j]))
                .max(distance(&self.spectra[i], &other.spectra[j]));
        }
        d
    }
}

fn cpu_time() -> f64 {
    #[repr(C)]
    struct Timespec {
        sec: std::ffi::c_long,
        nsec: std::ffi::c_long,
    }
    unsafe extern "C" {
        fn clock_gettime(clock: std::ffi::c_int, time: *mut Timespec) -> std::ffi::c_int;
    }
    let mut t = Timespec { sec: 0, nsec: 0 };
    // CLOCK_THREAD_CPUTIME_ID on the campaign's Linux host.
    assert_eq!(unsafe { clock_gettime(3, &mut t) }, 0);
    t.sec as f64 + (t.nsec as f64) * 1e-9
}

struct Polish {
    sol: m76::PolishedSolution,
    inv: Invariants,
    full_rank: usize,
    moduli: i32,
    gauge_log_distance: f64,
    gauge_log_res: f64,
    gauge_bits: i32,
    cpu_s: f64,
}

fn polish(ans: &Ansatz, x: &[f64], oct: &OctTables) -> Polish {
    let cpu = cpu_time();
    let sol = m76::polish_150_digits(ans, x, oct);
    let inv = Invariants::new(&sol.fac_fp);
    let rounded: Vec<_> = sol.x_fp.iter().map(|v| v.to_f64()).collect();
    let (full_rank, _, moduli) = crate::oct::full_jacobian_rank(ans, &rounded);
    let col = *sol
        .fixed_cols
        .iter()
        .max_by(|&&i, &&j| rounded[i].abs().total_cmp(&rounded[j].abs()))
        .unwrap();
    let (mut gauge_log_distance, mut gauge_log_res, mut gauge_bits) = (0.0, 0.0, 0);
    for bits in [8, 12, 16, 20] {
        let test = m76::perturb_gauge(ans, &sol, col, bits, oct);
        gauge_log_distance = inv.log_distance(&Invariants::new(&test.fac_fp), [0, 1, 2]);
        gauge_log_res = test.full_512_log10_err;
        gauge_bits = bits;
        if gauge_log_res < -145.0 && gauge_log_distance < -120.0 {
            break;
        }
    }
    Polish {
        sol,
        inv,
        full_rank,
        moduli,
        gauge_log_distance,
        gauge_log_res,
        gauge_bits,
        cpu_s: cpu_time() - cpu,
    }
}

#[derive(Default)]
struct Scan {
    found: BTreeMap<String, (Vec<i128>, f64)>,
    above: usize,
    unresolved: Vec<String>,
    cpu_s: f64,
}

fn scan(p: &Polish, id: &str) -> Scan {
    let cpu = cpu_time();
    let mut scan = Scan::default();
    let mut cache: BTreeMap<Fp, Pslq> = BTreeMap::new();
    let mut test = |label: String, value: Fp| {
        // Collapse repeated values within the same numerical resolution.
        let tol = Fp::from_f64(1e-143);
        let known = cache
            .range((value - tol)..=(value + tol))
            .next()
            .map(|(&key, _)| key);
        let result = cache
            .entry(known.unwrap_or(value))
            .or_insert_with(|| pslq_power(value, 12));
        match result {
            Pslq::Relation(c, r) => {
                scan.found.insert(label, (c.clone(), *r));
            }
            Pslq::AboveHeight => scan.above += 1,
            Pslq::Unresolved => scan.unresolved.push(label),
        }
    };
    let inv = &p.inv;
    let weights = &inv.fp.lambda_sq;
    for (name, value) in [
        ("weight_min", weights[0]),
        ("weight_median_low", weights[11]),
        ("weight_median_high", weights[12]),
        ("weight_max", weights[23]),
        ("weight_sum", inv.weight_sum),
    ] {
        test(name.into(), value);
    }
    for (mode, grams) in inv.modes().into_iter().enumerate() {
        test(format!("trace2_{mode}"), inv.spectra[mode][1]);
        for (i, &v) in grams.iter().enumerate() {
            test(format!("gram{mode}_{i}"), v);
        }
    }
    for (i, &v) in p.sol.x_fp.iter().enumerate() {
        test(format!("x_{i}"), v);
    }
    scan.cpu_s = cpu_time() - cpu;
    eprintln!(
        "{id}: PSLQ {} distinct inputs, {} labeled relations, {} unresolved ({:.2} CPU s)",
        cache.len(),
        scan.found.len(),
        scan.unresolved.len(),
        scan.cpu_s
    );
    scan
}

fn calibrate_pslq() {
    let two = Fp::from_i64(2).sqrt();
    let three = Fp::from_i64(3).sqrt();
    for (x, expected) in [
        (two, vec![-2, 0, 1]),
        (two + three, vec![1, 0, -10, 0, 1]),
        (Fp::from_i64(-7) / Fp::from_i64(11), vec![7, 11]),
    ] {
        match pslq_power(x, expected.len() - 1) {
            Pslq::Relation(c, _) => assert_eq!(c, expected),
            _ => panic!("PSLQ exact polynomial control failed"),
        }
        match pslq_power(x, 12) {
            Pslq::Relation(c, _) => assert!((c.len() - 1) >= expected.len() - 1),
            _ => panic!("PSLQ padded polynomial control failed"),
        }
    }
}

fn load_reps(input: &str) -> Vec<Representative> {
    fs::read_to_string(input)
        .unwrap()
        .lines()
        .map(|line| Representative {
            id: field(line, "id").into(),
            group: field(line, "group").parse().unwrap(),
            min_tn: number(line, "min_tn"),
            census_fp: [0.0; 3],
            x: coordinates(line),
            source: field(line, "source").into(),
            err: 0.0,
        })
        .collect()
}

fn compare(polished: &[OnceLock<Polish>], reps: &[Representative]) -> Vec<Option<usize>> {
    let mut duplicates = vec![None; polished.len()];
    let mut separation = f64::INFINITY;
    let mut triality_separation = f64::INFINITY;
    for i in 0..polished.len() {
        for j in 0..i {
            let a = &polished[i].get().unwrap().inv;
            let b = &polished[j].get().unwrap().inv;
            let d = a.log_distance(b, [0, 1, 2]);
            let triality = [
                [0, 1, 2],
                [0, 2, 1],
                [1, 0, 2],
                [1, 2, 0],
                [2, 0, 1],
                [2, 1, 0],
            ]
            .into_iter()
            .map(|p| a.log_distance(b, p))
            .fold(f64::INFINITY, f64::min);
            separation = separation.min(d);
            triality_separation = triality_separation.min(triality);
            if d < -120.0 {
                eprintln!(
                    "Fingerprint match {} / {} (log10 distance {d})",
                    reps[i].id, reps[j].id
                );
                duplicates[i] = Some(j);
            }
        }
    }
    eprintln!(
        "Minimum log10 fingerprint separation: ordered={separation:.4}, triality={triality_separation:.4}"
    );
    duplicates
}

pub fn sweep(oct: &OctTables, limit: Option<&str>) {
    calibrate_pslq();
    let (_, _, _, catalog) = build_all_catalog(oct);
    let ans = NAMES.map(|name| catalog.iter().find(|a| a.name == name).unwrap());
    for a in ans {
        verify_full_equation_coverage(a, oct);
    }
    let mut reps = load_reps(&format!("{WORK}/representatives.jsonl"));
    assert_eq!(reps.len(), 41);
    if let Some(id) = limit {
        reps.retain(|r| r.id == id);
        assert_eq!(reps.len(), 1);
    }
    let n = reps.len();
    let start = Instant::now();
    let gate = Barrier::new(WORKERS);
    let polish_index = AtomicUsize::new(0);
    let scan_index = AtomicUsize::new(0);
    let cert_index = AtomicUsize::new(0);
    let polish_results: Vec<OnceLock<Polish>> = (0..n).map(|_| OnceLock::new()).collect();
    let scans: Vec<OnceLock<Scan>> = (0..n).map(|_| OnceLock::new()).collect();
    let certs: Vec<OnceLock<(m76::KrawczykCertResult, f64)>> =
        (0..n).map(|_| OnceLock::new()).collect();
    let duplicates = OnceLock::new();
    let cert_start = OnceLock::new();
    fs::create_dir_all(format!("{WORK}/certificates")).unwrap();

    std::thread::scope(|scope| {
        for worker in 0..WORKERS {
            let job = || {
                while let Some(r) = reps.get(polish_index.fetch_add(1, Ordering::Relaxed)) {
                    // Index by identity because each worker owns a fetched row.
                    let i = reps.iter().position(|v| v.id == r.id).unwrap();
                    let p = polish(ans[r.group], &r.x, oct);
                    eprintln!(
                        "{}: polish {:.2}, gauge {:.2}/{:.2}, ranks {}/{}",
                        r.id,
                        p.sol.full_512_log10_err,
                        p.gauge_log_res,
                        p.gauge_log_distance,
                        p.sol.reduced_rank,
                        p.full_rank
                    );
                    polish_results[i].set(p).ok().unwrap();
                }
            };
            let (reps, polish_results, scans, certs) = (&reps, &polish_results, &scans, &certs);
            let (gate, duplicates, cert_start) = (&gate, &duplicates, &cert_start);
            let (scan_index, cert_index) = (&scan_index, &cert_index);
            scope.spawn(move || {
                job();
                gate.wait();
                if worker == 0 {
                    duplicates.set(compare(polish_results, reps)).unwrap();
                }
                gate.wait();
                let duplicates = duplicates.get().unwrap();
                loop {
                    let i = scan_index.fetch_add(1, Ordering::Relaxed);
                    let Some(r) = reps.get(i) else { break };
                    let p = polish_results[i].get().unwrap();
                    if duplicates[i].is_none() && p.sol.full_512_log10_err < -145.0 {
                        scans[i].set(scan(p, &r.id)).ok().unwrap();
                    }
                }
                gate.wait();
                if worker == 0 {
                    cert_start.set(Instant::now()).unwrap();
                }
                gate.wait();
                loop {
                    let i = cert_index.fetch_add(1, Ordering::Relaxed);
                    let Some(r) = reps.get(i) else { break };
                    let p = polish_results[i].get().unwrap();
                    if duplicates[i].is_none()
                        && p.sol.reduced_rank == 128
                        && p.sol.full_512_log10_err < -145.0
                    {
                        let cpu = cpu_time();
                        let c = m76::build_krawczyk_witness(
                            ans[r.group],
                            &p.sol,
                            &format!("{WORK}/certificates/{}.txt", r.id),
                            true,
                        );
                        let cpu = cpu_time() - cpu;
                        eprintln!("{}: K={:.6e} verified={}", r.id, c.k_bound_f64, c.verified);
                        certs[i].set((c, cpu)).ok().unwrap();
                    }
                }
            });
        }
    });
    let wall_s = start.elapsed().as_secs_f64();
    let cert_wall_s = cert_start.get().unwrap().elapsed().as_secs_f64();
    let mut rows = String::new();
    let mut table = String::from(
        "| Orbit | Group | Min TN | log10 residual | Reduced rank | PSLQ witness | K |\n|---|---|---:|---:|---:|---|---:|\n",
    );
    let mut cpu_s = 0.0;
    let intervals: Vec<_> = reps
        .iter()
        .zip(&certs)
        .map(|(r, c)| {
            c.get()
                .filter(|(c, _)| c.verified)
                .map(|(c, _)| weight_intervals(ans[r.group], c))
        })
        .collect();
    let mut disjoint = 0;
    for (i, a) in intervals.iter().enumerate() {
        for b in &intervals[..i] {
            if let (Some(a), Some(b)) = (a, b) {
                disjoint += usize::from(a.iter().zip(b).any(|(a, b)| a.0 > b.1 || b.0 > a.1));
            }
        }
    }
    eprintln!(
        "Integer interval separation: {disjoint} of {} pairs",
        n * (n - 1) / 2
    );
    for (i, r) in reps.iter().enumerate() {
        let p = polish_results[i].get().unwrap();
        let s = scans[i].get();
        let c = certs[i].get();
        let cert_k = c.map_or("null".into(), |(v, _)| format!("{:.9e}", v.k_bound_f64));
        let cpu = p.cpu_s + s.map_or(0.0, |v| v.cpu_s) + c.map_or(0.0, |(_, cpu)| *cpu);
        cpu_s += cpu;
        let fp = &p.inv;
        let mut verdict = String::from("Skipped");
        let mut relation_json = Vec::new();
        if let Some(s) = s {
            let keys = ["weight_sum", "trace2_0", "weight_min", "weight_max"];
            verdict = keys
                .iter()
                .find_map(|&key| {
                    (!s.found.contains_key(key) && !s.unresolved.iter().any(|k| k == key))
                        .then(|| format!("{key}: above height"))
                })
                .unwrap_or_else(|| "No exclusion witness".into());
            for (key, (c, log)) in &s.found {
                relation_json.push(format!("\"{key}\":{{\"c\":{c:?},\"log10_res\":{log:.4}}}"));
            }
        }
        let cert_digest = c
            .map(|(v, _)| {
                let bytes = fs::read(&v.cert_path).unwrap();
                let hash = bytes.iter().fold(0xcbf29ce484222325u64, |h, &b| {
                    (h ^ u64::from(b)).wrapping_mul(0x100000001b3)
                });
                format!("\"{hash:016x}\"")
            })
            .unwrap_or("null".into());
        writeln!(rows, concat!(
            "{{\"orbit_id\":\"{}\",\"group\":\"{}\",\"min_tn\":{},\"source\":\"{}\",",
            "\"log10_res\":{:.5},\"reduced_J_rk\":{},\"full_J_rk\":{},\"moduli\":{},",
            "\"gauge_log10_res\":{:.5},\"gauge_log10_distance\":{:.5},\"gauge_step_bits\":{},\"duplicate_of\":{},",
            "\"sum_lambda_sq\":\"{}\",\"sum_lambda_fourth\":\"{}\",\"gram_power_sums\":{:?},",
            "\"pslq_verdict\":\"{}\",\"pslq_above_height\":{},\"pslq_unresolved\":{:?},\"relations\":{{{}}},",
            "\"krawczyk_K\":{},\"krawczyk_verified\":{},\"excluded_term_denominators_through_24\":{:?},\"cert_fnv1a64\":{},\"job_cpu_s\":{:.6}}}"),
            r.id, ans[r.group].group_name, r.min_tn, r.source, p.sol.full_512_log10_err, p.sol.reduced_rank,
            p.full_rank, p.moduli, p.gauge_log_res, p.gauge_log_distance, p.gauge_bits,
            duplicates.get().unwrap()[i].map_or("null".into(), |j| format!("\"{}\"", reps[j].id)),
            fp.weight_sum.to_dec_string(154), fp.weight_sq_sum.to_dec_string(154),
            fp.spectra.clone().map(|v| v.iter().map(|x| x.to_dec_string(154)).collect::<Vec<_>>()),
            verdict, s.map_or(0, |v| v.above), s.map_or(&[] as &[String], |v| &v.unresolved), relation_json.join(","),
            cert_k, c.is_some_and(|(v, _)| v.verified), intervals[i].as_ref().map_or_else(Vec::new, |w| unmatched_denominators(w)), cert_digest, cpu).unwrap();
        writeln!(
            table,
            "| {} | {} | {:.4} | {:.2} | {}/128 | {} | {} |",
            r.id,
            ans[r.group].group_name,
            r.min_tn,
            p.sol.full_512_log10_err,
            p.sol.reduced_rank,
            verdict,
            cert_k
        )
        .unwrap();
    }
    eprintln!(
        "Wall {wall_s:.3} s, summed job CPU {cpu_s:.3} s, Effective Parallelism {:.3}, certification wall {cert_wall_s:.3} s",
        cpu_s / wall_s
    );
    let output = if limit.is_some() {
        WORK.to_string()
    } else {
        format!("{RUN}/results")
    };
    fs::write(format!("{output}/m76_all41_summary.jsonl"), rows).unwrap();
    fs::write(format!("{WORK}/table.md"), table).unwrap();
    group_check(&reps, &polish_results, &scans, duplicates.get().unwrap());
}

fn group_check(
    reps: &[Representative],
    polished: &[OnceLock<Polish>],
    scans: &[OnceLock<Scan>],
    duplicates: &[Option<usize>],
) {
    let mut groups = BTreeMap::<(&str, Vec<i128>), BTreeSet<&str>>::new();
    for (r, s) in reps.iter().zip(scans) {
        let Some(s) = s.get() else { continue };
        for key in ["weight_sum", "trace2_0"] {
            if let Some((c, _)) = s.found.get(key) {
                groups.entry((key, c.clone())).or_default().insert(&r.id);
            }
        }
    }
    for ((key, c), ids) in groups {
        if ids.len() > 1 {
            eprintln!("Shared PSLQ candidate for {key}: {c:?}, {ids:?}");
        }
    }
    for group in 0..2 {
        for field in ["weight_sum", "trace2_0"] {
            let values: Vec<_> = (0..reps.len())
                .filter(|&i| reps[i].group == group && duplicates[i].is_none())
                .map(|i| {
                    let inv = &polished[i].get().unwrap().inv;
                    if field == "weight_sum" {
                        inv.weight_sum
                    } else {
                        inv.spectra[0][1]
                    }
                })
                .collect();
            // The common dyadic scaling keeps all degrees inside the Fp integer range.
            let shift = values
                .iter()
                .map(|x| (x.log10_abs() / std::f64::consts::LOG10_2).ceil() as i32)
                .max()
                .unwrap_or(0);
            let mut elem = vec![Fp::ZERO; values.len() + 1];
            elem[0] = Fp::ONE;
            for (i, x) in values.into_iter().enumerate() {
                let x = x.shl(-shift);
                for k in (1..=i + 1).rev() {
                    let term = x * elem[k - 1];
                    elem[k] += term;
                }
            }
            let mut found = Vec::new();
            let mut unresolved = Vec::new();
            for (k, &v) in elem.iter().enumerate().skip(1) {
                match pslq_power(v, 1) {
                    Pslq::Relation(c, _) => found.push((k, c)),
                    Pslq::AboveHeight => {}
                    Pslq::Unresolved => unresolved.push(k),
                }
            }
            eprintln!(
                "Subset {group} {field}: all {} elementary sums, argument scale 2^-{shift}, rational candidates {found:?}, unresolved {unresolved:?}",
                elem.len() - 1
            );
        }
    }
}

fn verify_full_equation_coverage(ans: &Ansatz, oct: &OctTables) {
    type Polynomial = BTreeMap<[usize; 3], i32>;
    let polynomial = |a: usize, b: usize, c: usize| {
        let mut p = Polynomial::new();
        for t in &ans.terms {
            for &(i, u) in &t.m[0][a] {
                for &(j, v) in &t.m[1][b] {
                    for &(k, w) in &t.m[2][c] {
                        assert_eq!(u, u.round());
                        assert_eq!(v, v.round());
                        assert_eq!(w, w.round());
                        let mut vars = [i, j, k];
                        vars.sort_unstable();
                        *p.entry(vars).or_default() += u as i32 * v as i32 * w as i32;
                    }
                }
            }
        }
        p.retain(|_, v| *v != 0);
        let rhs = oct.t[a][b][c] as i32;
        // Match a residual polynomial up to multiplication by -1.
        let sign = p.values().next().copied().unwrap_or(rhs).signum();
        for v in p.values_mut() {
            *v *= sign;
        }
        (p, rhs * sign)
    };
    let active: BTreeSet<_> = ans
        .active_eqs
        .iter()
        .map(|eq| {
            assert_eq!(eq.rhs, oct.t[eq.a][eq.b][eq.c] as i32);
            polynomial(eq.a, eq.b, eq.c)
        })
        .collect();
    assert_eq!(active.len(), 128);
    for a in 0..8 {
        for b in 0..8 {
            for c in 0..8 {
                let p = polynomial(a, b, c);
                assert!((p.0.is_empty() && p.1 == 0) || active.contains(&p));
            }
        }
    }
}

/// Outward-rounded, exact enclosures for the sorted squared term weights.
fn weight_intervals(ans: &Ansatz, cert: &m76::KrawczykCertResult) -> Vec<(u128, u128)> {
    let bits = cert.root_center_bits;
    let radius = cert.root_radius_56.div_ceil(1 << (56 - bits));
    let norm_shift = 2 * bits - 30;
    let mut lower = Vec::new();
    let mut upper = Vec::new();
    for term in &ans.terms {
        let mut term_lo = 1u128;
        let mut term_hi = 1u128;
        for mode in &term.m {
            let mut norm_lo = 0u128;
            let mut norm_hi = 0u128;
            for entry in mode {
                let center = entry
                    .iter()
                    .fold(0i128, |s, &(i, c)| {
                        s.checked_add(cert.root_center[i].checked_mul(c as i128).unwrap())
                            .unwrap()
                    })
                    .unsigned_abs();
                let slope: u128 = entry.iter().map(|&(_, c)| (c as i128).unsigned_abs()).sum();
                let range = slope.checked_mul(radius).unwrap();
                norm_lo = norm_lo
                    .checked_add(center.saturating_sub(range).checked_pow(2).unwrap())
                    .unwrap();
                norm_hi = norm_hi
                    .checked_add(center.checked_add(range).unwrap().checked_pow(2).unwrap())
                    .unwrap();
            }
            // Round squared norms to 2^-30. Weight units are 2^-90.
            term_lo = term_lo.checked_mul(norm_lo >> norm_shift).unwrap();
            term_hi = term_hi
                .checked_mul(norm_hi.div_ceil(1 << norm_shift))
                .unwrap();
        }
        lower.push(term_lo);
        upper.push(term_hi);
    }
    lower.sort_unstable();
    upper.sort_unstable();
    lower.into_iter().zip(upper).collect()
}

fn unmatched_denominators(weights: &[(u128, u128)]) -> Vec<u32> {
    (1..=24u32)
        .filter(|&d| {
            let d2 = u128::from(d * d);
            weights.iter().any(|&(lo, hi)| {
                lo.checked_mul(d2).unwrap().div_ceil(1 << 90) > hi.checked_mul(d2).unwrap() >> 90
            })
        })
        .collect()
}

pub fn verify_witnesses(oct: &OctTables, paths: &[String]) {
    assert!(!paths.is_empty(), "provide at least one full witness path");
    let (_, _, _, catalog) = build_all_catalog(oct);
    let list = |s: &str| -> Vec<i128> {
        s.strip_prefix('[')
            .unwrap()
            .strip_suffix(']')
            .unwrap()
            .split(',')
            .map(|x| x.trim().parse().unwrap())
            .collect()
    };
    for path in paths {
        let cert = fs::read_to_string(path).unwrap();
        let value = |key: &str| {
            cert.lines()
                .find_map(|line| {
                    let (name, value) = line.split_once(": ")?;
                    (name == key).then_some(value)
                })
                .unwrap()
        };
        let ans = catalog.iter().find(|a| a.name == value("ansatz")).unwrap();
        assert!(NAMES.contains(&ans.name.as_str()));
        verify_full_equation_coverage(ans, oct);
        assert_eq!(value("scale_bits"), "28");
        assert_eq!(value("y_scale_bits"), "28");
        let pivots = |key| {
            list(value(key))
                .into_iter()
                .map(|x| usize::try_from(x).unwrap())
                .collect::<Vec<_>>()
        };
        let rows = pivots("piv_rows");
        let cols = pivots("piv_cols");
        let center = list(value("x0_int_scale_2p28"));
        let inverse: Vec<_> = cert
            .lines()
            .filter_map(|line| line.strip_prefix("y_int_row: "))
            .map(list)
            .collect();
        let verified = m76::verify_krawczyk_witness(ans, &rows, &cols, &center, &inverse);
        assert!(verified.verified);
        let expected = |key| {
            value(key)
                .split_ascii_whitespace()
                .next()
                .unwrap()
                .parse::<u128>()
                .unwrap()
        };
        assert_eq!(verified.k_56, expected("k_56_int"));
        assert_eq!(verified.rho_56, expected("rho_56_int"));
        assert_eq!(verified.eta_56, expected("eta_56_int"));
        assert_eq!(verified.alpha_28, expected("alpha_28_int"));
        assert_eq!(verified.l_28, expected("lip_28_int"));
        let refined = list(value("root_center_36"));
        assert_eq!(
            m76::refine_krawczyk_box(ans, &rows, &cols, &center, &inverse, &refined, &verified),
            expected("root_radius_56")
        );
        println!(
            "{} VERIFIED_EXACT_I128 K={:.9e}",
            path,
            verified.k_56 as f64 * 2f64.powi(-56)
        );
    }
}
