mod lift;
mod search;
use search::Cert;
use serde::{Deserialize, Serialize};
use std::{env, fs, path::Path, process::ExitCode, time::Instant};

type Row = [i32; 9];
type Model = [[Row; 23]; 3];
const USAGE: &str = "ring51 enumerate BITS
ring51 solve BITS DIRECTORY [--threads N] [--all | --orbit ID]
ring51 verify BITS RESULT.json
ring51 minimize BITS WITNESS.json OUTPUT.json";
const LIMITS: [usize; 3] = [11, 13, 13];

#[derive(Serialize, Deserialize)]
struct Record {
    version: u32,
    orbit: usize,
    model: Model,
    legs: Vec<Cert>,
    failed_leg: Option<usize>,
}

impl Record {
    fn check(&self, id: usize, model: &Model) -> Result<(), String> {
        if !matches!(self.version, 1 | 2)
            || self.orbit != id
            || &self.model != model
            || !lift::valid(model)
        {
            return Err("wrong input, orbit or checkpoint version".into());
        }
        if self.legs.len() > 3
            || self.failed_leg != (self.legs.len() < 3).then_some(self.legs.len())
        {
            return Err("invalid leg count".into());
        }
        for (i, c) in self.legs.iter().enumerate() {
            if !c.check(&model[i], LIMITS[i], self.version == 2) {
                return Err(format!("invalid certificate for leg {i}"));
            }
        }
        Ok(())
    }
    fn summary(&self) -> String {
        if let Some(i) = self.failed_leg {
            return format!("no solution in search scope for leg {}", ["A", "B", "C"][i]);
        }
        let counts: Vec<_> = self.legs.iter().map(|x| x.steps.len()).collect();
        format!(
            "verified {} + {} + ({} + 14) = {} core additions",
            counts[0],
            counts[1],
            counts[2],
            counts.iter().sum::<usize>() + 14
        )
    }
}

fn read_record(path: &Path) -> Result<Record, String> {
    serde_json::from_slice(&fs::read(path).map_err(|e| e.to_string())?).map_err(|e| e.to_string())
}
fn run() -> Result<(), String> {
    let args: Vec<_> = env::args().skip(1).collect();
    if args.is_empty() || args[0] == "--help" {
        println!("{USAGE}");
        return Ok(());
    }
    let input = fs::read_to_string(args.get(1).ok_or(USAGE)?).map_err(|e| e.to_string())?;
    let space = lift::Space::new(&input)?;
    let models = space.models();
    println!(
        "{} normalized models, {} orbits, {} models per orbit",
        models.len() * space.multiplicity(),
        models.len(),
        space.multiplicity()
    );
    if args[0] == "enumerate" && args.len() == 2 {
        return Ok(());
    }
    let dir = Path::new(args.get(2).ok_or(USAGE)?);
    let minimize = args[0] == "minimize" && args.len() == 4;
    if (args[0] == "verify" && args.len() == 3) || minimize {
        let r = read_record(dir)?;
        r.check(r.orbit, models.get(r.orbit).ok_or("unknown orbit")?)?;
        if r.failed_leg.is_some() {
            return Err("negative checkpoint is not a proof".into());
        }
        if minimize {
            let mut out = Record {
                version: 2,
                legs: vec![],
                ..r
            };
            for (i, c) in r.legs.iter().enumerate() {
                let start = Instant::now();
                let best = search::conversion::minimize(&out.model[i], LIMITS[i], c)
                    .ok_or("conversion search requires 0 to 2 slack operations")?;
                println!(
                    "leg {} cost {} -> {} ({:.3}s)",
                    ["A", "B", "C"][i],
                    search::conversion::cost(c),
                    search::conversion::cost(&best),
                    start.elapsed().as_secs_f64()
                );
                out.legs.push(best);
            }
            out.check(out.orbit, &models[out.orbit])?;
            let total: usize = out.legs.iter().map(search::conversion::cost).sum();
            println!(
                "{} conversions {total}, one-shot {}",
                out.summary(),
                total + 14 + out.legs.iter().map(|c| c.steps.len()).sum::<usize>()
            );
            use std::io::Write;
            std::fs::File::create_new(&args[3])
                .and_then(|mut f| f.write_all(&serde_json::to_vec_pretty(&out).unwrap()))
                .map_err(|e| e.to_string())?;
            return Ok(());
        }
        println!("{}", r.summary());
        return Ok(());
    }
    if args[0] != "solve" {
        return Err(USAGE.into());
    }
    let mut opts = args[3..].iter();
    let mut all = false;
    let mut orbit: Option<usize> = None;
    let mut threads = std::thread::available_parallelism().map_or(1, usize::from);
    while let Some(opt) = opts.next() {
        match opt.as_str() {
            "--all" => all = true,
            "--orbit" => orbit = Some(opts.next().ok_or(USAGE)?.parse().map_err(|_| USAGE)?),
            "--threads" => {
                threads = opts
                    .next()
                    .ok_or(USAGE)?
                    .parse()
                    .ok()
                    .filter(|&n| n > 0)
                    .ok_or(USAGE)?
            }
            _ => return Err(USAGE.into()),
        }
    }
    if orbit.is_some_and(|id| all || id >= models.len()) {
        return Err(USAGE.into());
    }
    rayon::ThreadPoolBuilder::new()
        .num_threads(threads)
        .build_global()
        .map_err(|e| e.to_string())?;
    fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    println!("{threads} threads, targets {LIMITS:?}");
    let mut found = false;
    for (id, model) in models.into_iter().enumerate() {
        if orbit.is_some_and(|n| id != n) {
            continue;
        }
        let path = dir.join(format!("orbit-{id:04}.json"));
        let start = Instant::now();
        let r = if path.try_exists().map_err(|e| e.to_string())? {
            let r = read_record(&path)?;
            if r.version != 1 {
                return Err("expected a search checkpoint".into());
            }
            r.check(id, &model)?;
            println!("resumed {}", path.display());
            r
        } else {
            let mut r = Record {
                version: 1,
                orbit: id,
                model,
                legs: vec![],
                failed_leg: None,
            };
            for i in 0..3 {
                println!("orbit {id}, leg {}", ["A", "B", "C"][i]);
                if let Some(c) = search::solve(&model[i], LIMITS[i]) {
                    r.legs.push(c)
                } else {
                    r.failed_leg = Some(i);
                    break;
                }
            }
            r.check(id, &model)?;
            let tmp = path.with_extension("tmp");
            fs::write(&tmp, serde_json::to_vec_pretty(&r).unwrap())
                .and_then(|_| fs::rename(tmp, &path))
                .map_err(|e| e.to_string())?;
            r
        };
        println!(
            "{} {} ({:.3}s)",
            path.display(),
            r.summary(),
            start.elapsed().as_secs_f64()
        );
        if r.failed_leg.is_none() {
            found = true;
            if !all {
                break;
            }
        }
    }
    if !found {
        return Err("no witness in the searched scope".into());
    }
    Ok(())
}
fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const BITS: &str = include_str!("../../fixtures/i12w219c23fg.bits");
    fn witness() -> Model {
        let mut x = [[[0; 9]; 23]; 3];
        for (leg, s) in x.iter_mut().zip([
            include_str!("../../runs/20261220T1535Z-model12-ring51/results/m12_A.slegs"),
            include_str!("../../runs/20261220T1535Z-model12-ring51/results/m12_B.slegs"),
            include_str!("../../runs/20261220T1535Z-model12-ring51/results/m12_C.slegs"),
        ]) {
            for (v, t) in leg.iter_mut().flatten().zip(s.split_whitespace()) {
                *v = t.parse().unwrap()
            }
        }
        x
    }
    #[test]
    fn reference() {
        let space = lift::Space::new(BITS).unwrap();
        let models = space.models();
        assert_eq!((models.len(), space.multiplicity()), (32, 64));
        let mut x = witness();
        assert!(lift::valid(&x));
        let canonical = space.canonical(x);
        assert_eq!(models.iter().filter(|&&m| m == canonical).count(), 1);
        println!(
            "reference orbit {}",
            models.iter().position(|&m| m == canonical).unwrap()
        );
        x[0][0][0] *= -1;
        assert!(!lift::valid(&x));
        assert!(lift::Space::new(&BITS[1..]).is_err());
    }
    #[test]
    fn helper_tiers() {
        let mut rows = [[0; 9]; 10];
        for (i, r) in rows[..9].iter_mut().enumerate() {
            r[i] = 1
        }
        for n in 2..=4 {
            rows[9][..n].fill(1);
            assert!(search::solve(&rows, n - 2).is_none());
            let c = search::solve(&rows, n - 1).unwrap();
            assert!(c.check(&rows, n - 1, false));
        }
    }
    #[test]
    fn retained_chains() {
        let log = include_str!("../../runs/20261220T1535Z-model12-ring51/results/run.log");
        let model = witness();
        for (i, label) in ["A", "B", "C"].iter().enumerate() {
            let block = log
                .split_once(&format!("----- {label} -----"))
                .unwrap()
                .1
                .split("-----")
                .next()
                .unwrap();
            let c = search::from_log(&model[i], block);
            assert_eq!(c.steps.len(), LIMITS[i]);
            assert!(c.check(&model[i], LIMITS[i], false));
            assert!(!c.check(&model[i], LIMITS[i] - 1, false));
        }
    }
    #[test]
    fn cheaper_unit_basis() {
        let mut rows = [[0; 9]; 9];
        for (i, r) in rows.iter_mut().enumerate() {
            r[i] = 1;
        }
        rows[0][1] = 1;
        let seed = Cert {
            basis: rows.to_vec(),
            steps: vec![],
        };
        let best = search::conversion::minimize(&rows, 1, &seed).unwrap();
        assert_eq!(search::conversion::cost(&best), 0);
        assert!(best.check(&rows, 1, true));
        assert!(!best.check(&rows, 1, false));
        assert!(search::conversion::minimize(&rows, 3, &seed).is_none());
    }
    #[test]
    fn tiny() {
        let mut rows = [[0; 9]; 9];
        for (i, r) in rows.iter_mut().enumerate() {
            r[i] = 1
        }
        let mut c = search::solve(&rows, 0).unwrap();
        assert!(c.check(&rows, 0, false));
        c.steps.push((0, 9, 1));
        assert!(!c.check(&rows, 1, false));
    }
    #[test]
    #[ignore = "explicit CPU server integration check"]
    fn known_search() {
        for (i, rows) in witness().iter().enumerate() {
            let cert = search::solve(rows, LIMITS[i]).unwrap();
            assert!(cert.check(rows, LIMITS[i], false));
        }
    }
}
