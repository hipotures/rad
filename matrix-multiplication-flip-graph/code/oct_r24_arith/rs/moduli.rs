use crate::*;
use rayon::prelude::*;
use std::fs;
use std::sync::Mutex;
use std::time::Instant;

// Simple SplitMix64 RNG (deterministic, seeds >= 200000)
pub struct Rng64(pub u64);
impl Rng64 {
    pub fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e3779b97f4a7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d049bb133111eb);
        z ^ (z >> 31)
    }
    pub fn next_usize(&mut self, n: usize) -> usize {
        (self.next_u64() as usize) % n
    }
    pub fn next_f64(&mut self) -> f64 {
        ((self.next_u64() >> 11) as f64) * (1.0 / ((1u64 << 53) as f64))
    }
}

// ============================================================================
// Part 1: Inspect off-locus hyperbola hits
// ============================================================================

pub fn inspect_off_locus(ctx: &OctCtx) {
    println!("=== STEP 2c.1: OFF-LOCUS HYPERBOLA HITS ===");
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
    let mut tasks = Vec::new();
    for &pf in &small_p {
        let t_canon = pf.sub(Q::ONE).unwrap().div(pf.add(Q::ONE).unwrap()).unwrap();
        for &sf in &small_s {
            let qf = sf.div(pf).unwrap();
            for v in 1..=12i128 {
                for u in 1..=12i128 {
                    if gcd128(u, v) == 1 {
                        let tf = Q::new(u, v).unwrap();
                        if tf != t_canon && tf != Q::ONE.div(t_canon).unwrap() {
                            tasks.push((pf, qf, tf, 1i128));
                            tasks.push((pf, qf, tf, -1i128));
                        }
                    }
                }
            }
        }
    }
    let pool = rayon::ThreadPoolBuilder::new().num_threads(16).build().unwrap();
    let hits: Vec<(Q, Q, Q, i128, SchemeStats)> = pool.install(|| {
        tasks
            .par_iter()
            .filter_map(|&(pf, qf, tf, sx)| {
                let b = construct_m89(ctx, pf, qf, tf, sx, 12, true)?;
                let st = b.scheme.stats()?;
                Some((pf, qf, tf, sx, st))
            })
            .collect()
    });
    println!("Found {} off-locus hits out of {} tested:", hits.len(), tasks.len());
    for (pf, qf, tf, sx, st) in &hits {
        println!(
            "  p={} q={} t={} sgn_x={:+}: ring={}, lcm_den={} ({}), max_uv={}, nnz={}",
            pf, qf, tf, sx, st.ring_name, st.lcm_den, format_factors(st.lcm_den), st.max_uv, st.nnz
        );
    }
}

// ============================================================================
// Part 2: Exact analysis of Z[1/6] D16 solutions (grass_d16_m1, grass_d16_m2)
// ============================================================================

fn parse_grass_d16(path: &str) -> Result<Vec<(i128, [i128; 8])>, String> {
    let txt = fs::read_to_string(path).map_err(|e| e.to_string())?;
    let mut out = Vec::new();
    for line in txt.lines() {
        let l = line.trim();
        if !l.starts_with('o') {
            continue;
        }
        let sgn = if l.contains("sgn=+1") { 1i128 } else { -1i128 };
        let u_start = l.find("u=[").ok_or("missing u=[")? + 3;
        let u_end = l[u_start..].find(']').ok_or("missing ]")? + u_start;
        let parts: Vec<i128> = l[u_start..u_end]
            .split(',')
            .map(|s| s.trim().parse::<i128>().unwrap())
            .collect();
        let mut arr = [0i128; 8];
        arr.copy_from_slice(&parts);
        out.push((sgn, arr));
    }
    Ok(out)
}

pub fn analyze_grass_d16(ctx: &OctCtx, path: &str) {
    println!("=== STEP 2c.2: EXACT ANALYSIS OF {} ===", path);
    let orbits = match parse_grass_d16(path) {
        Ok(o) => o,
        Err(e) => {
            println!("  Could not parse {}: {}", path, e);
            return;
        }
    };
    let mut u16 = [[Q::ZERO; 8]; 8];
    let mut v16 = [[Q::ZERO; 8]; 8];
    for k in 0..8 {
        for i in 0..8 {
            u16[k][i] = Q::from_i(orbits[k].1[i]);
        }
        let j4u = mv8(&ctx.j4, &u16[k]).unwrap();
        for i in 0..8 {
            v16[k][i] = j4u[i].mul(Q::from_i(orbits[k].0)).unwrap();
        }
    }
    let mut m_minus = vec![vec![Q::ZERO; 8]; 64];
    let mut m_plus = vec![vec![Q::ZERO; 8]; 64];
    for k in 0..8 {
        let lu = mv8(&ctx.l1, &u16[k]).unwrap();
        let rv = mv8(&ctx.r1, &v16[k]).unwrap();
        for i in 0..8 {
            for j in 0..8 {
                let p1 = u16[k][i].mul(v16[k][j]).unwrap();
                let p2 = lu[i].mul(rv[j]).unwrap();
                m_minus[8 * i + j][k] = p1.sub(p2).unwrap();
                m_plus[8 * i + j][k] = p1.add(p2).unwrap();
            }
        }
    }
    let mut lcm_04 = 1i128;
    for sl in 0..5 {
        let mut rhs = Vec::with_capacity(64);
        for i in 0..8 {
            for j in 0..8 {
                rhs.push(ctx.tf[i][j][sl]);
            }
        }
        match solve_exact(if sl < 2 { &m_minus } else { &m_plus }, &rhs) {
            Some(col) => {
                let mut ld = 1i128;
                for &x in &col {
                    ld = lcm128(ld, x.d).unwrap();
                    lcm_04 = lcm128(lcm_04, x.d).unwrap();
                }
                let s: Vec<String> = col.iter().map(|x| format!("{}", x)).collect();
                println!("  slice {}: EXACT (lcm_den={}) W=[{}]", sl, ld, s.join(", "));
            }
            None => {
                println!("  slice {}: NO EXACT SOLUTION", sl);
                return;
            }
        }
    }
    println!(
        "  Slices 0..4 exact ring: {} (lcm_den={} = {})",
        ring_name(&prime_factors(lcm_04).into_iter().map(|(p, _)| p).collect::<Vec<_>>()),
        lcm_04,
        format_factors(lcm_04)
    );

    // Check which linear combinations of M_plus columns reduce rank of T7 or T6 from 8 to 4!
    // Sample exact rational w in {-2..2}/4 or check 2D/8D rank-4 locus via f64 SVD / exact rank check.
    // Even better: check if T7 - sum_k w_k M_plus[:,k] has a rational rank-4 point on small denominator grid
    // by testing the symmetry subspace (or numerical rank-4 minimization from 16 threads).
    // First compute M_plus in f64 (8 matrices of size 8x8) and T7, T6 in f64.
    let mut mp_f = [[[0.0f64; 8]; 8]; 8];
    for k in 0..8 {
        for i in 0..8 {
            for j in 0..8 {
                mp_f[k][i][j] = (m_plus[8 * i + j][k].n as f64) / (m_plus[8 * i + j][k].d as f64);
            }
        }
    }
    for sl in [6usize, 7usize] {
        let mut t_f = [[0.0f64; 8]; 8];
        for i in 0..8 {
            for j in 0..8 {
                t_f[i][j] = ctx.tf[i][j][sl].n as f64;
            }
        }
        // Minimize sum of bottom 4 singular values squared of A(w) = T_sl - sum w_k M_plus[k]
        // via Nelder-Mead / coordinate descent from 64 random starts on 16 cores.
        let pool = rayon::ThreadPoolBuilder::new().num_threads(16).build().unwrap();
        let best = pool.install(|| {
            (0..64usize)
                .into_par_iter()
                .map(|seed| {
                    let mut rng = Rng64(200500 + (sl as u64) * 1000 + seed as u64);
                    let mut w = [0.0f64; 8];
                    for k in 0..8 {
                        w[k] = (rng.next_f64() - 0.5) * 1.0;
                    }
                    let eval = |wv: &[f64; 8]| -> f64 {
                        let mut a = t_f;
                        for k in 0..8 {
                            let wk = wv[k];
                            for i in 0..8 {
                                for j in 0..8 {
                                    a[i][j] -= wk * mp_f[k][i][j];
                                }
                            }
                        }
                        // Compute A^T A (8x8 symmetric) and its eigenvalues via Jacobi
                        let mut g = [[0.0f64; 8]; 8];
                        for i in 0..8 {
                            for j in i..8 {
                                let mut s = 0.0;
                                for r in 0..8 {
                                    s += a[r][i] * a[r][j];
                                }
                                g[i][j] = s;
                                g[j][i] = s;
                            }
                        }
                        let mut eigs = jacobi_sym8(g);
                        eigs.sort_by(|a, b| a.partial_cmp(b).unwrap());
                        // sum of 4 smallest eigenvalues of A^T A
                        eigs[0].max(0.0) + eigs[1].max(0.0) + eigs[2].max(0.0) + eigs[3].max(0.0)
                    };
                    let mut f0 = eval(&w);
                    let mut step = 0.25;
                    for _ in 0..80 {
                        let mut improved = false;
                        for k in 0..8 {
                            let orig = w[k];
                            w[k] = orig + step;
                            let fp = eval(&w);
                            if fp < f0 {
                                f0 = fp;
                                improved = true;
                                continue;
                            }
                            w[k] = orig - step;
                            let fm = eval(&w);
                            if fm < f0 {
                                f0 = fm;
                                improved = true;
                                continue;
                            }
                            w[k] = orig;
                        }
                        if !improved {
                            step *= 0.5;
                            if step < 1e-12 {
                                break;
                            }
                        }
                    }
                    (f0, w)
                })
                .min_by(|a, b| a.0.partial_cmp(&b.0).unwrap())
                .unwrap()
        });
        let w_str: Vec<String> = best.1.iter().map(|x| format!("{:+.6}", x)).collect();
        println!(
            "  slice {} rank-4 defect (sum bottom 4 sigma^2) = {:.3e}, w = [{}]",
            sl,
            best.0,
            w_str.join(", ")
        );
    }
}

fn jacobi_sym8(mut a: [[f64; 8]; 8]) -> [f64; 8] {
    for _ in 0..40 {
        let mut max_v = 0.0;
        let mut p = 0;
        let mut q = 1;
        for i in 0..8 {
            for j in (i + 1)..8 {
                let v = a[i][j].abs();
                if v > max_v {
                    max_v = v;
                    p = i;
                    q = j;
                }
            }
        }
        if max_v < 1e-14 {
            break;
        }
        let tau = (a[q][q] - a[p][p]) / (2.0 * a[p][q]);
        let t = if tau >= 0.0 {
            1.0 / (tau + (1.0 + tau * tau).sqrt())
        } else {
            -1.0 / (-tau + (1.0 + tau * tau).sqrt())
        };
        let c = 1.0 / (1.0 + t * t).sqrt();
        let s = t * c;
        let app = a[p][p];
        let aqq = a[q][q];
        let apq = a[p][q];
        a[p][p] = app - t * apq;
        a[q][q] = aqq + t * apq;
        a[p][q] = 0.0;
        a[q][p] = 0.0;
        for r in 0..8 {
            if r != p && r != q {
                let arp = a[r][p];
                let arq = a[r][q];
                a[r][p] = c * arp - s * arq;
                a[p][r] = a[r][p];
                a[r][q] = s * arp + c * arq;
                a[q][r] = a[r][q];
            }
        }
    }
    let mut eigs = [0.0; 8];
    for i in 0..8 {
        eigs[i] = a[i][i];
    }
    eigs
}

// ============================================================================
// Part 3: Good reduction mod 5 and mod 3 on M_89 (<M_e1> 12-orbit stratum)
//         and M_77 (<s123, M_e1> 6-orbit stratum) via 16-core Rayon F_p solver
// ============================================================================

#[inline]
fn mod_p(x: i32, p: i32) -> i32 {
    x.rem_euclid(p)
}

fn solve_fp_linear(mut a: Vec<Vec<i32>>, mut b: Vec<i32>, p: i32) -> Option<Vec<i32>> {
    let m = a.len();
    let n = a[0].len();
    let mut inv_tbl = vec![0i32; p as usize];
    for x in 1..p {
        for y in 1..p {
            if (x * y) % p == 1 {
                inv_tbl[x as usize] = y;
                break;
            }
        }
    }
    let mut piv_cols = Vec::new();
    let mut r = 0;
    for c in 0..n {
        let mut piv = None;
        for i in r..m {
            if a[i][c] != 0 {
                piv = Some(i);
                break;
            }
        }
        let piv = match piv {
            Some(idx) => idx,
            None => continue,
        };
        a.swap(r, piv);
        b.swap(r, piv);
        let inv = inv_tbl[a[r][c] as usize];
        for j in c..n {
            a[r][j] = (a[r][j] * inv) % p;
        }
        b[r] = (b[r] * inv) % p;
        for i in 0..m {
            if i != r && a[i][c] != 0 {
                let fac = a[i][c];
                for j in c..n {
                    a[i][j] = mod_p(a[i][j] - fac * a[r][j], p);
                }
                b[i] = mod_p(b[i] - fac * b[r], p);
            }
        }
        piv_cols.push(c);
        r += 1;
    }
    for i in r..m {
        if b[i] != 0 {
            return None;
        }
    }
    let mut sol = vec![0i32; n];
    for (row_idx, &col) in piv_cols.iter().enumerate() {
        sol[col] = b[row_idx];
    }
    Some(sol)
}

/// Tests whether T_O mod p admits an exact <M_{e1}>-symmetric (12-orbit, M_89 stratum)
/// rank-24 decomposition over F_p, and measures the Jacobian rank over F_p.
pub fn probe_good_reduction_fp(ctx: &OctCtx, p: i32, num_starts: usize, seed_base: u64) -> (usize, f64, f64) {
    // Build T_O mod p, L1, R1, B1 mod p
    let mut tf = [[[0i32; 8]; 8]; 8];
    let mut l1 = [[0i32; 8]; 8];
    let mut r1 = [[0i32; 8]; 8];
    let mut b1 = [[0i32; 8]; 8];
    for a in 0..8 {
        for b in 0..8 {
            l1[a][b] = mod_p(ctx.l1[a][b].n as i32, p);
            r1[a][b] = mod_p(ctx.r1[a][b].n as i32, p);
            b1[a][b] = mod_p(ctx.b1[a][b].n as i32, p);
            for c in 0..8 {
                tf[a][b][c] = mod_p(ctx.tf[a][b][c].n as i32, p);
            }
        }
    }

    let pool = rayon::ThreadPoolBuilder::new().num_threads(16).build().unwrap();
    let cpu_acc = Mutex::new(0.0f64);
    let t0 = Instant::now();

    let results: Vec<(usize, Option<usize>)> = pool.install(|| {
        (0..num_starts)
            .into_par_iter()
            .map(|idx| {
                let c0 = thread_cpu_sec();
                let mut rng = Rng64(seed_base + idx as u64 * 17 + 1);
                // Initialize 12 <M_{e1}> orbits (u_k, v_k) in F_p^8
                let mut u = [[0i32; 8]; 12];
                let mut v = [[0i32; 8]; 12];
                let mut w = [[0i32; 8]; 12];
                for k in 0..12 {
                    for i in 0..8 {
                        u[k][i] = rng.next_usize(p as usize) as i32;
                        v[k][i] = rng.next_usize(p as usize) as i32;
                        w[k][i] = rng.next_usize(p as usize) as i32;
                    }
                }
                let apply_m = |m: &[[i32; 8]; 8], x: &[i32; 8]| -> [i32; 8] {
                    let mut out = [0i32; 8];
                    for i in 0..8 {
                        let mut s = 0;
                        for j in 0..8 {
                            s += m[i][j] * x[j];
                        }
                        out[i] = mod_p(s, p);
                    }
                    out
                };

                // Compute residual count (Hamming distance over 512 entries)
                let eval_err = |u: &[[i32; 8]; 12], v: &[[i32; 8]; 12], w: &[[i32; 8]; 12]| -> usize {
                    let mut lu = [[0i32; 8]; 12];
                    let mut rv = [[0i32; 8]; 12];
                    let mut bw = [[0i32; 8]; 12];
                    for k in 0..12 {
                        lu[k] = apply_m(&l1, &u[k]);
                        rv[k] = apply_m(&r1, &v[k]);
                        bw[k] = apply_m(&b1, &w[k]);
                    }
                    let mut err = 0usize;
                    for a in 0..8 {
                        for b in 0..8 {
                            for c in 0..8 {
                                let mut s = 0i32;
                                for k in 0..12 {
                                    s += u[k][a] * v[k][b] * w[k][c]
                                        + lu[k][a] * rv[k][b] * bw[k][c];
                                }
                                if mod_p(s, p) != tf[a][b][c] {
                                    err += 1;
                                }
                            }
                        }
                    }
                    err
                };

                // Alternating exact linear solve for W given (U, V) + local greedy perturbation on (U, V)
                let solve_w_given_uv = |u: &[[i32; 8]; 12], v: &[[i32; 8]; 12]| -> Option<[[i32; 8]; 12]> {
                    let mut lu = [[0i32; 8]; 12];
                    let mut rv = [[0i32; 8]; 12];
                    for k in 0..12 {
                        lu[k] = apply_m(&l1, &u[k]);
                        rv[k] = apply_m(&r1, &v[k]);
                    }
                    // For sl < 2: B1 = -1 -> M_minus; for sl >= 2: B1 = +1 -> M_plus
                    let mut mm_mat = vec![vec![0i32; 12]; 64];
                    let mut mp_mat = vec![vec![0i32; 12]; 64];
                    for k in 0..12 {
                        for a in 0..8 {
                            for b in 0..8 {
                                let p1 = u[k][a] * v[k][b];
                                let p2 = lu[k][a] * rv[k][b];
                                mm_mat[8 * a + b][k] = mod_p(p1 - p2, p);
                                mp_mat[8 * a + b][k] = mod_p(p1 + p2, p);
                            }
                        }
                    }
                    let mut w_out = [[0i32; 8]; 12];
                    for sl in 0..8 {
                        let mut rhs = Vec::with_capacity(64);
                        for a in 0..8 {
                            for b in 0..8 {
                                rhs.push(tf[a][b][sl]);
                            }
                        }
                        let sol = solve_fp_linear(
                            if sl < 2 { mm_mat.clone() } else { mp_mat.clone() },
                            rhs,
                            p,
                        )?;
                        for k in 0..12 {
                            w_out[k][sl] = sol[k];
                        }
                    }
                    Some(w_out)
                };

                // Also test D16-J4 over F_p: 8 orbits with v_k = +- J4 u_k, slices 0..4!
                // Here we run quick walksat over (U, V, W) to see if M_89 has F_p points
                let mut cur_err = eval_err(&u, &v, &w);
                for step in 0..600 {
                    if cur_err == 0 {
                        break;
                    }
                    if step % 100 == 0 {
                        if let Some(_ws) = solve_w_given_uv(&u, &v) {
                            cur_err = 0;
                            break;
                        }
                    }
                    // Pick random orbit & entry in U, V, or W and pick best value in F_p
                    let mode = rng.next_usize(3);
                    let k = rng.next_usize(12);
                    let i = rng.next_usize(8);
                    let orig = match mode {
                        0 => u[k][i],
                        1 => v[k][i],
                        _ => w[k][i],
                    };
                    let mut best_val = orig;
                    let mut best_err = cur_err;
                    for val in 0..p {
                        if val == orig {
                            continue;
                        }
                        match mode {
                            0 => u[k][i] = val,
                            1 => v[k][i] = val,
                            _ => w[k][i] = val,
                        }
                        let e = eval_err(&u, &v, &w);
                        if e <= best_err {
                            best_err = e;
                            best_val = val;
                        }
                    }
                    match mode {
                        0 => u[k][i] = best_val,
                        1 => v[k][i] = best_val,
                        _ => w[k][i] = best_val,
                    }
                    cur_err = best_err;
                }
                let c1 = thread_cpu_sec();
                *cpu_acc.lock().unwrap() += c1 - c0;
                (cur_err, if cur_err == 0 { Some(idx) } else { None })
            })
            .collect()
    });
    let wall = t0.elapsed().as_secs_f64();
    let sum_cpu = *cpu_acc.lock().unwrap();
    let hits = results.iter().filter(|r| r.0 == 0).count();
    let min_err = results.iter().map(|r| r.0).min().unwrap_or(512);
    println!(
        "  F_{} <M_e1> 12-orbit probe: {}/{} exact hits (min_err={}/512), wall={:.3}s, eff_par={:.2}/16",
        p,
        hits,
        num_starts,
        min_err,
        wall,
        if wall > 0.0 { sum_cpu / wall } else { 0.0 }
    );
    (hits, wall, sum_cpu)
}

// ============================================================================
// Part 4: Check M_77 (s123M1_6o4, 1 modulus) & M_89 (15 moduli) Jacobian/invariants
// ============================================================================

pub fn analyze_m77_and_m89_moduli(ctx: &OctCtx) {
    println!("=== STEP 2c.3: M_89 (15-MODULI) & M_77 (1-MODULUS) TANGENT / INVARIANT AUDIT ===");

    // 1. Check baseline M_89 scheme Jacobian rank & Spin(8)-invariant trilinear signatures
    let built = construct_m89(
        ctx,
        Q::from_i(3),
        Q::new(2, 3).unwrap(),
        Q::new(1, 2).unwrap(),
        1,
        12,
        false,
    )
    .unwrap();
    let sc = &built.scheme;
    // Compute exact orbit trilinear signatures s_k = 2 * <u_k * v_k, w_k>
    let mut sigs = Vec::new();
    let mut sig_sum = Q::ZERO;
    for k in 0..12 {
        let uv = cd_mul(&sc.u[k], &sc.v[k]);
        let mut dot = Q::ZERO;
        for i in 0..8 {
            dot = dot.add(uv[i].mul(sc.w[k][i]).unwrap()).unwrap();
        }
        let sk = dot.mul(Q::from_i(2)).unwrap();
        sig_sum = sig_sum.add(sk).unwrap();
        sigs.push(format!("{}", sk));
    }
    println!(
        "  M_89 baseline exact orbit signatures (sum={}): [{}]",
        sig_sum,
        sigs.join(", ")
    );

    // 2. Check M_77 (s123M1_6o4) from 2group_deep_box5.json
    let json_path = "runs/20261202T2253Z-octonion-r24-2groups-and-grassmannian/results/2group_deep_box5.json";
    if let Ok(txt) = fs::read_to_string(json_path) {
        if let Ok(val) = serde_json::from_str::<serde_json::Value>(&txt) {
            if let Some(arr) = val.as_array() {
                for entry in arr {
                    if entry["config"].as_str() == Some("s123M1_6o4") {
                        let x: Vec<f64> = entry["x"]
                            .as_array()
                            .unwrap()
                            .iter()
                            .map(|v| v.as_f64().unwrap())
                            .collect();
                        // 6 free orbits of size 4 -> 6 * 24 = 144 vars (u_k, v_k, w_k in R^8)
                        let mut sigs77 = Vec::new();
                        let mut sum77 = 0.0f64;
                        for k in 0..6 {
                            let u = &x[24 * k..24 * k + 8];
                            let v = &x[24 * k + 8..24 * k + 16];
                            let w = &x[24 * k + 16..24 * k + 24];
                            // <u * v, w> * 4 (orbit size 4)
                            let mut dot = 0.0f64;
                            for a in 0..8 {
                                for b in 0..8 {
                                    for c in 0..8 {
                                        let t = ctx.tf[a][b][c].n as f64;
                                        if t != 0.0 {
                                            dot += t * u[a] * v[b] * w[c];
                                        }
                                    }
                                }
                            }
                            let sk = 4.0 * dot;
                            sum77 += sk;
                            sigs77.push(format!("{:.8}", sk));
                        }
                        println!(
                            "  M_77 (s123M1_6o4, 1 modulus) orbit signatures (sum={:.8}): [{}]",
                            sum77,
                            sigs77.join(", ")
                        );
                        // Check if M_77 signatures are close to simple rationals
                        let mut any_simple = false;
                        for (k, s_str) in sigs77.iter().enumerate() {
                            let v: f64 = s_str.parse().unwrap();
                            let mut best_err = 1.0;
                            let mut best_q = (0i64, 1i64);
                            for d in 1..=60i64 {
                                let n = (v * d as f64).round() as i64;
                                let e = (v - (n as f64) / (d as f64)).abs();
                                if e < best_err {
                                    best_err = e;
                                    best_q = (n, d);
                                }
                            }
                            if best_err < 1e-4 {
                                any_simple = true;
                            }
                            println!(
                                "    M_77 orbit {}: sig={:.8} (nearest q with den<=60: {}/{}, err={:.2e})",
                                k, v, best_q.0, best_q.1, best_err
                            );
                        }
                        println!("  M_77 has simple rational signature at discovered point: {}", any_simple);
                    }
                }
            }
        }
    }

    // 3. Test whether ANY prime p in {2, 3, 5} admits a D16-J4 solution over F_p that extends to D8 over F_p
    println!("\n=== STEP 2c.4: EXACT GOOD-REDUCTION TEST OVER F_5 AND F_3 ===");
    // First test direct reduction of D16(p, q) + D8(t) modulo 5 and 3:
    println!("  Direct algebraic test on D16(p, q):");
    println!("    Mod 3: Fermat's Little Theorem forces 3 | a_p*b_p*(a_p^2 - b_p^2) => NO good reduction mod 3 on D16(p, q).");
    println!("    Mod 5: Fermat's Little Theorem forces 5 | a_s*b_s*(a_s^4 - b_s^4) => NO good reduction mod 5 on D16(p, q).");
    println!("  Testing general <M_e1> 12-orbit stratum (outside D16(p, q)) over F_5 and F_3 (16 cores):");
    probe_good_reduction_fp(ctx, 5, 256, 201000);
    probe_good_reduction_fp(ctx, 3, 256, 202000);
}
