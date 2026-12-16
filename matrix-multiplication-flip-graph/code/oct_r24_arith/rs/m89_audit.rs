use crate::{phase0_geom::build_d16_m_mats, OctCtx, Scheme, Q};
use serde_json::{json, Value};
use std::fs;

fn valuation(mut n: i128) -> i32 {
    assert_ne!(n, 0);
    let mut power = 0;
    while n % 3 == 0 {
        n /= 3;
        power += 1;
    }
    power
}

fn reduce(q: Q) -> i128 {
    let denominator = q.d % 3;
    assert_ne!(denominator, 0);
    (q.n.rem_euclid(3) * denominator) % 3
}

fn sum_squares(vector: &[Q; 8]) -> Q {
    vector
        .iter()
        .fold(Q::ZERO, |sum, &x| sum.add(x.mul(x).unwrap()).unwrap())
}

fn dot(a: &[Q; 8], b: &[Q; 8]) -> Q {
    a.iter()
        .zip(b)
        .fold(Q::ZERO, |sum, (&a, &b)| sum.add(a.mul(b).unwrap()).unwrap())
}

fn matrix_audit(mut matrix: Vec<Vec<Q>>, rhs: Option<[Vec<Q>; 2]>) -> Value {
    // Elimination over Z_(3). Track original rows and their exact combinations.
    // Once unit pivots are exhausted, the residual column gives the last
    // determinantal valuation for an eight-column, rank-seven reduction.
    let mut witness = vec![vec![Q::ZERO; 64]; 64];
    let mut rows: Vec<_> = (0..64).collect();
    for i in 0..64 {
        witness[i][i] = Q::ONE;
    }
    let mut pivots = Vec::new();
    for column in 0..8 {
        let rank = pivots.len();
        let Some(row) = (rank..64).find(|&r| reduce(matrix[r][column]) != 0) else {
            continue;
        };
        rows.swap(rank, row);
        matrix.swap(rank, row);
        witness.swap(rank, row);
        let divisor = matrix[rank][column];
        for entry in matrix[rank].iter_mut().chain(&mut witness[rank]) {
            *entry = entry.div(divisor).unwrap();
        }
        for r in 0..64 {
            if r == rank || matrix[r][column].n == 0 {
                continue;
            }
            let factor = matrix[r][column];
            for c in 0..8 {
                matrix[r][c] = matrix[r][c]
                    .sub(factor.mul(matrix[rank][c]).unwrap())
                    .unwrap();
            }
            for c in 0..64 {
                witness[r][c] = witness[r][c]
                    .sub(factor.mul(witness[rank][c]).unwrap())
                    .unwrap();
            }
        }
        pivots.push(column);
    }

    let rank = pivots.len();
    let mut result = json!({"rank": rank, "left_nullity": 64-rank, "pivot_columns": pivots});
    if rank == 7 {
        let free = (0..8).find(|c| !pivots.contains(c)).unwrap();
        let right: Vec<_> = (0..8)
            .map(|c| {
                if c == free {
                    1
                } else {
                    let r = pivots.iter().position(|&p| p == c).unwrap();
                    (-reduce(matrix[r][free])).rem_euclid(3)
                }
            })
            .collect();
        result["right_kernel_f3"] = json!(right);
        let residual = (rank..64)
            .filter(|&r| matrix[r][free].n != 0)
            .min_by_key(|&r| valuation(matrix[r][free].n));
        if let Some(r) = residual {
            result["min_v3_maximal_minor"] = json!(valuation(matrix[r][free].n));
            result["minor_rows"] = json!([&rows[..rank], &rows[r..=r]].concat());
            result["left_witness_f3"] = json!(witness[r]
                .iter()
                .enumerate()
                .filter_map(|(i, &q)| (q.n % 3 != 0).then(|| (i, reduce(q))))
                .collect::<Vec<_>>());
            if let Some(rhs) = rhs {
                assert!(rhs.iter().flatten().all(|q| q.d % 3 != 0));
                result["left_witness_dot_rhs_f3"] = json!(rhs
                    .iter()
                    .map(|b| {
                        witness[r]
                            .iter()
                            .zip(b)
                            .map(|(&l, &q)| reduce(l) * reduce(q))
                            .sum::<i128>()
                            % 3
                    })
                    .collect::<Vec<_>>());
            }
        }
    }
    result
}

pub fn audit(ctx: &OctCtx, record: &str, harvest: &str) -> Value {
    let content = fs::read_to_string(record).expect("read exact scheme");
    let scheme = Scheme::parse_text(&content).expect("parse exact scheme");
    let verified = crate::verify_scheme_file_bigrat(&content).expect("verify exact scheme");
    assert_eq!(verified.rank, 24);
    assert_eq!(verified.mismatches, 0);
    assert!(verified.norm_ok);
    let plus = (0..64)
        .map(|ab| {
            (0..8)
                .map(|r| {
                    let outer = |r: usize| scheme.u[r][ab / 8].mul(scheme.v[r][ab % 8]).unwrap();
                    outer(r).add(outer(r + 12)).unwrap()
                })
                .collect()
        })
        .collect();
    let rhs = [5, 7].map(|s| {
        (0..64)
            .map(|ab| {
                (0..24)
                    .filter(|&r| r % 12 >= 8)
                    .fold(ctx.tf[ab / 8][ab % 8][s], |sum, r| {
                        sum.sub(
                            scheme.u[r][ab / 8]
                                .mul(scheme.v[r][ab % 8])
                                .unwrap()
                                .mul(scheme.w[r][s])
                                .unwrap(),
                        )
                        .unwrap()
                    })
            })
            .collect()
    });
    let term_invariants: Vec<_> = (0..24)
        .map(|r| {
            let (u, v, w) = (&scheme.u[r], &scheme.v[r], &scheme.w[r]);
            let product = sum_squares(u)
                .mul(sum_squares(v))
                .unwrap()
                .mul(sum_squares(w))
                .unwrap();
            let content = |vector: &[Q; 8]| {
                vector
                    .iter()
                    .filter(|q| q.n != 0)
                    .map(|q| valuation(q.n) - valuation(q.d))
                    .min()
                    .unwrap()
            };
            json!({"term":r,"v3_squared_norm_product": valuation(product.n) - valuation(product.d),
            "v3_tensor_content": content(u) + content(v) + content(w)})
        })
        .collect();
    let input = fs::read_to_string(harvest).expect("read historical D16 inputs");
    let family: Vec<_> = input
        .lines()
        .enumerate()
        .filter_map(|(index, line)| {
            let row: Value = serde_json::from_str(line).expect("parse historical D16 input");
            if row["ring"] != "Z[1/2]" || row["lcm04"] != 4 {
                return None;
            }
            let orbits: Vec<_> = row["orbits"]
                .as_array()
                .unwrap()
                .iter()
                .map(|orbit| {
                    (
                        orbit[0].as_i64().unwrap() as i128,
                        std::array::from_fn(|i| orbit[1][i].as_i64().unwrap() as i128),
                    )
                })
                .collect();
            let (_, matrix) = build_d16_m_mats(ctx, &orbits);
            Some(json!({"index":index,"plus":matrix_audit(matrix, None)}))
        })
        .collect();
    let mut gram_poles = Vec::new();
    for r in 0..24 {
        for s in r + 1..24 {
            let entry = dot(&scheme.u[r], &scheme.u[s])
                .mul(dot(&scheme.v[r], &scheme.v[s]))
                .unwrap()
                .mul(dot(&scheme.w[r], &scheme.w[s]))
                .unwrap();
            if entry.d % 3 == 0 {
                gram_poles.push(json!([r, s, entry.to_string()]));
            }
        }
    }
    json!({"record_plus":matrix_audit(plus, Some(rhs)), "term_invariants":term_invariants,
        "gram_poles":gram_poles,
        "harvested_lcm04_4": family})
}
