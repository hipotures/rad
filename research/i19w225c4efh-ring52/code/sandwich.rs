#[allow(dead_code)]
#[path = "../../i12w219c23fg-ring51/code/ring51/lift.rs"]
mod lift;
#[allow(dead_code)]
#[path = "../../i12w219c23fg-ring51/code/ring51/search.rs"]
mod search;
#[allow(dead_code)]
mod telemetry;
use serde_json::json;
use std::{array::from_fn, collections::BTreeSet, fs};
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
// A fresh output gives a new independent relation over the wire labels.
fn enough(t: &[usize]) -> bool {
    let mut pos = [0u32; 512];
    for (i, &x) in t.iter().enumerate() {
        pos[x] = 1 << i
    }
    let mut piv = [0u32; 22];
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
fn sets(rows: &[Row; 23], limit: usize) -> Vec<Vec<usize>> {
    let mut t: Vec<_> = rows
        .iter()
        .map(|w| (0..9).map(|i| ((w[i] & 1) as usize) << i).sum::<usize>())
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect();
    assert_eq!(t.len(), 20);
    let mut out = vec![];
    if enough(&t) {
        out.push(t.clone())
    }
    for x in 1..512 {
        if t.contains(&x) {
            continue;
        }
        t.push(x);
        if enough(&t) {
            out.push(t.clone())
        }
        if limit == 13 {
            for y in x + 1..512 {
                if t.contains(&y) {
                    continue;
                }
                t.push(y);
                if enough(&t) {
                    out.push(t.clone())
                }
                t.pop();
            }
        }
        t.pop();
    }
    out
}
fn bound(u: Axis, v: Axis, sets: &[Vec<usize>]) -> usize {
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
                out.push(b)
            }
        }
    }
    out
}
fn main() {
    let dir = std::path::PathBuf::from(std::env::args_os().nth(1).unwrap());
    fs::create_dir(&dir).unwrap();
    let mv = telemetry::Run::with_definition(include_str!("sandwich.json"));
    let m = lift::Space::new(include_str!("../fixtures/frontier.bits"))
        .unwrap()
        .models();
    let limits = [13, 13, 12];
    let mut axes = vec![];
    for x in 1..8 {
        for y in x + 1..8 {
            for z in y + 1..8 {
                if x ^ y != z {
                    axes.push([x, y, z].map(|a| from_fn(|i| (a >> i) & 1)))
                }
            }
        }
    }
    assert_eq!(axes.len(), 28);
    let tables: Vec<_> = (0..3)
        .map(|i| {
            let opts = sets(&m[3][i], limits[i]);
            println!("leg {i} rank survivors {}", opts.len());
            let mut table = [[0; 28]; 28];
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
    let mut hist = [0usize; 28];
    let mut candidates = vec![];
    for i in 0..28 {
        for j in 0..28 {
            for k in 0..28 {
                let costs = [tables[0][i][j], tables[1][j][k], tables[2][i][k]];
                let sum: usize = costs.iter().sum();
                hist[sum] += 1;
                if sum <= 3 {
                    println!("candidate {i} {j} {k} {costs:?}");
                    candidates.push([axes[i], axes[j], axes[k]])
                }
            }
        }
    }
    println!("histogram {hist:?}");
    let mut seen = BTreeSet::new();
    for [a, b, c] in candidates {
        for p in lifts(a) {
            for q in lifts(b) {
                for r in lifts(c) {
                    for id in [3, 7] {
                        let model = transform(m[id], [p, q, r]);
                        assert!(lift::valid(&model));
                        if model.iter().flatten().flatten().any(|x| x.abs() > 1) {
                            continue;
                        }
                        let mut legs = vec![];
                        for i in 0..3 {
                            let seed = search::solve(&model[i], limits[i]).unwrap();
                            let cert =
                                search::conversion::minimize(&model[i], limits[i], &seed).unwrap();
                            assert!(cert.check(&model[i], limits[i], true));
                            let cost = search::conversion::cost(&cert);
                            println!("orbit {id} leg {i} cost {cost}");
                            if cost != 1 {
                                break;
                            }
                            legs.push(cert);
                        }
                        if legs.len() == 3 && seen.insert(id) {
                            let bits: String = model
                                .iter()
                                .flatten()
                                .flatten()
                                .map(|&x| if x == 0 { '0' } else { '1' })
                                .collect();
                            let rec = json!({"version":2,"orbit":id,"model":model,"legs":legs,"failed_leg":null,"axes":[p,q,r]});
                            println!("winner {id} {p:?} {q:?} {r:?}");
                            fs::write(dir.join(format!("lift-{id}.bits")), format!("{bits}\n"))
                                .unwrap();
                            fs::write(dir.join(format!("lift-{id}.json")), rec.to_string())
                                .unwrap();
                        }
                    }
                }
            }
        }
    }
    mv.finish(
        &hist
            .iter()
            .enumerate()
            .map(|(i, n)| json!({"cost":i.to_string(),"triples":n}))
            .collect::<Vec<_>>(),
    );
}
