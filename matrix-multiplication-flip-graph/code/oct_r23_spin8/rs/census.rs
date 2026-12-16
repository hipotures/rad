//! Track 2A: High-throughput RTX 4090 R=24 component census + 16-core parallel
//! Jacobian rank & Spin(8) x (R^x)^48 invariant clustering + automatic gold-mining
//! of rigid (mod=0) and low-moduli (mod<=3) components.

use std::collections::BTreeMap;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Instant;

use crate::m76::{compute_fingerprint_fp, polish_150_digits};
use crate::mp::{Fp, find_minpoly_lll};
use crate::oct::{Ansatz, OctTables, full_jacobian_rank};

#[derive(Clone, Debug)]
pub struct F64Fingerprint {
    pub lambda_sq: Vec<f64>, // sorted len 24
    pub tr_gu2: f64,
    pub tr_gv2: f64,
    pub tr_gw2: f64,
}

pub fn compute_fingerprint_f64(fac: &[[[f64; 8]; 3]]) -> F64Fingerprint {
    let r = fac.len();
    let dot8 = |a: &[f64; 8], b: &[f64; 8]| -> f64 {
        let mut s = 0.0;
        for i in 0..8 {
            s += a[i] * b[i];
        }
        s
    };
    let mut nu2 = vec![0.0; r];
    let mut nv2 = vec![0.0; r];
    let mut nw2 = vec![0.0; r];
    let mut lambda_sq = Vec::with_capacity(r);
    for k in 0..r {
        nu2[k] = dot8(&fac[k][0], &fac[k][0]);
        nv2[k] = dot8(&fac[k][1], &fac[k][1]);
        nw2[k] = dot8(&fac[k][2], &fac[k][2]);
        lambda_sq.push(nu2[k] * nv2[k] * nw2[k]);
    }
    lambda_sq.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));

    let mut tr_gu2 = r as f64;
    let mut tr_gv2 = r as f64;
    let mut tr_gw2 = r as f64;
    for i in 0..r {
        for j in (i + 1)..r {
            let du = dot8(&fac[i][0], &fac[j][0]);
            let dv = dot8(&fac[i][1], &fac[j][1]);
            let dw = dot8(&fac[i][2], &fac[j][2]);
            tr_gu2 += 2.0 * (du * du) / (nu2[i] * nu2[j]).max(1e-30);
            tr_gv2 += 2.0 * (dv * dv) / (nv2[i] * nv2[j]).max(1e-30);
            tr_gw2 += 2.0 * (dw * dw) / (nw2[i] * nw2[j]).max(1e-30);
        }
    }
    F64Fingerprint {
        lambda_sq,
        tr_gu2,
        tr_gv2,
        tr_gw2,
    }
}

pub fn fingerprint_rel_dist(a: &F64Fingerprint, b: &F64Fingerprint) -> f64 {
    let mut md = 0.0f64;
    for (&x, &y) in a.lambda_sq.iter().zip(b.lambda_sq.iter()) {
        let d = (x - y).abs() / (1.0 + x.abs().max(y.abs()));
        if d > md {
            md = d;
        }
    }
    let mut ga = [a.tr_gu2, a.tr_gv2, a.tr_gw2];
    let mut gb = [b.tr_gu2, b.tr_gv2, b.tr_gw2];
    ga.sort_by(|x, y| x.partial_cmp(y).unwrap_or(std::cmp::Ordering::Equal));
    gb.sort_by(|x, y| x.partial_cmp(y).unwrap_or(std::cmp::Ordering::Equal));
    let dg = ((ga[0] - gb[0]).abs() + (ga[1] - gb[1]).abs() + (ga[2] - gb[2]).abs())
        / (1.0 + ga[0] + ga[1] + ga[2]);
    md.max(dg)
}

pub struct HarvestedHit {
    pub ansatz_name: String,
    pub group_name: String,
    pub x: Vec<f64>,
    pub res_l2: f64,
    pub res_linf: f64,
    pub max_tn: f64,
    pub j_rk: usize,
    pub kern: usize,
    pub moduli: i32,
    pub fp: F64Fingerprint,
}

/// Analyze a batch of candidate `x` vectors on `ans` in parallel across all 16 CPU cores.
/// Filters for `res_linf < 1e-10 && max_tn < 25.0`, computes `full_jacobian_rank` and
/// `Spin(8) x (R^x)^48` fingerprints, and returns `(hits, cpu_wall_s, cpu_work_s)`.
pub fn analyze_candidates_parallel(
    ans: &Ansatz,
    oct: &OctTables,
    candidates: &[Vec<f64>],
) -> (Vec<HarvestedHit>, f64, f64) {
    let t_wall = Instant::now();
    // First quickly filter candidates by full_512_metrics
    let n_threads = std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(16)
        .min(16);

    let next_idx = AtomicUsize::new(0);
    let results: Vec<(Vec<HarvestedHit>, f64)> = std::thread::scope(|s| {
        let mut handles = Vec::with_capacity(n_threads);
        for _ in 0..n_threads {
            let next_ref = &next_idx;
            handles.push(s.spawn(move || {
                let mut local_hits = Vec::new();
                let mut local_work = 0.0f64;
                loop {
                    let i = next_ref.fetch_add(1, Ordering::Relaxed);
                    if i >= candidates.len() {
                        break;
                    }
                    let t0 = Instant::now();
                    let xi = &candidates[i];
                    if xi.iter().any(|v| !v.is_finite()) {
                        continue;
                    }
                    let (l2, linf, tn) = ans.full_512_metrics(xi, oct);
                    if linf < 1e-10 && tn < 25.0 {
                        let (j_rk, kern, moduli) = full_jacobian_rank(ans, xi);
                        let fac = ans.eval_factors(xi);
                        let fp = compute_fingerprint_f64(&fac);
                        local_hits.push(HarvestedHit {
                            ansatz_name: ans.name.clone(),
                            group_name: ans.group_name.clone(),
                            x: xi.clone(),
                            res_l2: l2,
                            res_linf: linf,
                            max_tn: tn,
                            j_rk,
                            kern,
                            moduli,
                            fp,
                        });
                    }
                    local_work += t0.elapsed().as_secs_f64();
                }
                (local_hits, local_work)
            }));
        }
        handles.into_iter().map(|h| h.join().unwrap()).collect()
    });

    let mut all_hits = Vec::new();
    let mut total_cpu_s = 0.0;
    for (mut lh, w) in results {
        all_hits.append(&mut lh);
        total_cpu_s += w;
    }
    (all_hits, t_wall.elapsed().as_secs_f64(), total_cpu_s)
}

pub struct ComponentCluster {
    pub id: String,
    pub kern: usize,
    pub j_rk: usize,
    pub moduli: i32,
    pub count: usize,
    pub best_linf: f64,
    pub min_max_tn: f64,
    pub sample_ansatz: String,
    pub sample_group: String,
    pub rep_fp: F64Fingerprint,
    pub rep_x: Vec<f64>,
    pub gold_mined_note: Option<String>,
}

/// Cluster harvested hits into distinct components:
/// - For rigid (`moduli <= 0`) hits, cluster strictly by `Spin(8) x (R^x)^48` fingerprint (`rel_dist < 1e-4`),
///   matching known rigid orbits `M_76a` and `M_76b` first!
/// - For positive-moduli (`moduli >= 1`) hits, group by `kern` stratum (e.g. `M_77`, `M_82`, `M_89`, or `M_{kern}`).
pub fn cluster_hits(
    hits: &[HarvestedHit],
    known_rigid: &[(&str, F64Fingerprint)],
) -> Vec<ComponentCluster> {
    let mut clusters: Vec<ComponentCluster> = Vec::new();
    let mut rigid_seq = 0usize;

    for h in hits {
        if h.moduli <= 0 {
            // Check known rigid reference orbits first
            let mut matched_idx = None;
            for (ci, c) in clusters.iter().enumerate() {
                if c.kern == h.kern && fingerprint_rel_dist(&c.rep_fp, &h.fp) < 1e-4 {
                    matched_idx = Some(ci);
                    break;
                }
            }
            if let Some(ci) = matched_idx {
                let c = &mut clusters[ci];
                c.count += 1;
                if h.res_linf < c.best_linf {
                    c.best_linf = h.res_linf;
                    c.rep_x = h.x.clone();
                }
                if h.max_tn < c.min_max_tn {
                    c.min_max_tn = h.max_tn;
                }
            } else {
                let mut label = None;
                for &(kname, ref kfp) in known_rigid {
                    if fingerprint_rel_dist(kfp, &h.fp) < 1e-4 {
                        label = Some(kname.to_string());
                        break;
                    }
                }
                let id = label.unwrap_or_else(|| {
                    rigid_seq += 1;
                    format!("M_{}_rigid_{}", h.kern, rigid_seq)
                });
                clusters.push(ComponentCluster {
                    id,
                    kern: h.kern,
                    j_rk: h.j_rk,
                    moduli: h.moduli,
                    count: 1,
                    best_linf: h.res_linf,
                    min_max_tn: h.max_tn,
                    sample_ansatz: h.ansatz_name.clone(),
                    sample_group: h.group_name.clone(),
                    rep_fp: h.fp.clone(),
                    rep_x: h.x.clone(),
                    gold_mined_note: None,
                });
            }
        } else {
            // Positive-moduli stratum: group by (kern, group_name if low-moduli else kern)
            let id = format!("M_{}", h.kern);
            if let Some(c) = clusters.iter_mut().find(|c| c.id == id) {
                c.count += 1;
                if h.res_linf < c.best_linf {
                    c.best_linf = h.res_linf;
                    c.rep_x = h.x.clone();
                }
                if h.max_tn < c.min_max_tn {
                    c.min_max_tn = h.max_tn;
                }
            } else {
                clusters.push(ComponentCluster {
                    id,
                    kern: h.kern,
                    j_rk: h.j_rk,
                    moduli: h.moduli,
                    count: 1,
                    best_linf: h.res_linf,
                    min_max_tn: h.max_tn,
                    sample_ansatz: h.ansatz_name.clone(),
                    sample_group: h.group_name.clone(),
                    rep_fp: h.fp.clone(),
                    rep_x: h.x.clone(),
                    gold_mined_note: None,
                });
            }
        }
    }

    clusters.sort_by(|a, b| a.kern.cmp(&b.kern).then(b.count.cmp(&a.count)));
    clusters
}

/// Automatically gold-mine any newly discovered rigid (`moduli == 0`) component
/// whose ansatz has `n_vars <= 288` by polishing to 150 digits and testing PSLQ (deg <= 8)
/// on `sum(lambda_k^2)` and `lambda_k^2[0]`.
pub fn gold_mine_rigid_clusters(
    clusters: &mut [ComponentCluster],
    ans_map: &BTreeMap<String, &Ansatz>,
    oct: &OctTables,
) {
    for c in clusters.iter_mut() {
        if c.moduli != 0 || c.id == "M_76a" || c.id == "M_76b" {
            continue;
        }
        let Some(&ans) = ans_map.get(&c.sample_ansatz) else {
            continue;
        };
        if ans.n_vars > 288 {
            c.gold_mined_note = Some(format!(
                "new rigid orbit ({} vars; deferred 150-digit polish)",
                ans.n_vars
            ));
            continue;
        }
        println!(
            "  [GOLD-MINE] New rigid component {} (ansatz={}, count={}, min_tn={:.3}) -> 150-digit polish + PSLQ...",
            c.id, c.sample_ansatz, c.count, c.min_max_tn
        );
        let sol = polish_150_digits(ans, &c.rep_x, oct);
        let fp = compute_fingerprint_fp(&sol.fac_fp);
        let sum_lam: Fp = fp.lambda_sq.iter().copied().fold(Fp::ZERO, |a, b| a + b);
        let mp_sum = find_minpoly_lll(sum_lam, 8, 1_000_000_000_000);
        let mp_0 = find_minpoly_lll(fp.lambda_sq[0], 8, 1_000_000_000_000);
        let note = format!(
            "red_rk={}/{}, err=10^{:.1}, sum_lam={}, pslq_sum={:?}, pslq_l0={:?}",
            sol.reduced_rank,
            ans.active_eqs.len(),
            sol.full_512_log10_err,
            sum_lam.to_dec_string(20),
            mp_sum.as_ref().map(|m| (m.0, &m.1)),
            mp_0.as_ref().map(|m| (m.0, &m.1))
        );
        println!("    -> {}", note);
        c.gold_mined_note = Some(note);
    }
}

/// Write compact wave census summary JSON + append compact line to waves.jsonl + save raw hits to work/.
pub fn save_census_wave_outputs(
    wave_name: &str,
    mode: &str,
    total_starts: usize,
    total_hits: usize,
    gpu_s: f64,
    cpu_wall_s: f64,
    cpu_work_s: f64,
    wall_s: f64,
    clusters: &[ComponentCluster],
    hits: &[HarvestedHit],
) {
    let summary_path = format!(
        "runs/20261216-octonion-m76-census-border/results/census_r24_{}.json",
        wave_name
    );
    if let Some(p) = Path::new(&summary_path).parent() {
        let _ = fs::create_dir_all(p);
    }
    let eff_par = if cpu_wall_s > 1e-6 {
        cpu_work_s / cpu_wall_s
    } else {
        1.0
    };

    let mut js = String::new();
    js.push_str("{\n");
    js.push_str(&format!("  \"wave\": \"{}\",\n", wave_name));
    js.push_str(&format!("  \"mode\": \"{}\",\n", mode));
    js.push_str(&format!("  \"total_starts\": {},\n", total_starts));
    js.push_str(&format!("  \"total_hits\": {},\n", total_hits));
    js.push_str(&format!("  \"gpu_s\": {:.2},\n", gpu_s));
    js.push_str(&format!("  \"cpu_wall_s\": {:.2},\n", cpu_wall_s));
    js.push_str(&format!("  \"cpu_work_s\": {:.2},\n", cpu_work_s));
    js.push_str(&format!("  \"cpu_eff_parallelism\": {:.2},\n", eff_par));
    js.push_str(&format!("  \"wall_s\": {:.2},\n", wall_s));
    js.push_str("  \"components\": [\n");
    for (i, c) in clusters.iter().enumerate() {
        let comma = if i + 1 < clusters.len() { "," } else { "" };
        let note = c.gold_mined_note.as_deref().unwrap_or("");
        js.push_str(&format!(
            "    {{\"id\":\"{}\",\"kern\":{},\"j_rk\":{},\"moduli\":{},\"count\":{},\"best_linf\":{:.3e},\"min_max_tn\":{:.4},\"sample_ansatz\":\"{}\",\"sample_group\":\"{}\",\"lam_min\":{:.6},\"lam_max\":{:.6},\"tr_gu2\":{:.6},\"note\":\"{}\"}}{}\n",
            c.id,
            c.kern,
            c.j_rk,
            c.moduli,
            c.count,
            c.best_linf,
            c.min_max_tn,
            c.sample_ansatz,
            c.sample_group,
            c.rep_fp.lambda_sq[0],
            c.rep_fp.lambda_sq[c.rep_fp.lambda_sq.len() - 1],
            c.rep_fp.tr_gu2,
            note.replace('"', "'"),
            comma
        ));
    }
    js.push_str("  ]\n}\n");
    fs::write(&summary_path, js).expect("failed to write census summary json");

    // Append one compact JSON line to waves.jsonl
    let mut wf = OpenOptions::new()
        .create(true)
        .append(true)
        .open("runs/20261216-octonion-m76-census-border/waves.jsonl")
        .unwrap();
    let comp_brief: Vec<String> = clusters
        .iter()
        .map(|c| format!("{}:{}", c.id, c.count))
        .collect();
    writeln!(
        wf,
        "{{\"wave\":\"{}\",\"mode\":\"{}\",\"starts\":{},\"hits\":{},\"n_components\":{},\"gpu_s\":{:.1},\"cpu_par\":{:.2},\"wall_s\":{:.1},\"components\":\"{}\"}}",
        wave_name,
        mode,
        total_starts,
        total_hits,
        clusters.len(),
        gpu_s,
        eff_par,
        wall_s,
        comp_brief.join(",")
    )
    .unwrap();

    // Save representative hits (and up to 500 hits) to git-ignored work/oct-4090/oct-geometry-campaign/
    let raw_path = format!(
        "work/oct-4090/oct-geometry-campaign/census_hits_{}.jsonl",
        wave_name
    );
    if let Some(p) = Path::new(&raw_path).parent() {
        let _ = fs::create_dir_all(p);
    }
    let mut rf = fs::File::create(&raw_path).expect("failed to create raw hits file");
    for h in hits.iter().take(500) {
        let xs: Vec<String> = h.x.iter().map(|v| format!("{:.17e}", v)).collect();
        writeln!(
            rf,
            "{{\"ansatz\":\"{}\",\"group\":\"{}\",\"kern\":{},\"moduli\":{},\"res_linf\":{:.6e},\"max_tn\":{:.4},\"lam0\":{:.6},\"tr_gu2\":{:.6},\"x\":[{}]}}",
            h.ansatz_name,
            h.group_name,
            h.kern,
            h.moduli,
            h.res_linf,
            h.max_tn,
            h.fp.lambda_sq[0],
            h.fp.tr_gu2,
            xs.join(",")
        )
        .unwrap();
    }
}
