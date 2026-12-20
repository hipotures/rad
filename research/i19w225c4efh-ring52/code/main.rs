#[allow(dead_code)]
#[path = "../../i12w219c23fg-ring51/code/ring51/lift.rs"]
mod lift;
mod telemetry;
use serde_json::json;
use std::collections::{BTreeMap, BTreeSet};
type Row = [i32; 9];
type Model = [[Row; 23]; 3];
fn canon(mut x: Row) -> Row {
    if x.iter().find(|&&i| i != 0).is_some_and(|&i| i < 0) {
        x = x.map(|i| -i)
    }
    x
}
fn add(x: Row, y: Row, s: i32) -> Row {
    canon(std::array::from_fn(|i| x[i] + s * y[i]))
}
fn rank(rows: &[u32]) -> usize {
    let mut piv = [0; 32];
    for &v in rows {
        let mut r = v;
        while r != 0 {
            let p = &mut piv[r.trailing_zeros() as usize];
            if *p == 0 {
                *p = r;
                break;
            }
            r ^= *p
        }
    }
    piv.iter().filter(|&&p| p != 0).count()
}
// Every possible relation involving one new vertex, including doubling.
fn extend(t: &[Row]) -> (Vec<u32>, BTreeMap<Row, BTreeSet<u32>>) {
    let mut rules = BTreeSet::new();
    let mut out = BTreeMap::<Row, BTreeSet<u32>>::new();
    for (i, &x) in t.iter().enumerate() {
        for (j, &y) in t[..=i].iter().enumerate() {
            for s in [-1, 1] {
                let z = add(x, y, s);
                if z == [0; 9] {
                    continue;
                }
                let pair = (1 << i) ^ (1 << j);
                if let Some(k) = t.iter().position(|&w| w == z) {
                    rules.insert(pair ^ (1 << k));
                } else {
                    out.entry(z).or_default().insert(pair ^ (1 << t.len()));
                }
            }
        }
        if x.iter().all(|v| v % 2 == 0) && !t.contains(&x.map(|v| v / 2)) {
            out.entry(x.map(|v| v / 2)).or_default().insert(1 << i);
        }
    }
    (rules.into_iter().collect(), out)
}
fn audit(t: &[Row]) -> [usize; 3] {
    assert!(t.len() >= 20 && t.iter().flatten().all(|v| v.abs() <= 1));
    let (base, xs) = extend(t);
    let mut best = [rank(&base), 0, 0];
    for (x, edges) in xs {
        let mut r = base.clone();
        r.extend(edges);
        best[1] = best[1].max(rank(&r));
        if t.len() != 20 {
            continue;
        }
        let mut ext = t.to_vec();
        ext.push(x);
        let (_, ys) = extend(&ext);
        for (_, more) in ys {
            let n = r.len();
            r.extend(more);
            best[2] = best[2].max(rank(&r));
            r.truncate(n);
        }
    }
    best
}
#[allow(dead_code)]
#[path = "../../i12w219c23fg-ring51/code/ring51/search.rs"]
mod search;

fn main() {
    let dir = std::path::PathBuf::from(std::env::args_os().nth(1).expect("fresh result directory"));
    std::fs::create_dir(&dir).unwrap();
    let mv = telemetry::Run::new();
    let space = lift::Space::new(include_str!("../fixtures/frontier.bits")).unwrap();
    let models = space.models();
    assert_eq!((models.len(), space.multiplicity()), (16, 64));
    let mut rows = vec![];
    for (id, m) in models.iter().enumerate() {
        assert!(lift::valid(m));
        let t: Vec<_> = m[1]
            .iter()
            .copied()
            .map(canon)
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect();
        assert!(matches!(t.len(), 20 | 21));
        let ranks = audit(&t);
        // Without an anchor, at most two mixed target relations and one doubling.
        assert!(ranks[0] + 3 < 13);
        let excluded = (0..=2).all(|k| t.len() + k > 22 || ranks[k] + 9 < t.len() + k);
        let mut legs = vec![];
        let limits = [13, 13, 12];
        for (leg, limit) in m.iter().zip(limits) {
            let Some(cert) = search::solve(leg, limit) else {
                break;
            };
            assert!(cert.check(leg, limit, false));
            legs.push(cert);
        }
        let failed = (legs.len() < 3).then_some(legs.len());
        assert!(!excluded || legs.len() < 2);
        let save = |name: &str, version: u8, cs: &[search::Cert]| {
            let record =
                json!({"version":version,"orbit":id,"model":m,"legs":cs,"failed_leg":failed});
            std::fs::write(dir.join(format!("{name}-{id:04}.json")), record.to_string()).unwrap();
        };
        save("orbit", 1, &legs);
        let mut costs = vec![];
        if failed.is_none() {
            let converted: Vec<_> = legs
                .iter()
                .enumerate()
                .map(|(i, c)| {
                    let cert = search::conversion::minimize(&m[i], limits[i], c).unwrap();
                    assert!(cert.check(&m[i], limits[i], true));
                    costs.push(search::conversion::cost(&cert));
                    cert
                })
                .collect();
            save("converted", 2, &converted);
        }
        let outcome = failed.map_or("52", |i| ["A failed", "B failed", "C failed"][i]);
        let rank = if t.len() == 20 { Some(ranks[2]) } else { None };
        let row = json!({"orbit":id.to_string(),"targets":t.len(),"rank":rank,"excluded":excluded,"outcome":outcome});
        println!("{row} ranks={ranks:?} conversions={costs:?}");
        rows.push(row);
    }
    mv.finish(&rows);
}
