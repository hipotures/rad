mod arithmetic;
pub mod geometry;
pub mod planes;
mod precision;
mod tangent;
mod telemetry;
pub mod wave;
use crate::{cd_mul, inv_mat, mm, OctCtx, Q};
use rayon::prelude::*;
use serde_json::{json, Value};
use std::io::Write;
use std::time::Instant;

type Matrix = Vec<Vec<Q>>;
type Factors = [[f64; 8]; 3];
const NV: usize = 288;

pub struct Model {
    pub name: &'static str,
    swap: bool,
    signs: [[i128; 8]; 3],
    input_permutation: [[usize; 8]; 3],
    bases: [Matrix; 3],
    equations: Vec<Equation>,
}

struct Equation {
    first: [usize; 3],
    second: [usize; 3],
    sign: i128,
    target: Q,
}

fn identity() -> Matrix {
    (0..8)
        .map(|i| (0..8).map(|j| Q::from_i(i128::from(i == j))).collect())
        .collect()
}

fn diagonal(signs: [i128; 8]) -> Matrix {
    let mut result = identity();
    for i in 0..8 {
        result[i][i] = Q::from_i(signs[i]);
    }
    result
}

fn eigenbasis(matrix: &Matrix) -> (Matrix, [i128; 8]) {
    let mut columns = Vec::new();
    let mut signs = Vec::new();
    for sign in [1, -1] {
        let shifted = (0..8)
            .map(|i| {
                (0..8)
                    .map(|j| {
                        matrix[i][j]
                            .sub(Q::from_i(if i == j { sign } else { 0 }))
                            .unwrap()
                    })
                    .collect()
            })
            .collect::<Matrix>();
        for vector in crate::nullspace(&shifted).unwrap() {
            columns.push(vector);
            signs.push(sign);
        }
    }
    assert_eq!(columns.len(), 8);
    (crate::mt(&columns), signs.try_into().unwrap())
}

fn moufang(unit: [Q; 8]) -> [Matrix; 3] {
    let mut matrices = [identity(), identity(), identity()];
    for j in 0..8 {
        let basis = std::array::from_fn::<_, 8, _>(|i| Q::from_i(i128::from(i == j)));
        let left = cd_mul(&unit, &basis);
        let right = cd_mul(&basis, &unit);
        let both = cd_mul(&left, &unit);
        for i in 0..8 {
            matrices[0][i][j] = left[i];
            matrices[1][i][j] = right[i];
            matrices[2][i][j] = both[i];
        }
    }
    matrices
}

fn as_float(q: Q) -> f64 {
    q.n as f64 / q.d as f64
}

pub fn models(ctx: &OctCtx) -> Vec<Model> {
    let conjugation = diagonal([1, -1, -1, -1, -1, -1, -1, -1]);
    let s246 = diagonal([1, -1, 1, -1, 1, -1, 1, -1]);
    let e1 = moufang(std::array::from_fn(|i| Q::from_i(i128::from(i == 1))));
    let hurwitz = moufang(std::array::from_fn(|i| {
        if i % 2 == 1 {
            Q::new(1, 2).unwrap()
        } else {
            Q::ZERO
        }
    }));
    let rho_product = |m: &[Matrix; 3]| {
        [
            mm(&conjugation, &m[1]).unwrap(),
            mm(&conjugation, &m[0]).unwrap(),
            mm(&conjugation, &m[2]).unwrap(),
        ]
    };
    [
        (
            "C2_RHO",
            true,
            [
                conjugation.clone(),
                conjugation.clone(),
                conjugation.clone(),
            ],
        ),
        ("C2_RM1", true, rho_product(&e1)),
        ("HURW_C2_RHO_MV", true, rho_product(&hurwitz)),
        ("C2_N1", false, e1.map(|m| mm(&s246, &m).unwrap())),
    ]
    .into_iter()
    .map(|(name, swap, generator)| {
        let permutation = if swap { [1, 0, 2] } else { [0, 1, 2] };
        let mut bases = [identity(), identity(), identity()];
        let mut signs = [[1; 8]; 3];
        if swap {
            bases[1] = generator[1].clone();
        }
        for mode in if swap { 2 } else { 0 }..3 {
            (bases[mode], signs[mode]) = eigenbasis(&generator[mode]);
        }
        for mode in 0..3 {
            let lhs = mm(&generator[mode], &bases[permutation[mode]]).unwrap();
            let rhs = mm(&bases[mode], &diagonal(signs[mode])).unwrap();
            assert_eq!(lhs, rhs, "{name} conjugation check");
        }
        let inverse = bases.each_ref().map(|m| inv_mat(m).unwrap());
        let mut tensor: Vec<Q> = ctx.tf.iter().flatten().flatten().copied().collect();
        for mode in 0..3 {
            let stride = [64, 8, 1][mode];
            tensor = (0..512)
                .map(|row| {
                    let coordinate = (row / stride) % 8;
                    let origin = row - coordinate * stride;
                    (0..8).fold(Q::ZERO, |sum, i| {
                        sum.add(
                            inverse[mode][coordinate][i]
                                .mul(tensor[origin + i * stride])
                                .unwrap(),
                        )
                        .unwrap()
                    })
                })
                .collect();
        }
        let mut equations = Vec::new();
        for i in 0..8 {
            for j in 0..8 {
                for k in 0..8 {
                    let sign = signs[0][i] * signs[1][j] * signs[2][k];
                    let (p, q) = if swap { (j, i) } else { (i, j) };
                    let target = tensor[64 * i + 8 * j + k];
                    assert_eq!(
                        target,
                        tensor[64 * p + 8 * q + k].mul(Q::from_i(sign)).unwrap(),
                        "{name} exact tensor invariance at ({i},{j},{k})"
                    );
                    if (i, j) > (p, q) || ((i, j) == (p, q) && sign == -1) {
                        continue;
                    }
                    equations.push(Equation {
                        first: [i, 8 + j, 16 + k],
                        second: if swap {
                            [j, 8 + i, 16 + k]
                        } else {
                            [i, 8 + j, 16 + k]
                        },
                        sign,
                        target,
                    });
                }
            }
        }
        Model {
            name,
            swap,
            signs,
            input_permutation: std::array::from_fn(|_| std::array::from_fn(|i| i)),
            bases,
            equations,
        }
    })
    .collect()
}

fn native_n1(ctx: &OctCtx) -> Model {
    let s246 = [1, -1, 1, -1, 1, -1, 1, -1];
    let actions = [ctx.l1, ctx.r1, ctx.b1];
    let input_permutation =
        actions.map(|matrix| matrix.map(|row| row.iter().position(|q| q.n != 0).unwrap()));
    assert_eq!(input_permutation[2], std::array::from_fn(|i| i));
    let signs = std::array::from_fn(|m| {
        std::array::from_fn(|i| s246[i] * actions[m][i][input_permutation[m][i]].n)
    });
    let mut equations = Vec::new();
    for i in 0..8 {
        for j in 0..8 {
            let (a, b) = (input_permutation[0][i], input_permutation[1][j]);
            assert_ne!((i, j), (a, b));
            for k in 0..8 {
                let sign = signs[0][i] * signs[1][j] * signs[2][k];
                let target = ctx.tf[i][j][k];
                assert_eq!(target, ctx.tf[a][b][k].mul(Q::from_i(sign)).unwrap());
                if (i, j) < (a, b) {
                    equations.push(Equation {
                        first: [i, 8 + j, 16 + k],
                        second: [a, 8 + b, 16 + k],
                        sign,
                        target,
                    });
                }
            }
        }
    }
    Model {
        name: "C2_N1_native",
        swap: false,
        signs,
        input_permutation,
        bases: [identity(), identity(), identity()],
        equations,
    }
}

impl Model {
    fn evaluate(&self, x: &[f64], residual: &mut [f64], mut jacobian: Option<&mut [f64]>) {
        for (row, eq) in self.equations.iter().enumerate() {
            let mut value = -as_float(eq.target);
            let sign = eq.sign as f64;
            for (orbit, y) in x.chunks_exact(24).enumerate() {
                let [a, b, c] = eq.first;
                let [d, e, _] = eq.second;
                let first = y[a] * y[b];
                let second = sign * y[d] * y[e];
                value += (first + second) * y[c];
                if let Some(j) = jacobian.as_deref_mut() {
                    let start = row * NV + orbit * 24;
                    let j = &mut j[start..start + 24];
                    j.fill(0.0);
                    j[a] += y[b] * y[c];
                    j[b] += y[a] * y[c];
                    j[d] += sign * y[e] * y[c];
                    j[e] += sign * y[d] * y[c];
                    j[c] = first + second;
                }
            }
            residual[row] = value;
        }
    }

    fn factors(&self, x: &[f64]) -> Vec<Factors> {
        x.chunks_exact(24)
            .flat_map(|orbit| {
                [false, true].map(|partner| {
                    std::array::from_fn(|mode| {
                        let source = if partner && self.swap && mode < 2 {
                            1 - mode
                        } else {
                            mode
                        };
                        std::array::from_fn(|i| {
                            (0..8)
                                .map(|j| {
                                    let sign = if partner {
                                        self.signs[mode][j] as f64
                                    } else {
                                        1.0
                                    };
                                    let source_j = if partner {
                                        self.input_permutation[mode][j]
                                    } else {
                                        j
                                    };
                                    as_float(self.bases[mode][i][j])
                                        * orbit[8 * source + source_j]
                                        * sign
                                })
                                .sum()
                        })
                    })
                })
            })
            .collect()
    }
}

fn gram(jacobian: &[f64], rows: usize, n: usize, out: &mut [f64]) {
    assert_eq!(jacobian.len(), rows * n);
    assert_eq!(out.len(), rows * rows);
    // Matrixmultiply is single-threaded here. Rayon owns all job parallelism.
    unsafe {
        matrixmultiply::dgemm(
            rows,
            n,
            rows,
            1.0,
            jacobian.as_ptr(),
            n as isize,
            1,
            jacobian.as_ptr(),
            1,
            n as isize,
            0.0,
            out.as_mut_ptr(),
            rows as isize,
            1,
        );
    }
}

fn cholesky_solve(matrix: &mut [f64], rhs: &[f64], damping: f64, answer: &mut [f64]) -> bool {
    let n = rhs.len();
    for i in 0..n {
        let (previous, current) = matrix.split_at_mut(i * n);
        let row = &mut current[..n];
        row[i] += damping;
        for (j, other) in previous.chunks_exact(n).enumerate() {
            let dot: f64 = row[..j].iter().zip(other).map(|(a, b)| a * b).sum();
            row[j] = (row[j] - dot) / other[j];
        }
        let diagonal = row[i] - row[..i].iter().map(|x| x * x).sum::<f64>();
        if diagonal <= 0.0 || !diagonal.is_finite() {
            return false;
        }
        row[i] = diagonal.sqrt();
        let dot: f64 = row[..i].iter().zip(answer.iter()).map(|(a, b)| a * b).sum();
        answer[i] = (rhs[i] - dot) / row[i];
    }
    for i in (0..n).rev() {
        let dot: f64 = (i + 1..n).map(|j| matrix[j * n + i] * answer[j]).sum();
        answer[i] = (answer[i] - dot) / matrix[i * n + i];
    }
    true
}

fn infinity(values: &[f64]) -> f64 {
    values.iter().map(|x| x.abs()).fold(0.0, f64::max)
}

fn squared(values: &[f64]) -> f64 {
    values.iter().map(|x| x * x).sum()
}

struct Solver {
    j: Vec<f64>,
    g: Vec<f64>,
    work: Vec<f64>,
    residual: Vec<f64>,
    trial_residual: Vec<f64>,
    dual: Vec<f64>,
}

impl Solver {
    fn new(model: &Model) -> Self {
        let n = model.equations.len();
        Self {
            j: vec![0.0; n * NV],
            g: vec![0.0; n * n],
            work: vec![0.0; n * n],
            residual: vec![0.0; n],
            trial_residual: vec![0.0; n],
            dual: vec![0.0; n],
        }
    }

    fn correct(
        &mut self,
        model: &Model,
        x: &mut [f64; NV],
        iterations: usize,
        penalty: f64,
    ) -> bool {
        self.correct_with_pins(model, x, iterations, penalty, &[])
    }

    fn correct_pinned(
        &mut self,
        model: &Model,
        x: &mut [f64; NV],
        pinned: &[usize],
        iterations: usize,
    ) -> bool {
        self.correct_with_pins(model, x, iterations, 0.0, pinned)
    }

    fn correct_with_pins(
        &mut self,
        model: &Model,
        x: &mut [f64; NV],
        iterations: usize,
        penalty: f64,
        pinned: &[usize],
    ) -> bool {
        let mut damping = 0.1;
        let mut rhs = vec![0.0; self.residual.len()];
        for _ in 0..iterations {
            model.evaluate(x, &mut self.residual, Some(&mut self.j));
            if infinity(&self.residual) < 1.5e-15 {
                return true;
            }
            if !pinned.is_empty() {
                for row in self.j.chunks_exact_mut(NV) {
                    for &coordinate in pinned {
                        row[coordinate] = 0.0;
                    }
                }
            }
            let loss = squared(&self.residual) + penalty * squared(x);
            gram(&self.j, self.residual.len(), NV, &mut self.g);
            let mut accepted = false;
            for _ in 0..8 {
                self.work.copy_from_slice(&self.g);
                let shrink = penalty / (damping + penalty);
                for ((b, &r), row) in rhs
                    .iter_mut()
                    .zip(&self.residual)
                    .zip(self.j.chunks_exact(NV))
                {
                    *b = r - shrink * row.iter().zip(x.iter()).map(|(a, b)| a * b).sum::<f64>();
                }
                if cholesky_solve(&mut self.work, &rhs, damping + penalty, &mut self.dual) {
                    let mut trial = x.map(|v| v * (1.0 - shrink));
                    for (row, dual) in self.j.chunks_exact(NV).zip(&self.dual) {
                        for (z, derivative) in trial.iter_mut().zip(row) {
                            *z -= dual * derivative;
                        }
                    }
                    if infinity(&trial) < 10.0 {
                        model.evaluate(&trial, &mut self.trial_residual, None);
                        if squared(&self.trial_residual) + penalty * squared(&trial) < loss {
                            *x = trial;
                            damping = (damping * 0.25_f64).max(1e-12_f64);
                            accepted = true;
                            break;
                        }
                    }
                }
                damping *= 8.0;
            }
            if !accepted {
                break;
            }
        }
        model.evaluate(x, &mut self.residual, None);
        infinity(&self.residual) < 4e-15
    }
}

pub struct Rng(pub u64);
impl Rng {
    pub fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e3779b97f4a7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d049bb133111eb);
        z ^ (z >> 31)
    }
    fn symmetric(&mut self) -> f64 {
        (self.next_u64() >> 11) as f64 * (2.0 / (1_u64 << 53) as f64) - 1.0
    }
}

fn geometry(ctx: &OctCtx, factors: &[Factors]) -> (f64, f64, usize) {
    let mut residual = [0.0_f64; 512];
    let mut jacobian = vec![0.0_f64; 512 * 576];
    let mut max_norm = 0.0_f64;
    for (r, term) in factors.iter().enumerate() {
        let [u, v, w] = term;
        max_norm = max_norm.max((squared(u) * squared(v) * squared(w)).sqrt());
        for a in 0..8 {
            for b in 0..8 {
                for c in 0..8 {
                    let row = 64 * a + 8 * b + c;
                    residual[row] += u[a] * v[b] * w[c];
                    if r == factors.len() - 1 {
                        residual[row] -= as_float(ctx.tf[a][b][c]);
                    }
                    let offset = row * 576 + r * 24;
                    jacobian[offset + a] = v[b] * w[c];
                    jacobian[offset + 8 + b] = u[a] * w[c];
                    jacobian[offset + 16 + c] = u[a] * v[b];
                }
            }
        }
    }
    let linf = infinity(&residual);
    if linf >= 1e-14 || max_norm >= 15.0 {
        return (linf, max_norm, 0);
    }
    (linf, max_norm, numerical_rank(&mut jacobian, 576, 1e-8))
}

fn numerical_rank(matrix: &mut [f64], columns: usize, tol: f64) -> usize {
    let rows = matrix.len() / columns;
    let mut rank = 0;
    for c in 0..columns {
        let Some(p) = (rank..rows).max_by(|&a, &b| {
            matrix[a * columns + c]
                .abs()
                .total_cmp(&matrix[b * columns + c].abs())
        }) else {
            break;
        };
        let pivot = matrix[p * columns + c];
        if pivot.abs() < tol {
            continue;
        }
        for j in c..columns {
            matrix.swap(rank * columns + j, p * columns + j);
        }
        let (prior, remaining) = matrix.split_at_mut((rank + 1) * columns);
        let source = &prior[rank * columns..];
        for row in remaining.chunks_exact_mut(columns) {
            let factor = row[c] / pivot;
            for j in c + 1..columns {
                row[j] -= factor * source[j];
            }
        }
        rank += 1;
    }
    rank
}

pub fn harvest(ctx: &OctCtx, path: &str, seed: u64, attempts: usize, iterations: usize) -> Value {
    let models = models(ctx);
    let elapsed = Instant::now();
    let mut records = Vec::new();
    let mut output = std::io::BufWriter::new(
        std::fs::OpenOptions::new()
            .create_new(true)
            .write(true)
            .open(path)
            .unwrap(),
    );
    for block in (0..attempts).step_by(256) {
        let batch: Vec<_> = (block..(block + 256).min(attempts))
            .into_par_iter()
            .map(|i| {
                let cpu = crate::thread_cpu_sec();
                let model = &models[i % models.len()];
                let mut rng = Rng(seed + i as u64);
                let mut x = std::array::from_fn(|_| rng.symmetric() * 0.55);
                let mut solver = Solver::new(model);
                solver.correct(model, &mut x, iterations / 2, 0.002);
                solver.correct(model, &mut x, iterations / 2, 0.0);
                let reduced_linf = infinity(&solver.residual);
                let (linf, max_norm, rank) = if reduced_linf < 1e-10 {
                    geometry(ctx, &model.factors(&x))
                } else {
                    (reduced_linf, 0.0, 0)
                };
                let result = if rank == 489 {
                    point_record(model.name, seed + i as u64, &x, linf, max_norm)
                } else {
                    Value::Null
                };
                (
                    model.name,
                    rank,
                    result,
                    crate::thread_cpu_sec() - cpu,
                    linf,
                    max_norm,
                )
            })
            .collect();
        for (name, rank, hit, cpu, linf, max_norm) in batch {
            if !hit.is_null() {
                writeln!(output, "{hit}").unwrap();
            }
            records.push((name, rank, cpu, linf, max_norm));
        }
        output.flush().unwrap();
    }
    let wall = elapsed.elapsed().as_secs_f64();
    let cpu: f64 = records.iter().map(|r| r.2).sum();
    let groups: Vec<_> = models.iter().map(|m| {
        let mut ranks = std::collections::BTreeMap::new();
        let mut min_linf = 10.0_f64;
        let mut min_norm = None::<f64>;
        for &(_,rank,_,linf,norm) in records.iter().filter(|r| r.0 == m.name) {
            *ranks.entry(rank).or_insert(0_u32) += 1;
            min_linf = min_linf.min(linf);
            if norm > 0.0 {min_norm = Some(min_norm.unwrap_or(norm).min(norm));}
        }
        json!({"group":m.name,"active_equations":m.equations.len(),"signs":m.signs,"rank_histogram":ranks,"min_linf":min_linf,"min_max_term_norm":min_norm})
    }).collect();
    json!({"groups":groups,"seed_base":seed,"attempts":attempts,"iterations":iterations,
        "wall_sec":wall,"sum_cpu_sec":cpu,"eff_par":cpu/wall})
}

fn point_record(group: &str, seed: u64, x: &[f64], linf: f64, max_norm: f64) -> Value {
    json!({"group":group,"seed":seed,"x":x,"res_linf":linf,"max_term_norm":max_norm,"jacobian_rank":489,"moduli":11})
}
