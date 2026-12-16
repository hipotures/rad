//! Compact, streaming exports of the two campaign lanes.
use crate::final_cpu::field;
use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::io::{BufRead, BufReader};
use std::path::Path;

const RUN: &str = "runs/20261216-octonion-final-border-complex-m77-m82";
const WORK: &str = "work/oct-4090/oct-final";

fn lines(path: impl AsRef<Path>) -> impl Iterator<Item = String> {
    std::fs::File::open(path)
        .ok()
        .into_iter()
        .flat_map(|f| BufReader::new(f).lines())
        .map(Result::unwrap)
}

fn float(line: &str, key: &str) -> f64 {
    field(line, key)
        .and_then(|s| s.parse().ok())
        .unwrap_or_default()
}

fn integer(line: &str, key: &str) -> usize {
    field(line, key)
        .and_then(|s| s.parse().ok())
        .unwrap_or_default()
}

#[derive(Default)]
struct Gpu {
    starts: usize,
    batches: usize,
    best: f64,
    candidates: usize,
}

#[derive(Default)]
struct Cpu {
    charts: usize,
    continuations: usize,
    steps: usize,
    checks: usize,
    crossings: usize,
    snaps: usize,
    max_tn: f64,
    mod3: usize,
    mod5: usize,
    h3: usize,
    h5: usize,
}

pub fn export() {
    let ledger: Vec<_> = lines(format!("{RUN}/waves.jsonl")).collect();
    let mut report = String::from(
        "# Final octonion border rank and arithmetic campaign\n\n        The [phase 0 report](phase0.md) contains the eight swamp autopsies and the split and Laurent controls.         The [protocol](protocol.json) and [reproduction guide](reproduce.md) describe the two lanes.         Candidate bounds apply to the explored configurations. Exact asymptotic pole orders,         global curve topology, and untested field heights remain open.\n\n        ## Concurrent utilization\n\n        | Wave | Wall h | GPU utilization | Busy GPU h | CPU side effective cores | Host CPU utilization | GPU starts |\n        |---:|---:|---:|---:|---:|---:|---:|\n",
    );
    let mut totals = [0.0; 3];
    for wave in &ledger {
        let w = integer(wave, "wave");
        let wall = float(wave, "wall_s") / 3600.;
        let gpu = float(wave, "gpu_hours");
        let eff = float(wave, "cpu_side_eff_par");
        writeln!(
            report,
            "| {w} | {wall:.4} | {:.2}% | {gpu:.4} | {eff:.3} | {:.2}% | {} |",
            float(wave, "gpu_util_pct"),
            float(wave, "host_cpu_pct"),
            integer(wave, "starts")
        )
        .unwrap();
        totals[0] += wall;
        totals[1] += gpu;
        totals[2] += float(wave, "cpu_thread_seconds") / 3600.;
    }
    writeln!(report,"\nCompleted **{} waves**, with **{:.3} h wall**, **{:.3} busy GPU h**, and **{:.3} summed CPU side-lane h**. Colab use was zero.\n",
        ledger.len(),totals[0],totals[1],totals[2]).unwrap();
    report.push_str("## GPU search\n\n| Wave | Target | Rank | Degree | Batches | Starts | Best full residual | Bounded numerical hits |\n|---:|---|---:|---:|---:|---:|---:|---:|\n");
    let mut cpu_table = String::from(
        "\n## CPU continuation and arithmetic\n\n| Wave | Chart | Segments | Continued | Steps | 512-bit slices | Rational crossings | Exact snap attempts | Max term norm |\n|---:|---|---:|---:|---:|---:|---:|---:|---:|---:|\n",
    );
    let mut modular = String::new();
    let mut cert_table = String::from("\n## Candidate verification\n\n");
    for wave in &ledger {
        let w = integer(wave, "wave");
        let mut gpu = BTreeMap::<(String, usize, usize), Gpu>::new();
        let mut gpu_evidence = String::new();
        for row in lines(format!("{WORK}/gpu-{w}.jsonl")) {
            let key = (
                field(&row, "track").unwrap(),
                integer(&row, "rank"),
                integer(&row, "degree"),
            );
            let g = gpu.entry(key).or_insert_with(|| Gpu {
                best: f64::INFINITY,
                ..Gpu::default()
            });
            g.starts += integer(&row, "starts");
            g.batches += 1;
            let res = float(&row, "res_linf");
            g.best = g.best.min(res);
            if res < 1e-11 {
                g.candidates += 1;
            }
            writeln!(gpu_evidence, "{row}").unwrap();
        }
        assert!(!gpu.is_empty(), "missing GPU evidence for wave {w}");
        std::fs::write(format!("{RUN}/results/gpu-wave-{w:02}.jsonl"), gpu_evidence).unwrap();
        for ((track, rank, degree), g) in gpu {
            writeln!(
                report,
                "| {w} | {track} | {rank} | {degree} | {} | {} | {:.6e} | {} |",
                g.batches, g.starts, g.best, g.candidates
            )
            .unwrap();
        }

        let mut cpu = BTreeMap::<String, Cpu>::new();
        let mut atlas = BTreeMap::<String, Vec<(f64, String)>>::new();
        for row in lines(format!("{WORK}/cpu-{w}.jsonl")) {
            let group = field(&row, "group").unwrap();
            let a = cpu.entry(group.clone()).or_insert_with(|| Cpu {
                mod3: usize::MAX,
                mod5: usize::MAX,
                ..Cpu::default()
            });
            a.charts += 1;
            a.steps += integer(&row, "steps");
            a.checks += integer(&row, "high_precision_slices");
            a.crossings += integer(&row, "rational_crossings");
            a.snaps += integer(&row, "snap_attempts");
            a.continuations += usize::from(field(&row, "continued").as_deref() == Some("true"));
            let tn = float(&row, "max_tn");
            a.max_tn = a.max_tn.max(tn);
            a.mod3 = a.mod3.min(integer(&row, "mod3_min_mismatches"));
            a.mod5 = a.mod5.min(integer(&row, "mod5_min_mismatches"));
            a.h3 = a.h3.max(integer(&row, "hensel3_exponent"));
            a.h5 = a.h5.max(integer(&row, "hensel5_exponent"));
            let sample = atlas.entry(group).or_default();
            if sample.len() < 8 || tn > sample.last().unwrap().0 {
                sample.push((tn, row));
                sample.sort_by(|a, b| b.0.total_cmp(&a.0));
                sample.truncate(8);
            }
        }
        let mut atlas_text = String::new();
        for (group, subset) in atlas {
            for (_, data) in subset {
                writeln!(atlas_text,"{{\"chart\":\"{group}\",\"retention\":\"highest observed term norms\",\"trajectory\":{data}}}").unwrap();
            }
        }
        std::fs::write(format!("{RUN}/results/atlas-wave-{w:02}.jsonl"), atlas_text).unwrap();
        assert!(!cpu.is_empty(), "missing CPU evidence for wave {w}");
        for (chart, a) in cpu {
            writeln!(
                cpu_table,
                "| {w} | {chart} | {} | {} | {} | {} | {} | {} | {:.5} |",
                a.charts, a.continuations, a.steps, a.checks, a.crossings, a.snaps, a.max_tn
            )
            .unwrap();
            if w >= 5 {
                writeln!(
                    modular,
                    "| {w} | {chart} | {} | {} | {} | {} |",
                    a.mod3, a.mod5, a.h3, a.h5
                )
                .unwrap();
            }
        }
        let reviews: Vec<_> = lines(format!("{WORK}/review-{w}.jsonl")).collect();
        let confirmed_count = reviews
            .iter()
            .filter(|l| {
                field(l, "exact_q").as_deref() == Some("true")
                    || field(l, "krawczyk_K").is_some_and(|k| k != "null")
            })
            .count();
        let points = std::fs::read_dir(WORK)
            .unwrap()
            .filter_map(Result::ok)
            .filter(|f| {
                f.file_name()
                    .to_string_lossy()
                    .starts_with(&format!("exact-{w}-"))
            })
            .count();
        writeln!(cert_table,"- Wave {w} processed {} bounded GPU candidates, with {confirmed_count} full-system confirmations and {points} exact CPU reconstructions.",reviews.len()).unwrap();
    }
    report.push_str(&cpu_table);
    if !modular.is_empty() {
        report.push_str("\n| Wave | Chart | Fewest mod-3 mismatches | Fewest mod-5 mismatches | Best 3-adic lift exponent | Best 5-adic lift exponent |\n|---:|---|---:|---:|---:|---:|\n");
        report.push_str(&modular);
        report.push_str("\nThe reductions and Hensel checks start from finite snapped seeds. They give no finite-field nonexistence certificate.\n");
    }
    report.push_str(&cert_table);
    report.push_str("\nThe [results directory](results/) retains the compact GPU batch records and the eight largest term-norm trajectories per chart and wave. The full CPU trajectory logs remain in the local scratch directory. The M77 continuation checks selected implicit charts with overlapping restarts. A finite arc atlas does not provide global connectedness or genus. Follow-up claims require proof on the full polynomial system.\n");
    std::fs::write(format!("{RUN}/report.md"), report).unwrap();
}
