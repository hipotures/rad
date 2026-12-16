use super::{arithmetic, geometry, models, native_n1, tangent, OctCtx, Rng, Solver, NV};
use super::telemetry::{Counts, Telemetry};
use rayon::prelude::*;
use serde_json::{json, Value};
use std::io::{BufRead, BufReader, Write};
use std::path::Path;
use std::sync::Mutex;
use std::time::{Duration, Instant};

const PRIMES: [i128; 3] = [3, 5, 7];
const EXPONENTS: [u32; 3] = [28, 24, 20];
type GroupCount = [[FieldCount; 3]; 4];

struct Point {
    group: usize,
    coordinates: [f64; NV],
    snapped: usize,
    norm: f64,
    seed: u64,
}

fn point_order(a: &Point, b: &Point) -> std::cmp::Ordering {
    b.snapped
        .cmp(&a.snapped)
        .then(a.norm.total_cmp(&b.norm))
        .then(a.seed.cmp(&b.seed))
}

fn retain(checkpoint: &mut Vec<Point>, point: Point, limit: usize) {
    if checkpoint.len() < limit {
        checkpoint.push(point);
    } else {
        let last = (0..limit)
            .max_by(|&a, &b| point_order(&checkpoint[a], &checkpoint[b]))
            .unwrap();
        if point_order(&point, &checkpoint[last]).is_lt() {
            checkpoint[last] = point;
        }
    }
}

#[derive(Default)]
struct FieldCount {
    attempts: u64,
    symmetric_frame_starts: u64,
    full_rank_both: u64,
    consistent: u64,
    reconstructions: u64,
    exact: u64,
    ranks: [[u64; 13]; 2],
}

impl FieldCount {
    fn record(&mut self, reductions: [(usize, bool); 2]) -> bool {
        self.attempts += 1;
        for (i, (rank, _)) in reductions.iter().enumerate() {
            self.ranks[i][*rank] += 1;
        }
        self.full_rank_both += u64::from(reductions.iter().all(|&(rank, _)| rank == 12));
        let consistent = reductions.iter().all(|&(_, consistent)| consistent);
        self.consistent += u64::from(consistent);
        consistent
    }

    fn merge(&mut self, other: Self) {
        self.attempts += other.attempts;
        self.symmetric_frame_starts += other.symmetric_frame_starts;
        self.full_rank_both += other.full_rank_both;
        self.consistent += other.consistent;
        self.reconstructions += other.reconstructions;
        self.exact += other.exact;
        for i in 0..2 {
            for j in 0..13 {
                self.ranks[i][j] += other.ranks[i][j];
            }
        }
    }

    fn json(&self, prime: i128) -> Value {
        json!({"prime":prime,"attempts":self.attempts,"symmetric_frame_starts":self.symmetric_frame_starts,"full_rank_both":self.full_rank_both,
            "consistent":self.consistent,"reconstructions":self.reconstructions,
            "exact":self.exact,"rank_histograms":self.ranks})
    }
}

fn save_record(
    scheme: crate::Scheme,
    ctx: &OctCtx,
    group: &str,
    seed: u64,
    scratch: &Path,
    best: &Mutex<((usize, i128), i128, i128, usize)>,
) -> bool {
    if !crate::verify_scheme_i128(ctx, &scheme) {
        return false;
    }
    if scheme.w.iter().flatten().any(|q| {
        let mut d = q.d;
        for prime in [2, 3] {
            while d % prime == 0 {
                d /= prime;
            }
        }
        d != 1
    }) {
        return true;
    }
    let Some(stats) = scheme.stats() else {
        return true;
    };
    if stats.rank != 24 || stats.rr.0 > 3 {
        return true;
    }
    let mut bound = best.lock().unwrap();
    let key = (stats.rr, stats.lcm_den, stats.max_abs, stats.nnz);
    let beats = stats.rr.0 < (bound.0).0
        || (stats.rr == bound.0
            && (stats.lcm_den < bound.1
                || (stats.lcm_den == bound.1 && (stats.max_abs < bound.2 || stats.nnz < bound.3))));
    if beats {
        let data = scheme.format_text(
            "octonion_r24_m87",
            &format!("M87 arithmetic seed {seed}"),
            group,
        );
        let audit = crate::verify_scheme_file_bigrat(&data).expect("verify record over BigRat");
        assert_eq!(audit.mismatches, 0);
        assert!(audit.norm_ok);
        let stem = format!(
            "candidate-{}-{}-{}-{}",
            stats.ring_name.replace(['[', ']'], "").replace('/', "_"),
            stats.lcm_den,
            stats.max_abs,
            stats.nnz
        );
        let pending = scratch.join(format!("{stem}.pending"));
        std::fs::write(&pending, data).unwrap();
        std::fs::rename(pending, scratch.join(format!("{stem}.txt"))).unwrap();
        *bound = key;
    }
    true
}

pub fn run(ctx: &OctCtx, wave: &str, path: &str, scratch: &Path, seed: u64, seconds: u64) -> Value {
    let pilot = wave == "wave01";
    let models = models(ctx);
    let completions: Vec<_> = models.iter().map(arithmetic::Completion::new).collect();
    let binary_model = native_n1(ctx);
    let binary_completion = arithmetic::Completion::new(&binary_model);
    let generators: Vec<_> = models.iter().map(tangent::generators).collect();
    let read = |file: std::fs::File| -> Vec<Point> {
        BufReader::new(file)
            .lines()
            .map(|line| {
                let row: Value = serde_json::from_str(&line.unwrap()).unwrap();
                let group = models
                    .iter()
                    .position(|m| Some(m.name) == row["group"].as_str())
                    .unwrap();
                let values = row["x"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|v| v.as_f64().unwrap())
                    .collect::<Vec<_>>()
                    .try_into()
                    .unwrap();
                Point {
                    group,
                    coordinates: values,
                    snapped: row["snapped"].as_u64().unwrap_or(0) as usize,
                    norm: row["max_term_norm"].as_f64().unwrap(),
                    seed: row["seed"].as_u64().unwrap(),
                }
            })
            .collect()
    };
    let mut existing = Vec::new();
    let checkpoint_path = scratch.join("points-merged.jsonl");
    if !pilot {
        if let Ok(file) = std::fs::File::open(&checkpoint_path) {
            existing = read(file);
        }
    }
    let mut points = read(std::fs::File::open(path).unwrap());
    let original_points = points.len();
    points.extend(existing);
    let input_points = points.len();
    assert!(!points.is_empty());
    let best = Mutex::new(((3, 6), 24, 8, 338));
    let telemetry = Telemetry::open(scratch, wave);
    if let Some(telemetry) = &telemetry {
        telemetry.start();
    }
    let now = Instant::now();
    let duration = Duration::from_secs(seconds);
    let results: Vec<_> = (0..16)
        .into_par_iter()
        .map(|worker| {
            let worker_seed = seed + worker * 10_000_000;
            let mut rng = Rng(worker_seed);
            let mut counts = GroupCount::default();
            let mut exact_sieves = 0;
            let mut real_starts = 0;
            let mut real_hits = 0;
            let mut dimensions = std::collections::BTreeMap::new();
            let mut tangent_histogram = [0usize; 8];
            let mut accepted_steps = 0;
            let mut max_snapped = 0;
            let mut max_pinned = 0;
            let mut final_rank_489 = 0;
            let mut refinements = 0;
            let mut refined_linf: Option<f64> = None;
            let mut binary = FieldCount::default();
            let mut binary_seeds = [0u64; 3];
            let mut charts = 0;
            let mut retained: [Vec<Point>; 4] = std::array::from_fn(|_| Vec::new());
            let cpu = crate::thread_cpu_sec();
            let mut last_telemetry = now;
            while now.elapsed() < duration && !scratch.join("stop-after-record").exists() {
                for batch in 0..64 {
                    if !pilot && worker >= 14 && batch % 2 == 0 {
                        let pinned = (rng.next_u64() % 3 + 1) as usize;
                        binary_seeds[pinned - 1] += 1;
                        if let Some(inputs) =
                            arithmetic::binary_seed(&binary_model, &mut rng, pinned)
                        {
                            if binary.record(binary_completion.modular(&inputs, 2)) {
                                for _ in 0..4 {
                                    if let Some((u, w)) = binary_completion.lift(
                                        &binary_model,
                                        &inputs,
                                        2,
                                        30,
                                        &mut rng,
                                    ) {
                                        binary.reconstructions += 1;
                                        if let Some(scheme) =
                                            arithmetic::encode_scheme(&binary_model, &u, &w)
                                        {
                                            binary.exact += u64::from(save_record(
                                                scheme,
                                                ctx,
                                                binary_model.name,
                                                worker_seed,
                                                scratch,
                                                &best,
                                            ));
                                        }
                                    }
                                }
                            }
                        }
                        continue;
                    }
                    let point = &points[rng.next_u64() as usize % points.len()];
                    let height = i128::from(rng.next_u64() % 31 + 1);
                    let mut inputs = arithmetic::sample(&point.coordinates, &mut rng, height, true);
                    let which = (rng.next_u64() % 3) as usize;
                    let prime = PRIMES[which];
                    // Direct field starts span the complete residue alphabet.
                    let direct = batch % 8 == 0;
                    let group = if direct {
                        (rng.next_u64() % 4) as usize
                    } else {
                        point.group
                    };
                    if direct {
                        for orbit in &mut inputs {
                            for mode in orbit {
                                *mode = std::array::from_fn(|_| i128::from(rng.next_u64()) % prime);
                            }
                        }
                    }
                    let completion = &completions[group];
                    let model = &models[group];
                    if !pilot
                        && direct
                        && batch % 16 == 0
                        && completion.pin_symmetric_field(&mut inputs, prime, &mut rng)
                    {
                        counts[group][which].symmetric_frame_starts += 1;
                    }
                    if !pilot
                        && !direct
                        && batch % 16 == 1
                        && completion
                            .pin_symmetric_rational(
                                &mut inputs,
                                &point.coordinates,
                                1 << (height % 5 + 1),
                            )
                            .is_some()
                    {
                        for count in &mut counts[group] {
                            count.symmetric_frame_starts += 1;
                        }
                    }
                    let mut compatible = [false; 3];
                    for (i, &p) in PRIMES.iter().enumerate() {
                        if direct && i != which {
                            continue;
                        }
                        compatible[i] = counts[group][i].record(completion.modular(&inputs, p));
                        if compatible[i] {
                            for _ in 0..4 {
                                if let Some((u, v)) =
                                    completion.lift(model, &inputs, p, EXPONENTS[i], &mut rng)
                                {
                                    counts[group][i].reconstructions += 1;
                                    if let Some(scheme) = arithmetic::encode_scheme(model, &u, &v) {
                                        let verified = save_record(
                                            scheme,
                                            ctx,
                                            model.name,
                                            worker_seed,
                                            scratch,
                                            &best,
                                        );
                                        counts[group][i].exact += u64::from(verified);
                                    }
                                }
                            }
                        }
                    }
                    if !direct && compatible[1] && compatible[2] {
                        if let Some(scheme) = completion.candidate(model, ctx, &inputs) {
                            exact_sieves += u64::from(save_record(
                                scheme,
                                ctx,
                                model.name,
                                worker_seed,
                                scratch,
                                &best,
                            ));
                        }
                    }
                }
                if worker < 2 {
                    let group = (rng.next_u64() % 4) as usize;
                    let model = &models[group];
                    let mut solver = Solver::new(model);
                    let point_seed = rng.0;
                    let mut x: [f64; NV] = std::array::from_fn(|_| rng.symmetric() * 0.55);
                    real_starts += 1;
                    solver.correct(model, &mut x, 180, 0.002);
                    if solver.correct(model, &mut x, 180, 0.0) {
                        let (_, norm, rank) = geometry(ctx, &model.factors(&x));
                        real_hits += usize::from(rank == 489);
                        if !pilot && rank == 489 {
                            retain(
                                &mut retained[group],
                                Point {
                                    group,
                                    coordinates: x,
                                    snapped: 0,
                                    norm,
                                    seed: point_seed,
                                },
                                8,
                            );
                        }
                    }
                }
                if (2..8).contains(&worker) {
                    let point = &points[rng.next_u64() as usize % points.len()];
                    let group = point.group;
                    let point_seed = rng.0;
                    let model = &models[group];
                    let steps = if pilot {
                        24
                    } else {
                        [96, 192, 384][rng.next_u64() as usize % 3]
                    };
                    let use_chart = !pilot && rng.next_u64() % 2 == 0;
                    let result = tangent::walk(
                        ctx,
                        model,
                        &generators[group],
                        point.coordinates,
                        &mut rng,
                        steps,
                        use_chart,
                    );
                    charts += usize::from(result.projective_chart);
                    *dimensions.entry(result.dimension).or_insert(0_u64) += 1;
                    let scale_index = [1, 2, 4, 8, 16, 32, 6, 12]
                        .iter()
                        .position(|&s| s == result.scale)
                        .unwrap();
                    tangent_histogram[scale_index] += 1;
                    accepted_steps += result.accepted;
                    max_snapped = max_snapped.max(result.max_snapped);
                    max_pinned = max_pinned.max(result.pinned);
                    if let Some(refined) = result.refined {
                        refinements += 1;
                        refined_linf = Some(refined_linf.unwrap_or(refined.linf).min(refined.linf));
                        if let Some(factors) = refined.factors {
                            if let Some((inputs, weights)) = arithmetic::decode_rational(&factors) {
                                if let Some(scheme) =
                                    arithmetic::encode_scheme(model, &inputs, &weights)
                                {
                                    exact_sieves += u64::from(save_record(
                                        scheme,
                                        ctx,
                                        model.name,
                                        worker_seed,
                                        scratch,
                                        &best,
                                    ));
                                }
                            }
                        }
                    }
                    if result.accepted > 0 {
                        let (_, norm, rank) = geometry(ctx, &model.factors(&result.point));
                        final_rank_489 += usize::from(rank == 489);
                        if !pilot && rank == 489 {
                            retain(
                                &mut retained[group],
                                Point {
                                    group,
                                    coordinates: result.point,
                                    snapped: result.max_snapped,
                                    norm,
                                    seed: point_seed,
                                },
                                8,
                            );
                        }
                        let inputs = arithmetic::sample(&result.point, &mut rng, 24, false);
                        let c = &completions[group];
                        if [5, 7]
                            .into_iter()
                            .all(|p| c.modular(&inputs, p).iter().all(|&(_, ok)| ok))
                        {
                            if let Some(scheme) = c.candidate(model, ctx, &inputs) {
                                exact_sieves += u64::from(save_record(
                                    scheme,
                                    ctx,
                                    model.name,
                                    worker_seed,
                                    scratch,
                                    &best,
                                ));
                            }
                        }
                    }
                }
                if let Some(telemetry) = &telemetry {
                    if last_telemetry.elapsed() >= Duration::from_secs(2) {
                        let fields = counts.iter().flatten();
                        telemetry.update(worker as usize, Counts {
                            checks: fields.clone().map(|field| field.attempts).sum(),
                            consistent: fields.map(|field| field.consistent).sum(),
                            steps: accepted_steps as u64,
                            exact: exact_sieves,
                        });
                        last_telemetry = Instant::now();
                    }
                }
            }
            (
                counts,
                exact_sieves,
                real_starts,
                real_hits,
                crate::thread_cpu_sec() - cpu,
                dimensions,
                tangent_histogram,
                accepted_steps,
                max_snapped,
                max_pinned,
                final_rank_489,
                refinements,
                refined_linf,
                binary,
                binary_seeds,
                charts,
                retained,
            )
        })
        .collect();
    let wall = now.elapsed().as_secs_f64();
    let mut totals = GroupCount::default();
    let (mut exact, mut real_starts, mut real_hits, mut cpu) = (0, 0, 0, 0.0);
    let mut dimensions = std::collections::BTreeMap::new();
    let mut scale_histogram = [0usize; 8];
    let (mut steps, mut snapped, mut pinned, mut full_rank) = (0, 0, 0, 0);
    let mut refinements = 0;
    let mut refined_linf: Option<f64> = None;
    let mut binary = FieldCount::default();
    let mut binary_seeds = [0u64; 3];
    let mut projective_charts = 0;
    let mut checkpoint: [Vec<Point>; 4] = std::array::from_fn(|_| Vec::new());
    for (
        counts,
        found,
        started,
        hits,
        seconds,
        dims,
        scales,
        accepted,
        max_snapped,
        max_pinned,
        final_rank_489,
        refined_attempts,
        refined_best,
        binary_counts,
        binary_draws,
        charts,
        retained,
    ) in results
    {
        exact += found;
        real_starts += started;
        real_hits += hits;
        cpu += seconds;
        steps += accepted;
        snapped = snapped.max(max_snapped);
        pinned = pinned.max(max_pinned);
        full_rank += final_rank_489;
        refinements += refined_attempts;
        binary.merge(binary_counts);
        projective_charts += charts;
        for (pool, added) in checkpoint.iter_mut().zip(retained) {
            for point in added {
                retain(pool, point, 64);
            }
        }
        for (sum, add) in binary_seeds.iter_mut().zip(binary_draws) {
            *sum += add;
        }
        if let Some(linf) = refined_best {
            refined_linf = Some(refined_linf.unwrap_or(linf).min(linf));
        }
        for (dim, count) in dims {
            *dimensions.entry(dim).or_insert(0_u64) += count;
        }
        for (count, incoming) in scale_histogram.iter_mut().zip(scales) {
            *count += incoming;
        }
        for (target, source) in totals.iter_mut().zip(counts) {
            for (target, source) in target.iter_mut().zip(source) {
                target.merge(source);
            }
        }
    }
    let groups: Vec<_> = totals
        .iter()
        .zip(models)
        .map(|(counts, model)| {
            let primes: Vec<_> = counts.iter().zip(PRIMES).map(|(c, p)| c.json(p)).collect();
            json!({"group":model.name,"fields":primes})
        })
        .collect();
    let mut checkpoint_counts = [0; 4];
    if !pilot {
        for point in points.into_iter().skip(original_points) {
            let group = point.group;
            retain(&mut checkpoint[group], point, 64);
        }
        let pending = scratch.join("points-merged.pending");
        let mut writer = std::io::BufWriter::new(std::fs::File::create(&pending).unwrap());
        for (group, pool) in checkpoint.iter_mut().enumerate() {
            pool.sort_by(point_order);
            checkpoint_counts[group] = pool.len();
            for point in pool {
                let row = json!({"group":groups[group]["group"],"seed":point.seed,
                    "x":point.coordinates.as_slice(),"snapped":point.snapped,"max_term_norm":point.norm});
                writeln!(writer, "{row}").unwrap();
            }
        }
        writer.flush().unwrap();
        std::fs::rename(pending, checkpoint_path).unwrap();
    }
    let summary = json!({"wave":wave,"seed":seed,"planned_seconds":seconds,"real_starts":real_starts,"real_hits":real_hits,
        "exact_sieve_hits":exact,"wall_sec":wall,"sum_cpu_sec":cpu,"eff_par":cpu/wall,"groups":groups,
        "tangent":{"dimensions":dimensions,"scales":[1,2,4,8,16,32,6,12],"scale_histogram":scale_histogram,
        "accepted_steps":steps,"max_snapped":snapped,"max_pinned":pinned,"final_rank_489":full_rank,
        "refinements":refinements,"refined_linf":refined_linf,"projective_charts":projective_charts},
        "native_n1_binary":{"pin_counts":binary_seeds,"completion":binary.json(2)},
        "input_points":input_points,"retained_point_counts":checkpoint_counts});
    if let Some(telemetry) = &telemetry {
        telemetry.finish(Counts::from_summary(&summary), scratch.join("stop-after-record").exists());
    }
    summary
}
