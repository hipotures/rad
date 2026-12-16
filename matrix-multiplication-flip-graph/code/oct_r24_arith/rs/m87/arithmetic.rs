use super::{Equation, Model, Rng, NV};
use crate::{balance_diagonal_gauge, clear_vec8, solve_exact, OctCtx, Scheme, Q};
use num_bigint::BigInt;
use num_traits::ToPrimitive;

const ORBITS: usize = 12;
const WIDTH: usize = 20;
type Input = [[[i128; 8]; 2]; ORBITS];

pub fn binary_seed(model: &Model, rng: &mut Rng, pinned: usize) -> Option<Input> {
    let mut terms: Input = std::array::from_fn(|_| {
        std::array::from_fn(|_| std::array::from_fn(|_| i128::from(rng.next_u64() & 1)))
    });
    let weights: [u16; 3] = std::array::from_fn(|_| rng.next_u64() as u16);
    let mut system = [0u128; 96];
    let mut rank = 0;
    for eq in model.equations.iter().filter(|e| e.first[2] < 16 + pinned) {
        let [a, b, c] = eq.first;
        let [d, e, _] = eq.second;
        let mut row = (q_mod(eq.target, 2) as u128) << 96;
        for (r, term) in terms.iter().enumerate() {
            if weights[c - 16] & (1 << r) != 0 {
                row ^= (term[0][a] as u128) << (r * 8 + b - 8);
                row ^= (term[0][d] as u128) << (r * 8 + e - 8);
            }
        }
        loop {
            let pivot = row.trailing_zeros() as usize;
            if pivot == 96 {
                return None;
            }
            if pivot > 96 {
                break;
            }
            if system[pivot] == 0 {
                system[pivot] = row;
                rank += 1;
                break;
            }
            row ^= system[pivot];
        }
    }
    if rank == 0 {
        return None;
    }
    let mut solved = 1u128 << 96;
    for (i, &row) in system.iter().enumerate().rev() {
        let entry = if row == 0 {
            u128::from(rng.next_u64() & 1)
        } else {
            u128::from((row & solved).count_ones() % 2)
        };
        solved |= entry << i;
    }
    for (r, term) in terms.iter_mut().enumerate() {
        term[1] = std::array::from_fn(|i| ((solved >> (r * 8 + i)) & 1) as i128);
    }
    Some(terms)
}

struct Row {
    indices: [usize; 4],
    sign: i128,
    targets: Vec<Q>,
}

struct Block {
    slices: Vec<usize>,
    rows: Vec<Row>,
}

pub struct Completion {
    blocks: Vec<Block>,
    symmetric: Option<[[Q; 8]; 8]>,
}

fn q_mod(x: Q, p: i128) -> i128 {
    let d = x.d.rem_euclid(p);
    assert_ne!(d, 0);
    let (g, inverse, _) = crate::egcd128(d, p);
    assert_eq!(g, 1);
    let inverse = inverse.rem_euclid(p);
    (x.n.rem_euclid(p) * inverse) % p
}

impl Completion {
    pub fn new(model: &Model) -> Self {
        let blocks = [1, -1]
            .into_iter()
            .map(|sign| {
                let slices: Vec<_> = (0..8).filter(|&k| model.signs[2][k] == sign).collect();
                let first = *slices.first().unwrap();
                let rows = model
                    .equations
                    .iter()
                    .filter(|e| e.first[2] == 16 + first)
                    .map(
                        |&Equation {
                             first,
                             second,
                             sign,
                             ..
                         }| {
                            let targets = slices
                                .iter()
                                .map(|k| {
                                    model
                                        .equations
                                        .iter()
                                        .find(|e| e.first == [first[0], first[1], 16 + k])
                                        .unwrap()
                                        .target
                                })
                                .collect();
                            Row {
                                indices: [first[0], first[1] - 8, second[0], second[1] - 8],
                                sign,
                                targets,
                            }
                        },
                    )
                    .collect();
                Block { slices, rows }
            })
            .collect();
        let symmetric = model.swap.then(|| {
            std::array::from_fn(|i| {
                std::array::from_fn(|j| {
                    let [a, b] = [i.min(j), i.max(j)];
                    model
                        .equations
                        .iter()
                        .find(|eq| eq.first == [a, 8 + b, 16])
                        .unwrap()
                        .target
                })
            })
        });
        Self { blocks, symmetric }
    }

    pub fn pin_symmetric_field(&self, uv: &mut Input, p: i128, rng: &mut Rng) -> bool {
        let Some(target) = self.symmetric else {
            return false;
        };
        let half = q_mod(Q::new(1, 2).unwrap(), p);
        let mut frame = [[0i128; WIDTH]; 8];
        for i in 0..8 {
            for r in 0..ORBITS {
                frame[i][r] = uv[r][0][i].rem_euclid(p);
            }
            for j in i..8 {
                let skew = if i == j {
                    0
                } else {
                    i128::from(rng.next_u64()) % p
                };
                let sym = q_mod(target[i][j], p) * half;
                frame[i][ORBITS + j] = (sym + skew).rem_euclid(p);
                frame[j][ORBITS + i] = (sym - skew).rem_euclid(p);
            }
        }
        let mut pivots = [0; 8];
        let mut is_pivot = [false; ORBITS];
        let mut rank = 0;
        for c in 0..ORBITS {
            let Some(r) = (rank..8).find(|&r| frame[r][c] != 0) else {
                continue;
            };
            frame.swap(rank, r);
            let inverse = q_mod(Q::new(1, frame[rank][c]).unwrap(), p);
            for a in &mut frame[rank][c..] {
                *a = (*a * inverse) % p;
            }
            for r in 0..8 {
                if r == rank {
                    continue;
                }
                let factor = frame[r][c];
                for j in c..WIDTH {
                    frame[r][j] = (frame[r][j] - factor * frame[rank][j]).rem_euclid(p);
                }
            }
            pivots[rank] = c;
            is_pivot[c] = true;
            rank += 1;
            if rank == 8 {
                break;
            }
        }
        if rank != 8 {
            return false;
        }
        for i in 0..8 {
            for j in 0..8 {
                let free: i128 = (0..ORBITS)
                    .filter(|&r| !is_pivot[r])
                    .map(|r| frame[i][r] * uv[r][1][j])
                    .sum();
                uv[pivots[i]][1][j] = (frame[i][ORBITS + j] - free).rem_euclid(p);
            }
        }
        true
    }

    pub fn pin_symmetric_rational(
        &self,
        uv: &mut Input,
        point: &[f64; NV],
        denominator: i128,
    ) -> Option<()> {
        let target = self.symmetric?;
        let mut frame = [[Q::ZERO; WIDTH]; 8];
        let mut skew = [[Q::ZERO; 8]; 8];
        for i in 0..8 {
            for j in i + 1..8 {
                let cross: f64 = point
                    .chunks_exact(24)
                    .map(|x| 0.5 * (x[i] * x[8 + j] - x[j] * x[8 + i]) * x[16])
                    .sum();
                skew[i][j] = Q::new((cross * denominator as f64).round() as i128, denominator)?;
                skew[j][i] = skew[i][j].neg()?;
            }
        }
        for i in 0..8 {
            for r in 0..ORBITS {
                frame[i][r] = Q::from_i(uv[r][0][i]);
            }
            for j in 0..8 {
                frame[i][ORBITS + j] = target[i][j].div(Q::from_i(2))?.add(skew[i][j])?;
            }
        }
        let mut pivots = [0; 8];
        let mut is_pivot = [false; ORBITS];
        let mut rank = 0;
        for c in 0..ORBITS {
            let Some(r) = (rank..8)
                .filter(|&r| frame[r][c].n != 0)
                .min_by_key(|&r| (frame[r][c].n.unsigned_abs(), frame[r][c].d))
            else {
                continue;
            };
            frame.swap(rank, r);
            let divisor = frame[rank][c];
            for a in &mut frame[rank][c..] {
                *a = a.div(divisor)?;
            }
            for r in 0..8 {
                if r == rank || frame[r][c].n == 0 {
                    continue;
                }
                let factor = frame[r][c];
                for j in c..WIDTH {
                    frame[r][j] = frame[r][j].sub(factor.mul(frame[rank][j])?)?;
                }
            }
            pivots[rank] = c;
            is_pivot[c] = true;
            rank += 1;
            if rank == 8 {
                break;
            }
        }
        if rank != 8 {
            return None;
        }
        let mut v = [[Q::ZERO; 8]; ORBITS];
        for r in (0..ORBITS).filter(|&r| !is_pivot[r]) {
            let x = &point[r * 24..r * 24 + 24];
            let i = (0..8).max_by_key(|&i| uv[r][0][i].abs())?;
            let gauge = x[i] / uv[r][0][i] as f64;
            for j in 0..8 {
                v[r][j] = Q::new(
                    (x[8 + j] * x[16] * gauge * denominator as f64).round() as i128,
                    denominator,
                )?;
            }
        }
        for i in 0..8 {
            for j in 0..8 {
                let mut value = frame[i][ORBITS + j];
                for r in (0..ORBITS).filter(|&r| !is_pivot[r]) {
                    value = value.sub(frame[i][r].mul(v[r][j])?)?;
                }
                v[pivots[i]][j] = value;
            }
        }
        let mut result = *uv;
        for (r, vector) in v.iter().enumerate() {
            let (primitive, _) = clear_vec8(vector)?;
            if primitive.iter().any(|q| q.abs() > i128::from(i32::MAX)) {
                return None;
            }
            result[r][1] = primitive;
        }
        *uv = result;
        Some(())
    }

    pub fn modular(&self, uv: &Input, p: i128) -> [(usize, bool); 2] {
        std::array::from_fn(|b| {
            let block = &self.blocks[b];
            if p == 3 {
                block.ternary(uv)
            } else {
                block.modular(uv, p)
            }
        })
    }

    fn exact(&self, uv: &Input) -> Option<[[Q; 8]; ORBITS]> {
        let mut weights = [[Q::ZERO; 8]; ORBITS];
        for block in &self.blocks {
            let matrix: Vec<Vec<_>> = block
                .rows
                .iter()
                .map(|row| {
                    uv.iter()
                        .map(|orbit| Q::from_i(row.coefficient(orbit)))
                        .collect()
                })
                .collect();
            for (s, &k) in block.slices.iter().enumerate() {
                let targets: Vec<_> = block.rows.iter().map(|row| row.targets[s]).collect();
                let solution = solve_exact(&matrix, &targets)?;
                for (i, q) in solution.into_iter().enumerate() {
                    weights[i][k] = q;
                }
            }
        }
        Some(weights)
    }

    pub fn candidate(&self, model: &Model, ctx: &OctCtx, inputs: &Input) -> Option<Scheme> {
        let weights = self.exact(inputs)?;
        let scheme = encode_scheme(model, inputs, &weights)?;
        if !crate::verify_scheme_i128(ctx, &scheme) {
            return None;
        }
        Some(balance_diagonal_gauge(&scheme))
    }

    pub fn lift(
        &self,
        model: &Model,
        uv: &Input,
        p: i128,
        exponent: u32,
        rng: &mut Rng,
    ) -> Option<(Input, [[Q; 8]; ORBITS])> {
        assert!(p.pow(exponent) <= 1_000_000_000_000_000_000);
        let mut point = [0i128; NV];
        for (r, orbit) in uv.iter().enumerate() {
            for mode in 0..2 {
                for i in 0..8 {
                    point[r * 24 + mode * 8 + i] = orbit[mode][i].rem_euclid(p);
                }
            }
        }
        for block in &self.blocks {
            let matrix: Vec<Vec<_>> = block
                .rows
                .iter()
                .map(|row| {
                    uv.iter()
                        .map(|orbit| row.coefficient(orbit).rem_euclid(p))
                        .collect()
                })
                .collect();
            let elimination = FiniteElimination::new(matrix, p);
            for (s, &k) in block.slices.iter().enumerate() {
                let rhs: Vec<_> = block
                    .rows
                    .iter()
                    .map(|row| q_mod(row.targets[s], p))
                    .collect();
                let solution = elimination.solve(rhs, None)?;
                for (r, w) in solution.into_iter().enumerate() {
                    point[r * 24 + 16 + k] = w;
                }
            }
        }
        let jacobian = model
            .equations
            .iter()
            .map(|eq| {
                let [a, b, c] = eq.first;
                let [d, e, _] = eq.second;
                let mut row = vec![0; NV];
                for (r, x) in point.chunks_exact(24).enumerate() {
                    let j = &mut row[r * 24..r * 24 + 24];
                    j[a] += x[b] * x[c];
                    j[b] += x[a] * x[c];
                    j[d] += eq.sign * x[e] * x[c];
                    j[e] += eq.sign * x[d] * x[c];
                    j[c] += x[a] * x[b] + eq.sign * x[d] * x[e];
                    for coefficient in j {
                        *coefficient = coefficient.rem_euclid(p);
                    }
                }
                row
            })
            .collect();
        let elimination = FiniteElimination::new(jacobian, p);
        let mut power = p;
        for _ in 1..exponent {
            let modulus = power * p;
            let rhs: Option<Vec<_>> = model
                .equations
                .iter()
                .map(|eq| {
                    let [a, b, c] = eq.first;
                    let [d, e, _] = eq.second;
                    // At the configured exponents, the product of two residues
                    // is below i128::MAX. Reduce before the third multiplication.
                    let value = point
                        .chunks_exact(24)
                        .fold(-q_mod(eq.target, modulus), |v, x| {
                            let uv = (x[a] * x[b] + eq.sign * x[d] * x[e]).rem_euclid(modulus);
                            (v + uv * x[c]).rem_euclid(modulus)
                        })
                        .rem_euclid(modulus);
                    (value % power == 0).then(|| (-value / power).rem_euclid(p))
                })
                .collect();
            let correction = elimination.solve(rhs?, Some(rng))?;
            for (x, dx) in point.iter_mut().zip(correction) {
                *x += power * dx;
            }
            power = modulus;
        }
        let modulus = BigInt::from(power);
        let values: Option<Vec<_>> = point
            .into_iter()
            .map(|r| {
                let (n, d) =
                    crate::engine_c_padic::rational_reconstruct(&BigInt::from(r), &modulus)?;
                let q = Q::new(n.to_i128()?, d.to_i128()?)?;
                assert_ne!(q.d % p, 0);
                Some(q)
            })
            .collect();
        let values = values?;
        decode_rational(&values)
    }
}

pub fn decode_rational(values: &[Q]) -> Option<(Input, [[Q; 8]; ORBITS])> {
    assert_eq!(values.len(), NV);
    let mut inputs = [[[0; 8]; 2]; ORBITS];
    let mut weights = [[Q::ZERO; 8]; ORBITS];
    for (r, x) in values.chunks_exact(24).enumerate() {
        let (u, a) = clear_vec8(x[..8].try_into().unwrap())?;
        let (v, b) = clear_vec8(x[8..16].try_into().unwrap())?;
        inputs[r] = [u, v];
        for k in 0..8 {
            weights[r][k] = x[16 + k].mul(a)?.mul(b)?;
        }
    }
    Some((inputs, weights))
}

impl Row {
    fn coefficient(&self, uv: &[[i128; 8]; 2]) -> i128 {
        let [a, b, c, d] = self.indices;
        uv[0][a] * uv[1][b] + self.sign * uv[0][c] * uv[1][d]
    }
}

impl Block {
    fn ternary(&self, uv: &Input) -> (usize, bool) {
        let mut basis = [(0u32, 0u32); ORBITS];
        let mut rank = 0;
        let mut consistent = true;
        for row in &self.rows {
            let mut one = 0u32;
            let mut two = 0u32;
            for (i, digit) in uv
                .iter()
                .map(|x| row.coefficient(x).rem_euclid(3))
                .chain(row.targets.iter().map(|&q| q_mod(q, 3)))
                .enumerate()
            {
                one |= u32::from(digit == 1) << i;
                two |= u32::from(digit == 2) << i;
            }
            loop {
                let column = ((one | two) & ((1 << ORBITS) - 1)).trailing_zeros() as usize;
                if column >= ORBITS {
                    consistent &= one | two == 0;
                    break;
                }
                if two & (1 << column) != 0 {
                    std::mem::swap(&mut one, &mut two);
                }
                let (sub_one, sub_two) = basis[column];
                if sub_one == 0 {
                    basis[column] = (one, two);
                    rank += 1;
                    break;
                }
                let zero = !(one | two);
                let sub_zero = !(sub_one | sub_two);
                (one, two) = (
                    (one & sub_zero) | (two & sub_one) | (zero & sub_two),
                    (two & sub_zero) | (zero & sub_one) | (one & sub_two),
                );
            }
        }
        (rank, consistent)
    }

    fn modular(&self, uv: &Input, p: i128) -> (usize, bool) {
        let mut basis = [[0i128; WIDTH]; ORBITS];
        let mut rank = 0;
        let mut consistent = true;
        let width = ORBITS + self.slices.len();
        for row in &self.rows {
            let mut values = [0; WIDTH];
            for (i, x) in uv.iter().enumerate() {
                values[i] = row.coefficient(x).rem_euclid(p);
            }
            for (i, &q) in row.targets.iter().enumerate() {
                values[ORBITS + i] = q_mod(q, p);
            }
            for c in 0..ORBITS {
                let factor = values[c];
                if factor == 0 {
                    continue;
                }
                if basis[c][c] == 0 {
                    let inv = q_mod(Q::new(1, factor).unwrap(), p);
                    for i in c..width {
                        basis[c][i] = (values[i] * inv) % p;
                    }
                    rank += 1;
                    break;
                }
                for i in c..width {
                    values[i] = (values[i] - factor * basis[c][i]).rem_euclid(p);
                }
            }
            if values[..ORBITS].iter().all(|&x| x == 0) {
                consistent &= values[ORBITS..width].iter().all(|&x| x == 0);
            }
        }
        (rank, consistent)
    }
}

struct FiniteElimination {
    rows: Vec<Vec<i128>>,
    operations: Vec<(usize, usize, i128)>,
    pivots: Vec<usize>,
    p: i128,
}

impl FiniteElimination {
    fn new(mut rows: Vec<Vec<i128>>, p: i128) -> Self {
        let mut operations = Vec::new();
        let mut pivots = Vec::new();
        for c in 0..rows[0].len() {
            let rank = pivots.len();
            let Some(r) = (rank..rows.len()).find(|&r| rows[r][c] != 0) else {
                continue;
            };
            rows.swap(rank, r);
            operations.push((rank, r, 0));
            let inverse = q_mod(Q::new(1, rows[rank][c]).unwrap(), p);
            for entry in &mut rows[rank][c..] {
                *entry = (*entry * inverse) % p;
            }
            operations.push((rank, rank, inverse));
            for r in 0..rows.len() {
                if r == rank || rows[r][c] == 0 {
                    continue;
                }
                let factor = p - rows[r][c];
                for j in c..rows[r].len() {
                    rows[r][j] = (rows[r][j] + factor * rows[rank][j]) % p;
                }
                operations.push((r, rank, factor));
            }
            pivots.push(c);
        }
        Self {
            rows,
            operations,
            pivots,
            p,
        }
    }

    fn solve(&self, mut rhs: Vec<i128>, rng: Option<&mut Rng>) -> Option<Vec<i128>> {
        for &(r, s, k) in &self.operations {
            if k == 0 {
                rhs.swap(r, s);
            } else if r == s {
                rhs[r] = (rhs[r] * k) % self.p;
            } else {
                rhs[r] = (rhs[r] + rhs[s] * k) % self.p;
            }
        }
        if rhs[self.pivots.len()..].iter().any(|&v| v != 0) {
            return None;
        }
        let mut x = vec![0; self.rows[0].len()];
        if let Some(rng) = rng {
            for (c, v) in x.iter_mut().enumerate() {
                if self.pivots.binary_search(&c).is_err() {
                    *v = i128::from(rng.next_u64()) % self.p;
                }
            }
        }
        for (r, &c) in self.pivots.iter().enumerate() {
            let free_sum: i128 = self.rows[r].iter().zip(&x).map(|(&a, &b)| a * b).sum();
            x[c] = (rhs[r] - free_sum).rem_euclid(self.p);
        }
        Some(x)
    }
}

pub fn sample(x: &[f64; NV], rng: &mut Rng, height: i128, perturb: bool) -> Input {
    std::array::from_fn(|r| {
        std::array::from_fn(|mode| {
            let x = &x[r * 24 + mode * 8..r * 24 + mode * 8 + 8];
            let pivot = (0..8)
                .max_by(|&a, &b| x[a].abs().total_cmp(&x[b].abs()))
                .unwrap();
            let (height, _) = (1..=height)
                .map(|h| {
                    let err = x
                        .iter()
                        .map(|v| {
                            let scaled = *v / x[pivot] * (h as f64);
                            (scaled - scaled.round()).powi(2)
                        })
                        .sum::<f64>();
                    (h, err + 0.001 * h as f64)
                })
                .min_by(|a, b| a.1.total_cmp(&b.1))
                .unwrap();
            std::array::from_fn(|i| {
                let shift = if perturb && i != pivot && rng.next_u64() % 8 == 0 {
                    (rng.next_u64() % 3) as i128 - 1
                } else {
                    0
                };
                (x[i] / x[pivot] * height as f64).round() as i128 + shift
            })
        })
    })
}

pub fn encode_scheme(model: &Model, inputs: &Input, weights: &[[Q; 8]; ORBITS]) -> Option<Scheme> {
    let mut scheme = Scheme {
        u: Vec::new(),
        v: Vec::new(),
        w: Vec::new(),
    };
    for (r, input) in inputs.iter().enumerate() {
        for partner in [false, true] {
            let mut factors = [[Q::ZERO; 8]; 3];
            for mode in 0..3 {
                let source = if partner && model.swap && mode < 2 {
                    1 - mode
                } else {
                    mode
                };
                for i in 0..8 {
                    for j in 0..8 {
                        let sign = if partner { model.signs[mode][j] } else { 1 };
                        let source_j = if partner {
                            model.input_permutation[mode][j]
                        } else {
                            j
                        };
                        let x = if mode == 2 {
                            weights[r][source_j]
                        } else {
                            Q::from_i(input[source][source_j])
                        };
                        factors[mode][i] = factors[mode][i]
                            .add(model.bases[mode][i][j].mul(x)?.mul(Q::from_i(sign))?)?;
                    }
                }
            }
            let (u, a) = clear_vec8(&factors[0])?;
            let (v, b) = clear_vec8(&factors[1])?;
            if !u.iter().any(|&q| q != 0) || !v.iter().any(|&q| q != 0) {
                return None;
            }
            let mut w = [Q::ZERO; 8];
            for i in 0..8 {
                w[i] = factors[2][i].mul(a)?.mul(b)?;
            }
            scheme.u.push(u.map(Q::from_i));
            scheme.v.push(v.map(Q::from_i));
            scheme.w.push(w);
        }
    }
    Some(scheme)
}

#[cfg(test)]
mod tests {
    use super::{binary_seed, q_mod, Completion, FiniteElimination, Rng, ORBITS};
    use crate::{
        m87::{models, native_n1},
        OctCtx,
    };

    #[test]
    fn ternary_bit_elimination_matches_scalar_elimination() {
        let models = models(&OctCtx::new());
        let mut rng = Rng(220000);
        for model in &models {
            let completion = Completion::new(model);
            for _ in 0..64 {
                let input = std::array::from_fn(|_| {
                    std::array::from_fn(|_| std::array::from_fn(|_| i128::from(rng.next_u64()) % 3))
                });
                for block in &completion.blocks {
                    assert_eq!(block.ternary(&input), block.modular(&input, 3));
                }
            }
        }
    }

    #[test]
    fn symmetric_frame_enforces_one_block_in_each_field() {
        let models = models(&OctCtx::new());
        let mut rng = Rng(220001);
        for model in models.iter().filter(|m| m.swap) {
            let completion = Completion::new(model);
            for p in [3, 5, 7] {
                for _ in 0..16 {
                    let mut input = std::array::from_fn(|_| {
                        std::array::from_fn(|_| {
                            std::array::from_fn(|_| i128::from(rng.next_u64()) % p)
                        })
                    });
                    if completion.pin_symmetric_field(&mut input, p, &mut rng) {
                        assert!(completion.modular(&input, p)[0].1);
                    }
                }
            }
        }
    }

    #[test]
    fn native_binary_seed_really_fixes_the_requested_slices() {
        let model = native_n1(&OctCtx::new());
        let mut rng = Rng(220002);
        for pinned in 1..=3 {
            let mut saw_consistent_seed = false;
            for _ in 0..64 {
                let Some(inputs) = binary_seed(&model, &mut rng, pinned) else {
                    continue;
                };
                saw_consistent_seed = true;
                for k in 0..pinned {
                    let equations: Vec<_> = model
                        .equations
                        .iter()
                        .filter(|e| e.first[2] == 16 + k)
                        .collect();
                    let matrix = equations
                        .iter()
                        .map(|eq| {
                            let [a, b, _] = eq.first;
                            let [c, d, _] = eq.second;
                            (0..ORBITS)
                                .map(|p| {
                                    let [u, v] = inputs[p];
                                    (u[a] * v[b - 8] + u[c] * v[d - 8]) % 2
                                })
                                .collect()
                        })
                        .collect();
                    let rhs = equations.iter().map(|e| q_mod(e.target, 2)).collect();
                    assert!(FiniteElimination::new(matrix, 2).solve(rhs, None).is_some());
                }
            }
            if pinned == 1 {
                assert!(saw_consistent_seed);
            }
        }
    }
}
