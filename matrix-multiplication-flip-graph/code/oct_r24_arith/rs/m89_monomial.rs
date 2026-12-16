use crate::{clear_vec8, mv8, OctCtx, Scheme, Q};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};

type Vector = [i128; 8];
type Pair = [Vector; 2];

fn projective(mut v: Vector) -> Vector {
    let gcd = v.iter().fold(0, |g, &x| crate::gcd128(g, x));
    let sign = v.iter().find(|&&x| x != 0).unwrap().signum();
    for x in &mut v {
        *x = *x / gcd * sign;
    }
    v
}

fn target_bases(ctx: &OctCtx, input: &str) -> BTreeMap<Vec<Pair>, Vec<usize>> {
    let mut keys = BTreeMap::new();
    for (index, line) in input.lines().enumerate() {
        let v: Value = serde_json::from_str(line).unwrap();
        if v["ring"] != "Z[1/2]" || v["lcm04"] != 4 {
            continue;
        }
        let mut key = Vec::new();
        for row in v["orbits"].as_array().unwrap() {
            let u = std::array::from_fn(|i| Q::from_i(i128::from(row[1][i].as_i64().unwrap())));
            let v = mv8(&ctx.j4, &u).unwrap();
            let lu = mv8(&ctx.l1, &u).unwrap();
            let rv = mv8(&ctx.r1, &v).unwrap();
            for (u, v) in [(u, v), (lu, rv)] {
                key.push([projective(u.map(|q| q.n)), projective(v.map(|q| q.n))]);
            }
        }
        key.sort_unstable();
        keys.entry(key).or_insert_with(Vec::new).push(index);
    }
    keys
}

fn sign_solution(ctx: &OctCtx, permutations: &[[usize; 8]; 3]) -> Option<u32> {
    let mut pivots = [0u32; 24];
    for a in 0..8 {
        for b in 0..8 {
            let c = a ^ b;
            let source = ctx.tf[a][b][c];
            let destination = ctx.tf[permutations[0][a]][permutations[1][b]][permutations[2][c]];
            assert_eq!(source.n.abs(), 1);
            assert_eq!(destination.n.abs(), 1);
            let mismatch = u32::from(source != destination);
            let mut row = (1 << a) | (1 << (8 + b)) | (1 << (16 + c)) | (mismatch << 24);
            loop {
                let pivot = row.trailing_zeros() as usize;
                if pivot >= 24 {
                    if row != 0 {
                        return None;
                    }
                    break;
                }
                if pivots[pivot] == 0 {
                    pivots[pivot] = row;
                    break;
                }
                row ^= pivots[pivot];
            }
        }
    }
    assert_eq!(pivots.iter().filter(|&&p| p != 0).count(), 19);
    let mut bits = 1u32 << 24;
    for (i, &row) in pivots.iter().enumerate().rev() {
        bits |= ((row & bits).count_ones() % 2) << i;
    }
    Some(bits & ((1 << 24) - 1))
}

fn permute(v: &Vector, permutation: &[usize; 8], signs: u32) -> Vector {
    let mut result = [0; 8];
    for i in 0..8 {
        result[permutation[i]] = if signs & (1 << i) == 0 { v[i] } else { -v[i] };
    }
    result
}

fn permute_q(v: &[Q; 8], permutation: &[usize; 8], signs: u32) -> [Q; 8] {
    let mut result = [Q::ZERO; 8];
    for i in 0..8 {
        result[permutation[i]] = if signs & (1 << i) == 0 {
            v[i]
        } else {
            v[i].neg().unwrap()
        };
    }
    result
}

fn preserves_split(ctx: &OctCtx, permutation: &[[usize; 8]; 3], signs: u32) -> bool {
    if permutation[2][5..].iter().any(|&i| i < 5) {
        return false;
    }
    [Q::ONE, Q::from_i(-1)].into_iter().any(|sign| {
        [ctx.l1, ctx.r1].iter().enumerate().all(|(m, matrix)| {
            (0..8).all(|c| {
                let column = std::array::from_fn(|r| matrix[r][c]);
                let e = std::array::from_fn(|r| Q::from_i(i128::from(r == c)));
                let em = permute_q(&e, &permutation[m], signs >> (8 * m));
                let lhs = permute_q(&column, &permutation[m], signs >> (8 * m));
                let rhs = mv8(matrix, &em).unwrap().map(|q| q.mul(sign).unwrap());
                lhs == rhs
            })
        })
    })
}

pub fn search(ctx: &OctCtx, record_path: &str, harvest_path: &str) -> Value {
    let record = std::fs::read_to_string(record_path).unwrap();
    let scheme = Scheme::parse_text(&record).unwrap();
    assert!(crate::verify_scheme_i128(ctx, &scheme));
    let harvest = std::fs::read_to_string(harvest_path).unwrap();
    let targets = target_bases(ctx, &harvest);
    let terms: Vec<_> = (0..24)
        .filter(|r| r % 12 < 8)
        .map(|r| {
            [
                clear_vec8(&scheme.u[r]).unwrap().0,
                clear_vec8(&scheme.v[r]).unwrap().0,
            ]
        })
        .collect();
    let mut witnesses = BTreeMap::new();
    let mut split_witnesses = BTreeMap::new();
    let mut signatures = 0;
    for a in 1..8 {
        for b in 1..8 {
            if a == b {
                continue;
            }
            for c in 1..8 {
                if c == a || c == b || c == a ^ b {
                    continue;
                }
                let linear = [0, a, b, a ^ b, c, a ^ c, b ^ c, a ^ b ^ c];
                for u in 0..8 {
                    for v in 0..8 {
                        let shift = [u, v, u ^ v];
                        let permutation = shift.map(|s| linear.map(|j| j ^ s));
                        let Some(signs) = sign_solution(ctx, &permutation) else {
                            continue;
                        };
                        signatures += 32;
                        for character in 0usize..8 {
                            let mask = (0..8)
                                .fold(0, |s, i| s | (((i & character).count_ones() % 2) << i));
                            // The remaining two characters negate complete modes
                            // and do not change the primitive projective inputs.
                            let signs = signs ^ (mask | (mask << 8) | (mask << 16));
                            let mut key: Vec<_> = terms
                                .iter()
                                .map(|term| {
                                    std::array::from_fn(|m| {
                                        projective(permute(
                                            &term[m],
                                            &permutation[m],
                                            signs >> (8 * m),
                                        ))
                                    })
                                })
                                .collect();
                            key.sort_unstable();
                            let Some(indices) = targets.get(&key) else {
                                continue;
                            };
                            let split = preserves_split(ctx, &permutation, signs);
                            let fresh: Vec<_> = indices
                                .iter()
                                .filter(|&&i| {
                                    !witnesses.contains_key(&i)
                                        || (split && !split_witnesses.contains_key(&i))
                                })
                                .copied()
                                .collect();
                            if fresh.is_empty() {
                                continue;
                            }
                            let transform = |terms: &[[Q; 8]], mode| {
                                terms
                                    .iter()
                                    .map(|term| {
                                        permute_q(term, &permutation[mode], signs >> (8 * mode))
                                    })
                                    .collect()
                            };
                            let image = Scheme {
                                u: transform(&scheme.u, 0),
                                v: transform(&scheme.v, 1),
                                w: transform(&scheme.w, 2),
                            };
                            assert!(crate::verify_scheme_i128(ctx, &image));
                            assert_eq!(image.stats().unwrap().lcm_den, 24);
                            for index in fresh {
                                let witness = json!({"permutation":permutation,
                                    "sign_masks": [signs&255,(signs>>8)&255,(signs>>16)&255]});
                                if split {
                                    split_witnesses
                                        .entry(index)
                                        .or_insert_with(|| witness.clone());
                                }
                                witnesses.entry(index).or_insert(witness);
                            }
                        }
                    }
                }
            }
        }
    }
    let historical = BTreeSet::from([98, 41, 30, 82, 53, 27, 10, 6, 89, 50, 23]);
    let matched: Vec<_> = historical
        .intersection(&witnesses.keys().copied().collect())
        .copied()
        .collect();
    json!({"signed_monomial_stabilizers":signatures,"historical_highlighted_indices":historical,
        "matched_highlighted_indices":matched,"witnesses":witnesses,
        "split_preserving_witnesses":split_witnesses})
}
