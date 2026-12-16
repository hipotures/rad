use super::{as_float, models, numerical_rank, OctCtx, NV};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::io::{BufRead, BufReader};

pub fn summarize(ctx: &OctCtx, path: &str) -> Value {
    let models = models(ctx);
    let points = BufReader::new(std::fs::File::open(path).unwrap());
    let mut groups = BTreeMap::<_, BTreeMap<_, u32>>::new();
    for point in points.lines() {
        let v: Value = serde_json::from_str(&point.unwrap()).unwrap();
        let m = models
            .iter()
            .find(|m| Some(m.name) == v["group"].as_str())
            .unwrap();
        if !m.swap {
            continue;
        }
        let x: [f64; NV] = std::array::from_fn(|i| v["x"][i].as_f64().unwrap());
        let refs: Vec<_> = x.chunks_exact(24).collect();
        let symmetric: Vec<_> = m.equations.iter().filter(|e| e.first[2] == 16).collect();
        let alternating: Vec<_> = m.equations.iter().filter(|e| e.first[2] == 17).collect();
        let coefficient = |r: &super::Equation, t: &[f64]| {
            let [a, b, _] = r.first;
            let [d, e, _] = r.second;
            t[a] * t[b] + r.sign as f64 * t[d] * t[e]
        };
        let mut sym: Vec<_> = symmetric
            .iter()
            .flat_map(|r| refs.iter().map(|t| coefficient(r, t)))
            .collect();
        let mut alt: Vec<_> = alternating
            .iter()
            .flat_map(|r| refs.iter().map(|t| coefficient(r, t)))
            .collect();
        let rank_sym = numerical_rank(&mut sym, 12, 1e-8);
        let rank_alt = numerical_rank(&mut alt, 12, 1e-8);
        let mut augmented = Vec::new();
        for row in &alternating {
            for t in &refs {
                augmented.push(coefficient(row, t));
            }
            for k in 17..24 {
                let eq = m
                    .equations
                    .iter()
                    .find(|e| e.first == [row.first[0], row.first[1], k])
                    .unwrap();
                augmented.push(as_float(eq.target));
            }
        }
        let rank_augmented = numerical_rank(&mut augmented, 19, 1e-8);

        // A common map on the projective representatives would satisfy
        // P v_r = lambda_r u_r in all 96 rows. Gauge is absorbed in lambda.
        let mut common = vec![0.0; 96 * 76];
        for (r, t) in refs.iter().enumerate() {
            for i in 0..8 {
                let row = &mut common[(8 * r + i) * 76..(8 * r + i + 1) * 76];
                row[8 * i..8 * i + 8].copy_from_slice(&t[8..16]);
                row[64 + r] = -t[i];
            }
        }
        let common_nullity = 76 - numerical_rank(&mut common, 76, 1e-8);
        let sym_nonzero = refs.iter().filter(|t| t[16].abs() > 1e-8).count();
        let alt_nonzero = refs
            .iter()
            .filter(|t| super::infinity(&t[17..]) > 1e-8)
            .count();
        let key = format!(
            "{rank_sym}/{rank_alt}/{rank_augmented}/{common_nullity}/{sym_nonzero}/{alt_nonzero}"
        );
        *groups.entry(m.name).or_default().entry(key).or_default() += 1;
    }
    json!({"order":["symmetric_rank","alternating_rank","augmented_alternating_rank",
        "common_map_nullity","orbits_with_symmetric_weight","orbits_with_alternating_weight"],"groups":groups})
}
