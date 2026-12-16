//! Candidate queue checks for rank, Laurent, and complex GPU systems.
use crate::mp::{Fp, Pslq, pslq_power, solve_linear_fp};
use crate::oct::{Ansatz, OctTables};
use std::collections::BTreeMap;

type Polynomial = Vec<([usize; 3], i64)>;

struct System {
    polys: Vec<Polynomial>,
    rhs: Vec<i128>,
}

impl System {
    fn build(
        target: &OctTables,
        singular: &Ansatz,
        regular: &Ansatz,
        degree: usize,
        complex: bool,
    ) -> Self {
        let mut polys = Vec::new();
        let mut rhs = Vec::new();
        let n = singular.n_vars;
        let width = (degree + 1) * n;
        for power in 0..=degree {
            for a in 0..8 {
                for b in 0..8 {
                    for c in 0..8 {
                        let mut terms = BTreeMap::new();
                        let mut cubic =
                            |indices: [&[(usize, f64)]; 3], offset: [usize; 3], sign: i64| {
                                let scaled = |c: f64| {
                                    let c = c * 256.;
                                    assert_eq!(c, c.round(), "expected dyadic ansatz");
                                    c as i64
                                };
                                for &(i, u) in indices[0] {
                                    for &(j, v) in indices[1] {
                                        for &(k, w) in indices[2] {
                                            let mut vars =
                                                [i + offset[0], j + offset[1], k + offset[2]];
                                            vars.sort_unstable();
                                            *terms.entry(vars).or_insert(0_i64) +=
                                                sign * scaled(u) * scaled(v) * scaled(w);
                                        }
                                    }
                                }
                            };
                        for t in &singular.terms {
                            for i in 0..=degree {
                                for j in 0..=degree {
                                    let k = if complex {
                                        power ^ i ^ j
                                    } else {
                                        if i + j > power {
                                            continue;
                                        }
                                        power - i - j
                                    };
                                    let sign = if complex && i + j + k >= 2 { -1 } else { 1 };
                                    cubic(
                                        [&t.m[0][a], &t.m[1][b], &t.m[2][c]],
                                        [i * n, j * n, k * n],
                                        sign,
                                    )
                                }
                            }
                        }
                        if !complex && power == degree {
                            for t in &regular.terms {
                                cubic([&t.m[0][a], &t.m[1][b], &t.m[2][c]], [width; 3], 1)
                            }
                        }
                        let target_power = if complex { 0 } else { degree };
                        rhs.push(if power == target_power {
                            i128::from(target.t[a][b][c])
                        } else {
                            0
                        });
                        polys.push(terms.into_iter().filter(|(_, c)| *c != 0).collect());
                    }
                }
            }
        }
        Self { polys, rhs }
    }

    fn evaluate(&self, x: &[Fp]) -> Vec<Fp> {
        self.polys
            .iter()
            .zip(&self.rhs)
            .map(|(poly, &y)| {
                poly.iter()
                    .fold(Fp::ZERO, |s, &([i, j, k], c)| {
                        s + Fp::from_i64(c) * x[i] * x[j] * x[k]
                    })
                    .shl(-24)
                    - Fp::from_i128(y)
            })
            .collect()
    }

    fn exact(&self, x: &[i128], q: i128) -> bool {
        let Some(scale) = q.checked_pow(3).and_then(|v| v.checked_mul(1 << 24)) else {
            return false;
        };
        self.polys.iter().zip(&self.rhs).all(|(poly, &y)| {
            let lhs = poly.iter().try_fold(0i128, |s, &([i, j, k], c)| {
                let v = i128::from(c)
                    .checked_mul(x[i])?
                    .checked_mul(x[j])?
                    .checked_mul(x[k])?;
                s.checked_add(v)
            });
            lhs.is_some() && lhs == y.checked_mul(scale)
        })
    }

    fn f64_pivots(&self, x: &[f64]) -> (Vec<usize>, Vec<usize>) {
        let mut jac: Vec<_> = self
            .polys
            .iter()
            .map(|poly| {
                let mut j = vec![0.; x.len()];
                for &([a, b, c], f) in poly {
                    let f = f as f64 / 16777216.;
                    j[a] += f * x[b] * x[c];
                    j[b] += f * x[a] * x[c];
                    j[c] += f * x[a] * x[b];
                }
                j
            })
            .collect();
        let (m, n) = (jac.len(), x.len());
        let mut rows: Vec<_> = (0..m).collect();
        let mut cols: Vec<_> = (0..n).collect();
        let mut rank = 0;
        for k in 0..m.min(n) {
            let mut pivot = (k, k, 1e-8);
            for (i, row) in jac.iter().enumerate().skip(k) {
                for (j, &v) in row.iter().enumerate().skip(k) {
                    if v.abs() > pivot.2 {
                        pivot = (i, j, v.abs());
                    }
                }
            }
            if pivot.2 <= 1e-8 {
                break;
            }
            jac.swap(k, pivot.0);
            rows.swap(k, pivot.0);
            cols.swap(k, pivot.1);
            for row in &mut jac {
                row.swap(k, pivot.1);
            }
            let (top, rest) = jac.split_at_mut(k + 1);
            for row in rest {
                let factor = row[k] / top[k][k];
                for j in k + 1..n {
                    row[j] -= top[k][j] * factor;
                }
            }
            rank += 1;
        }
        rows.truncate(rank);
        cols.truncate(rank);
        (rows, cols)
    }

    fn polish(&self, seed: &[f64]) -> (Vec<Fp>, usize, f64) {
        let (rows, cols) = self.f64_pivots(seed);
        let mut indices = vec![None; seed.len()];
        for (i, &j) in cols.iter().enumerate() {
            indices[j] = Some(i);
        }
        let mut x: Vec<_> = seed.iter().copied().map(Fp::from_f64).collect();
        let mut log = 0.0;
        for _ in 0..8 {
            let residual = self.evaluate(&x);
            log = residual.iter().map(|v| v.log10_abs()).fold(-999., f64::max);
            if log < -145. {
                break;
            }
            let jac = rows
                .iter()
                .map(|&i| {
                    let mut row = vec![Fp::ZERO; cols.len()];
                    for &([a, b, c], f) in &self.polys[i] {
                        let factor = Fp::from_i64(f).shl(-24);
                        for (i, j, k) in [(a, b, c), (b, a, c), (c, a, b)] {
                            if let Some(q) = indices[i] {
                                row[q] += factor * x[j] * x[k];
                            }
                        }
                    }
                    row
                })
                .collect();
            let rhs = rows.iter().map(|&i| -residual[i]).collect();
            let Some(delta) = solve_linear_fp(jac, rhs) else {
                break;
            };
            if delta.iter().any(|d| d.abs() > Fp::ONE) {
                break;
            }
            for (&i, &d) in cols.iter().zip(&delta) {
                x[i] += d;
            }
        }
        (x, rows.len(), log)
    }
}

fn reconstruct(x: &[Fp]) -> Option<(Vec<i128>, i128)> {
    let rationals: Vec<_> = x
        .iter()
        .map(|&v| match pslq_power(v, 1) {
            Pslq::Relation(c, _) if c.len() == 2 => Some((-c[0], c[1])),
            _ => None,
        })
        .collect::<Option<_>>()?;
    let mut q = 1i128;
    for &(_, den) in &rationals {
        let (mut a, mut b) = (q, den);
        while b != 0 {
            (a, b) = (b, a % b);
        }
        q = q.checked_mul(den / a)?;
        if q > 1 << 30 {
            return None;
        }
    }
    let ints = rationals
        .iter()
        .map(|&(n, d)| n.checked_mul(q / d))
        .collect::<Option<_>>()?;
    Some((ints, q))
}

pub fn inspect(
    wave: usize,
    index: usize,
    line: &str,
    oct: &OctTables,
    split: &OctTables,
    groups: &[crate::subgroups::GroupInfo],
) -> String {
    use crate::final_cpu::field;
    let track = field(line, "track").unwrap();
    let number = |key| field(line, key).unwrap().parse::<usize>().unwrap();
    let rank = number("rank");
    let (degree, s) = (number("degree"), number("singular"));
    let complex = track == "complex-rank";
    let target = if track.starts_with("split") {
        split
    } else {
        oct
    };

    let split_groups = if track.starts_with("split") {
        crate::final_campaign::split_groups(split)
    } else {
        Vec::new()
    };
    let recover = |size, name: &str| {
        if name.is_empty() || name.starts_with("UNCONSTRAINED_") {
            return Ansatz::build_unconstrained(size, target);
        }
        if name.starts_with("HURW_C2_NV_") {
            let (groups, _, _) = crate::nonmonomial::build_nonmonomial_catalog(target);
            let group = groups.iter().find(|g| g.name == "HURW_C2_NV").unwrap();
            return crate::nonmonomial::hurwitz_nv_rank(group, size, target).unwrap();
        }
        groups
            .iter()
            .chain(&split_groups)
            .find(|g| name.starts_with(&format!("{}_R", g.name)))
            .and_then(|g| {
                crate::enumerate_partitions_for_rank(g, size, 8)
                    .into_iter()
                    .find(|a| a.name == name)
            })
            .expect("recorded equivariant layout disappeared")
    };
    let layout = field(line, "layout").unwrap_or_default();
    let (order, singular, regular) = if complex {
        (
            1,
            Ansatz::build_unconstrained(rank, target),
            Ansatz::build_unconstrained(0, target),
        )
    } else if degree == 0 {
        (
            0,
            recover(rank, &layout),
            Ansatz::build_unconstrained(0, target),
        )
    } else {
        let (sn, rn) = layout.split_once('|').unwrap_or(("", ""));
        (degree, recover(s, sn), recover(rank - s, rn))
    };
    let x = crate::final_campaign::coordinates(line).unwrap();
    assert_eq!(x.len(), (order + 1) * singular.n_vars + regular.n_vars);
    let system = System::build(target, &singular, &regular, order, complex);
    let (polished, rank_j, residual) = system.polish(&x);
    let exact = reconstruct(&polished).filter(|(x, q)| system.exact(x, *q));
    let certified = exact.is_some();
    let mut contraction = None;
    if residual < -120. {
        if let Some((k, radius, rows, cols, center, inverse)) = certify(&system, &polished) {
            contraction = Some(k as f64 * 2f64.powi(-56));
            std::fs::write(format!("work/oct-4090/oct-final/gpu-kraw-{wave}-{index}.txt"),format!("{line}\nk56={k} radius56={radius}\nrows={rows:?}\ncols={cols:?}\ncenter28={center:?}\ninverse20={inverse:?}\n")).unwrap();
        }
    }
    if let Some((x, q)) = exact {
        std::fs::write(
            format!("work/oct-4090/oct-final/gpu-exact-{wave}-{index}.txt"),
            format!("track={track} rank={rank} degree={degree} denominator={q}\n{x:?}\n"),
        )
        .unwrap();
    }
    let k = contraction.map_or("null".into(), |x| format!("{x:.9e}"));
    format!(
        "{{\"track\":\"{track}\",\"rank\":{rank},\"degree\":{degree},\"gpu_hit_index\":{index},\"all_equations\":{},\"slice_rank\":{rank_j},\"log10_res\":{residual:.6},\"exact_q\":{certified},\"krawczyk_K\":{k}}}",
        system.polys.len()
    )
}

/// Exact cubic Krawczyk check. Require symbolic coverage of the full system by
/// the selected rows, since a root of a proper subsystem is insufficient.
fn certify(
    system: &System,
    x: &[Fp],
) -> Option<(
    u128,
    u128,
    Vec<usize>,
    Vec<usize>,
    Vec<i128>,
    Vec<Vec<i128>>,
)> {
    use std::collections::BTreeSet;
    let (rows, cols) = system.f64_pivots(&x.iter().map(|v| v.to_f64()).collect::<Vec<_>>());
    let equations: BTreeSet<_> = rows
        .iter()
        .map(|&i| (&system.polys[i], system.rhs[i]))
        .collect();
    for (p, &y) in system.polys.iter().zip(&system.rhs) {
        if p.is_empty() && y == 0 {
            continue;
        }
        if !equations.contains(&(p, y)) {
            let negative = p.iter().map(|&(i, c)| (i, -c)).collect();
            if !equations.contains(&(&negative, -y)) {
                return None;
            }
        }
    }
    let n = rows.len();
    let center: Vec<_> = x.iter().map(|v| v.shl(28).round_i128()).collect();
    let mut index = vec![None; x.len()];
    for (j, &i) in cols.iter().enumerate() {
        index[i] = Some(j);
    }
    let mut f = vec![0i128; n];
    let mut j = vec![vec![0i128; n]; n];
    for (i, &r) in rows.iter().enumerate() {
        f[i] = system.rhs[r].checked_mul(-(1i128 << 108))?;
        for &([a, b, c], p) in &system.polys[r] {
            let local = i128::from(p);
            let mul = |a: usize, b: usize| local.checked_mul(center[a])?.checked_mul(center[b]);
            f[i] = f[i].checked_add(mul(a, b)?.checked_mul(center[c])?)?;
            for (p, a, b) in [(a, b, c), (b, a, c), (c, a, b)] {
                if let Some(k) = index[p] {
                    j[i][k] = j[i][k].checked_add(mul(a, b)?)?;
                }
            }
        }
    }
    let inverse = crate::m76::invert_f64_matrix(
        j.iter()
            .map(|r| r.iter().map(|&v| v as f64 * 2f64.powi(-80)).collect())
            .collect(),
    )?;
    let inverse: Vec<Vec<_>> = inverse
        .iter()
        .map(|r| {
            r.iter()
                .map(|&v| (v * 2f64.powi(20)).round() as i128)
                .collect()
        })
        .collect();
    let eta = inverse
        .iter()
        .map(|r| {
            r.iter()
                .zip(&f)
                .try_fold(0i128, |s, (&y, &f)| s.checked_add(y.checked_mul(f)?))
                .map(|x| x.unsigned_abs())
        })
        .collect::<Option<Vec<_>>>()?
        .into_iter()
        .max()?
        .div_ceil(1 << 72);
    let radius = eta.checked_mul(8)?.max(1 << 28);
    let radius_28 = radius.div_ceil(1 << 28);
    let mut a = 0;
    for (i, row) in inverse.iter().enumerate() {
        let mut size = 0u128;
        for k in 0..n {
            let dot = row
                .iter()
                .zip(&j)
                .try_fold(0i128, |s, (&y, j)| s.checked_add(y.checked_mul(j[k])?))?;
            let delta = if i == k {
                (1i128 << 100).checked_sub(dot)?
            } else {
                dot
            };
            size = size.checked_add(delta.unsigned_abs())?;
        }
        a = a.max(size);
    }
    let l: Vec<u128> = rows
        .iter()
        .map(|&i| {
            system.polys[i]
                .iter()
                .try_fold(0u128, |mut s, &([a, b, c], v)| {
                    for (p, a, b) in [(a, b, c), (b, a, c), (c, a, b)] {
                        if index[p].is_some() {
                            let bound = center[a]
                                .unsigned_abs()
                                .checked_add(center[b].unsigned_abs())?
                                .checked_add(radius_28)?;
                            s = s.checked_add(u128::from(v.unsigned_abs()).checked_mul(bound)?)?;
                        }
                    }
                    Some(s)
                })
        })
        .collect::<Option<_>>()?;
    let lipschitz = inverse
        .iter()
        .map(|r| {
            r.iter().zip(&l).try_fold(0u128, |s, (&y, &l)| {
                s.checked_add(y.unsigned_abs().checked_mul(l)?)
            })
        })
        .collect::<Option<Vec<_>>>()?
        .into_iter()
        .max()?;
    let k = a
        .div_ceil(1 << 44)
        .checked_add(lipschitz.checked_mul(radius_28)?.div_ceil(1 << 44))?;
    if k >= 1 << 56 || eta.checked_add(k.checked_mul(radius)?.div_ceil(1 << 56))? > radius {
        return None;
    }
    Some((k, radius, rows, cols, center, inverse))
}
