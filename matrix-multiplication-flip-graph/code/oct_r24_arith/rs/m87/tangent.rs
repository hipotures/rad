use super::{as_float, geometry, infinity, moufang, squared, Model, OctCtx, Rng, Solver, NV};
use crate::{inv_mat, mm, Q};

type Lie = [[[f64; 8]; 8]; 3];

pub fn generators(model: &Model) -> Vec<Lie> {
    let inverse = model.bases.each_ref().map(|m| inv_mat(m).unwrap());
    let units: Vec<Lie> = (1..8)
        .map(|k| {
            let [left, right, _] = moufang(std::array::from_fn(|i| Q::from_i(i128::from(i == k))));
            let twice = (0..8)
                .map(|i| {
                    (0..8)
                        .map(|j| left[i][j].add(right[i][j]).unwrap())
                        .collect()
                })
                .collect();
            [left, right, twice]
                .into_iter()
                .enumerate()
                .map(|(mode, m)| {
                    let conjugated =
                        mm(&mm(&inverse[mode], &m).unwrap(), &model.bases[mode]).unwrap();
                    std::array::from_fn(|i| std::array::from_fn(|j| as_float(conjugated[i][j])))
                })
                .collect::<Vec<_>>()
                .try_into()
                .unwrap()
        })
        .collect();
    let mut generators = units.clone();
    for i in 0..7 {
        for j in i + 1..7 {
            generators.push(std::array::from_fn(|mode| {
                std::array::from_fn(|a| {
                    std::array::from_fn(|b| {
                        (0..8)
                            .map(|k| {
                                units[i][mode][a][k] * units[j][mode][k][b]
                                    - units[j][mode][a][k] * units[i][mode][k][b]
                            })
                            .sum()
                    })
                })
            }));
        }
    }
    for g in &mut generators {
        let original = *g;
        for mode in 0..3 {
            let partner = if model.swap && mode < 2 {
                1 - mode
            } else {
                mode
            };
            for a in 0..8 {
                for b in 0..8 {
                    g[mode][a][b] += original[partner][a][b]
                        * (model.signs[mode][a] * model.signs[mode][b]) as f64;
                }
            }
        }
    }
    generators
}

fn subtract_projection(value: &mut [f64; NV], basis: &[[f64; NV]]) {
    for row in basis {
        let projection: f64 = value.iter().zip(row).map(|(&v, &b)| v * b).sum();
        for (v, b) in value.iter_mut().zip(row) {
            *v -= projection * b;
        }
    }
}

fn add_row(row: &[f64], basis: &mut Vec<[f64; NV]>) {
    let mut value: [f64; NV] = row.try_into().unwrap();
    let scale = squared(&value).sqrt();
    if scale < 1e-14 {
        return;
    }
    subtract_projection(&mut value, basis);
    subtract_projection(&mut value, basis);
    let remaining = squared(&value).sqrt();
    if remaining > scale * 1e-8 {
        for v in &mut value {
            *v /= remaining;
        }
        basis.push(value);
    }
}

fn quotient_constraints(
    solver: &mut Solver,
    model: &Model,
    x: &[f64; NV],
    generators: &[Lie],
) -> Vec<[f64; NV]> {
    model.evaluate(x, &mut solver.residual, Some(&mut solver.j));
    let mut basis = Vec::with_capacity(NV);
    for row in solver.j.chunks_exact(NV) {
        add_row(row, &mut basis);
    }
    for orbit in 0..12 {
        for mode in 0..2 {
            let mut field = [0.0; NV];
            for i in 0..8 {
                field[orbit * 24 + mode * 8 + i] = x[orbit * 24 + mode * 8 + i];
                field[orbit * 24 + 16 + i] = -x[orbit * 24 + 16 + i];
            }
            add_row(&field, &mut basis);
        }
    }
    for generator in generators {
        let field: [f64; NV] = std::array::from_fn(|i| {
            let mode = (i % 24) / 8;
            let coordinate = i % 8;
            let offset = i - coordinate;
            (0..8)
                .map(|j| generator[mode][coordinate][j] * x[offset + j])
                .sum()
        });
        add_row(&field, &mut basis);
    }
    basis
}

fn objective(x: &[f64; NV], scale: f64) -> f64 {
    x.iter()
        .map(|v| (std::f64::consts::PI * scale * v).sin().powi(2) + 0.002 * (v * v + 1e-8).sqrt())
        .sum()
}

fn chart(x: &[f64; NV]) -> ([f64; NV], [(usize, usize); 12]) {
    let mut mapped = *x;
    let mut pivots = [(0, 0); 12];
    for (r, term) in x.chunks_exact(24).enumerate() {
        let u = (0..8)
            .max_by(|&a, &b| term[a].abs().total_cmp(&term[b].abs()))
            .unwrap();
        let v = (8..16)
            .max_by(|&a, &b| term[a].abs().total_cmp(&term[b].abs()))
            .unwrap();
        pivots[r] = (u, v);
        for i in 0..8 {
            mapped[r * 24 + i] = term[i] / term[u];
            mapped[r * 24 + 8 + i] = term[i + 8] / term[v];
            mapped[r * 24 + 16 + i] = term[i + 16] * term[u] * term[v];
        }
    }
    (mapped, pivots)
}

fn chart_pullback(
    direction: &mut [f64; NV],
    x: &[f64; NV],
    mapped: &[f64; NV],
    pivots: [(usize, usize); 12],
) {
    let dot = |a: &[f64], b: &[f64]| a.iter().zip(b).map(|(&a, &b)| a * b).sum::<f64>();
    for (r, (p, q)) in pivots.into_iter().enumerate() {
        let start = 24 * r;
        let g = &mut direction[start..start + 24];
        let x = &x[start..start + 24];
        let y = &mapped[start..start + 24];
        let output = dot(&g[16..], &y[16..]);
        let du = (output - dot(&g[..8], &y[..8])) / x[p];
        let dv = (output - dot(&g[8..16], &y[8..16])) / x[q];
        for i in 0..8 {
            g[i] /= x[p];
            g[i + 8] /= x[q];
            g[i + 16] *= x[p] * x[q];
        }
        g[p] += du;
        g[q] += dv;
    }
}

pub struct Trajectory {
    pub point: [f64; NV],
    pub dimension: usize,
    pub accepted: usize,
    pub pinned: usize,
    pub max_snapped: usize,
    pub scale: u32,
    pub refined: Option<super::precision::Refined>,
    pub projective_chart: bool,
}

pub fn walk(
    ctx: &OctCtx,
    model: &Model,
    generators: &[Lie],
    mut x: [f64; NV],
    rng: &mut Rng,
    steps: usize,
    projective_chart: bool,
) -> Trajectory {
    let mut accepted = 0;
    let mut solver = Solver::new(model);
    let mut dimension = 0;
    let scale = [1, 2, 4, 8, 16, 32, 6, 12][rng.next_u64() as usize % 8];
    let mut max_snapped = 0;
    let mut pinned = 0;
    let mut refined = None;
    let s = f64::from(scale);
    let mut step = 0.025;

    for iteration in 0..steps {
        let basis = quotient_constraints(&mut solver, model, &x, generators);
        dimension = NV - basis.len();
        if dimension != 11 {
            break;
        }
        let (mapped, pivots) = if projective_chart {
            chart(&x)
        } else {
            (x, [(0, 0); 12])
        };
        let mut direction = mapped.map(|q| {
            let lattice = std::f64::consts::TAU * s * q;
            -(lattice.sin() + 0.002 * q / (q * q + 1e-8).sqrt())
        });
        if projective_chart {
            chart_pullback(&mut direction, &x, &mapped, pivots);
        }
        if iteration % 13 == 0 {
            for v in &mut direction {
                *v += 0.15 * rng.symmetric();
            }
        }
        subtract_projection(&mut direction, &basis);
        subtract_projection(&mut direction, &basis);
        let norm = squared(&direction).sqrt();
        if norm < 1e-12 {
            break;
        }
        let before = objective(&mapped, s);
        let mut trial = std::array::from_fn(|i| x[i] + step * direction[i] / norm);
        if solver.correct(model, &mut trial, 16, 0.0) && infinity(&solver.residual) < 1e-13 {
            let presented = if projective_chart {
                chart(&trial).0
            } else {
                trial
            };
            if objective(&presented, s) >= before {
                step *= 0.5;
                if step < 1e-7 {
                    break;
                }
                continue;
            }
            let factors = model.factors(&trial);
            let within_box = factors
                .iter()
                .all(|[u, v, w]| squared(u) * squared(v) * squared(w) < 225.0);
            if within_box {
                x = trial;
                accepted += 1;
                step = (step * 1.25).min(0.06);
                let snapped = presented
                    .iter()
                    .filter(|&&q| (q * s - (q * s).round()).abs() < 0.06)
                    .count();
                max_snapped = max_snapped.max(snapped);
                if snapped >= 188 {
                    let (count, attempt) = try_pin(ctx, model, &presented, scale);
                    pinned = pinned.max(count);
                    if let Some(attempt) = attempt {
                        if refined
                            .as_ref()
                            .is_none_or(|old: &super::precision::Refined| {
                                attempt.factors.is_some() || attempt.linf < old.linf
                            })
                        {
                            refined = Some(attempt);
                        }
                    }
                }
                continue;
            }
        }
        step *= 0.5;
        if step < 1e-7 {
            break;
        }
    }
    Trajectory {
        point: x,
        dimension,
        accepted,
        pinned,
        max_snapped,
        scale,
        refined,
        projective_chart,
    }
}

fn try_pin(
    ctx: &OctCtx,
    model: &Model,
    point: &[f64; NV],
    lattice: u32,
) -> (usize, Option<super::precision::Refined>) {
    let scale = f64::from(lattice);
    let mut trial = *point;
    let mut candidates: Vec<_> = (0..NV)
        .filter(|&i| (trial[i] * scale - (trial[i] * scale).round()).abs() < 0.06)
        .collect();
    let gap = |i: usize| (trial[i] * scale - (trial[i] * scale).round()).abs();
    candidates.sort_by(|&a, &b| gap(a).total_cmp(&gap(b)));
    let mut solver = Solver::new(model);
    let mut retained = 0;
    for chunk in candidates.chunks(8) {
        let mut next = trial;
        for &i in chunk {
            next[i] = (next[i] * scale).round() / scale;
        }
        let pinned = &candidates[..(retained + chunk.len())];
        if !solver.correct_pinned(model, &mut next, pinned, 20) {
            break;
        }
        let (residual, norm, _) = geometry(ctx, &model.factors(&next));
        if residual >= 1e-13 || norm >= 15.0 {
            break;
        }
        trial = next;
        retained += chunk.len();
    }
    let refinement = (retained > 0)
        .then(|| super::precision::refine(model, &trial, &candidates[..retained], lattice));
    (retained, refinement)
}
