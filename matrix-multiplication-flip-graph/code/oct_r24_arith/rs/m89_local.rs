//! Finite-field completion of the Moufang 16+8 block modulo 3.
mod lift;
use crate::{OctCtx, Scheme, Q};
use rayon::prelude::*;
use serde_json::{json, Value};

type Mat = [u8; 16];
type FieldVector = [u8; 4];

#[derive(Clone, Copy)]
struct Anchor {
    directions: [usize; 3],
    span_indices: [usize; 3],
    matrices: [Mat; 3],
    relative: [Mat; 2],
}

const fn field_table(product: bool) -> [[u8; 9]; 9] {
    let mut table = [[0; 9]; 9];
    let mut a = 0;
    while a < 9 {
        let mut b = 0;
        while b < 9 {
            let (x, y, z, t) = ((a % 3) as u8, (a / 3) as u8, (b % 3) as u8, (b / 3) as u8);
            let (real, imag) = if product {
                (x * z + 9 - y * t, x * t + y * z)
            } else {
                (x + z, y + t)
            };
            table[a][b] = real % 3 + 3 * (imag % 3);
            b += 1;
        }
        a += 1;
    }
    table
}
const ADD: [[u8; 9]; 9] = field_table(false);
const MUL: [[u8; 9]; 9] = field_table(true);
const NEG: [u8; 9] = [0, 2, 1, 6, 8, 7, 3, 5, 4];
const INV: [u8; 9] = [0, 1, 2, 6, 5, 4, 3, 8, 7];

fn add(a: u8, b: u8) -> u8 {
    ADD[a as usize][b as usize]
}
fn mul(a: u8, b: u8) -> u8 {
    MUL[a as usize][b as usize]
}

fn plus(a: &Mat, b: &Mat) -> Mat {
    std::array::from_fn(|i| add(a[i], b[i]))
}
fn minus(a: &Mat, b: &Mat) -> Mat {
    std::array::from_fn(|i| add(a[i], NEG[b[i] as usize]))
}
fn scale(m: &Mat, s: u8) -> Mat {
    m.map(|x| mul(s, x))
}
fn product(a: &Mat, b: &Mat) -> Mat {
    std::array::from_fn(|n| {
        let (i, j) = (n / 4, n % 4);
        (0..4).fold(0, |sum, k| add(sum, mul(a[4 * i + k], b[4 * k + j])))
    })
}

fn invert(matrix: &Mat) -> Option<Mat> {
    let mut a = *matrix;
    let mut b: Mat = std::array::from_fn(|i| u8::from(i / 4 == i % 4));
    for c in 0..4 {
        let r = (c..4).find(|&r| a[r * 4 + c] != 0)?;
        for j in 0..4 {
            a.swap(r * 4 + j, c * 4 + j);
            b.swap(r * 4 + j, c * 4 + j);
        }
        let inverse = INV[a[c * 4 + c] as usize];
        debug_assert_eq!(mul(inverse, a[c * 4 + c]), 1);
        for j in 0..4 {
            a[c * 4 + j] = mul(a[c * 4 + j], inverse);
            b[c * 4 + j] = mul(b[c * 4 + j], inverse);
        }
        for r in 0..4 {
            if r == c {
                continue;
            }
            let factor = NEG[a[r * 4 + c] as usize];
            for j in 0..4 {
                a[r * 4 + j] = add(a[r * 4 + j], mul(factor, a[c * 4 + j]));
                b[r * 4 + j] = add(b[r * 4 + j], mul(factor, b[c * 4 + j]));
            }
        }
    }
    Some(b)
}

fn f3(x: Q) -> u8 {
    assert_ne!(x.d % 3, 0);
    (x.n.rem_euclid(3) * (x.d % 3) % 3) as u8
}

fn compress(ctx: &OctCtx, m: [[Q; 8]; 8]) -> Mat {
    for i in 0..8 {
        for j in 0..8 {
            let lhs = (0..8).fold(0, |s, k| add(s, mul(f3(ctx.l1[i][k]), f3(m[k][j]))));
            let rhs = (0..8).fold(0, |s, k| add(s, mul(f3(m[i][k]), f3(ctx.r1[k][j]))));
            assert_eq!(lhs, rhs);
        }
    }
    std::array::from_fn(|n| {
        let (i, j) = (2 * (n / 4), 2 * (n % 4));
        let orientation = f3(ctx.l1[i + 1][i]);
        assert_ne!(orientation, 0);
        f3(m[i][j]) + 3 * mul(orientation, f3(m[i + 1][j]))
    })
}

fn digits(mut n: usize, radix: u8) -> [u8; 4] {
    std::array::from_fn(|_| {
        let d = (n % usize::from(radix)) as u8;
        n /= usize::from(radix);
        d
    })
}

fn axis_independent(a: [u8; 3], b: [u8; 3], c: [u8; 3]) -> bool {
    let mut det = 0i32;
    for i in 0..3 {
        let (j, k) = ((i + 1) % 3, (i + 2) % 3);
        det += i32::from(a[i])
            * (i32::from(b[j]) * i32::from(c[k]) - i32::from(b[k]) * i32::from(c[j]));
    }
    det % 3 != 0
}

fn common_kernel(cosets: [&[Mat]; 3], left: bool) -> Vec<[u8; 4]> {
    let singular: Vec<Vec<_>> = cosets
        .iter()
        .map(|coset| coset.iter().filter(|m| invert(m).is_none()).collect())
        .collect();
    (1..9usize.pow(4))
        .map(|n| digits(n, 9))
        .filter(|v| v.iter().find(|&&x| x != 0) == Some(&1))
        .filter(|v| {
            singular.iter().all(|list| {
                list.iter().any(|m| {
                    (0..4).all(|i| {
                        (0..4).fold(0, |sum, j| {
                            let k = if left { 4 * j + i } else { 4 * i + j };
                            add(sum, mul(m[k], v[j]))
                        }) == 0
                    })
                })
            })
        })
        .collect()
}

fn candidates(inverse: &Mat, coset: &[Mat]) -> Vec<(usize, Mat)> {
    coset
        .iter()
        .enumerate()
        .filter_map(|(i, b)| {
            let mapped = product(inverse, b);
            let trace = (0..4).fold(0, |trace, j| add(trace, mapped[5 * j]));
            if trace >= 3 {
                return None;
            }
            let cube = product(&product(&mapped, &mapped), &mapped);
            (cube == mapped).then_some((i, mapped))
        })
        .collect()
}

fn joint_eigenspace(m: &Mat, n: &Mat, a: u8, b: u8) -> Vec<FieldVector> {
    let shifted = |matrix: &Mat, value: u8| {
        std::array::from_fn::<_, 4, _>(|i| {
            std::array::from_fn::<_, 4, _>(|j| {
                add(
                    matrix[i * 4 + j],
                    if i == j { NEG[value as usize] } else { 0 },
                )
            })
        })
    };
    let mut rows = [shifted(m, a), shifted(n, b)].concat();
    let mut pivots = Vec::new();
    for c in 0..4 {
        let k = pivots.len();
        let Some(r) = (k..8).find(|&r| rows[r][c] != 0) else {
            continue;
        };
        rows.swap(k, r);
        let reciprocal = INV[rows[k][c] as usize];
        rows[k] = rows[k].map(|x| mul(x, reciprocal));
        for r in 0..8 {
            if r == k {
                continue;
            }
            let factor = NEG[rows[r][c] as usize];
            for j in c..4 {
                rows[r][j] = add(rows[r][j], mul(factor, rows[k][j]));
            }
        }
        pivots.push(c);
    }
    (0..4)
        .filter(|c| !pivots.contains(c))
        .map(|c| {
            let mut v = [0; 4];
            v[c] = 1;
            for (r, &pivot) in pivots.iter().enumerate() {
                v[pivot] = NEG[rows[r][c] as usize];
            }
            v
        })
        .collect()
}

struct ModularCompletion {
    u: [[i32; 8]; 4],
    v: [[i32; 8]; 4],
    w8: [[i32; 3]; 4],
    w16: [[i32; 3]; 8],
}

fn decode_anchor(
    ctx: &OctCtx,
    scheme: &Scheme,
    anchor: Anchor,
    directions: &[[u8; 3]],
) -> ModularCompletion {
    let mut eigenpairs = Vec::new();
    for a in 0..3 {
        for b in 0..3 {
            for v in joint_eigenspace(&anchor.relative[0], &anchor.relative[1], a, b) {
                eigenpairs.push(([1, a, b], v));
            }
        }
    }
    assert_eq!(eigenpairs.len(), 4);
    let frame = std::array::from_fn(|i| eigenpairs[i % 4].1[i / 4]);
    let u = product(&anchor.matrices[0], &frame);
    let v = invert(&frame).unwrap();
    let directions = anchor.directions.map(|i| directions[i]);
    let direction_inverse = invert(&std::array::from_fn(|i| {
        if i / 4 < 3 && i % 4 < 3 {
            directions[i / 4][i % 4]
        } else {
            u8::from(i == 15)
        }
    }))
    .unwrap();
    let weights = |w: [u8; 3]| -> [i32; 3] {
        std::array::from_fn(|i| {
            i32::from((0..3).fold(0, |sum, j| {
                add(sum, mul(direction_inverse[i * 4 + j], w[j]))
            }))
        })
    };
    let unpack = |x: u8, axis: usize, left: bool| -> i32 {
        if axis % 2 == 0 {
            return i32::from(x % 3);
        }
        let sign = if left {
            f3(ctx.l1[axis][axis - 1])
        } else {
            f3(ctx.r1[axis - 1][axis])
        };
        i32::from(mul(x / 3, sign))
    };
    let u: [[i32; 8]; 4] =
        std::array::from_fn(|r| std::array::from_fn(|a| unpack(u[4 * (a / 2) + r], a, true)));
    let v: [[i32; 8]; 4] =
        std::array::from_fn(|r| std::array::from_fn(|b| unpack(v[4 * r + b / 2], b, false)));
    let w8 = std::array::from_fn(|i| weights(eigenpairs[i].0));
    let w16 = std::array::from_fn(|i| {
        weights(
            anchor
                .span_indices
                .map(|n| ((n / 3usize.pow(i as u32)) % 3) as u8),
        )
    });
    let u8 = u.map(|row| row.map(|q| Q::from_i(i128::from(q))));
    let v8 = v.map(|row| row.map(|q| Q::from_i(i128::from(q))));
    let partners = std::array::from_fn::<_, 4, _>(|i| {
        (
            crate::mv8(&ctx.l1, &u8[i]).unwrap(),
            crate::mv8(&ctx.r1, &v8[i]).unwrap(),
        )
    });
    for a in 0..8 {
        for b in 0..8 {
            for s in 0..8 {
                let mut value = 0i32;
                for r in 0..8 {
                    for i in [r, r + 12] {
                        let weight = if s >= 5 {
                            w16[r][s - 5]
                        } else {
                            i32::from(f3(scheme.w[i][s]))
                        };
                        value +=
                            i32::from(f3(scheme.u[i][a])) * i32::from(f3(scheme.v[i][b])) * weight;
                    }
                }
                if s >= 5 {
                    for r in 0..4 {
                        value += w8[r][s - 5]
                            * (u[r][a] * v[r][b]
                                + i32::from(f3(partners[r].0[a]))
                                    * i32::from(f3(partners[r].1[b])));
                    }
                }
                assert_eq!(value.rem_euclid(3), i32::from(f3(ctx.tf[a][b][s])));
            }
        }
    }
    ModularCompletion { u, v, w8, w16 }
}

pub fn audit(
    ctx: &OctCtx,
    record_path: &str,
    lifting: Option<(usize, u64, &std::path::Path)>,
) -> Value {
    let record = std::fs::read_to_string(record_path).unwrap();
    let scheme = Scheme::parse_text(&record).unwrap();
    assert!(crate::verify_scheme_i128(ctx, &scheme));
    let columns: Vec<_> = (0..8)
        .map(|r| {
            compress(
                ctx,
                std::array::from_fn(|i| {
                    std::array::from_fn(|j| {
                        scheme.u[r][i]
                            .mul(scheme.v[r][j])
                            .unwrap()
                            .add(scheme.u[r + 12][i].mul(scheme.v[r + 12][j]).unwrap())
                            .unwrap()
                    })
                }),
            )
        })
        .collect();
    let span: Vec<_> = (0..3usize.pow(7))
        .map(|mut n| {
            columns[..7].iter().fold([0; 16], |matrix, c| {
                let out = plus(&matrix, &scale(c, (n % 3) as u8));
                n /= 3;
                out
            })
        })
        .collect();
    assert_eq!(
        span.iter().collect::<std::collections::BTreeSet<_>>().len(),
        2187
    );
    assert!(span.contains(&columns[7]));
    let target: [Mat; 3] = [5, 6, 7].map(|s| {
        compress(
            ctx,
            std::array::from_fn(|i| std::array::from_fn(|j| ctx.tf[i][j][s])),
        )
    });
    let directions: Vec<[u8; 3]> = (1..27)
        .map(|n| {
            let d = digits(n, 3);
            [d[0], d[1], d[2]]
        })
        .filter(|v| v.iter().find(|&&x| x != 0) == Some(&1))
        .collect();
    let cosets: Vec<Vec<_>> = directions
        .iter()
        .map(|d| {
            let target = (0..3).fold([0; 16], |sum, i| plus(&sum, &scale(&target[i], d[i])));
            span.iter().map(|m| minus(&target, m)).collect()
        })
        .collect();
    let identity =
        [[1, 0, 0], [0, 1, 0], [0, 0, 1]].map(|a| directions.iter().position(|&b| a == b).unwrap());
    let axes = identity.map(|i| cosets[i].as_slice());
    let left = common_kernel(axes, true);
    let right = common_kernel(axes, false);
    let any_zero = cosets.iter().any(|c| c.contains(&[0; 16]));
    let tests: Vec<_> = directions
        .iter()
        .enumerate()
        .flat_map(|(a, &v)| {
            let b = (0..13).find(|&b| b != a).unwrap();
            let c = (0..13)
                .find(|&c| axis_independent(v, directions[b], directions[c]))
                .unwrap();
            (0..span.len()).map(move |i| (a, b, c, i))
        })
        .collect();
    let inverse_trials = std::sync::atomic::AtomicUsize::new(0);
    let commute_trials = std::sync::atomic::AtomicUsize::new(0);
    use std::sync::atomic::Ordering::Relaxed;
    let witness = tests.into_par_iter().find_map_first(|(a, b, c, i)| {
        let inverse = invert(&cosets[a][i])?;
        inverse_trials.fetch_add(1, Relaxed);
        let bs = candidates(&inverse, &cosets[b]);
        let cs = candidates(&inverse, &cosets[c]);
        for (j, m) in bs {
            for &(k, n) in &cs {
                commute_trials.fetch_add(1, Relaxed);
                if product(&m, &n) == product(&n, &m) {
                    return Some(Anchor {
                        directions: [a, b, c],
                        span_indices: [i, j, k],
                        matrices: [cosets[a][i], cosets[b][j], cosets[c][k]],
                        relative: [m, n],
                    });
                }
            }
        }
        None
    });
    let obstruction = !any_zero && left.is_empty() && right.is_empty() && witness.is_none();
    let decoded = witness.map(|anchor| decode_anchor(ctx, &scheme, anchor, &directions));
    let anchor = witness.map(|a| {
        json!({"directions":a.directions.map(|i| directions[i]),
        "span_indices":a.span_indices,"matrices_f9":a.matrices,"relative_matrices_f9":a.relative})
    });
    let exact_mod3 = decoded
        .as_ref()
        .map(|s| json!({"u8":s.u,"v8":s.v,"w8":s.w8,"w16":s.w16,"verified_entries":512}));
    let hensel = lifting
        .zip(decoded.as_ref())
        .map(|((attempts, seed, scratch), initial)| {
            lift::run(ctx, &scheme, initial, attempts, seed, scratch)
        });
    json!({"span_size":span.len(),"projective_directions":directions.len(),"any_zero_coset":any_zero,
        "common_left_kernel_vectors":left,"common_right_kernel_vectors":right,
        "invertible_anchor_tests":inverse_trials.load(Relaxed),"commutation_tests":commute_trials.load(Relaxed),
        "simultaneous_diagonalization_witness":anchor,"modular_completion":exact_mod3,"mod3_obstruction":obstruction,
        "hensel":hensel})
}

#[cfg(test)]
mod tests {
    use super::{mul, INV};
    #[test]
    fn inverse_table_matches_field_product() {
        for i in 1..9 {
            assert_eq!(mul(i, INV[i as usize]), 1);
        }
    }
}
