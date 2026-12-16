//! Final octonion campaign GPU and CPU lanes.
use crate::oct::{Ansatz, CudaEqEntry, OctTables, cd_conj, cd_mul};
use crate::{build_all_catalog, m76, nonmonomial, run_gpu_batch};
use std::io::Write;
use std::time::{Duration, Instant};

const RUN: &str = "runs/20261216-octonion-final-border-complex-m77-m82";
const WORK: &str = "work/oct-4090/oct-final";
const BASE_SEED: u64 = 320_000;

unsafe extern "C" {
    fn oct_gpu_init_blocking() -> i32;
    fn oct_gpu_lm_seeded(
        rank: i32,
        vars: i32,
        eq_count: i32,
        nnz: i32,
        eq: *const CudaEqEntry,
        row: *const i32,
        var: *const i32,
        coef: *const f32,
        count: i32,
        polish: i32,
        bound: f64,
        seed: u64,
        initial: *const f64,
        x: *mut f64,
        res: *mut f64,
        tn: *mut f64,
        seconds: *mut f64,
    ) -> i32;
    fn oct_gpu_border_batch(
        degree: i32,
        singular: i32,
        regular: i32,
        n0: i32,
        nr: i32,
        count: i32,
        sn: i32,
        rn: i32,
        eq: *const CudaEqEntry,
        sr: *const i32,
        sv: *const i32,
        sc: *const f32,
        rr: *const i32,
        rv: *const i32,
        rc: *const f32,
        starts: i32,
        coarse: i32,
        topk: i32,
        fine: i32,
        bound: f64,
        reg: f64,
        scale: f64,
        seed: u64,
        initial: *const f64,
        x: *mut f64,
        res: *mut f64,
        seconds: *mut f64,
    ) -> i32;
}

fn basis(i: usize) -> [i32; 8] {
    std::array::from_fn(|j| i32::from(i == j))
}

fn split_mul(x: &[i32; 8], y: &[i32; 8]) -> [i32; 8] {
    let (a, b, c, d) = (&x[..4], &x[4..], &y[..4], &y[4..]);
    let ac = cd_mul(a, c);
    let db = cd_mul(&cd_conj(d), b);
    let da = cd_mul(d, a);
    let bc = cd_mul(b, &cd_conj(c));
    std::array::from_fn(|i| {
        if i < 4 {
            ac[i] + db[i]
        } else {
            da[i - 4] + bc[i - 4]
        }
    })
}

fn zorn_mul(x: &[i32; 8], y: &[i32; 8]) -> [i32; 8] {
    let (a, b, c, d) = (x[0], x[1], y[0], y[1]);
    let (u, v, w, z) = (&x[2..5], &x[5..8], &y[2..5], &y[5..8]);
    let dot = |x: &[i32], y: &[i32]| (0..3).map(|i| x[i] * y[i]).sum::<i32>();
    let cross = |x: &[i32], y: &[i32], i: usize| {
        x[(i + 1) % 3] * y[(i + 2) % 3] - x[(i + 2) % 3] * y[(i + 1) % 3]
    };
    [
        a * c + dot(u, z),
        b * d + dot(v, w),
        a * w[0] + d * u[0] + cross(v, z, 0),
        a * w[1] + d * u[1] + cross(v, z, 1),
        a * w[2] + d * u[2] + cross(v, z, 2),
        c * v[0] + b * z[0] - cross(u, w, 0),
        c * v[1] + b * z[1] - cross(u, w, 1),
        c * v[2] + b * z[2] - cross(u, w, 2),
    ]
}

pub(crate) fn split_control() -> (OctTables, Vec<f64>) {
    // Columns of the exact change of basis from split CD to Zorn.
    let m = [
        [1, 1, 0, 0, 0, 0, 0, 0],
        [0, 0, 1, 0, 0, -1, 0, 0],
        [0, 0, 0, 1, 0, 0, -1, 0],
        [0, 0, 0, 0, 1, 0, 0, -1],
        [1, -1, 0, 0, 0, 0, 0, 0],
        [0, 0, -1, 0, 0, -1, 0, 0],
        [0, 0, 0, -1, 0, 0, -1, 0],
        [0, 0, 0, 0, -1, 0, 0, -1],
    ];
    let dot = |x: &[i32; 8], y: &[i32; 8]| (0..8).map(|i| x[i] * y[i]).sum::<i32>();
    let t = std::array::from_fn(|i| {
        std::array::from_fn(|j| {
            let cd = split_mul(&basis(i), &basis(j));
            let z = zorn_mul(&m[i], &m[j]);
            for k in 0..8 {
                assert_eq!(dot(&m[i], &m[j]), 2 * i32::from(i == j));
                assert_eq!(2 * cd[k], dot(&m[k], &z));
            }
            cd
        })
    });
    assert!((1..8).all(|i| t[i][i][0] == if i < 4 { -1 } else { 1 }));
    let idx = std::array::from_fn(|i| {
        std::array::from_fn(|j| t[i][j].iter().position(|&x| x != 0).unwrap())
    });
    let sgn = std::array::from_fn(|i| std::array::from_fn(|j| t[i][j][idx[i][j]]));
    let input = include_str!(
        "../../../runs/20261216-octonion-final-border-complex-m77-m82/results/zorn_rank21_input.json"
    );
    let terms = input.split_once("\"terms\"").unwrap().1;
    let zorn: Vec<[i32; 8]> = terms
        .split('[')
        .skip(2)
        .filter_map(|s| {
            let (s, _) = s.split_once(']')?;
            let values = s
                .split(',')
                .map(|x| {
                    let x = x.trim().trim_matches('"');
                    if let Some((n, d)) = x.split_once('/') {
                        let d: i32 = d.parse().unwrap();
                        assert!(d > 0 && 4 % d == 0);
                        n.parse::<i32>().unwrap() * (4 / d)
                    } else {
                        x.parse::<i32>().unwrap() * 4
                    }
                })
                .collect::<Vec<_>>();
            Some(values.try_into().unwrap())
        })
        .collect();
    assert_eq!(zorn.len(), 63);
    for a in 0..8 {
        for b in 0..8 {
            for c in 0..8 {
                let sum: i128 = zorn
                    .chunks_exact(3)
                    .map(|f| i128::from(f[0][a]) * i128::from(f[1][b]) * i128::from(f[2][c]))
                    .sum();
                assert_eq!(sum, i128::from(zorn_mul(&basis(a), &basis(b))[c]) * 64);
            }
        }
    }
    let mut seed: Vec<_> = zorn
        .iter()
        .enumerate()
        .flat_map(|(i, v)| {
            m.map(|column| f64::from(dot(&column, v)) / if i % 3 == 2 { 8.0 } else { 4.0 })
        })
        .collect();
    balance_dyadic(&mut seed);
    (OctTables { t, idx, sgn }, seed)
}

fn balance_dyadic(seed: &mut [f64]) {
    for term in seed.chunks_exact_mut(24) {
        let max: Vec<_> = term
            .chunks_exact(8)
            .map(|v| v.iter().copied().map(f64::abs).fold(0.0, f64::max))
            .collect();
        let target = (max[0] * max[1] * max[2]).cbrt();
        let u = (target / max[0]).log2().round() as i32;
        let v = (target / max[1]).log2().round() as i32;
        for (i, factor) in term.chunks_exact_mut(8).enumerate() {
            for x in factor {
                *x *= 2f64.powi([u, v, -u - v][i]);
            }
        }
    }
}

fn seeded(
    ans: &Ansatz,
    initial: &[f64],
    iterations: i32,
    bound: f64,
    seed: u64,
) -> (Vec<f64>, f64) {
    assert_eq!(initial.len() % ans.n_vars, 0);
    let count = initial.len() / ans.n_vars;
    let csr = ans.to_csr();
    let mut x = vec![0.0; initial.len()];
    let (mut res, mut tn, mut seconds) = (vec![0.0; count], vec![0.0; count], 0.0);
    assert_eq!(
        unsafe {
            oct_gpu_lm_seeded(
                ans.rank as i32,
                ans.n_vars as i32,
                ans.active_eqs.len() as i32,
                csr.col_var.len() as i32,
                csr.eqs.as_ptr(),
                csr.row_ptr.as_ptr(),
                csr.col_var.as_ptr(),
                csr.col_coef.as_ptr(),
                count as i32,
                iterations,
                bound,
                seed,
                initial.as_ptr(),
                x.as_mut_ptr(),
                res.as_mut_ptr(),
                tn.as_mut_ptr(),
                &mut seconds,
            )
        },
        0
    );
    (x, seconds)
}

fn laurent(
    order: i32,
    singular: &Ansatz,
    regular: &Ansatz,
    starts: usize,
    top: usize,
    coarse: usize,
    fine: usize,
    seed: u64,
    initial: Option<&[f64]>,
) -> (Vec<f64>, f64, f64) {
    let degree = if order < 0 { 1 } else { order as usize };
    let width = (degree + 1) * singular.n_vars + regular.n_vars;
    let top = top.min(starts);
    if let Some(initial) = initial {
        assert_eq!(initial.len(), width * top);
    }
    let mut x = vec![0.0; top * width];
    let mut norms = vec![0.0; top];
    let mut seconds = 0.0;
    let a = singular.to_csr();
    let b = regular.to_csr();
    assert_eq!(a.eqs.len(), b.eqs.len());
    assert_eq!(
        unsafe {
            oct_gpu_border_batch(
                order,
                singular.rank as i32,
                regular.rank as i32,
                singular.n_vars as i32,
                regular.n_vars as i32,
                a.eqs.len() as i32,
                a.col_var.len() as i32,
                b.col_var.len() as i32,
                a.eqs.as_ptr(),
                a.row_ptr.as_ptr(),
                a.col_var.as_ptr(),
                a.col_coef.as_ptr(),
                b.row_ptr.as_ptr(),
                b.col_var.as_ptr(),
                b.col_coef.as_ptr(),
                starts as i32,
                coarse as i32,
                top as i32,
                fine as i32,
                6.0,
                1e-5,
                0.52,
                seed,
                initial.map_or(std::ptr::null(), |v| v.as_ptr()),
                x.as_mut_ptr(),
                norms.as_mut_ptr(),
                &mut seconds,
            )
        },
        0
    );
    let best = norms
        .iter()
        .enumerate()
        .min_by(|a, b| a.1.total_cmp(b.1))
        .unwrap()
        .0;
    (
        x[best * width..(best + 1) * width].to_vec(),
        norms[best],
        seconds,
    )
}

fn laurent_full(degree: usize, s: &Ansatz, r: &Ansatz, x: &[f64], oct: &OctTables) -> Vec<f64> {
    let factors: Vec<_> = (0..=degree)
        .map(|p| s.eval_factors(&x[p * s.n_vars..(p + 1) * s.n_vars]))
        .collect();
    let regular = r.eval_factors(&x[(degree + 1) * s.n_vars..]);
    let mut norms = vec![0.0f64; degree + 1];
    for p in 0..=degree {
        for a in 0..8 {
            for b in 0..8 {
                for c in 0..8 {
                    let mut sum = 0.0;
                    for k in 0..s.rank {
                        for i in 0..=p {
                            for j in 0..=p - i {
                                sum += factors[i][k][0][a]
                                    * factors[j][k][1][b]
                                    * factors[p - i - j][k][2][c];
                            }
                        }
                    }
                    if p == degree {
                        sum -= f64::from(oct.t[a][b][c]);
                        sum += regular
                            .iter()
                            .map(|f| f[0][a] * f[1][b] * f[2][c])
                            .sum::<f64>();
                    }
                    norms[p] = norms[p].max(sum.abs());
                }
            }
        }
    }
    norms
}

fn complex_full(a: &Ansatz, x: &[f64], oct: &OctTables) -> f64 {
    let re = a.eval_factors(&x[..a.n_vars]);
    let im = a.eval_factors(&x[a.n_vars..]);
    let mut max = 0.0f64;
    for i in 0..8 {
        for j in 0..8 {
            for k in 0..8 {
                let (mut real, mut imag) = (-f64::from(oct.t[i][j][k]), 0.0);
                for (u, v) in re.iter().zip(&im) {
                    let ab = u[0][i] * u[1][j] - v[0][i] * v[1][j];
                    let cd = u[0][i] * v[1][j] + v[0][i] * u[1][j];
                    real += ab * u[2][k] - cd * v[2][k];
                    imag += ab * v[2][k] + cd * u[2][k];
                }
                max = max.max(real.abs()).max(imag.abs());
            }
        }
    }
    max
}

pub(crate) fn complex_zorn_seed(zorn: &[f64], dropped: Option<usize>) -> Vec<f64> {
    let mut re = Vec::new();
    let mut im = Vec::new();
    for (n, t) in zorn.chunks_exact(24).enumerate() {
        if dropped == Some(n) {
            continue;
        }
        for (i, &v) in t.iter().enumerate() {
            if i % 8 < 4 {
                re.push(v);
                im.push(0.);
            } else {
                re.push(0.);
                im.push(if i / 8 == 2 { v } else { -v });
            }
        }
    }
    re.extend(im);
    re
}

fn calibration(oct: &OctTables) {
    let (split, seed) = split_control();
    let rank21 = Ansatz::build_unconstrained(21, &split);
    let (_, exact_residual, _) = rank21.full_512_metrics(&seed, &split);
    assert_eq!(exact_residual, 0.0);
    let complex = Ansatz::build_unconstrained(21, oct);
    assert_eq!(
        complex_full(&complex, &complex_zorn_seed(&seed, None), oct),
        0.0
    );
    // Perturb every factor so the GPU must actually correct the seed.
    let perturbed: Vec<_> = seed
        .iter()
        .enumerate()
        .map(|(i, v)| v + 1e-5 * ((i as f64 + 320000.0).sin()))
        .collect();
    let (fit, sec) = seeded(&rank21, &perturbed, 60, 6.0, BASE_SEED);
    let (_, res, tn) = rank21.full_512_metrics(&fit, &split);
    println!(
        "Split rank-21 input max coordinate={}",
        perturbed.iter().copied().map(f64::abs).fold(0.0, f64::max)
    );
    println!("Split rank-21 calibration residual={res:.6e} max_tn={tn:.6e} gpu_seconds={sec:.6}");
    assert!(res < 1e-13 && tn < 6.0);
    let (_, _, _, catalog) = build_all_catalog(oct);
    let source = catalog
        .iter()
        .find(|a| a.name == "V4_N1_S123_R24_6xfree_o4")
        .unwrap();
    let src = m76::load_hit_x_from_json(
        "runs/20261216-octonion-r23-spin8-sweep/results/V4_N1_S123_R24_6xfree_o4_hit.json",
    );
    let s = Ansatz::build_unconstrained(2, oct);
    let r = Ansatz::build_unconstrained(22, oct);
    let factors = source.eval_factors(&src);
    let regular: Vec<_> = factors[2..].iter().flatten().flatten().copied().collect();
    // Lift two known terms at the requested degree; the other 22 stay regular.
    for degree in [2, 3] {
        let mut initial = vec![0.0; (degree + 1) * s.n_vars + r.n_vars];
        for (k, f) in factors[..2].iter().enumerate() {
            for i in 0..8 {
                initial[degree * s.n_vars + k * 24 + i] = f[0][i];
                initial[k * 24 + 8 + i] = f[1][i];
                initial[k * 24 + 16 + i] = f[2][i];
            }
        }
        initial[(degree + 1) * s.n_vars..].copy_from_slice(&regular);
        for (i, v) in initial.iter_mut().enumerate() {
            *v += 2e-6 * ((BASE_SEED as usize + i) as f64).cos();
        }
        let (fit, weighted, gpu) = laurent(
            degree as i32,
            &s,
            &r,
            1,
            1,
            0,
            90,
            BASE_SEED + degree as u64,
            Some(&initial),
        );
        let residual = laurent_full(degree, &s, &r, &fit, oct);
        println!(
            "Laurent degree={degree} rank=24 residuals={residual:?} weighted={weighted:.6e} gpu_seconds={gpu:.6}"
        );
        assert!(residual.iter().all(|&x| x < 1e-13));
    }
}

pub fn command(oct: &OctTables, args: &[String]) {
    match args.first().map(String::as_str) {
        Some("curve-rel") => crate::final_cpu::curve_relations(oct),
        Some("report") => crate::final_report::export(),
        Some("self-check") => crate::final_hits::self_check(oct),
        Some("cpu") => {
            crate::final_cpu::run(oct, args[1].parse().unwrap(), args[2].parse().unwrap())
        }
        Some("wave") => wave_run(args[1].parse().unwrap(), args[2].parse().unwrap()),
        Some("gpu") => {
            assert_eq!(unsafe { oct_gpu_init_blocking() }, 0);
            gpu_work(oct, args[1].parse().unwrap(), args[2].parse().unwrap());
        }
        Some("autopsy") => {
            assert_eq!(unsafe { oct_gpu_init_blocking() }, 0);
            caps_autopsy(oct);
        }
        Some("calibrate") => {
            assert_eq!(unsafe { oct_gpu_init_blocking() }, 0);
            calibration(oct);
        }
        _ => panic!("expected oct-final calibrate"),
    }
}

fn append(path: &str, line: &str) {
    let mut file = std::fs::OpenOptions::new()
        .append(true)
        .create(true)
        .open(path)
        .unwrap();
    writeln!(file, "{line}").unwrap();
}

fn caps_autopsy(oct: &OctTables) {
    let (_, _, mut r23, _) = build_all_catalog(oct);
    let (_, mut hurwitz, _) = nonmonomial::build_nonmonomial_catalog(oct);
    r23.append(&mut hurwitz);
    let historical = std::fs::read_to_string("work/oct-4090/sweep_r23_results.jsonl").unwrap();
    let mut names: Vec<_> = historical
        .lines()
        .filter(|l| {
            l.contains("BORDER_RANK_SWAMP")
                && (l.contains("\"group\":\"C2_N1\"") || l.contains("\"group\":\"C2_RN1\""))
        })
        .filter_map(|l| crate::final_cpu::field(l, "name"))
        .collect();
    names.extend(
        r23.iter()
            .filter(|a| a.group_name == "HURW_C2_NV" && !a.name.contains("9xfree_5xbal"))
            .map(|a| a.name.clone()),
    );
    assert_eq!(names.len(), 8, "expected the eight historical swamps");
    let path = format!("{WORK}/autopsy.jsonl");
    let _ = std::fs::remove_file(&path);
    let _ = std::fs::remove_file(format!("{WORK}/autopsy-centers.jsonl"));
    for (n, name) in names.iter().enumerate() {
        let a = r23.iter().find(|a| &a.name == name).unwrap();
        let seed = BASE_SEED + (n * 10_000) as u64;
        let mut x = run_gpu_batch(a, oct, 2048, 200, 64, 200, 8.0, 1e-5, 0.65, seed).best_x;
        let mut norms = Vec::new();
        let mut residuals = Vec::new();
        let caps = [8., 16., 32., 64., 128.];
        for (i, &bound) in caps.iter().enumerate() {
            if i != 0 {
                // Refine from the preceding cap and several small deterministic
                // perturbations. Keep term labels linked along the path.
                let seeds = (0..32)
                    .flat_map(|k| {
                        x.iter().enumerate().map(move |(j, &v)| {
                            v + if k == 0 {
                                0.
                            } else {
                                0.003 * ((seed as usize + k * 127 + j * 27) as f64).sin()
                            }
                        })
                    })
                    .collect::<Vec<_>>();
                let (next, _) = seeded(a, &seeds, 120, bound, seed + i as u64);
                x.copy_from_slice(&next[..a.n_vars]);
            }
            let (_, res, tn) = a.full_512_metrics(&x, oct);
            let f = a.eval_factors(&x);
            norms.push(
                f.iter()
                    .map(|t| t.map(|v| v.iter().map(|x| x * x).sum::<f64>().sqrt()))
                    .collect::<Vec<_>>(),
            );
            residuals.push((res, tn));
            append(
                &format!("{WORK}/autopsy-centers.jsonl"),
                &format!(
                    "{{\"ansatz\":\"{name}\",\"cap\":{bound},\"res_linf\":{res:e},\"x\":{x:?}}}"
                ),
            );
        }
        let log2_caps = [3., 4., 5., 6., 7.];
        let gamma: Vec<[f64; 3]> = (0..23)
            .map(|k| {
                std::array::from_fn(|m| {
                    (0..5)
                        .map(|i| (log2_caps[i] - 5.) * norms[i][k][m].max(1e-30).log2())
                        .sum::<f64>()
                        / 10.
                })
            })
            .collect();
        let residuals: Vec<_> = residuals.into_iter().map(|(r, t)| [r, t]).collect();
        append(
            &path,
            &format!(
                "{{\"ansatz\":\"{name}\",\"seed\":{seed},\"caps\":{caps:?},\"residual_and_tn\":{residuals:?},\"gamma\":{gamma:?}}}"
            ),
        );
        println!("Autopsy {name} complete");
    }
}

fn merged_split_seed(zorn: &[f64], i: usize, j: usize) -> Vec<f64> {
    let a = &zorn[i * 24..(i + 1) * 24];
    let b = &zorn[j * 24..(j + 1) * 24];
    let mut factors: [[f64; 8]; 3] = std::array::from_fn(|m| std::array::from_fn(|k| a[m * 8 + k]));
    for _ in 0..10 {
        for m in 0..3 {
            let n = (m + 1) % 3;
            let p = (m + 2) % 3;
            let dot = |src: &[f64], m: usize| {
                src[m * 8..(m + 1) * 8]
                    .iter()
                    .zip(factors[m])
                    .map(|(x, y)| x * y)
                    .sum::<f64>()
            };
            let (r, s) = (dot(a, n) * dot(a, p), dot(b, n) * dot(b, p));
            let out = std::array::from_fn::<_, 8, _>(|k| r * a[m * 8 + k] + s * b[m * 8 + k]);
            let norm = out.iter().map(|x| x * x).sum::<f64>().sqrt();
            if norm > 1e-20 {
                factors[m] = out.map(|x| x / norm);
                if m == 2 {
                    let scale = norm.cbrt();
                    for f in &mut factors {
                        for x in f {
                            *x *= scale;
                        }
                    }
                }
            }
        }
    }
    let mut x = Vec::new();
    for (k, t) in zorn.chunks_exact(24).enumerate() {
        if k == i {
            x.extend(factors.into_iter().flatten());
        } else if k != j {
            x.extend(t);
        }
    }
    x
}

fn has_r23_certificate() -> bool {
    std::fs::read_dir(WORK)
        .ok()
        .into_iter()
        .flatten()
        .filter_map(Result::ok)
        .filter(|f| {
            f.file_name().to_string_lossy().starts_with("gpu-kraw-")
                || f.file_name().to_string_lossy().starts_with("gpu-exact-")
        })
        .filter_map(|f| std::fs::read_to_string(f.path()).ok())
        .any(|s| {
            s.lines().next().is_some_and(|l| {
                (l.contains("\"track\":\"real-laurent\"") && l.contains("\"rank\":23,"))
                    || l.starts_with("track=real-laurent rank=23 ")
            })
        })
}

fn gpu_work(oct: &OctTables, wave: usize, seconds: u64) {
    let start = Instant::now();
    let (groups, _, r23, _) = build_all_catalog(oct);
    let (orth_groups, hurwitz, _) = nonmonomial::build_nonmonomial_catalog(oct);
    let (split, zorn) = split_control();
    let split_symmetries = if wave >= 5 {
        split_groups(&split)
    } else {
        Vec::new()
    };
    let split_hurwitz = (wave >= 5).then(|| nonmonomial::split_hurwitz_group(&split));
    let mut batch = 0usize;
    let path = format!("{WORK}/gpu-{wave}.jsonl");
    while start.elapsed().as_secs() < seconds {
        let seed = BASE_SEED + wave as u64 * 10_000_000 + batch as u64 * 4096;
        let mut layout = String::new();
        let mut coeff_residuals = Vec::new();
        let mut seed_source = String::from("random");
        let (track, rank, degree, singular, starts, res, tn, gpu_s, x, coeff) = if wave == 0 {
            let ans = r23.iter().find(|a| a.group_name == "C2_N1").unwrap();
            let starts = 4096;
            let fit = run_gpu_batch(ans, oct, starts, 130, 32, 55, 8.0, 1e-5, 0.65, seed);
            (
                "smoke-r23",
                23,
                0,
                0,
                starts,
                fit.best_res_linf,
                fit.best_max_tn,
                fit.gpu_time_s,
                fit.best_x,
                0.,
            )
        } else if wave <= 4 {
            let degree = 2 + (batch + wave) % 2;
            let rank = if has_r23_certificate() { 22 } else { 23 };
            let s_count = [3, 4, 6, 8, 12][(batch / 2 + wave) % 5];
            let split_group = [
                "C2_N1",
                "C2_RN1",
                "HURW_C2_NV",
                "C2_RHO",
                "C2_RM1",
                "C2_M1",
                "V4_N1_S123",
            ];
            let name = split_group[(batch / 2 + wave) % split_group.len()];
            let warm = if batch % 5 == 0 && rank == 23 {
                swamp_seed(degree, s_count, batch / 5 + wave, &r23, &hurwitz)
            } else {
                None
            };
            let eq_group = groups.iter().find(|g| g.name == name);
            let orth = orth_groups.iter().find(|g| g.name == name);
            let s = orth
                .and_then(|g| nonmonomial::hurwitz_nv_rank(g, s_count, oct))
                .or_else(|| {
                    eq_group.and_then(|g| {
                        crate::enumerate_partitions_for_rank(g, s_count, 1)
                            .into_iter()
                            .next()
                    })
                });
            let r = orth
                .and_then(|g| nonmonomial::hurwitz_nv_rank(g, rank - s_count, oct))
                .or_else(|| {
                    eq_group.and_then(|g| {
                        crate::enumerate_partitions_for_rank(g, rank - s_count, 1)
                            .into_iter()
                            .next()
                    })
                });
            let (s, r) = match (s, r) {
                (Some(s), Some(r)) if batch % 4 != 3 && warm.is_none() => (s, r),
                _ => (
                    Ansatz::build_unconstrained(s_count, oct),
                    Ansatz::build_unconstrained(rank - s_count, oct),
                ),
            };

            layout = format!("{}|{}", s.name, r.name);
            let starts = if warm.is_some() { 64 } else { 4096 };
            let initial = warm.map(|(x, source)| {
                seed_source = source;
                (0..starts)
                    .flat_map(|k| {
                        x.iter().enumerate().map(move |(j, &v)| {
                            if k == 0 {
                                v
                            } else {
                                v + 0.02 * ((seed as usize + j + 37 * k) as f64).sin()
                            }
                        })
                    })
                    .collect::<Vec<_>>()
            });
            let top = if initial.is_some() { starts } else { 24 };
            let (x, _, gpu) = laurent(
                degree as i32,
                &s,
                &r,
                starts,
                top,
                44,
                55,
                seed,
                initial.as_deref(),
            );
            coeff_residuals = laurent_full(degree, &s, &r, &x, oct);
            let res = coeff_residuals.iter().copied().fold(0., f64::max);
            let max = x.iter().map(|x| x.abs()).fold(0., f64::max);
            (
                "real-laurent",
                rank,
                degree,
                s_count,
                starts,
                res,
                0.,
                gpu,
                x,
                max,
            )
        } else if batch % 4 == 0 {
            let rank = if wave == 5 && batch == 0 { 21 } else { 20 };
            let ans = if rank == 21 {
                nonmonomial::split_hurwitz_rank(split_hurwitz.as_ref().unwrap(), rank, &split)
                    .unwrap()
            } else if (batch / 4 + wave) % 2 == 0 {
                let g = &split_symmetries[(batch / 4 + wave) % split_symmetries.len()];
                crate::enumerate_partitions_for_rank(g, rank, 1)
                    .into_iter()
                    .next()
                    .unwrap_or_else(|| Ansatz::build_unconstrained(rank, &split))
            } else {
                Ansatz::build_unconstrained(rank, &split)
            };
            layout = ans.name.clone();
            let starts = 4096;
            let fit = run_gpu_batch(
                &ans,
                &split,
                starts,
                100,
                32,
                75,
                [4., 8., 16., 32.][(batch / 4) % 4],
                1e-5,
                0.6,
                seed,
            );
            (
                "split-rank",
                rank,
                0,
                0,
                starts,
                fit.best_res_linf,
                fit.best_max_tn,
                fit.gpu_time_s,
                fit.best_x,
                0.,
            )
        } else if batch % 4 == 1 {
            let ans = Ansatz::build_unconstrained(20, &split);
            let starts = 128;

            let pairs: Vec<_> = (0..21)
                .flat_map(|i| (i + 1..21).map(move |j| (i, j)))
                .collect();
            let initial = (0..starts)
                .flat_map(|k| {
                    let (i, j) = pairs[(k + (batch / 4 + wave) * 113) % pairs.len()];
                    let seed_x = if k % 2 == 0 {
                        merged_split_seed(&zorn, i, j)
                    } else {
                        zorn.chunks_exact(24)
                            .enumerate()
                            .filter(|(i, _)| *i != k % 21)
                            .flat_map(|(_, term)| term.iter().copied())
                            .collect()
                    };
                    seed_x
                        .into_iter()
                        .enumerate()
                        .map(move |(j, a)| a + 0.03 * ((seed as usize + j + k * 79) as f64).sin())
                })
                .collect::<Vec<_>>();
            seed_source = "Zorn21-removal-or-merge".into();
            let bound = [4., 8., 16., 32.][(batch / 4 + wave) % 4];
            let (fits, sec) = seeded(&ans, &initial, 100, bound, seed);
            let x = fits[..ans.n_vars].to_vec();
            let (_, res, tn) = ans.full_512_metrics(&x, &split);
            ("split-zorn-descent", 20, 0, 0, starts, res, tn, sec, x, 0.)
        } else if batch % 4 == 2 {
            let a = Ansatz::build_unconstrained(20, oct);
            let empty = Ansatz::build_unconstrained(0, oct);
            let starts = if (batch / 4 + wave) % 2 == 0 {
                48
            } else {
                4096
            };
            let initial = (starts == 48).then(|| {
                (0..starts)
                    .flat_map(|k| {
                        complex_zorn_seed(&zorn, Some(k % 21))
                            .into_iter()
                            .enumerate()
                            .map(move |(j, v)| {
                                v + 0.025 * ((seed as usize + j + k * 79) as f64).sin()
                            })
                    })
                    .collect::<Vec<_>>()
            });
            let (x, _, gpu) = laurent(
                -1,
                &a,
                &empty,
                starts,
                starts.min(48),
                48,
                85,
                seed,
                initial.as_deref(),
            );
            let res = complex_full(&a, &x, oct);
            let max = x.iter().map(|x| x.abs()).fold(0., f64::max);
            ("complex-rank", 20, 0, 0, starts, res, 0., gpu, x, max)
        } else {
            let rank = 20 - (batch / 4 + wave) % 3;
            let degree = 1 + (batch / 4) % 2;
            let s_count = [3, 4, 6, 8][(batch / 4 + wave) % 4];
            let group = &split_symmetries[(batch / 4 + wave) % split_symmetries.len()];

            let dyadic = split_hurwitz.as_ref().unwrap();
            let ds = nonmonomial::split_hurwitz_rank(dyadic, s_count, &split);
            let dr = nonmonomial::split_hurwitz_rank(dyadic, rank - s_count, &split);
            let s = crate::enumerate_partitions_for_rank(group, s_count, 1)
                .into_iter()
                .next();
            let r = crate::enumerate_partitions_for_rank(group, rank - s_count, 1)
                .into_iter()
                .next();
            let (s, r) = match (ds, dr, s, r) {
                (Some(s), Some(r), _, _) => (s, r),
                (_, _, Some(s), Some(r)) if (batch / 4 + wave) % 2 == 0 => (s, r),
                _ => (
                    Ansatz::build_unconstrained(s_count, &split),
                    Ansatz::build_unconstrained(rank - s_count, &split),
                ),
            };
            layout = format!("{}|{}", s.name, r.name);
            let starts = 4096;
            let (x, _, gpu) = laurent(degree as i32, &s, &r, starts, 24, 50, 60, seed, None);
            coeff_residuals = laurent_full(degree, &s, &r, &x, &split);
            let res = coeff_residuals.iter().copied().fold(0., f64::max);
            let max = x.iter().map(|x| x.abs()).fold(0., f64::max);
            (
                "split-laurent",
                rank,
                degree,
                s_count,
                starts,
                res,
                0.,
                gpu,
                x,
                max,
            )
        };
        let row = format!(
            "{{\"track\":\"{track}\",\"batch\":{batch},\"layout\":\"{layout}\",\"seed_source\":\"{seed_source}\",\"rank\":{rank},\"degree\":{degree},\"singular\":{singular},\"seed\":{seed},\"starts\":{starts},\"res_linf\":{res:.9e},\"tn\":{tn:.8},\"max_coeff\":{coeff:.8},\"coeff_res_linf\":{coeff_residuals:?},\"gpu_seconds\":{gpu_s:.6}}}"
        );
        append(&path, &row);
        if res < 1e-11 && x.iter().all(|v| v.is_finite() && v.abs() < 20.) {
            append(
                &format!("{WORK}/gpu-hits-{wave}.jsonl"),
                &format!("{{\"meta\":{row},\"x\":{x:?}}}"),
            );
        }
        println!("{row}");
        batch += 1;
    }
}

fn host_cpu() -> (u64, u64) {
    let stat = std::fs::read_to_string("/proc/stat").unwrap();
    let cpu: Vec<u64> = stat
        .lines()
        .next()
        .unwrap()
        .split_whitespace()
        .skip(1)
        .take(8)
        .map(|x| x.parse().unwrap())
        .collect();
    (cpu.iter().sum(), cpu[3] + cpu[4])
}

fn health() {
    use std::process::Command;
    for (command, args) in [
        (
            "nvidia-smi",
            vec![
                "--query-gpu=name,memory.free,utilization.gpu",
                "--format=csv",
            ],
        ),
        ("df", vec!["-h", "."]),
        ("df", vec!["-ih", "."]),
        ("free", vec!["-h"]),
    ] {
        let output = Command::new(command).args(&args).output().unwrap();
        assert!(output.status.success());
        let data = String::from_utf8(output.stdout).unwrap();
        print!("{data}");
        if command == "df" {
            let used = data
                .lines()
                .last()
                .unwrap()
                .split_whitespace()
                .nth(4)
                .unwrap()
                .trim_end_matches('%')
                .parse::<u32>()
                .unwrap();
            let limit = if args[0] == "-h" { 80 } else { 70 };
            assert!(used < limit);
        }
    }
    let mem = std::fs::read_to_string("/proc/meminfo").unwrap();
    let available: u64 = mem
        .lines()
        .find(|l| l.starts_with("MemAvailable:"))
        .unwrap()
        .split_whitespace()
        .nth(1)
        .unwrap()
        .parse()
        .unwrap();
    assert!(available > 16 * 1024 * 1024);
}

fn wave_run(wave: usize, seconds: u64) {
    use std::process::{Command, Stdio};
    health();
    let exe = std::env::current_exe().unwrap();
    let number = wave.to_string();
    let requested = seconds.to_string();
    let log =
        |lane| Stdio::from(std::fs::File::create(format!("{WORK}/{lane}-{wave}.log")).unwrap());
    let stop = format!("{WORK}/stop-cpu-{wave}");
    if std::path::Path::new(&stop).exists() {
        std::fs::remove_file(&stop).unwrap();
    }
    let (total_start, idle_start) = host_cpu();
    let start = Instant::now();
    let mut cpu = Command::new("nice")
        .args(["-n", "10"])
        .arg(&exe)
        .args(["oct-final", "cpu", &number, &(seconds + 3600).to_string()])
        .stdout(log("cpu-run"))
        .stderr(log("cpu-errors"))
        .spawn()
        .unwrap();
    let mut gpu = Command::new(&exe)
        .args(["oct-final", "gpu", &number, &requested])
        .stdout(log("gpu-run"))
        .stderr(log("gpu-errors"))
        .spawn()
        .unwrap();
    let mut samples = Vec::new();
    let gpu_status = loop {
        if let Some(status) = gpu.try_wait().unwrap() {
            break status;
        }
        if let Some(status) = cpu.try_wait().unwrap() {
            eprintln!("CPU lane exited during GPU work: {status}");
            gpu.kill().ok();
            break gpu.wait().unwrap();
        }
        let output = Command::new("nvidia-smi")
            .args([
                "--query-gpu=utilization.gpu",
                "--format=csv,noheader,nounits",
            ])
            .output()
            .unwrap();
        if let Ok(value) = String::from_utf8_lossy(&output.stdout)
            .lines()
            .next()
            .unwrap_or("")
            .trim()
            .parse::<f64>()
        {
            samples.push(value);
        }
        std::thread::sleep(Duration::from_secs(1));
    };
    let wall = start.elapsed().as_secs_f64();
    let (total, idle) = host_cpu();
    std::fs::write(&stop, "GPU lane ended\n").unwrap();
    let cpu_status = cpu.wait().unwrap();
    let cpu_s = std::fs::read_to_string(format!("{WORK}/cpu-{wave}.seconds"))
        .unwrap_or_default()
        .lines()
        .map(|s| s.parse::<f64>().unwrap())
        .sum::<f64>();
    let gpu_util = samples.iter().sum::<f64>() / samples.len().max(1) as f64;
    let gpu_rows = std::fs::read_to_string(format!("{WORK}/gpu-{wave}.jsonl")).unwrap_or_default();
    let gpu_device_s = gpu_rows
        .lines()
        .filter_map(|l| crate::final_cpu::field(l, "gpu_seconds"))
        .map(|x| x.parse::<f64>().unwrap())
        .sum::<f64>();
    let starts = gpu_rows
        .lines()
        .filter_map(|l| crate::final_cpu::field(l, "starts"))
        .map(|x| x.parse::<u64>().unwrap())
        .sum::<u64>();
    let host_pct = 100. * (1. - (idle - idle_start) as f64 / (total - total_start).max(1) as f64);
    let eff = cpu_s / wall;
    let passed = gpu_status.success()
        && cpu_status.success()
        && gpu_util >= 85.
        && eff >= 11.
        && host_pct >= 80.
        && wall >= seconds as f64;
    let row = format!(
        "{{\"wave\":{wave},\"requested_seconds\":{seconds},\"wall_s\":{wall:.3},\"gpu_util_pct\":{gpu_util:.3},\"gpu_hours\":{:.6},\"gpu_device_event_s\":{gpu_device_s:.3},\"cpu_side_eff_par\":{eff:.3},\"cpu_thread_seconds\":{cpu_s:.3},\"host_cpu_pct\":{host_pct:.3},\"gpu_samples\":{},\"starts\":{starts},\"passed\":{passed}}}",
        wall * gpu_util / 360000.,
        samples.len()
    );
    println!("{row}");
    if passed {
        let dst = if wave == 0 {
            format!("{RUN}/results/smoke.jsonl")
        } else {
            format!("{RUN}/waves.jsonl")
        };
        append(&dst, &row);
    } else {
        append(&format!("{WORK}/failed-waves.jsonl"), &row);
        panic!("dual-lane gate failed");
    }
}

pub(crate) fn coordinates(line: &str) -> Option<Vec<f64>> {
    let v = line.split_once("\"x\":[")?.1.split_once(']')?.0;
    v.split(',').map(|s| s.trim().parse::<f64>().ok()).collect()
}

fn interpolate(nodes: &[f64], values: &[f64]) -> Vec<f64> {
    let mut result = vec![0.0; nodes.len()];
    for (i, &node) in nodes.iter().enumerate() {
        let mut basis = vec![values[i]];
        for (j, &other) in nodes.iter().enumerate() {
            if i == j {
                continue;
            }
            let scale = 1. / (node - other);
            basis.push(0.);
            for k in (1..basis.len()).rev() {
                basis[k] = (basis[k - 1] - other * basis[k]) * scale;
            }
            basis[0] *= -other * scale;
        }
        for (a, b) in result.iter_mut().zip(basis) {
            *a += b;
        }
    }
    result
}

fn swamp_seed(
    degree: usize,
    count: usize,
    index: usize,
    catalog: &[Ansatz],
    orth: &[Ansatz],
) -> Option<(Vec<f64>, String)> {
    use std::collections::BTreeMap;
    let input = std::fs::read_to_string(format!("{WORK}/autopsy-centers.jsonl")).ok()?;
    let mut data = BTreeMap::<String, Vec<(f64, Vec<f64>)>>::new();
    for line in input.lines() {
        let name = crate::final_cpu::field(line, "ansatz")?;
        let cap = crate::final_cpu::field(line, "cap")?.parse().ok()?;
        data.entry(name)
            .or_default()
            .push((cap, coordinates(line)?));
    }
    let complete: Vec<_> = data.iter().filter(|(_, c)| c.len() == 5).collect();
    if complete.is_empty() {
        return None;
    }
    let (name, centers) = complete[index % complete.len()];
    let ans = catalog.iter().chain(orth).find(|a| &a.name == name)?;
    let fac: Vec<_> = centers.iter().map(|(_, x)| ans.eval_factors(x)).collect();
    let norm = |a: &[f64; 8]| a.iter().map(|x| x * x).sum::<f64>().sqrt();
    let slopes: Vec<_> = (0..23)
        .map(|k| {
            [0, 1, 2].map(|m| {
                (norm(&fac[4][k][m]).max(1e-20) / norm(&fac[0][k][m]).max(1e-20)).log2() / 4.
            })
        })
        .collect();
    let mut order: Vec<_> = (0..23).collect();
    let score = |k: usize| slopes[k].into_iter().sum::<f64>();
    order.sort_by(|&a, &b| score(b).total_cmp(&score(a)));
    let nodes: Vec<_> = centers[4 - degree..].iter().map(|(b, _)| 16. / b).collect();
    let mut x = vec![0.; (degree + 1) * count * 24 + (23 - count) * 24];
    for (term, &k) in order[..count].iter().enumerate() {
        let mut power = [0; 3];
        for _ in 0..degree {
            let m = (0..3).max_by(|&i, &j| {
                (slopes[k][i] - power[i] as f64).total_cmp(&(slopes[k][j] - power[j] as f64))
            })?;
            power[m] += 1;
        }
        for m in 0..3 {
            for i in 0..8 {
                let values: Vec<_> = fac[4 - degree..]
                    .iter()
                    .zip(&nodes)
                    .map(|(v, &b)| v[k][m][i] * b.powi(power[m]))
                    .collect();
                for (p, value) in interpolate(&nodes, &values).into_iter().enumerate() {
                    x[p * count * 24 + term * 24 + m * 8 + i] = value.clamp(-5.4, 5.4);
                }
            }
        }
    }
    let offset = (degree + 1) * count * 24;
    for (i, &k) in order[count..].iter().enumerate() {
        for m in 0..3 {
            for j in 0..8 {
                x[offset + i * 24 + m * 8 + j] = fac[4][k][m][j].clamp(-5.4, 5.4);
            }
        }
    }
    Some((x, name.clone()))
}

pub(crate) fn split_groups(oct: &OctTables) -> Vec<crate::subgroups::GroupInfo> {
    use crate::oct::{
        SP, SymElem, close_group, compute_active_eqs, find_orbit_types, verify_t_invariance,
    };
    let conj = SP::diag([1, -1, -1, -1, -1, -1, -1, -1]);
    let rho = SymElem::new(conj, conj, conj, [1, 0, 2]);
    let a = SymElem::diag_g2([1, 1, 1, 1, -1, -1, -1, -1]);
    let b = SymElem::diag_g2([1, -1, 1, -1, 1, -1, 1, -1]);
    let moufang = SymElem::moufang(1, oct);
    let products = [
        ("SPLIT_C2_RHO", vec![rho]),
        ("SPLIT_C2_TWIST", vec![b.mul(moufang)]),
        ("SPLIT_V4_SIGN", vec![a, b]),
        ("SPLIT_V4_RHO_SIGN", vec![rho, a]),
        ("SPLIT_C4_MOUFANG", vec![moufang]),
    ];
    let mut groups = Vec::new();
    for (name, gens) in products {
        if let Some(elems) = close_group(&gens, 8) {
            if elems.iter().all(|&g| {
                verify_t_invariance(g, oct)
                    && g.m
                        .iter()
                        .all(|m| m.pi.iter().enumerate().all(|(i, &j)| (i < 4) == (j < 4)))
            }) {
                groups.push(crate::subgroups::GroupInfo {
                    name: name.into(),
                    desc: "Split norm-preserving signed isotopies".into(),
                    order: elems.len(),
                    active_eqs: compute_active_eqs(&elems, oct),
                    orbit_types: find_orbit_types(&elems),
                    elems,
                });
            }
        }
    }
    assert!(groups.len() >= 2);
    groups
}
