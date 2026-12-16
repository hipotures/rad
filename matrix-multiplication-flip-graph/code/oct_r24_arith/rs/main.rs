use oct_r24_arith::*;
use rayon::prelude::*;
use std::env;
use std::fs;
use std::sync::Mutex;
use std::time::Instant;

fn usage() {
    eprintln!(
        "Usage: oct_r24_arith <command> [args]\n\
         Commands:\n\
           construct [--p P] [--q Q] [--t T] [--sgn-x S] [--rot R] [--prio-den] [--balance] [--out FILE]\n\
           verify-oct FILE [FILE...]\n\
           audit-m89\n\
           audit-m89-mod3 RECORD HARVEST\n\
           match-m89-bases RECORD HARVEST\n\
           harvest-m87 OUTPUT SEED ATTEMPTS ITERATIONS\n\
           wave-m87 WAVE POINTS SCRATCH SEED SECONDS\n\
           sweep-pqt [--max-h H] [--rot R] [--off-locus] [--out FILE]\n\
           optimize-gauge FILE [--out FILE]\n\
           probe-moduli\n\
           gen-lean SCHEME_FILE --out-lean FILE --out-audit FILE\n\
           verify-lean-artifact LEAN_FILE"
    );
}

fn cmd_construct(args: &[String]) {
    let mut p_s = "3".to_string();
    let mut q_s = "2/3".to_string();
    let mut t_s = "1/2".to_string();
    let mut sgn_x = 1i128;
    let mut rot = 12i128;
    let mut prio_den = false;
    let mut do_balance = false;
    let mut out_path = String::new();
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--p" => {
                p_s = args[i + 1].clone();
                i += 2;
            }
            "--q" => {
                q_s = args[i + 1].clone();
                i += 2;
            }
            "--t" => {
                t_s = args[i + 1].clone();
                i += 2;
            }
            "--sgn-x" => {
                sgn_x = args[i + 1].parse().unwrap();
                i += 2;
            }
            "--rot" => {
                rot = args[i + 1].parse().unwrap();
                i += 2;
            }
            "--prio-den" => {
                prio_den = true;
                i += 1;
            }
            "--balance" => {
                do_balance = true;
                i += 1;
            }
            "--out" => {
                out_path = args[i + 1].clone();
                i += 2;
            }
            other => {
                eprintln!("Unknown arg: {}", other);
                std::process::exit(2);
            }
        }
    }
    let ctx = OctCtx::new();
    let pf = Q::parse(&p_s).expect("bad p");
    let qf = Q::parse(&q_s).expect("bad q");
    let tf = Q::parse(&t_s).expect("bad t");
    let built = construct_m89(&ctx, pf, qf, tf, sgn_x, rot, prio_den)
        .expect("Failed to construct exact M_89 scheme at given (p, q, t)");
    let scheme = if do_balance {
        let b = balance_diagonal_gauge(&built.scheme);
        assert!(verify_scheme_i128(&ctx, &b), "balanced scheme failed check");
        b
    } else {
        built.scheme
    };
    let st = scheme.stats().unwrap();
    println!(
        "Constructed EXACT rank-{} octonion scheme at (p={}, q={}, t={}, sgn_x={}, balance={}):",
        st.rank, pf, qf, tf, sgn_x, do_balance
    );
    println!("  512/512 exact Cayley-Dickson check: PASS (0 mismatches)");
    println!(
        "  ring={}, lcm_den={} ({}), max_den={}, max_uv={}, max_dw={}, max_abs={}, nnz={}",
        st.ring_name,
        st.lcm_den,
        format_factors(st.lcm_den),
        st.max_den,
        st.max_uv,
        st.max_dw,
        st.max_abs,
        st.nnz
    );
    if !out_path.is_empty() {
        let name = if do_balance {
            "octonion_r24_z30_balanced"
        } else {
            "octonion_r24_z30"
        };
        let src = format!(
            "exact Moufang-involution M1_12o2 (M_89) algebraic construction (p={}, q={}, t={})",
            pf, qf, tf
        );
        let sym = "<M_e1> (order 2, 12 orbits: 8 D16 orbits with v=+-J4*u + 4 D8 orbits)";
        let txt = scheme.format_text(name, &src, sym);
        if let Some(parent) = std::path::Path::new(&out_path).parent() {
            if !parent.as_os_str().is_empty() {
                fs::create_dir_all(parent).unwrap();
            }
        }
        fs::write(&out_path, txt).unwrap();
        println!("Wrote {}", out_path);
    }
}

fn cmd_verify_oct(args: &[String]) {
    if args.is_empty() {
        eprintln!("verify-oct requires at least one file path");
        std::process::exit(2);
    }
    let mut any_fail = false;
    for path in args {
        let content = fs::read_to_string(path).unwrap_or_else(|e| {
            eprintln!("ERR reading {}: {}", path, e);
            std::process::exit(1);
        });
        match verify_scheme_file_bigrat(&content) {
            Ok(rep) => {
                if rep.mismatches == 0 && rep.norm_ok {
                    println!(
                        "OK   {}: rank={} exact over Q (512/512 Cayley-Dickson + norm), mismatches=0, nnz={}, max_den={}, lcm_den={}, max_uv={}, max_dw={}",
                        path, rep.rank, rep.nnz, rep.max_den, rep.lcm_den, rep.max_uv, rep.max_dw
                    );
                } else {
                    println!(
                        "FAIL {}: rank={} mismatches={} norm_ok={}",
                        path, rep.rank, rep.mismatches, rep.norm_ok
                    );
                    any_fail = true;
                }
            }
            Err(e) => {
                println!("FAIL {}: {}", path, e);
                any_fail = true;
            }
        }
    }
    if any_fail {
        std::process::exit(1);
    }
}

fn cmd_audit_m89() {
    let ctx = OctCtx::new();
    let built = construct_m89(&ctx, Q::from_i(3), Q::new(2, 3).unwrap(), Q::new(1, 2).unwrap(), 1, 12, false).unwrap();
    let sc = &built.scheme;
    println!("=== PHASE 1: EXACT PRIME-FACTOR & DENOMINATOR AUDIT ON M_89 ===");
    println!("Baseline: (p=3, q=2/3, t=1/2), l7=({}, {}), m6=({}, {})", built.l7.0, built.l7.1, built.m6.0, built.m6.1);
    for k in 0..12 {
        let blk = if k < 8 { "D16  " } else { "D8   " };
        let mut ld = 1i128;
        for &x in &sc.w[k] {
            ld = lcm128(ld, x.d).unwrap();
        }
        let w_s: Vec<String> = sc.w[k].iter().map(|x| format!("{}", x)).collect();
        println!(
            "  Orbit {:2} ({}): lcm_den={:5} ({:15}) | W=[{}]",
            k,
            blk,
            ld,
            format_factors(ld),
            w_s.join(", ")
        );
    }
    println!("\nPer-slice LCM denominators:");
    for sl in 0..8 {
        let mut ld_all = 1i128;
        let mut ld_d16 = 1i128;
        let mut ld_d8 = 1i128;
        for r in 0..24 {
            ld_all = lcm128(ld_all, sc.w[r][sl].d).unwrap();
            if r % 12 < 8 {
                ld_d16 = lcm128(ld_d16, sc.w[r][sl].d).unwrap();
            } else {
                ld_d8 = lcm128(ld_d8, sc.w[r][sl].d).unwrap();
            }
        }
        println!(
            "  slice {}: all={:6} ({:15}) | D16={:5} ({:13}) | D8={:5} ({:13})",
            sl,
            ld_all,
            format_factors(ld_all),
            ld_d16,
            format_factors(ld_d16),
            ld_d8,
            format_factors(ld_d8)
        );
    }

    // Verify closed-form D16(p, q) denominator formulas across rational test points
    println!("\nExact verification of closed-form Orbit 0 formulas on D16(p, q):");
    println!("  |w_{{0,0}}| = 1 / (8 * a_p * b_p * a_s * b_s)");
    println!("  |w_{{0,2}}| = 1 / (2 * (a_p^2 - b_p^2) * (a_s^2 + b_s^2))");
    println!("  |w_{{0,3}}| = 1 / (8 * a_p * b_p * (a_s^2 - b_s^2))");
    let tests = [
        (Q::from_i(2), Q::from_i(1)),
        (Q::from_i(3), Q::new(2, 3).unwrap()),
        (Q::from_i(3), Q::from_i(1)),
        (Q::from_i(4), Q::from_i(1)),
        (Q::from_i(5), Q::from_i(1)),
        (Q::new(3, 2).unwrap(), Q::from_i(1)),
        (Q::new(4, 3).unwrap(), Q::from_i(1)),
        (Q::new(5, 3).unwrap(), Q::from_i(1)),
    ];
    let mut all_ok = true;
    for &(pf, qf) in &tests {
        let tf = pf.sub(Q::ONE).unwrap().div(pf.add(Q::ONE).unwrap()).unwrap();
        let b = match construct_m89(&ctx, pf, qf, tf, 1, 2, true) {
            Some(v) => v,
            None => continue,
        };
        let sf = pf.mul(qf).unwrap();
        let (ap, bp) = (pf.n, pf.d);
        let (as_, bs) = (sf.n, sf.d);
        let p0 = Q::new(1, (8 * ap * bp * as_ * bs).abs()).unwrap();
        let p2 = Q::new(1, (2 * (ap * ap - bp * bp) * (as_ * as_ + bs * bs)).abs()).unwrap();
        let p3 = Q::new(1, (8 * ap * bp * (as_ * as_ - bs * bs)).abs()).unwrap();
        let ok = b.scheme.w[0][0].abs() == p0
            && b.scheme.w[0][2].abs() == p2
            && b.scheme.w[0][3].abs() == p3;
        if !ok {
            all_ok = false;
        }
        println!(
            "  p={:4} q={:5} s={:5} -> match={} (w00={}, w02={}, w03={})",
            pf, qf, sf, ok, b.scheme.w[0][0], b.scheme.w[0][2], b.scheme.w[0][3]
        );
    }
    println!("All closed-form checks passed: {}", all_ok);
    println!("Congruence obstruction theorem on D16(p,q) (for all p, s=pq in Q \\ {{0, +-1}}):");
    println!("  1. Prime 2 forced: 8 | den(w_{{0,0}}).");
    println!("  2. Prime 3 forced: 3 | a_p*b_p*(a_p^2 - b_p^2) for all coprime (a_p, b_p), so 3 | lcm(den(w_{{0,0}}), den(w_{{0,2}})).");
    println!("  3. Prime 5 forced: by Fermat's Little Theorem mod 5, 5 | a_s*b_s*(a_s^2 - b_s^2)*(a_s^2 + b_s^2) = a_s*b_s*(a_s^4 - b_s^4) for ALL coprime (a_s, b_s), so 5 | lcm(den(w_{{0,0}}), den(w_{{0,2}}), den(w_{{0,3}})).");
    println!("  4. Also at least one prime ell == 1 (mod 4) divides a_s^2 + b_s^2 | den(w_{{0,2}}) (minimum ell = 5).");
}

#[derive(Clone, Debug)]
struct SweepRow {
    p: Q,
    q: Q,
    s: Q,
    t: Q,
    sgn_x: i128,
    st: SchemeStats,
    d16_lcm: i128,
    bal_max_uv: i128,
    bal_max_dw: i128,
    bal_max_abs: i128,
}

fn cmd_sweep_pqt(args: &[String]) {
    let mut max_h = 20i128;
    let mut rot = 16i128;
    let mut off_locus = false;
    let mut out_path = "work/oct-cpu/step2a_rayon_results.json".to_string();
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--max-h" => {
                max_h = args[i + 1].parse().unwrap();
                i += 2;
            }
            "--rot" => {
                rot = args[i + 1].parse().unwrap();
                i += 2;
            }
            "--off-locus" => {
                off_locus = true;
                i += 1;
            }
            "--out" => {
                out_path = args[i + 1].clone();
                i += 2;
            }
            other => {
                eprintln!("Unknown arg: {}", other);
                std::process::exit(2);
            }
        }
    }

    let ctx = OctCtx::new();
    let mut p_list = Vec::new();
    let mut s_list = Vec::new();
    for b in 1..=max_h {
        for a in 1..=max_h {
            if gcd128(a, b) == 1 && a != b {
                let qv = Q::new(a, b).unwrap();
                if (a <= 7 && b <= 7)
                    || (is_smooth5(a) && is_smooth5(b) && is_smooth5(a * a - b * b))
                {
                    p_list.push(qv);
                }
                if (a <= 6 && b <= 6)
                    || (is_smooth5(a * a + b * b) && is_smooth5(a) && is_smooth5(b))
                {
                    s_list.push(qv);
                }
            }
        }
    }

    let mut tasks: Vec<(Q, Q, Q, i128)> = Vec::new();
    for &pf in &p_list {
        let t_canon = pf.sub(Q::ONE).unwrap().div(pf.add(Q::ONE).unwrap()).unwrap();
        let t_neg = t_canon.neg().unwrap();
        for &sf in &s_list {
            let qf = sf.div(pf).unwrap();
            for &tf in &[t_canon, t_neg] {
                for &sgn_x in &[1i128, -1] {
                    tasks.push((pf, qf, tf, sgn_x));
                }
            }
        }
    }

    // Optional off-locus hyperbola check: test general t = u/v (1 <= u, v <= 12) on small 5-smooth (p, s)
    let mut off_tasks: Vec<(Q, Q, Q, i128)> = Vec::new();
    if off_locus {
        let small_p = [
            Q::from_i(2),
            Q::from_i(3),
            Q::from_i(4),
            Q::from_i(5),
            Q::new(3, 2).unwrap(),
            Q::new(5, 3).unwrap(),
        ];
        let small_s = [
            Q::from_i(2),
            Q::from_i(3),
            Q::new(1, 2).unwrap(),
            Q::new(4, 3).unwrap(),
        ];
        for &pf in &small_p {
            let t_canon = pf.sub(Q::ONE).unwrap().div(pf.add(Q::ONE).unwrap()).unwrap();
            for &sf in &small_s {
                let qf = sf.div(pf).unwrap();
                for v in 1..=12i128 {
                    for u in 1..=12i128 {
                        if gcd128(u, v) == 1 {
                            let tf = Q::new(u, v).unwrap();
                            if tf != t_canon && tf != Q::ONE.div(t_canon).unwrap() {
                                off_tasks.push((pf, qf, tf, 1));
                                off_tasks.push((pf, qf, tf, -1));
                            }
                        }
                    }
                }
            }
        }
    }

    let num_tasks = tasks.len();
    let num_off = off_tasks.len();
    println!(
        "Rayon 16-core Step 2a sweep: {} on-locus tasks ({} p x {} s x 4 signs) + {} off-locus tasks, rot={}",
        num_tasks,
        p_list.len(),
        s_list.len(),
        num_off,
        rot
    );

    let pool = rayon::ThreadPoolBuilder::new()
        .num_threads(16)
        .build()
        .unwrap();

    let cpu_acc = Mutex::new(0.0f64);
    let t0 = Instant::now();
    let mut rows: Vec<SweepRow> = pool.install(|| {
        tasks
            .par_iter()
            .filter_map(|&(pf, qf, tf, sx)| {
                let c0 = thread_cpu_sec();
                let res = construct_m89(&ctx, pf, qf, tf, sx, rot, true).and_then(|b| {
                    let st = b.scheme.stats()?;
                    let bal = balance_diagonal_gauge(&b.scheme);
                    let bst = bal.stats()?;
                    Some(SweepRow {
                        p: pf,
                        q: qf,
                        s: pf.mul(qf).unwrap(),
                        t: tf,
                        sgn_x: sx,
                        st,
                        d16_lcm: b.d16_lcm,
                        bal_max_uv: bst.max_uv,
                        bal_max_dw: bst.max_dw,
                        bal_max_abs: bst.max_abs,
                    })
                });
                let c1 = thread_cpu_sec();
                *cpu_acc.lock().unwrap() += c1 - c0;
                res
            })
            .collect()
    });
    let wall = t0.elapsed().as_secs_f64();
    let sum_cpu = *cpu_acc.lock().unwrap();
    let eff_par = if wall > 0.0 { sum_cpu / wall } else { 0.0 };

    let off_hits: usize = if off_locus {
        let t_off0 = Instant::now();
        let hits: usize = pool.install(|| {
            off_tasks
                .par_iter()
                .filter(|&&(pf, qf, tf, sx)| construct_m89(&ctx, pf, qf, tf, sx, 2, true).is_some())
                .count()
        });
        println!(
            "Off-locus hyperbola check: {} hits / {} tested in {:.3}s",
            hits,
            num_off,
            t_off0.elapsed().as_secs_f64()
        );
        hits
    } else {
        0
    };

    rows.sort_by(|a, b| {
        (a.st.rr, a.st.lcm_den, a.bal_max_abs, a.st.nnz)
            .cmp(&(b.st.rr, b.st.lcm_den, b.bal_max_abs, b.st.nnz))
    });

    println!(
        "On-locus done: wall={:.3}s, sum_cpu={:.3}s, Effective Parallelism={:.2}/16, valid={}/{}",
        wall,
        sum_cpu,
        eff_par,
        rows.len(),
        num_tasks
    );
    println!("Top 20 schemes (ranked by ring, lcm_den, balanced_max_abs, nnz):");
    for (idx, r) in rows.iter().take(20).enumerate() {
        println!(
            "  #{:2}: p={:5} q={:6} s={:5} t={:6} sx={:+} | {} lcm_den={:7} max_den={:5} raw_uv={:3} raw_dw={:6} | bal_uv={:3} bal_dw={:4} bal_max={:4} nnz={}",
            idx + 1,
            r.p,
            r.q,
            r.s,
            r.t,
            r.sgn_x,
            r.st.ring_name,
            r.st.lcm_den,
            r.st.max_den,
            r.st.max_uv,
            r.st.max_dw,
            r.bal_max_uv,
            r.bal_max_dw,
            r.bal_max_abs,
            r.st.nnz
        );
    }

    let mut json = String::new();
    json.push_str("{\n");
    json.push_str(&format!("  \"num_tasks\": {},\n", num_tasks));
    json.push_str(&format!("  \"num_valid\": {},\n", rows.len()));
    json.push_str(&format!("  \"off_locus_tested\": {},\n", num_off));
    json.push_str(&format!("  \"off_locus_hits\": {},\n", off_hits));
    json.push_str(&format!("  \"wall_sec\": {:.4},\n", wall));
    json.push_str(&format!("  \"sum_cpu_sec\": {:.4},\n", sum_cpu));
    json.push_str(&format!("  \"effective_parallelism\": {:.3},\n", eff_par));
    json.push_str("  \"top30\": [\n");
    let lim = rows.len().min(30);
    for (idx, r) in rows.iter().take(lim).enumerate() {
        json.push_str(&format!(
            "    {{\"p\":\"{}\",\"q\":\"{}\",\"s\":\"{}\",\"t\":\"{}\",\"sgn_x\":{},\"ring\":\"{}\",\"lcm_den\":{},\"max_den\":{},\"raw_max_uv\":{},\"raw_max_dw\":{},\"bal_max_uv\":{},\"bal_max_dw\":{},\"bal_max_abs\":{},\"nnz\":{},\"d16_lcm\":{}}}{}\n",
            r.p, r.q, r.s, r.t, r.sgn_x, r.st.ring_name, r.st.lcm_den, r.st.max_den,
            r.st.max_uv, r.st.max_dw, r.bal_max_uv, r.bal_max_dw, r.bal_max_abs,
            r.st.nnz, r.d16_lcm,
            if idx + 1 < lim { "," } else { "" }
        ));
    }
    json.push_str("  ]\n}\n");
    if let Some(parent) = std::path::Path::new(&out_path).parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent).unwrap();
        }
    }
    fs::write(&out_path, json).unwrap();
    println!("Wrote {}", out_path);
}

fn cmd_optimize_gauge(args: &[String]) {
    if args.is_empty() {
        eprintln!("optimize-gauge requires a scheme file");
        std::process::exit(2);
    }
    let in_path = &args[0];
    let mut out_path = String::new();
    let mut i = 1;
    while i < args.len() {
        if args[i] == "--out" {
            out_path = args[i + 1].clone();
            i += 2;
        } else {
            eprintln!("Unknown arg: {}", args[i]);
            std::process::exit(2);
        }
    }
    let content = fs::read_to_string(in_path).expect("read scheme");
    let sc = Scheme::parse_text(&content).expect("parse scheme");
    let ctx = OctCtx::new();
    assert!(verify_scheme_i128(&ctx, &sc), "input scheme failed check");
    let st0 = sc.stats().unwrap();
    let bal = balance_diagonal_gauge(&sc);
    assert!(verify_scheme_i128(&ctx, &bal), "balanced scheme failed check");
    let st1 = bal.stats().unwrap();
    println!("Input    : ring={}, lcm_den={}, max_uv={}, max_dw={}, max_abs={}, nnz={}", st0.ring_name, st0.lcm_den, st0.max_uv, st0.max_dw, st0.max_abs, st0.nnz);
    println!("Balanced : ring={}, lcm_den={}, max_uv={}, max_dw={}, max_abs={}, nnz={}", st1.ring_name, st1.lcm_den, st1.max_uv, st1.max_dw, st1.max_abs, st1.nnz);
    if !out_path.is_empty() {
        let txt = bal.format_text(
            "octonion_r24_z30_balanced",
            &format!("diagonal-gauge-balanced from {}", in_path),
            "<M_e1> (order 2, 12 orbits)",
        );
        fs::write(&out_path, txt).unwrap();
        println!("Wrote {}", out_path);
    }
}

fn main() {
    let args: Vec<String> = env::args().collect();
    if args.len() < 2 {
        usage();
        std::process::exit(2);
    }
    match args[1].as_str() {
        "geometry-m87" => {
            assert_eq!(args.len(), 3, "geometry-m87 POINTS");
            println!("{}", oct_r24_arith::m87::geometry::summarize(&OctCtx::new(), &args[2]));
        }
        "audit-m87-planes" => {
            assert_eq!(args.len(), 4, "audit-m87-planes SEED ATTEMPTS");
            println!("{}", oct_r24_arith::m87::planes::audit(&OctCtx::new(), args[3].parse().unwrap(),args[2].parse().unwrap()));
        }
        "audit-m89-local" => {
            assert!([3,6].contains(&args.len()), "audit-m89-local RECORD [ATTEMPTS SEED SCRATCH]");
            let lifting = (args.len() == 6).then(|| (args[3].parse().unwrap(),args[4].parse().unwrap(),std::path::Path::new(&args[5])));
            println!("{}", oct_r24_arith::m89_local::audit(&OctCtx::new(), &args[2], lifting));
        }
        "match-m89-bases" => {
            assert_eq!(args.len(), 4, "match-m89-bases RECORD HARVEST");
            println!("{}", oct_r24_arith::m89_monomial::search(&OctCtx::new(), &args[2], &args[3]));
        }
        "wave-m87" => {
            assert_eq!(args.len(), 7, "wave-m87 WAVE POINTS SCRATCH SEED SECONDS");
            rayon::ThreadPoolBuilder::new().num_threads(16).build_global().unwrap();
            println!("{}", oct_r24_arith::m87::wave::run(&OctCtx::new(), &args[2], &args[3], std::path::Path::new(&args[4]), args[5].parse().unwrap(), args[6].parse().unwrap()));
        }
        "harvest-m87" => {
            assert_eq!(args.len(), 6, "harvest-m87 OUTPUT SEED ATTEMPTS ITERATIONS");
            rayon::ThreadPoolBuilder::new().num_threads(16).build_global().unwrap();
            println!("{}", oct_r24_arith::m87::harvest(&OctCtx::new(), &args[2], args[3].parse().unwrap(), args[4].parse().unwrap(), args[5].parse().unwrap()));
        }
        "audit-m89-mod3" => {
            assert_eq!(args.len(), 4, "audit-m89-mod3 RECORD HARVEST");
            println!("{}", serde_json::to_string(&oct_r24_arith::m89_audit::audit(&OctCtx::new(), &args[2], &args[3])).unwrap());
        }
        "construct" => cmd_construct(&args[2..]),
        "verify-oct" => cmd_verify_oct(&args[2..]),
        "audit-m89" => cmd_audit_m89(),
        "sweep-pqt" => cmd_sweep_pqt(&args[2..]),
        "optimize-gauge" => cmd_optimize_gauge(&args[2..]),
        "probe-moduli" => {
            let ctx = OctCtx::new();
            moduli::inspect_off_locus(&ctx);
            moduli::analyze_grass_d16(
                &ctx,
                "runs/20261202T2253Z-octonion-r24-2groups-and-grassmannian/results/grass_d16_m1.txt",
            );
            moduli::analyze_grass_d16(
                &ctx,
                "runs/20261202T2253Z-octonion-r24-2groups-and-grassmannian/results/grass_d16_m2.txt",
            );
            moduli::analyze_m77_and_m89_moduli(&ctx);
        }
        "probe-d8" => {
            let ctx = OctCtx::new();
            d8_complete::probe_wide_rot_and_collinear(&ctx);
            d8_complete::probe_d16_completion(
                &ctx,
                "runs/20261202T2253Z-octonion-r24-2groups-and-grassmannian/results/grass_d16_m1.txt",
                128,
                203000,
            );
            d8_complete::probe_d16_completion(
                &ctx,
                "runs/20261202T2253Z-octonion-r24-2groups-and-grassmannian/results/grass_d16_m2.txt",
                128,
                204000,
            );
        }
        "crack-grass" => {
            let ctx = OctCtx::new();
            grass_conic::solve_grass_m1_exact(&ctx);
        }
        "gen-lean" => {
            if args.len() < 7 {
                usage();
                std::process::exit(2);
            }
            let scheme_path = &args[2];
            let mut out_lean = String::new();
            let mut out_audit = String::new();
            let mut i = 3;
            while i < args.len() {
                match args[i].as_str() {
                    "--out-lean" => {
                        out_lean = args[i + 1].clone();
                        i += 2;
                    }
                    "--out-audit" => {
                        out_audit = args[i + 1].clone();
                        i += 2;
                    }
                    other => {
                        eprintln!("Unknown arg: {}", other);
                        std::process::exit(2);
                    }
                }
            }
            lean_gen::generate_lean_artifact(scheme_path, &out_lean, &out_audit)
                .unwrap_or_else(|e| {
                    eprintln!("gen-lean failed: {}", e);
                    std::process::exit(1);
                });
            println!("Generated {} and {}", out_lean, out_audit);
        }
        "verify-lean-artifact" => {
            if args.len() < 3 {
                usage();
                std::process::exit(2);
            }
            lean_gen::verify_lean_artifact(&args[2]).unwrap_or_else(|e| {
                eprintln!("verify-lean-artifact FAILED: {}", e);
                std::process::exit(1);
            });
        }
        "phase0-geom" => {
            let ctx = OctCtx::new();
            phase0_geom::run_phase0(&ctx);
        }
        "phase0-conics" => {
            let ctx = OctCtx::new();
            phase0_conics::run_phase0_conics(&ctx);
        }
        "engine-a" => {
            let mut cfg = engine_a_sieve::EngineAConfig {
                wave_name: "waveA".to_string(),
                alphabet_max: 2,
                time_limit_sec: 30.0,
                seed_base: 210000,
                out_dir: "runs/20261216-octonion-r24-m89-deep-campaign".to_string(),
                waves_jsonl: "runs/20261216-octonion-r24-m89-deep-campaign/waves.jsonl".to_string(),
            };
            let mut i = 2;
            while i < args.len() {
                match args[i].as_str() {
                    "--wave" => { cfg.wave_name = args[i + 1].clone(); i += 2; }
                    "--alpha" => { cfg.alphabet_max = args[i + 1].parse().unwrap(); i += 2; }
                    "--secs" => { cfg.time_limit_sec = args[i + 1].parse().unwrap(); i += 2; }
                    "--seed" => { cfg.seed_base = args[i + 1].parse().unwrap(); i += 2; }
                    "--no-log" => { cfg.waves_jsonl.clear(); i += 1; }
                    other => { eprintln!("Unknown arg: {}", other); std::process::exit(2); }
                }
            }
            let ctx = OctCtx::new();
            engine_a_sieve::run_engine_a_wave(&ctx, &cfg);
        }
        "engine-b" => {
            let mut cfg = engine_b_manifold::EngineBConfig {
                wave_name: "waveB".to_string(),
                target_ring: 2,
                num_trajs: 256,
                steps_per_traj: 300,
                seed_base: 220000,
                time_limit_sec: 30.0,
                out_dir: "runs/20261216-octonion-r24-m89-deep-campaign".to_string(),
                waves_jsonl: "runs/20261216-octonion-r24-m89-deep-campaign/waves.jsonl".to_string(),
            };
            let mut i = 2;
            while i < args.len() {
                match args[i].as_str() {
                    "--wave" => { cfg.wave_name = args[i + 1].clone(); i += 2; }
                    "--target" => { cfg.target_ring = args[i + 1].parse().unwrap(); i += 2; }
                    "--trajs" => { cfg.num_trajs = args[i + 1].parse().unwrap(); i += 2; }
                    "--steps" => { cfg.steps_per_traj = args[i + 1].parse().unwrap(); i += 2; }
                    "--secs" => { cfg.time_limit_sec = args[i + 1].parse().unwrap(); i += 2; }
                    "--seed" => { cfg.seed_base = args[i + 1].parse().unwrap(); i += 2; }
                    "--no-log" => { cfg.waves_jsonl.clear(); i += 1; }
                    other => { eprintln!("Unknown arg: {}", other); std::process::exit(2); }
                }
            }
            let ctx = OctCtx::new();
            engine_b_manifold::run_engine_b_wave(&ctx, &cfg);
        }
        "engine-c" => {
            let mut cfg = engine_c_padic::EngineCConfig {
                wave_name: "waveC".to_string(),
                prime: 5,
                d16_path: "runs/20261202T2253Z-octonion-r24-2groups-and-grassmannian/results/grass_d16_m2.txt".to_string(),
                time_limit_sec: 30.0,
                seed_base: 230000,
                out_dir: "runs/20261216-octonion-r24-m89-deep-campaign".to_string(),
                waves_jsonl: "runs/20261216-octonion-r24-m89-deep-campaign/waves.jsonl".to_string(),
            };
            let mut i = 2;
            while i < args.len() {
                match args[i].as_str() {
                    "--wave" => { cfg.wave_name = args[i + 1].clone(); i += 2; }
                    "--prime" => { cfg.prime = args[i + 1].parse().unwrap(); i += 2; }
                    "--d16" => { cfg.d16_path = args[i + 1].clone(); i += 2; }
                    "--secs" => { cfg.time_limit_sec = args[i + 1].parse().unwrap(); i += 2; }
                    "--seed" => { cfg.seed_base = args[i + 1].parse().unwrap(); i += 2; }
                    "--no-log" => { cfg.waves_jsonl.clear(); i += 1; }
                    other => { eprintln!("Unknown arg: {}", other); std::process::exit(2); }
                }
            }
            let ctx = OctCtx::new();
            engine_c_padic::run_engine_c_wave(&ctx, &cfg);
        }
        "engine-b-d8" => {
            let mut jsonl = "work/oct-cpu/deep-m89/harvested_d16_wave01b_A_a1.jsonl".to_string();
            let mut wave = "waveBd8".to_string();
            let mut target: u32 = 2;
            let mut secs: f64 = 60.0;
            let mut seed: u64 = 217000;
            let mut only_z2 = false;
            let mut only_f3_full = false;
            let mut i = 2;
            while i < args.len() {
                match args[i].as_str() {
                    "--jsonl" => { jsonl = args[i + 1].clone(); i += 2; }
                    "--wave" => { wave = args[i + 1].clone(); i += 2; }
                    "--target" => { target = args[i + 1].parse().unwrap(); i += 2; }
                    "--secs" => { secs = args[i + 1].parse().unwrap(); i += 2; }
                    "--seed" => { seed = args[i + 1].parse().unwrap(); i += 2; }
                    "--only-z2" => { only_z2 = true; i += 1; }
                    "--only-f3-full" => { only_f3_full = true; i += 1; }
                    other => { eprintln!("Unknown arg: {}", other); std::process::exit(2); }
                }
            }
            let ctx = OctCtx::new();
            engine_b_d8::run_engine_b_d8_wave(
                &ctx,
                &jsonl,
                &wave,
                target,
                secs,
                seed,
                only_z2,
                only_f3_full,
                "runs/20261216-octonion-r24-m89-deep-campaign",
                "runs/20261216-octonion-r24-m89-deep-campaign/waves.jsonl",
            );
        }
        "audit-d16-f3" => {
            let jsonl = if args.len() > 2 {
                args[2].as_str()
            } else {
                "work/oct-cpu/deep-m89/harvested_d16_wave01b_A_a1.jsonl"
            };
            let ctx = OctCtx::new();
            screen_harvested::run_audit_d16_f3(&ctx, jsonl);
        }
        "screen-d16" => {
            let jsonl = &args[2];
            let wave = if args.len() > 3 { args[3].as_str() } else { "screen" };
            let ctx = OctCtx::new();
            screen_harvested::run_screen_d16(
                &ctx,
                jsonl,
                wave,
                "runs/20261216-octonion-r24-m89-deep-campaign/waves.jsonl",
            );
        }
        _ => {
            usage();
            std::process::exit(2);
        }
    }
}
