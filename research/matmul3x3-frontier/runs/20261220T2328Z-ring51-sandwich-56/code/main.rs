#[allow(dead_code)]
#[path = "../../../../i12w219c23fg-ring51/code/ring51/lift.rs"]
mod lift;
#[allow(dead_code)]
#[path = "../../../../i12w219c23fg-ring51/code/ring51/search.rs"]
mod search;

use rayon::prelude::*;
use serde_json::json;
use std::{array::from_fn, collections::BTreeSet, fs, path::PathBuf};

type Row = [i32; 9];
type Model = [[Row; 23]; 3];
type Axis = [[i32; 3]; 3];

fn cross(a: [i32; 3], b: [i32; 3]) -> [i32; 3] {
    from_fn(|i| a[(i + 1) % 3] * b[(i + 2) % 3] - a[(i + 2) % 3] * b[(i + 1) % 3])
}
fn dual(a: Axis) -> Axis {
    let d: Axis = from_fn(|i| cross(a[(i + 1) % 3], a[(i + 2) % 3]));
    let det: i32 = (0..3).map(|i| a[0][i] * d[0][i]).sum();
    assert_eq!(det.abs(), 1);
    d.map(|r| r.map(|x| x * det))
}
fn transform(m: Model, [p, q, r]: [Axis; 3]) -> Model {
    let pairs = [(dual(p), q), (dual(q), r), (p, dual(r))];
    from_fn(|i| {
        let (u, v) = pairs[i];
        m[i].map(|w| {
            from_fn(|k| {
                (0..9)
                    .map(|j| w[j] * u[k / 3][j / 3] * v[k % 3][j % 3])
                    .sum()
            })
        })
    })
}

fn enough(t: &[usize]) -> bool {
    let mut pos = [0u32; 512];
    for (i, &x) in t.iter().enumerate() {
        pos[x] = 1 << i;
    }
    let mut piv = [0u32; 24];
    let mut rank = 0;
    for (i, &x) in t.iter().enumerate() {
        for &y in &t[..i] {
            let z = pos[x ^ y];
            if z <= pos[x] {
                continue;
            }
            let mut v = pos[x] | pos[y] | z;
            while v != 0 {
                let p = &mut piv[v.trailing_zeros() as usize];
                if *p == 0 {
                    *p = v;
                    rank += 1;
                    break;
                }
                v ^= *p;
            }
        }
    }
    rank + 9 >= t.len()
}

fn sets_from_bits(bits: &[usize], limit: usize) -> Vec<Vec<usize>> {
    let mut t: Vec<usize> = bits.iter().copied().collect::<BTreeSet<_>>().into_iter().collect();
    let d = t.len();
    let slack = (limit + 9).checked_sub(d).unwrap_or(99);
    if slack > 2 {
        return vec![];
    }
    let mut out = vec![];
    if enough(&t) {
        out.push(t.clone());
    }
    if slack >= 1 {
        for x in 1..512 {
            if t.contains(&x) {
                continue;
            }
            t.push(x);
            if enough(&t) {
                out.push(t.clone());
            }
            if slack == 2 {
                for y in (x + 1)..512 {
                    if t.contains(&y) {
                        continue;
                    }
                    t.push(y);
                    if enough(&t) {
                        out.push(t.clone());
                    }
                    t.pop();
                }
            }
            t.pop();
        }
    }
    out
}

fn bound(u: Axis, v: Axis, sets: &[Vec<usize>]) -> usize {
    if sets.is_empty() {
        return 99;
    }
    let units: [usize; 9] = from_fn(|k| {
        (0..9)
            .map(|i| ((u[k / 3][i / 3] * v[k % 3][i % 3] & 1) as usize) << i)
            .sum()
    });
    sets.iter()
        .map(|t| units.iter().filter(|x| !t.contains(x)).count())
        .min()
        .unwrap()
}

fn lifts(a: Axis) -> Vec<Axis> {
    let mut out = vec![a];
    for i in 0..3 {
        for j in 0..3 {
            if a[i][j] == 0 || a[i][..j].iter().all(|&x| x == 0) {
                continue;
            }
            for k in 0..out.len() {
                let mut b = out[k];
                b[i][j] = -1;
                out.push(b);
            }
        }
    }
    out
}

fn all_axes() -> Vec<Axis> {
    let mut axes = vec![];
    for x in 1..8 {
        for y in (x + 1)..8 {
            for z in (y + 1)..8 {
                if x ^ y != z {
                    axes.push([x, y, z].map(|a| from_fn(|i| (a >> i) & 1)));
                }
            }
        }
    }
    assert_eq!(axes.len(), 28);
    axes
}

fn model_to_bits(m: &Model) -> [[usize; 23]; 3] {
    from_fn(|l| {
        from_fn(|t| (0..9).map(|i| ((m[l][t][i] & 1) as usize) << i).sum::<usize>())
    })
}

fn solve_bits(label: &str, bits_str: &str, limits: [usize; 3], max_cand_sum: usize, out_dir: &PathBuf) {
    let space = lift::Space::new(bits_str).unwrap();
    let models = space.models();
    println!("[{label}] orbits={} limits={limits:?}", models.len());
    let f2 = model_to_bits(&models[0]);
    let axes = all_axes();
    let tables: Vec<[[usize; 28]; 28]> = (0..3)
        .map(|i| {
            let opts = sets_from_bits(&f2[i], limits[i]);
            let mut table = [[99usize; 28]; 28];
            if opts.is_empty() {
                return table;
            }
            println!("[{label}] leg {i} (d={}) rank survivors: {}", f2[i].iter().collect::<BTreeSet<_>>().len(), opts.len());
            for (j, &a) in axes.iter().enumerate() {
                for (k, &b) in axes.iter().enumerate() {
                    table[j][k] = if i == 2 {
                        bound(dual(a), b, &opts)
                    } else {
                        bound(a, dual(b), &opts)
                    };
                }
            }
            table
        })
        .collect();

    if tables.iter().any(|t| t[0][0] == 99) {
        println!("[{label}] no survivors on at least one leg for limits={limits:?}");
        return;
    }

    let mut hist = [0usize; 28];
    let mut cands = vec![];
    let mut min_sum = 99usize;
    for i in 0..28 {
        for j in 0..28 {
            for k in 0..28 {
                let costs = [tables[0][i][j], tables[1][j][k], tables[2][i][k]];
                let sum: usize = costs.iter().sum();
                if sum < 28 {
                    hist[sum] += 1;
                }
                if sum < min_sum {
                    min_sum = sum;
                }
                if sum <= max_cand_sum {
                    cands.push((sum, i, j, k, costs));
                }
            }
        }
    }
    cands.sort_by_key(|x| x.0);
    println!("[{label}] min_binary_conv_lb={min_sum} hist[0..=12]={:?} cands(<= {max_cand_sum})={}", &hist[..13], cands.len());

    // First verify which orbits in the original basis actually solve core=51!
    let orig_orbits: Vec<usize> = (0..models.len())
        .into_par_iter()
        .filter(|&id| {
            (0..3).all(|i| search::solve(&models[id][i], limits[i]).is_some())
        })
        .collect();
    println!("[{label}] orig orbits solving core={}: {orig_orbits:?}", limits.iter().sum::<usize>() + 14);
    if orig_orbits.is_empty() {
        return;
    }

    let mut best_conv: usize = 99;
    let mut tried_triples = 0usize;
    for (lb_sum, i, j, k, costs) in cands {
        if lb_sum >= best_conv {
            break;
        }
        tried_triples += 1;
        if tried_triples > 40 && best_conv < 12 {
            break;
        }
        let [a, b, c] = [axes[i], axes[j], axes[k]];
        let ps = lifts(a);
        let qs = lifts(b);
        let rs = lifts(c);
        // Parallel over (p, q, r, orbit)
        let mut jobs = vec![];
        for &p in &ps {
            for &q in &qs {
                for &r in &rs {
                    jobs.push((p, q, r));
                }
            }
        }
        let found = jobs.par_iter().find_map_any(|&(p, q, r)| {
            for &id in &orig_orbits {
                let model = transform(models[id], [p, q, r]);
                if model.iter().flatten().flatten().any(|x| x.abs() > 1) {
                    continue;
                }
                if !lift::valid(&model) {
                    continue;
                }
                let mut legs = vec![];
                let mut total_conv = 0usize;
                for l in 0..3 {
                    let Some(seed) = search::solve(&model[l], limits[l]) else {
                        break;
                    };
                    let Some(cert) = search::conversion::minimize(&model[l], limits[l], &seed) else {
                        break;
                    };
                    if !cert.check(&model[l], limits[l], true) {
                        break;
                    }
                    let cc = search::conversion::cost(&cert);
                    total_conv += cc;
                    if total_conv >= best_conv {
                        break;
                    }
                    legs.push((cc, cert));
                }
                if legs.len() == 3 && total_conv < best_conv {
                    return Some((total_conv, id, p, q, r, model, legs));
                }
            }
            None
        });
        if let Some((total_conv, id, p, q, r, model, legs)) = found {
            best_conv = total_conv;
            let lc: Vec<usize> = legs.iter().map(|x| x.0).collect();
            let certs: Vec<_> = legs.into_iter().map(|x| x.1).collect();
            let core_cost: usize = limits.iter().sum::<usize>() + 14;
            println!(
                "[{label}] *** NEW BEST *** core={core_cost} + conv={total_conv} {lc:?} = one-shot {} (lb_sum={lb_sum} {costs:?} triple=({i},{j},{k}) orbit={id})",
                core_cost + total_conv
            );
            let bits: String = model
                .iter()
                .flatten()
                .flatten()
                .map(|&x| if x == 0 { '0' } else { '1' })
                .collect();
            let rec = json!({
                "label": label,
                "core": core_cost,
                "conv": total_conv,
                "conv_legs": lc,
                "one_shot": core_cost + total_conv,
                "limits": limits,
                "orbit": id,
                "lb_sum": lb_sum,
                "lb_costs": costs,
                "triple": [i, j, k],
                "axes": [p, q, r],
                "model": model,
                "legs": certs,
                "bits": bits,
            });
            let fname = format!("{label}_c{core_cost}_conv{total_conv}_os{}.json", core_cost + total_conv);
            fs::write(out_dir.join(&fname), serde_json::to_string_pretty(&rec).unwrap()).unwrap();
        }
    }
    println!("[{label}] DONE best_conv={best_conv} (one-shot={})", limits.iter().sum::<usize>() + 14 + best_conv);
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let mode = args.get(1).map(String::as_str).unwrap_or("ring51");
    let out_dir = PathBuf::from("work/ring51-sandwich/out");
    fs::create_dir_all(&out_dir).unwrap();

    if mode == "ring51" {
        let bits = fs::read_to_string("../i12w219c23fg-ring51/fixtures/i12w219c23fg.bits").unwrap();
        solve_bits("i12w219c23fg", bits.trim(), [11, 13, 13], 10, &out_dir);
    } else if mode == "solve_tops" {
        let raw = fs::read_to_string("work/ring51-sandwich/class0_core51_candidates.jsonl").unwrap();
        let targets: &[(u64, [usize; 3])] = &[
            (17, [13, 12, 12]),
            (7814, [12, 13, 12]),
            (152, [12, 13, 12]),
            (9757, [13, 12, 12]),
            (109, [14, 12, 11]),
            (6752, [12, 14, 11]),
            (615, [13, 13, 11]),
            (9150, [13, 13, 11]),
        ];
        for line in raw.lines() {
            let v: serde_json::Value = serde_json::from_str(line).unwrap();
            let idx = v["idx"].as_u64().unwrap();
            for &(ti, lim) in targets {
                if idx == ti {
                    let mut bits = String::with_capacity(621);
                    for l in 0..3 {
                        for t in 0..23 {
                            let m = v["f2"][l][t].as_u64().unwrap();
                            for b in 0..9 {
                                bits.push(if ((m >> b) & 1) == 1 { '1' } else { '0' });
                            }
                        }
                    }
                    let lbl = format!("idx{idx}_{}_{}_{}", lim[0], lim[1], lim[2]);
                    solve_bits(&lbl, &bits, lim, 9, &out_dir);
                }
            }
        }
    } else if mode == "screen_all" {
        let raw = fs::read_to_string("work/ring51-sandwich/class0_core51_candidates.jsonl").unwrap();
        let axes = all_axes();
        let mut bests = vec![];
        for line in raw.lines() {
            let v: serde_json::Value = serde_json::from_str(line).unwrap();
            let idx = v["idx"].as_u64().unwrap();
            let d = v["d"].as_u64().unwrap() as usize;
            let f2: [[usize; 23]; 3] = from_fn(|l| {
                from_fn(|t| v["f2"][l][t].as_u64().unwrap() as usize)
            });
            let perms: &[[usize; 3]] = if d == 60 {
                &[
                    [11, 13, 13], [13, 11, 13], [13, 13, 11],
                    [11, 12, 14], [11, 14, 12], [12, 11, 14], [12, 14, 11], [14, 11, 12], [14, 12, 11],
                    [12, 12, 13], [12, 13, 12], [13, 12, 12],
                ]
            } else {
                &[
                    [11, 13, 13], [13, 11, 13], [13, 13, 11],
                    [12, 12, 13], [12, 13, 12], [13, 12, 12],
                    [11, 12, 14], [11, 14, 12], [12, 11, 14], [12, 14, 11], [14, 11, 12], [14, 12, 11],
                ]
            };
            // Precompute sets_from_bits for each leg & possible slack in {0,1,2}
            let leg_d: [usize; 3] = from_fn(|l| f2[l].iter().collect::<BTreeSet<_>>().len());
            let mut tbl_cache = [[[99usize; 28]; 28]; 9]; // (leg*3 + slack)
            let mut computed = [false; 9];
            for &lim in perms {
                if (0..3).any(|l| lim[l] + 9 < leg_d[l] || (lim[l] + 9 - leg_d[l]) > 2) {
                    continue;
                }
                for l in 0..3 {
                    let sl = lim[l] + 9 - leg_d[l];
                    let ci = l * 3 + sl;
                    if !computed[ci] {
                        computed[ci] = true;
                        let opts = sets_from_bits(&f2[l], lim[l]);
                        if !opts.is_empty() {
                            for (j, &a) in axes.iter().enumerate() {
                                for (k, &b) in axes.iter().enumerate() {
                                    tbl_cache[ci][j][k] = if l == 2 {
                                        bound(dual(a), b, &opts)
                                    } else {
                                        bound(a, dual(b), &opts)
                                    };
                                }
                            }
                        }
                    }
                }
                let s0 = lim[0] + 9 - leg_d[0];
                let s1 = 3 + lim[1] + 9 - leg_d[1];
                let s2 = 6 + lim[2] + 9 - leg_d[2];
                if tbl_cache[s0][0][0] == 99 || tbl_cache[s1][0][0] == 99 || tbl_cache[s2][0][0] == 99 {
                    continue;
                }
                let mut best = 99usize;
                for i in 0..28 {
                    for j in 0..28 {
                        let ab = tbl_cache[s0][i][j];
                        if ab >= best { continue; }
                        for k in 0..28 {
                            let s = ab + tbl_cache[s1][j][k] + tbl_cache[s2][i][k];
                            if s < best { best = s; }
                        }
                    }
                }
                if best <= 8 {
                    bests.push((best, d, idx, lim, leg_d));
                    println!("HIT idx={idx} d={d} leg_d={leg_d:?} lim={lim:?} min_conv_lb={best}");
                }
            }
        }
        bests.sort();
        println!("TOTAL hits <= 8: {}", bests.len());
        for b in bests.iter().take(20) {
            println!("  TOP: conv_lb={} d={} idx={} lim={:?} leg_d={:?}", b.0, b.1, b.2, b.3, b.4);
        }
    }
}
