//! CPU continuation and exact small-height arithmetic probes.
use crate::census::compute_fingerprint_f64;
use crate::oct::{Ansatz, LinTerm, OctTables, SP, SymElem, close_group, compute_active_eqs};
use crate::{
    build_all_catalog, m76,
    mp::{Fp, Pslq, pslq_power},
};
use std::io::Write;
use std::sync::{
    Mutex,
    atomic::{AtomicUsize, Ordering},
};
use std::time::{Duration, Instant};

pub fn thread_seconds() -> f64 {
    #[repr(C)]
    struct Timespec {
        sec: std::ffi::c_long,
        nsec: std::ffi::c_long,
    }
    unsafe extern "C" {
        fn clock_gettime(id: i32, ts: *mut Timespec) -> i32;
    }
    let mut ts = Timespec { sec: 0, nsec: 0 };
    assert_eq!(unsafe { clock_gettime(3, &mut ts) }, 0);
    ts.sec as f64 + 1e-9 * ts.nsec as f64
}

pub struct Seed {
    pub ans: Ansatz,
    pub x: Vec<f64>,
    pub source: String,
}

pub fn seeds(oct: &OctTables, m82: bool) -> Vec<Seed> {
    if m82 {
        return vec![s3_seed(oct)];
    }
    let (_, cal, _, catalog) = build_all_catalog(oct);
    let path = "work/oct-4090/oct-geometry-campaign/census_hits_wave08_deep_r24.jsonl";
    include_str!("../../../runs/20261216-octonion-final-border-complex-m77-m82/results/m77_census_seeds.jsonl")
        .lines()
        .filter_map(|line| {
            if !line.contains("\"kern\":77,\"moduli\":1") {
                return None;
            }
            let name = line.strip_prefix("{\"ansatz\":\"")?.split_once('"')?.0;
            if !name.starts_with("V4_M1_S123_") && !name.starts_with("C4_M1_P2_") {
                return None;
            }
            let ans = cal.iter().chain(&catalog).find(|a| a.name == name)?.clone();
            let x = line
                .split_once("\"x\":[")?
                .1
                .split_once(']')?
                .0
                .split(',')
                .map(|x| x.parse().unwrap())
                .collect();
            Some(Seed {
                ans,
                x,
                source: format!("{path}:{}", field(line,"source_line")?),
            })
        })
        .collect()
}

fn s3_seed(oct: &OctTables) -> Seed {
    let p3 = SP {
        pi: [0, 1, 4, 5, 6, 7, 2, 3],
        s: [1, 1, 1, 1, 1, -1, 1, -1],
    };
    let p2 = SP {
        pi: [0, 1, 2, 3, 6, 7, 4, 5],
        s: [1, 1, -1, -1, -1, 1, -1, 1],
    };
    let diagonal = |sp| SymElem::new(sp, sp, sp, [0, 1, 2]);
    let group = close_group(&[diagonal(p3), diagonal(p2)], 6).unwrap();
    let powers = [SP::ID, p3, p3.mul(p3)];
    let mut terms = Vec::new();
    for orbit in 0..6 {
        let fixed = orbit < 3;
        let width = if fixed { 4 } else { 8 };
        let base = if fixed {
            orbit * 12
        } else {
            36 + (orbit - 3) * 24
        };
        let off = [0, 1, 2, 3, 2, 3, 2, 3];
        let sign = [1., 1., 1., 1., 1., 1., 1., -1.];
        let actions = if fixed {
            vec![SP::ID, p2]
        } else {
            powers
                .into_iter()
                .chain(powers.map(|p| p2.mul(p)))
                .collect()
        };
        for action in actions {
            let inverse =
                std::array::from_fn::<_, 8, _>(|i| action.pi.iter().position(|&j| j == i).unwrap());
            let m = std::array::from_fn(|mode| {
                std::array::from_fn(|i| {
                    let j = inverse[i];
                    let (index, coeff) = if fixed { (off[j], sign[j]) } else { (j, 1.) };
                    vec![(base + mode * width + index, coeff * f64::from(action.s[j]))]
                })
            });
            terms.push(LinTerm { m });
        }
    }
    let ans = Ansatz {
        name: "S3_AUT_R24_3xpairs_3xfree".into(),
        group_name: "S3_AUT".into(),
        group_order: 6,
        rank: 24,
        n_vars: 108,
        n_gauge_dofs: 12,
        expected_dim: 8,
        partition_str: "3xpair+3xfree".into(),
        terms,
        active_eqs: compute_active_eqs(&group, oct),
    };
    assert_eq!(ans.active_eqs.len(), 88);
    ans.verify_equivariance(&group);
    let source = "runs/20261202T0830Z-octonion-r24-real-cert/results/oct_r24_s3_krawczyk.cert.txt";
    let cert = std::fs::read_to_string(source).unwrap();
    let x = cert
        .lines()
        .find_map(|s| s.strip_prefix("X0_NUM:"))
        .unwrap()
        .split(',')
        .map(|x| x.parse::<f64>().unwrap() / 2f64.powi(26))
        .collect::<Vec<_>>();
    assert_eq!(x.len(), 108);
    assert!(ans.full_512_metrics(&x, oct).1 < 2e-6);
    Seed {
        ans,
        x,
        source: source.into(),
    }
}

pub fn field(line: &str, key: &str) -> Option<String> {
    let value = line.split_once(&format!("\"{key}\":"))?.1.trim_start();
    Some(if let Some(s) = value.strip_prefix('"') {
        s.split_once('"')?.0.into()
    } else {
        value.split([',', '}']).next()?.into()
    })
}

fn equation(ans: &Ansatz, x: &[f64]) -> (Vec<f64>, Vec<Vec<f64>>) {
    let f = ans.eval_factors(x);
    let mut residual = Vec::with_capacity(ans.active_eqs.len());
    let mut jacobian = Vec::with_capacity(ans.active_eqs.len());
    for eq in &ans.active_eqs {
        let mut row = vec![0.0; ans.n_vars];
        let mut y = -f64::from(eq.rhs);
        let ix = [eq.a, eq.b, eq.c];
        for (t, mat) in ans.terms.iter().zip(&f) {
            let v = std::array::from_fn::<_, 3, _>(|m| mat[m][ix[m]]);
            y += v[0] * v[1] * v[2];
            for m in 0..3 {
                let dv = v[(m + 1) % 3] * v[(m + 2) % 3];
                for &(j, c) in &t.m[m][ix[m]] {
                    row[j] += c * dv;
                }
            }
        }
        residual.push(y);
        jacobian.push(row);
    }
    (residual, jacobian)
}

fn solve(mut a: Vec<Vec<f64>>, mut b: Vec<f64>) -> Option<Vec<f64>> {
    let n = b.len();
    for i in 0..n {
        let p = (i..n).max_by(|&j, &k| a[j][i].abs().total_cmp(&a[k][i].abs()))?;
        if a[p][i].abs() < 1e-10 {
            return None;
        }
        a.swap(i, p);
        b.swap(i, p);
        let (top, below) = a.split_at_mut(i + 1);
        let row = &top[i];
        let rhs = b[i];
        for (j, lower) in below.iter_mut().enumerate() {
            let t = lower[i] / row[i];
            for k in i + 1..n {
                lower[k] -= t * row[k];
            }
            b[i + 1 + j] -= t * rhs;
        }
    }
    for i in (0..n).rev() {
        for j in i + 1..n {
            b[i] -= a[i][j] * b[j];
        }
        b[i] /= a[i][i];
    }
    Some(b)
}

fn correct(ans: &Ansatz, mut x: Vec<f64>, rows: &[usize], cols: &[usize]) -> Option<Vec<f64>> {
    for _ in 0..9 {
        let (f, j) = equation(ans, &x);
        let rhs = rows.iter().map(|&i| -f[i]).collect::<Vec<_>>();
        let peak = f.into_iter().map(f64::abs).fold(0., f64::max);
        if peak < 2e-12 {
            return Some(x);
        }
        let a = rows
            .iter()
            .map(|&i| cols.iter().map(|&c| j[i][c]).collect())
            .collect();
        let step = solve(a, rhs)?;
        if step.iter().any(|d| !d.is_finite() || d.abs() > 2.0) {
            return None;
        }
        for (&c, d) in cols.iter().zip(step) {
            x[c] += d;
        }
    }
    None
}

fn invariant(ans: &Ansatz, x: &[f64]) -> [f64; 3] {
    let f = ans.eval_factors(x);
    let fp = compute_fingerprint_f64(&f);
    let gram: Vec<Vec<_>> = f
        .iter()
        .map(|a| {
            let norm = |v: &[f64; 8]| v.iter().map(|x| x * x).sum::<f64>();
            f.iter()
                .map(|b| {
                    a[0].iter().zip(b[0]).map(|(x, y)| x * y).sum::<f64>()
                        / (norm(&a[0]) * norm(&b[0])).sqrt()
                })
                .collect()
        })
        .collect();
    let mut trace3 = 0.0;
    for i in 0..f.len() {
        for j in 0..f.len() {
            for k in 0..f.len() {
                trace3 += gram[i][j] * gram[j][k] * gram[k][i];
            }
        }
    }
    [fp.lambda_sq.iter().sum(), fp.tr_gu2, trace3]
}

fn canonical_factors(ans: &Ansatz, x: &[f64]) -> Vec<[[f64; 8]; 3]> {
    let mut f = ans.eval_factors(x);
    for term in &mut f {
        for m in 0..2 {
            let v = *term[m]
                .iter()
                .max_by(|a, b| a.abs().total_cmp(&b.abs()))
                .unwrap();
            if v != 0.0 {
                for j in 0..8 {
                    term[m][j] /= v;
                    term[2][j] *= v;
                }
            }
        }
    }
    f
}

fn verify_ring(f: &[[[(i128, i128); 8]; 3]], d: i128, q: i128, oct: &OctTables) -> bool {
    let mul = |(a, b), (c, e)| (a * c + d * b * e, a * e + b * c);
    for a in 0..8 {
        for b in 0..8 {
            for c in 0..8 {
                let mut lhs = (0, 0);
                for term in f {
                    let (r, s) = mul(mul(term[0][a], term[1][b]), term[2][c]);
                    lhs = (lhs.0 + r, lhs.1 + s);
                }
                if lhs != (i128::from(oct.t[a][b][c]) * q * q * q, 0) {
                    return false;
                }
            }
        }
    }
    true
}

fn exact_snap(
    ans: &Ansatz,
    x: &[f64],
    oct: &OctTables,
    q: i128,
    d: i128,
) -> Option<Vec<[[(i128, i128); 8]; 3]>> {
    let factors = canonical_factors(ans, x);
    let f = factors
        .iter()
        .map(|term| {
            let mut valid = true;
            let normalized = term.map(|v| {
                v.map(|x| {
                    let y = x * q as f64;
                    let sqrt = (d as f64).sqrt();
                    let limit = if d == 0 { 0 } else { 6 };
                    let mut best = (f64::INFINITY, 0, 0);
                    for b in -limit..=limit {
                        let a = (y - b as f64 * sqrt).round();
                        let err = (y - a - b as f64 * sqrt).abs();
                        if err < best.0 {
                            best = (err, a as i128, b);
                        }
                    }
                    valid &= y.is_finite() && y.abs() <= 1e6 && best.0 < 1e-6;
                    (best.1, best.2)
                })
            });
            valid.then_some(normalized)
        })
        .collect::<Option<Vec<_>>>()?;
    verify_ring(&f, d, q, oct).then_some(f)
}

fn modular_probe(ans: &Ansatz, x: &[f64], p: i64, modulus: i64) -> usize {
    let a: Vec<_> = x
        .iter()
        .map(|&x| (x * modulus as f64).round() as i64)
        .collect();
    let f: Vec<_> = ans
        .terms
        .iter()
        .map(|t| {
            t.m.each_ref().map(|m| {
                m.each_ref().map(|v| {
                    v.iter()
                        .map(|&(i, c)| a[i] * c as i64)
                        .sum::<i64>()
                        .rem_euclid(p)
                })
            })
        })
        .collect();
    ans.active_eqs
        .iter()
        .filter(|e| {
            let sum: i64 = f.iter().map(|t| t[0][e.a] * t[1][e.b] * t[2][e.c]).sum();
            (sum - i64::from(e.rhs) * modulus.pow(3)).rem_euclid(p) != 0
        })
        .count()
}

fn trace(
    seed: &Seed,
    initial: Option<&[f64]>,
    id: usize,
    wave: usize,
    oct: &OctTables,
    deadline: Instant,
) -> (String, Option<Vec<f64>>) {
    let (a, x0) = (&seed.ans, initial.unwrap_or(&seed.x));
    let (rows, cols, fixed) = m76::select_square_pivots(a, x0);
    let mut x = correct(a, x0.to_vec(), &rows, &cols).unwrap_or_else(|| x0.to_vec());
    let x_start = x.clone();
    let which = id / 2 + wave * 43;
    let col = fixed[which % fixed.len()];
    let other = fixed[(which / fixed.len() + which + 1) % fixed.len()];
    let sign = if id % 2 == 0 { 1. } else { -1. };
    let phase = (320_000.0 + (wave * 1_000_003 + id * 83) as f64).sin();
    let mut step = (0.004 + 0.0015 * phase) * sign;
    let mut done = 0;
    let mut high = 0;
    let mut mod3 = usize::MAX;
    let mut mod5 = usize::MAX;
    let (mut h3, mut h5) = (0, 0);
    let (mut crossing_count, mut snaps) = (0, 0);
    let mut maximum = 0f64;
    let start_weight = invariant(a, &x)[0];
    let mut weight_span = [start_weight, start_weight];
    let mut path = Vec::new();
    let mut exact = None;
    for iter in 0..192 {
        if Instant::now() >= deadline
            || (iter % 8 == 0
                && std::path::Path::new(&format!("work/oct-4090/oct-final/stop-cpu-{wave}"))
                    .exists())
        {
            break;
        }
        let old = x.clone();
        let mut predictor = x.clone();
        let (_, j) = equation(a, &x);
        let a_sq = rows
            .iter()
            .map(|&i| cols.iter().map(|&c| j[i][c]).collect())
            .collect();
        let rhs = rows
            .iter()
            .map(|&i| -(j[i][col] + if wave >= 5 { 0.6 * j[i][other] } else { 0. }))
            .collect();
        let Some(tangent) = solve(a_sq, rhs) else {
            break;
        };
        let len = (1. + tangent.iter().map(|v| v * v).sum::<f64>()).sqrt();
        let delta = step / len;
        predictor[col] += delta;
        if (5..=8).contains(&wave) {
            predictor[other] += delta * 0.6;
            // Small attraction in fixed-chart directions, followed by
            // projection back to the full tensor equations.
            let q: f64 = [2., 6., 10., 12.][(iter + id) % 4];
            for &i in fixed.iter().skip((iter + id) % fixed.len()).take(6) {
                let center = predictor[i];
                let nearest = if (iter + id) % 5 == 0 {
                    let alpha: f64 = [2.0, 3.0, 5.0, 6.0][id % 4];
                    (-4..=4)
                        .map(|b| {
                            let shift = b as f64 * alpha.sqrt();
                            ((center * q - shift).round() + shift) / q
                        })
                        .min_by(|a, b| (a - center).abs().total_cmp(&(b - center).abs()))
                        .unwrap()
                } else {
                    (q * center).round() / q
                };
                predictor[i] += 0.12 * (nearest - center).clamp(-0.15, 0.15);
            }
        }
        for (&c, t) in cols.iter().zip(tangent) {
            predictor[c] += delta * t;
        }
        let Some(next) = correct(a, predictor, &rows, &cols) else {
            step *= 0.5;
            if step.abs() < 1e-7 {
                break;
            } else {
                continue;
            }
        };
        x = next;
        done += 1;
        step = sign * (step.abs() * (1.04 + 0.008 * phase)).min(0.055 + 0.008 * phase);
        let (_, res, tn) = a.full_512_metrics(&x, oct);
        if res > 2e-10 || tn > 64. {
            break;
        }
        maximum = maximum.max(tn);
        if iter % 8 == 0 {
            let inv = invariant(a, &x);
            weight_span[0] = weight_span[0].min(inv[0]);
            weight_span[1] = weight_span[1].max(inv[0]);
            path.push((x[col], inv, tn));
        }
        let q = if (iter + id + wave) % 7 == 0 {
            (2 + (iter * 53 + id * 71 + wave * 233) % 1007) as i128
        } else {
            [2, 4, 8, 16, 6, 12, 24, 36, 5, 10, 20, 60][(iter + id + wave) % 12]
        };
        let mut test = x.clone();
        if wave < 5 {
            let crossing = (x[col] * q as f64).round() / q as f64;
            if (old[col] - crossing) * (x[col] - crossing) <= 0.0 {
                let mut pinned = x.clone();
                pinned[col] = crossing;
                if let Some(point) = correct(a, pinned, &rows, &cols) {
                    crossing_count += 1;
                    test = point;
                }
            }
        } else {
            mod3 = mod3.min(modular_probe(a, &test, 3, 2));
            mod5 = mod5.min(modular_probe(a, &test, 5, 2));
            if iter % 24 == 0 {
                let (m, l) = hensel_probe(a, &test, 3);
                mod3 = mod3.min(m);
                h3 = h3.max(l);
                let (m, l) = hensel_probe(a, &test, 5);
                mod5 = mod5.min(m);
                h5 = h5.max(l);
            }
        }
        let d = [0, 0, 2, 3, 5, 6, 7, 10][(id + iter) % 8];
        snaps += 1;
        if let Some(f) = exact_snap(a, &test, oct, q, d) {
            exact = Some((d, q, f));
            break;
        }
        if iter % 24 == 0 {
            let sol = m76::polish_square(
                a,
                x.iter().copied().map(Fp::from_f64).collect(),
                rows.clone(),
                cols.clone(),
                fixed.clone(),
                oct,
            );
            if sol.full_512_log10_err < -140. {
                high += 1;
                // PSLQ on one coordinate of each high-precision slice.
                let _ = matches!(
                    pslq_power(sol.x_fp[cols[iter % cols.len()]], 12),
                    Pslq::Relation(..)
                );
                x = sol.x_fp.iter().map(|v| v.to_f64()).collect();
            }
        }
        if x.iter().any(|v| v.abs() > 96.) {
            break;
        }
    }
    if let Some((d, q, f)) = exact {
        let dir = "work/oct-4090/oct-final";
        let record = format!(
            "scheme={} field_d={d} denominator={q} orbit={id} wave={wave}\n{f:?}\n",
            a.name
        );
        crate::final_hits::write_verified(&format!("{dir}/exact-{wave}-{id}.txt"), record);
    }
    let displacement = x
        .iter()
        .zip(&x_start)
        .map(|(a, b)| (a - b).powi(2))
        .sum::<f64>()
        .sqrt();
    let row = format!("{{\"id\":{id},\"continued\":{},\"group\":\"{}\",\"source\":\"{}\",\"rank\":{},\"col\":{col},\"steps\":{done},\"snap_attempts\":{snaps},\"rational_crossings\":{crossing_count},\"hensel3_exponent\":{h3},\"hensel5_exponent\":{h5},\"high_precision_slices\":{high},\"max_tn\":{maximum:.8},\"displacement\":{displacement:.8},\"weight_span\":{weight_span:?},\"mod3_min_mismatches\":{mod3},\"mod5_min_mismatches\":{mod5},\"path\":{path:?}}}",initial.is_some(),a.group_name,seed.source,rows.len())
        .replace('(',"[").replace(')',"]");
    let endpoint =
        (done >= 180 && maximum < 60. && weight_span[1] - weight_span[0] > 1e-6).then_some(x);
    (row, endpoint)
}

pub fn run(oct: &OctTables, wave: usize, seconds: u64) {
    let seeds = seeds(oct, (5..=8).contains(&wave) || wave == 95);
    assert!(!seeds.is_empty(), "missing C1 seed data");
    let cpu_path = format!("work/oct-4090/oct-final/cpu-{wave}.jsonl");
    let out = Mutex::new(
        std::fs::OpenOptions::new()
            .append(true)
            .create(true)
            .open(cpu_path)
            .unwrap(),
    );
    let stats = Mutex::new(
        std::fs::File::create(format!("work/oct-4090/oct-final/cpu-{wave}.seconds")).unwrap(),
    );
    let next = AtomicUsize::new(0);
    let next_hit = Mutex::new(0usize);
    let hit_path = format!("work/oct-4090/oct-final/gpu-hits-{wave}.jsonl");
    let (groups, _, _, _) = build_all_catalog(oct);
    let (split, _) = crate::final_campaign::split_control();
    let deadline = Instant::now() + Duration::from_secs(seconds);
    std::thread::scope(|scope| {
        for _ in 0..14 {
            scope.spawn(|| {
                let time = thread_seconds();
                let mut frontier: Option<(usize, usize, Vec<f64>)> = None;
                while Instant::now() < deadline
                    && !std::path::Path::new(&format!("work/oct-4090/oct-final/stop-cpu-{wave}"))
                        .exists()
                {
                    let candidate = {
                        let mut index = next_hit.lock().unwrap();
                        let line = std::fs::read_to_string(&hit_path).ok().and_then(|text| {
                            let (complete, _) = text.rsplit_once('\n')?;
                            complete.lines().nth(*index).map(str::to_string)
                        });
                        line.map(|line| {
                            let i = *index;
                            *index += 1;
                            (i, line)
                        })
                    };
                    if let Some((i, line)) = candidate {
                        let result =
                            crate::final_hits::inspect(wave, i, &line, oct, &split, &groups);
                        let mut f = std::fs::OpenOptions::new()
                            .create(true)
                            .append(true)
                            .open(format!("work/oct-4090/oct-final/review-{wave}.jsonl"))
                            .unwrap();
                        writeln!(f, "{result}").unwrap();
                        continue;
                    }
                    let i = next.fetch_add(1, Ordering::Relaxed);

                    let (origin, direction, initial) = frontier.take().map_or_else(
                        || (((i / 2) + wave) % seeds.len(), i, None),
                        |(origin, direction, x)| (origin, direction, Some(x)),
                    );
                    let (result, endpoint) = trace(
                        &seeds[origin],
                        initial.as_deref(),
                        direction,
                        wave,
                        oct,
                        deadline,
                    );
                    // Alternate the straight continuation with fresh seed charts.
                    if i % 4 != 3 {
                        frontier = endpoint.map(|x| (origin, direction, x));
                    }
                    writeln!(out.lock().unwrap(), "{result}").unwrap();
                }
                writeln!(stats.lock().unwrap(), "{:.9}", thread_seconds() - time).unwrap();
            });
        }
    });
}

fn modular_solve(a: Vec<Vec<f64>>, b: Vec<i64>, p: i64) -> Option<(Vec<i64>, usize)> {
    let n = a.first()?.len();
    let mut m: Vec<_> = a
        .into_iter()
        .zip(b)
        .map(|(r, b)| {
            r.into_iter()
                .map(|x| (x.round() as i64).rem_euclid(p))
                .chain([b.rem_euclid(p)])
                .collect::<Vec<_>>()
        })
        .collect();
    let mut cols = Vec::new();
    for j in 0..n {
        let rank = cols.len();
        if rank == m.len() {
            break;
        }
        let Some(pivot) = (rank..m.len()).find(|&i| m[i][j] != 0) else {
            continue;
        };
        m.swap(rank, pivot);
        let inv = (1..p).find(|i| (i * m[rank][j]).rem_euclid(p) == 1)?;
        for v in &mut m[rank][j..] {
            *v = (*v * inv).rem_euclid(p);
        }
        for i in rank + 1..m.len() {
            let f = m[i][j];
            if f == 0 {
                continue;
            }
            for k in j..=n {
                m[i][k] = (m[i][k] - f * m[rank][k]).rem_euclid(p);
            }
        }
        cols.push(j);
    }
    if m[cols.len()..].iter().any(|r| r[n] != 0) {
        return None;
    }
    let mut x = vec![0; n];
    for (i, &j) in cols.iter().enumerate().rev() {
        let remainder = (j + 1..n).fold(m[i][n], |a, k| (a - m[i][k] * x[k]).rem_euclid(p));
        x[j] = remainder;
    }
    Some((x, cols.len()))
}

fn hensel_probe(ans: &Ansatz, x: &[f64], p: i64) -> (usize, usize) {
    // Candidate reductions of rounded dyadic coordinates. Failure applies
    // only to these seeds, since the finite-field solution set is not enumerated.
    let inv2 = (p + 1) / 2;
    let mut z: Vec<_> = x
        .iter()
        .map(|v| ((2. * v).round() as i64 * inv2).rem_euclid(p) as f64)
        .collect();
    let mut best = ans.active_eqs.len();
    let mut lift = 0;
    for _ in 0..3 {
        let (f, j) = equation(ans, &z);
        let res: Vec<_> = f.into_iter().map(|v| v.round() as i64).collect();
        let mismatches = res.iter().filter(|v| v.rem_euclid(p) != 0).count();
        best = best.min(mismatches);
        if mismatches == 0 {
            lift = 1;
            let mut modulus = p;
            while lift < 4 {
                let (f, j) = equation(ans, &z);
                let rhs: Vec<_> = f
                    .into_iter()
                    .map(|v| {
                        let v = v.round() as i64;
                        assert_eq!(v.rem_euclid(modulus), 0);
                        -(v / modulus)
                    })
                    .collect();
                let Some((delta, rank)) = modular_solve(j, rhs, p) else {
                    break;
                };
                if rank != ans.active_eqs.len() {
                    break;
                }
                for (v, d) in z.iter_mut().zip(delta) {
                    *v += (modulus * d) as f64;
                }
                modulus *= p;
                lift += 1;
            }
            break;
        }
        let Some((delta, _)) = modular_solve(j, res.into_iter().map(|v| -v).collect(), p) else {
            break;
        };
        for (v, d) in z.iter_mut().zip(delta) {
            *v = (*v + d as f64).rem_euclid(p as f64);
        }
    }
    (best, lift)
}

/// Sample independently polished points and test low-degree relations at
/// held-out points from both symmetry charts.
pub fn curve_relations(oct: &OctTables) {
    let seeds = seeds(oct, false);
    let mut samples = Vec::new();
    for seed in &seeds {
        let (rows, cols, fixed) = m76::select_square_pivots(&seed.ans, &seed.x);
        for id in 0..=fixed.len() {
            let mut initial = seed.x.clone();
            if id > 0 {
                initial[fixed[id - 1]] += 0.018;
            }
            let Some(x) = correct(&seed.ans, initial, &rows, &cols) else {
                continue;
            };
            let sol = m76::polish_square(
                &seed.ans,
                x.into_iter().map(Fp::from_f64).collect(),
                rows.clone(),
                cols.clone(),
                fixed.clone(),
                oct,
            );
            if sol.full_512_log10_err >= -138. {
                continue;
            }
            let w = m76::compute_fingerprint_fp(&sol.fac_fp)
                .lambda_sq
                .into_iter()
                .fold(Fp::ZERO, |a, b| a + b);
            let traces = crate::m76_all::gram_power_sums(&sol.fac_fp, 0);
            let values = [w.shl(-16), traces[1].shl(-8), traces[2].shl(-10)];
            if !samples.iter().any(|old: &[Fp; 3]| {
                old.iter()
                    .zip(values)
                    .all(|(&a, b)| (a - b).log10_abs() < -70.)
            }) {
                samples.push(values);
            }
        }
    }
    println!(
        "Independently polished invariant samples: {}",
        samples.len()
    );
    for pair in [[0, 1], [0, 2], [1, 2]] {
        for degree in 1..=4 {
            let powers: Vec<_> = (0..=degree)
                .flat_map(|i| (0..=degree - i).map(move |j| (i, j)))
                .collect();
            let monomials = |v: &[Fp; 3]| {
                powers
                    .iter()
                    .map(|&(i, j)| v[pair[0]].powi(i) * v[pair[1]].powi(j))
                    .collect::<Vec<_>>()
            };
            let mut matches = 0;
            for x in samples.iter().take(6) {
                let Some((c, res)) =
                    crate::mp::find_integer_relation_lll(&monomials(x), 0, 1_000_000)
                else {
                    continue;
                };
                if res > -120. {
                    continue;
                }
                let passed = samples
                    .iter()
                    .filter(|x| {
                        monomials(x)
                            .iter()
                            .zip(&c)
                            .fold(Fp::ZERO, |acc, (&x, &c)| acc + x * Fp::from_i128(c))
                            .log10_abs()
                            < -118.
                    })
                    .count();
                if passed == samples.len() && passed > 6 {
                    println!(
                        "Validated numerical relation pair={pair:?}, powers={powers:?}, coefficients={c:?}, samples={passed}"
                    );
                    matches += 1;
                    break;
                }
            }
            println!("Pair {pair:?} degree {degree}: {matches} held-out relation candidates");
        }
    }
}
