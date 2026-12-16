use super::{ModularCompletion, OctCtx, Scheme, Q};
use serde_json::{json, Value};
use std::path::Path;

pub(super) fn run(
    ctx: &OctCtx,
    scheme: &Scheme,
    initial: &ModularCompletion,
    attempts: usize,
    seed: u64,
    scratch: &Path,
) -> Value {
    let columns = std::array::from_fn(|r| {
        let (a, b) = (r / 8, r % 8);
        std::array::from_fn(|i| {
            let q = scheme.u[i][a]
                .mul(scheme.v[i][b])
                .unwrap()
                .add(scheme.u[i + 12][a].mul(scheme.v[i + 12][b]).unwrap())
                .unwrap();
            assert_eq!(q.d, 1);
            i64::try_from(q.n).unwrap()
        })
    });
    let target =
        std::array::from_fn(|s| std::array::from_fn(|r| ctx.tf[r / 8][r % 8][5 + s].n as i64));
    let index = |m: &[[Q; 8]; 8]| m.map(|row| row.iter().position(|q| q.n != 0).unwrap());
    let signs = |m: &[[Q; 8]; 8]| m.map(|row| row.iter().find(|q| q.n != 0).unwrap().n as i32);
    let mut successful = Vec::new();
    let kernel = [2, 2, 1, 1, 2, 2, 2, 1];
    assert!(columns.iter().all(|row| row
        .iter()
        .zip(kernel)
        .map(|(&m, k)| m * i64::from(k))
        .sum::<i64>()
        % 3
        == 0));
    let variations: Vec<_> = (0..27)
        .map(|n| {
            std::array::from_fn(|r| {
                std::array::from_fn(|s| {
                    (initial.w16[r][s] + kernel[r] * (n / 3_i32.pow(s as u32) % 3)) % 3
                })
            })
        })
        .collect();
    for level in [2, 3, 6, 12, 24, 28] {
        let mut lifted_count = 0;
        let mut reconstructed_count = 0;
        let mut exact_count = 0;
        let restarts = if level == 2 { 1 } else { attempts };
        for i in 0..27 * restarts {
            let mut rng = crate::moduli::Rng64(seed + i as u64);
            let result = crate::engine_c_padic::hensel_lift_d8(
                3,
                &[0, 1, 2],
                &columns,
                &target,
                &index(&ctx.l1),
                &signs(&ctx.l1),
                &index(&ctx.r1),
                &signs(&ctx.r1),
                &initial.u,
                &initial.v,
                &initial.w8,
                &variations[i % 27],
                level,
                &mut rng,
            );
            let Some((residue, modulus)) = result else {
                continue;
            };
            lifted_count += 1;
            if level < 24 {
                continue;
            }
            let values: Option<Vec<_>> = residue
                .iter()
                .map(|r| {
                    let (n, d) = crate::engine_c_padic::rational_reconstruct(r, &modulus)?;
                    Q::new(n.try_into().ok()?, d.try_into().ok()?)
                })
                .collect();
            let Some(values) = values else { continue };
            reconstructed_count += 1;
            let Some(candidate) = reconstruct_scheme(ctx, scheme, &values) else {
                continue;
            };
            if crate::verify_scheme_i128(ctx, &candidate) {
                exact_count += 1;
                let candidate = crate::balance_diagonal_gauge(&candidate);
                let stats = candidate.stats().unwrap();
                if stats.rr.0 <= 3 {
                    let name = format!(
                        "candidate-{}-{}-{}-{}",
                        stats.ring_name.replace(['[', ']'], "").replace('/', "_"),
                        stats.lcm_den,
                        stats.max_abs,
                        stats.nnz
                    );
                    let text = candidate.format_text("octonion_r24_m89_local",
                        &format!("M89 simultaneous-diagonalization modular seed at 3^{level}, restart seed {}",seed+i as u64),
                        "<M_e1> (order 2, 12 orbits)");
                    let checked = crate::verify_scheme_file_bigrat(&text).unwrap();
                    assert_eq!(checked.mismatches, 0);
                    assert!(checked.norm_ok);
                    std::fs::write(scratch.join(format!("{name}.pending")), text).unwrap();
                    std::fs::rename(
                        scratch.join(format!("{name}.pending")),
                        scratch.join(format!("{name}.txt")),
                    )
                    .unwrap();
                }
            }
        }
        successful.push(
            json!({"level":level,"attempts":27*restarts,"lifts":lifted_count,"reconstructed":reconstructed_count,
            "exact":exact_count}),
        );
        if lifted_count == 0 {
            break;
        }
    }
    json!({"restarts_per_kernel_variation":attempts,"seed":seed,"depths":successful})
}

fn reconstruct_scheme(ctx: &OctCtx, base: &Scheme, values: &[Q]) -> Option<Scheme> {
    let mut scheme = base.clone();
    for i in 0..8 {
        for s in 0..3 {
            scheme.w[i][s + 5] = values[8 * s + i];
            scheme.w[i + 12][s + 5] = values[8 * s + i];
        }
    }
    for r in 0..4 {
        let (u, su) = crate::clear_vec8(values[24 + 8 * r..32 + 8 * r].try_into().unwrap())?;
        let (v, sv) = crate::clear_vec8(values[56 + 8 * r..64 + 8 * r].try_into().unwrap())?;
        scheme.u[8 + r] = u.map(Q::from_i);
        scheme.u[20 + r] = crate::mv8(&ctx.l1, &scheme.u[8 + r])?;
        scheme.v[8 + r] = v.map(Q::from_i);
        scheme.v[20 + r] = crate::mv8(&ctx.r1, &scheme.v[8 + r])?;
        let product = su.mul(sv)?;
        for s in 0..3 {
            let w = values[88 + 3 * r + s].mul(product)?;
            scheme.w[8 + r][s + 5] = w;
            scheme.w[20 + r][s + 5] = w;
        }
    }
    Some(scheme)
}
