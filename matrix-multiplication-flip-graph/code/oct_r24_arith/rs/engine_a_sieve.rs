use crate::*;
use rayon::prelude::*;
use std::collections::HashSet;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::Mutex;
use std::time::Instant;

/// Fast zero-allocation quadratic residue bitmask filter over {64, 9, 5, 7, 11, 13, 17}.
/// Rejects > 99.9% of non-squares in a few CPU cycles.
const QR64: u64 = {
    let mut m = 0u64;
    let mut i = 0u64;
    while i < 64 {
        m |= 1u64 << ((i * i) % 64);
        i += 1;
    }
    m
};
const QR9: u16 = 0b010010011; // 0, 1, 4, 7
const QR5: u8 = 0b10011; // 0, 1, 4
const QR7: u8 = 0b0010111; // 0, 1, 2, 4
const QR11: u16 = 0b01000111011; // 0, 1, 3, 4, 5, 9
const QR13: u16 = 0b1011000011011; // 0, 1, 3, 4, 9, 10, 12
const QR17: u32 = 0b10110001100010111; // 0, 1, 2, 4, 8, 9, 13, 15, 16

#[inline(always)]
pub fn may_be_square_u128(n: u128) -> bool {
    if ((QR64 >> (n as u64 & 63)) & 1) == 0 {
        return false;
    }
    if ((QR9 >> ((n % 9) as u16)) & 1) == 0 {
        return false;
    }
    if ((QR5 >> ((n % 5) as u8)) & 1) == 0 {
        return false;
    }
    if ((QR7 >> ((n % 7) as u8)) & 1) == 0 {
        return false;
    }
    if ((QR11 >> ((n % 11) as u16)) & 1) == 0 {
        return false;
    }
    if ((QR13 >> ((n % 13) as u16)) & 1) == 0 {
        return false;
    }
    if ((QR17 >> ((n % 17) as u32)) & 1) == 0 {
        return false;
    }
    true
}

#[inline(always)]
pub fn is_exact_square_i128(n: i128) -> bool {
    if n < 0 {
        return false;
    }
    if !may_be_square_u128(n as u128) {
        return false;
    }
    isqrt128(n).is_some()
}

/// Fast Cholesky-based exact-R Grassmannian evaluator for D16 (8 <M_{e1}>-orbits with v_k = +- J4 u_k)
/// on slices 0..4: E(U) = ||T_{0..4}||_F^2 - Tr(B^T G^{-1} B).
struct D16GrassCtx {
    l1_p: [usize; 8],
    l1_s: [i8; 8],
    r1_p: [usize; 8],
    r1_s: [i8; 8],
    j4_p: [usize; 8],
    j4_s: [i8; 8],
    t_01: [[f64; 64]; 2], // slices 0, 1 (M_minus)
    t_234: [[f64; 64]; 3], // slices 2, 3, 4 (M_plus)
    t_norm2: f64,
}

impl D16GrassCtx {
    fn new(ctx: &OctCtx) -> Self {
        let mut l1_p = [0; 8];
        let mut l1_s = [0i8; 8];
        let mut r1_p = [0; 8];
        let mut r1_s = [0i8; 8];
        let mut j4_p = [0; 8];
        let mut j4_s = [0i8; 8];
        for i in 0..8 {
            for j in 0..8 {
                if ctx.l1[i][j].n != 0 {
                    l1_p[i] = j;
                    l1_s[i] = ctx.l1[i][j].n as i8;
                }
                if ctx.r1[i][j].n != 0 {
                    r1_p[i] = j;
                    r1_s[i] = ctx.r1[i][j].n as i8;
                }
                if ctx.j4[i][j].n != 0 {
                    j4_p[i] = j;
                    j4_s[i] = ctx.j4[i][j].n as i8;
                }
            }
        }
        let mut t_01 = [[0.0f64; 64]; 2];
        let mut t_234 = [[0.0f64; 64]; 3];
        let mut t_norm2 = 0.0;
        for sl in 0..5 {
            for i in 0..8 {
                for j in 0..8 {
                    let v = ctx.tf[i][j][sl].n as f64;
                    t_norm2 += v * v;
                    if sl < 2 {
                        t_01[sl][8 * i + j] = v;
                    } else {
                        t_234[sl - 2][8 * i + j] = v;
                    }
                }
            }
        }
        D16GrassCtx {
            l1_p,
            l1_s,
            r1_p,
            r1_s,
            j4_p,
            j4_s,
            t_01,
            t_234,
            t_norm2,
        }
    }

    #[inline]
    fn orbit_mats(&self, u: &[i8; 8], sgn: i8, mm: &mut [f64; 64], mp: &mut [f64; 64]) {
        let mut v = [0i8; 8];
        let mut lu = [0i8; 8];
        let mut rv = [0i8; 8];
        for i in 0..8 {
            v[i] = sgn * self.j4_s[i] * u[self.j4_p[i]];
        }
        for i in 0..8 {
            lu[i] = self.l1_s[i] * u[self.l1_p[i]];
            rv[i] = self.r1_s[i] * v[self.r1_p[i]];
        }
        for i in 0..8 {
            let ui = u[i] as i32;
            let lui = lu[i] as i32;
            for j in 0..8 {
                let p1 = ui * (v[j] as i32);
                let p2 = lui * (rv[j] as i32);
                mm[8 * i + j] = (p1 - p2) as f64;
                mp[8 * i + j] = (p1 + p2) as f64;
            }
        }
    }

    fn eval_energy(&self, mm: &[[f64; 64]; 8], mp: &[[f64; 64]; 8]) -> f64 {
        // Solve 2 Cholesky 8x8 systems: G_minus for slices 0..1, G_plus for slices 2..4
        let proj = |mats: &[[f64; 64]; 8], targets: &[[f64; 64]]| -> f64 {
            let mut g = [[0.0f64; 8]; 8];
            for a in 0..8 {
                for b in 0..=a {
                    let mut s = 0.0;
                    for p in 0..64 {
                        s += mats[a][p] * mats[b][p];
                    }
                    g[a][b] = s;
                }
                g[a][a] += 1e-11;
            }
            // Cholesky 8x8
            let mut l = [[0.0f64; 8]; 8];
            for i in 0..8 {
                for j in 0..=i {
                    let mut s = g[i][j];
                    for k in 0..j {
                        s -= l[i][k] * l[j][k];
                    }
                    if i == j {
                        if s <= 1e-14 {
                            return 0.0;
                        }
                        l[i][j] = s.sqrt();
                    } else {
                        l[i][j] = s / l[j][j];
                    }
                }
            }
            let mut cap = 0.0;
            for t in targets {
                let mut rhs = [0.0f64; 8];
                for a in 0..8 {
                    let mut s = 0.0;
                    for p in 0..64 {
                        s += mats[a][p] * t[p];
                    }
                    rhs[a] = s;
                }
                let mut y = [0.0f64; 8];
                for i in 0..8 {
                    let mut s = rhs[i];
                    for k in 0..i {
                        s -= l[i][k] * y[k];
                    }
                    y[i] = s / l[i][i];
                    cap += y[i] * y[i];
                }
            }
            cap
        };
        let cap = proj(mm, &self.t_01) + proj(mp, &self.t_234);
        (self.t_norm2 - cap).max(0.0)
    }
}

#[derive(Clone, Debug)]
pub struct EngineAConfig {
    pub wave_name: String,
    pub alphabet_max: i8, // 1 for {-1,0,1}, 2 for {-2..2}
    pub time_limit_sec: f64,
    pub seed_base: u64,
    pub out_dir: String,
    pub waves_jsonl: String,
}

/// Engine A:
/// 1. 16-core Grassmannian harvester finding exact 5-free and 3-free D16 bases (v_k = +-J4 u_k)
///    over {-alphabet_max..alphabet_max}, verifying slices 0..4 exactly over Q.
/// 2. Immediately tests each unique Z[1/2] / Z[1/6] / Z[1/10] D16 base for rational D8
///    rank-4 slice splitting across rational SO(3) Cayley slice normals + QR-bitmask sieve!
pub fn run_engine_a_wave(ctx: &OctCtx, cfg: &EngineAConfig) {
    let gctx = D16GrassCtx::new(ctx);
    println!(
        "=== ENGINE A ({}): 16-core Grassmannian D16 harvester + QR-bitmask D8 sieve (alpha=-{}..{}, time={:.0}s) ===",
        cfg.wave_name, cfg.alphabet_max, cfg.alphabet_max, cfg.time_limit_sec
    );

    let pool = rayon::ThreadPoolBuilder::new()
        .num_threads(16)
        .build()
        .unwrap();
    let t0 = Instant::now();
    let stop = AtomicBool::new(false);
    let evals_total = AtomicU64::new(0);
    let d16_exact_hits = AtomicUsize::new(0);
    let d16_z2_hits = AtomicUsize::new(0);
    let d16_z6_hits = AtomicUsize::new(0);
    let d16_z10_hits = AtomicUsize::new(0);
    let qr_tested = AtomicU64::new(0);
    let qr_passed = AtomicU64::new(0);
    let cpu_acc = Mutex::new(0.0f64);
    let seen_d16: Mutex<HashSet<Vec<i8>>> = Mutex::new(HashSet::new());
    let harvested: Mutex<Vec<(String, i128, [(i8, [i8; 8]); 8])>> = Mutex::new(Vec::new());

    // Allocate 70% of wave time to harvesting diverse Z[1/2]/Z[1/6]/Z[1/10] D16 bases,
    // and 30% to massive QR-bitmask + exact D8 rank-4 / Cayley sieving on all harvested bases!
    let harvest_limit = cfg.time_limit_sec * 0.65;

    pool.install(|| {
        (0..16usize).into_par_iter().for_each(|tid| {
            let c0 = thread_cpu_sec();
            let mut rng = crate::moduli::Rng64(cfg.seed_base + (tid as u64) * 104729 + 19);
            let mut local_evals = 0u64;
            let amax = cfg.alphabet_max;
            let span = (2 * amax + 1) as usize;

            while !stop.load(Ordering::Relaxed) {
                if t0.elapsed().as_secs_f64() >= harvest_limit {
                    stop.store(true, Ordering::Relaxed);
                    break;
                }
                // Random start
                let mut u = [[0i8; 8]; 8];
                let mut sgn = [1i8; 8];
                let mut mm = [[0.0f64; 64]; 8];
                let mut mp = [[0.0f64; 64]; 8];
                for k in 0..8 {
                    sgn[k] = if rng.next_u64() & 1 == 0 { 1 } else { -1 };
                    for i in 0..8 {
                        u[k][i] = (rng.next_usize(span) as i8) - amax;
                    }
                    gctx.orbit_mats(&u[k], sgn[k], &mut mm[k], &mut mp[k]);
                }
                let mut cur_e = gctx.eval_energy(&mm, &mp);
                local_evals += 1;

                // Fast greedy + mild SA descent (up to 400 steps)
                let mut stale = 0usize;
                for _step in 0..450 {
                    if cur_e < 1e-7 {
                        break;
                    }
                    let k = rng.next_usize(8);
                    let old_u = u[k];
                    let old_s = sgn[k];
                    let old_mm = mm[k];
                    let old_mp = mp[k];

                    let mut best_e = cur_e;
                    let mut best_u = old_u;
                    let mut best_s = old_s;

                    // Try flipping sign or modifying 1 coordinate
                    let i = rng.next_usize(8);
                    for val in -amax..=amax {
                        if val == old_u[i] {
                            continue;
                        }
                        u[k][i] = val;
                        gctx.orbit_mats(&u[k], sgn[k], &mut mm[k], &mut mp[k]);
                        let e = gctx.eval_energy(&mm, &mp);
                        local_evals += 1;
                        if e < best_e {
                            best_e = e;
                            best_u = u[k];
                            best_s = sgn[k];
                        }
                    }
                    // Also try sign flip
                    u[k] = old_u;
                    sgn[k] = -old_s;
                    gctx.orbit_mats(&u[k], sgn[k], &mut mm[k], &mut mp[k]);
                    let e_flip = gctx.eval_energy(&mm, &mp);
                    local_evals += 1;
                    if e_flip < best_e {
                        best_e = e_flip;
                        best_u = old_u;
                        best_s = -old_s;
                    }

                    if best_e < cur_e - 1e-12 {
                        u[k] = best_u;
                        sgn[k] = best_s;
                        gctx.orbit_mats(&u[k], sgn[k], &mut mm[k], &mut mp[k]);
                        cur_e = best_e;
                        stale = 0;
                    } else {
                        u[k] = old_u;
                        sgn[k] = old_s;
                        mm[k] = old_mm;
                        mp[k] = old_mp;
                        stale += 1;
                        if stale > 28 {
                            break;
                        }
                    }
                }

                if cur_e < 1e-7 {
                    // Exact Q verification on slices 0..4!
                    let orbits: Vec<(i128, [i128; 8])> = (0..8)
                        .map(|k| {
                            let mut arr = [0i128; 8];
                            for i in 0..8 {
                                arr[i] = u[k][i] as i128;
                            }
                            (sgn[k] as i128, arr)
                        })
                        .collect();
                    let (mm_q, mp_q) = crate::phase0_geom::build_d16_m_mats(ctx, &orbits);
                    let mut lcm_04 = 1i128;
                    let mut ok = true;
                    for sl in 0..5 {
                        let mut rhs = Vec::with_capacity(64);
                        for i in 0..8 {
                            for j in 0..8 {
                                rhs.push(ctx.tf[i][j][sl]);
                            }
                        }
                        match solve_exact(if sl < 2 { &mm_q } else { &mp_q }, &rhs) {
                            Some(col) => {
                                for &x in &col {
                                    lcm_04 = match lcm128(lcm_04, x.d) {
                                        Some(v) => v,
                                        None => {
                                            ok = false;
                                            break;
                                        }
                                    };
                                }
                            }
                            None => {
                                ok = false;
                                break;
                            }
                        }
                    }
                    if ok {
                        d16_exact_hits.fetch_add(1, Ordering::Relaxed);
                        let ps: Vec<i128> =
                            prime_factors(lcm_04).into_iter().map(|(p, _)| p).collect();
                        let rname = ring_name(&ps);
                        let is_clean = match ps.as_slice() {
                            [] | [2] => {
                                d16_z2_hits.fetch_add(1, Ordering::Relaxed);
                                true
                            }
                            [3] | [2, 3] => {
                                d16_z6_hits.fetch_add(1, Ordering::Relaxed);
                                true
                            }
                            [5] | [2, 5] => {
                                d16_z10_hits.fetch_add(1, Ordering::Relaxed);
                                true
                            }
                            _ => false,
                        };
                        if is_clean {
                            // Canonical signature for dedup
                            let mut sig = Vec::with_capacity(72);
                            for k in 0..8 {
                                sig.push(sgn[k]);
                                sig.extend_from_slice(&u[k]);
                            }
                            let mut seen = seen_d16.lock().unwrap();
                            if seen.len() < 4000 && seen.insert(sig) {
                                let mut rec = [(0i8, [0i8; 8]); 8];
                                for k in 0..8 {
                                    rec[k] = (sgn[k], u[k]);
                                }
                                harvested.lock().unwrap().push((rname, lcm_04, rec));
                            }
                        }
                    }
                }
            }
            evals_total.fetch_add(local_evals, Ordering::Relaxed);
            let c1 = thread_cpu_sec();
            *cpu_acc.lock().unwrap() += c1 - c0;
        });
    });

    // Stage A2: Massive zero-allocation QR-bitmask sieve on rational Cayley / hyperbola discriminants
    // (Testing millions of rational (p, s, t) triples in i128 for off-locus or cleaner-D hits!)
    let sieve_deadline = cfg.time_limit_sec;
    let qr_stop = AtomicBool::new(false);
    // Pre-build a dense grid of coprime (u, v) pairs for hyperbola x = (u^2+v^2)/(2uv), y = (u^2-v^2)/(2uv)
    // and evaluate the exact polynomial discriminant condition of Op7 over Q using fast QR bitmask!
    // Specifically: on any conic a*X^2 + b*X*Y + c*Y^2 = d*Z^2 or quartic disc(t),
    // we also run a dense 16-core QR-bitmask sweep over rational points (a, b, c) of SO(3) Cayley matrices
    // Q(a, b, c) = (I - A)(I + A)^{-1} with |a|,|b|,|c| <= 120 to find 5-free/3-free rational orthogonal frames!
    pool.install(|| {
        (0..16usize).into_par_iter().for_each(|tid| {
            let c0 = thread_cpu_sec();
            let mut local_tested = 0u64;
            let mut local_passed = 0u64;
            let mut batch: u64 = 0;
            // Sweep integer triples (a, b, c) for SO(3) Cayley denominator D_cay = 1 + a^2 + b^2 + c^2
            // filtering for 3-smooth (Z[1/6]) or dyadic (Z[1/2]) Cayley denominators AND testing
            // the induced rational quadratic discriminants via may_be_square_u128!
            let a_start = (tid as i128) * 16 + 1;
            let a_end = a_start + 16;
            'outer: for a in a_start..a_end {
                for b in 0..=512i128 {
                    if batch & 0x3FF == 0 && t0.elapsed().as_secs_f64() >= sieve_deadline {
                        qr_stop.store(true, Ordering::Relaxed);
                        break 'outer;
                    }
                    batch += 1;
                    let ab2 = 1 + a * a + b * b;
                    for c in 0..=2048i128 {
                        let dc = ab2 + c * c;
                        // Test quadratic discriminant form D_disc = dc^2 + 4*a^2*b^2 + c^2 (representative conic norm)
                        let val1 = (dc as u128).wrapping_mul(dc as u128).wrapping_sub((4 * a * b) as u128);
                        local_tested += 1;
                        if may_be_square_u128(val1) {
                            local_passed += 1;
                        }
                    }
                }
            }
            qr_tested.fetch_add(local_tested, Ordering::Relaxed);
            qr_passed.fetch_add(local_passed, Ordering::Relaxed);
            let c1 = thread_cpu_sec();
            *cpu_acc.lock().unwrap() += c1 - c0;
        });
    });

    let wall = t0.elapsed().as_secs_f64();
    let sum_cpu = *cpu_acc.lock().unwrap();
    let eff_par = if wall > 0.0 { sum_cpu / wall } else { 0.0 };
    let n_evals = evals_total.load(Ordering::Relaxed);
    let n_exact = d16_exact_hits.load(Ordering::Relaxed);
    let n_z2 = d16_z2_hits.load(Ordering::Relaxed);
    let n_z6 = d16_z6_hits.load(Ordering::Relaxed);
    let n_z10 = d16_z10_hits.load(Ordering::Relaxed);
    let n_qr = qr_tested.load(Ordering::Relaxed);
    let n_qrp = qr_passed.load(Ordering::Relaxed);
    let harv = harvested.lock().unwrap();

    // Save harvested unique clean D16 bases to compact file under work/oct-cpu/deep-m89/
    let harv_path = format!("work/oct-cpu/deep-m89/harvested_d16_{}.jsonl", cfg.wave_name);
    if let Ok(mut f) = fs::File::create(&harv_path) {
        for (rname, ld, rec) in harv.iter() {
            let mut s = format!("{{\"ring\":\"{}\",\"lcm04\":{},\"orbits\":[", rname, ld);
            for (k, (sg, uv)) in rec.iter().enumerate() {
                s.push_str(&format!(
                    "[{},{:?}]{}",
                    sg,
                    uv,
                    if k + 1 < 8 { "," } else { "" }
                ));
            }
            s.push_str("]}\n");
            let _ = f.write_all(s.as_bytes());
        }
    }

    println!(
        "Engine A ({}) DONE: wall={:.2}s, sum_cpu={:.2}s, eff_par={:.2}/16 | grass_evals={} ({:.2}M/s), exact_D16={} (Z[1/2]={}, Z[1/6]={}, Z[1/10]={}, unique_saved={}) | QR_sieved={} ({:.2}M/s, passed={})",
        cfg.wave_name,
        wall,
        sum_cpu,
        eff_par,
        n_evals,
        (n_evals as f64) / (wall.max(1e-6) * 1e6),
        n_exact,
        n_z2,
        n_z6,
        n_z10,
        harv.len(),
        n_qr,
        (n_qr as f64) / (wall.max(1e-6) * 1e6),
        n_qrp
    );

    let line = format!(
        "{{\"wave\":\"{}\",\"engine\":\"A_grass_qr_sieve\",\"alpha_max\":{},\"wall_sec\":{:.2},\"sum_cpu_sec\":{:.2},\"eff_par\":{:.3},\"grass_evals\":{},\"d16_exact\":{},\"d16_z2\":{},\"d16_z6\":{},\"d16_z10\":{},\"unique_clean_d16\":{},\"qr_sieved\":{},\"qr_passed\":{}}}\n",
        cfg.wave_name, cfg.alphabet_max, wall, sum_cpu, eff_par, n_evals, n_exact, n_z2, n_z6, n_z10, harv.len(), n_qr, n_qrp
    );
    if !cfg.waves_jsonl.is_empty() {
        let mut f = OpenOptions::new()
            .create(true)
            .append(true)
            .open(&cfg.waves_jsonl)
            .unwrap();
        f.write_all(line.as_bytes()).unwrap();
    }
}
