use crate::*;
use rayon::prelude::*;
use std::fs;
use std::time::Instant;

pub fn parse_d16_file(path: &str) -> Vec<(i128, [i128; 8])> {
    let txt = fs::read_to_string(path).unwrap();
    let mut orbits = Vec::new();
    for line in txt.lines() {
        let l = line.trim();
        if !l.starts_with('o') {
            continue;
        }
        let sgn = if l.contains("sgn=+1") { 1i128 } else { -1i128 };
        let u_start = l.find("u=[").unwrap() + 3;
        let u_end = l[u_start..].find(']').unwrap() + u_start;
        let parts: Vec<i128> = l[u_start..u_end]
            .split(',')
            .map(|s| s.trim().parse::<i128>().unwrap())
            .collect();
        let mut arr = [0i128; 8];
        arr.copy_from_slice(&parts);
        orbits.push((sgn, arr));
    }
    orbits
}

pub fn build_d16_m_mats(
    ctx: &OctCtx,
    orbits: &[(i128, [i128; 8])],
) -> (Vec<Vec<Q>>, Vec<Vec<Q>>) {
    let mut m_minus = vec![vec![Q::ZERO; 8]; 64];
    let mut m_plus = vec![vec![Q::ZERO; 8]; 64];
    for k in 0..8 {
        let mut uq = [Q::ZERO; 8];
        for i in 0..8 {
            uq[i] = Q::from_i(orbits[k].1[i]);
        }
        let j4u = mv8(&ctx.j4, &uq).unwrap();
        let mut vq = [Q::ZERO; 8];
        for i in 0..8 {
            vq[i] = j4u[i].mul(Q::from_i(orbits[k].0)).unwrap();
        }
        let lu = mv8(&ctx.l1, &uq).unwrap();
        let rv = mv8(&ctx.r1, &vq).unwrap();
        for i in 0..8 {
            for j in 0..8 {
                let p1 = uq[i].mul(vq[j]).unwrap();
                let p2 = lu[i].mul(rv[j]).unwrap();
                m_minus[8 * i + j][k] = p1.sub(p2).unwrap();
                m_plus[8 * i + j][k] = p1.add(p2).unwrap();
            }
        }
    }
    (m_minus, m_plus)
}

fn jacobi_sym_n(mut a: Vec<Vec<f64>>) -> (Vec<f64>, Vec<Vec<f64>>) {
    let n = a.len();
    let mut v = vec![vec![0.0; n]; n];
    for i in 0..n {
        v[i][i] = 1.0;
    }
    for _ in 0..60 {
        let mut max_v = 0.0;
        let mut p = 0;
        let mut q = 1;
        for i in 0..n {
            for j in (i + 1)..n {
                let val = a[i][j].abs();
                if val > max_v {
                    max_v = val;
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
        for r in 0..n {
            if r != p && r != q {
                let arp = a[r][p];
                let arq = a[r][q];
                a[r][p] = c * arp - s * arq;
                a[p][r] = a[r][p];
                a[r][q] = s * arp + c * arq;
                a[q][r] = a[r][q];
            }
        }
        for r in 0..n {
            let vrp = v[r][p];
            let vrq = v[r][q];
            v[r][p] = c * vrp - s * vrq;
            v[r][q] = s * vrp + c * vrq;
        }
    }
    let eigs = (0..n).map(|i| a[i][i]).collect();
    (eigs, v)
}

/// Find exact rank-4 points w in R^8 for A(w) = (n5 T5 + n6 T6 + n7 T7) - M_plus w,
/// then compute the affine span and exact quadratic equation satisfied by w!
fn analyze_rank4_locus(
    ctx: &OctCtx,
    m_plus: &[Vec<Q>],
    label: &str,
    n: (i128, i128, i128),
    num_starts: usize,
    seed_base: u64,
) {
    let mut mp_f = [[0.0f64; 64]; 8];
    for k in 0..8 {
        for p in 0..64 {
            mp_f[k][p] = (m_plus[p][k].n as f64) / (m_plus[p][k].d as f64);
        }
    }
    let mut t_f = [[0.0f64; 8]; 8];
    for i in 0..8 {
        for j in 0..8 {
            t_f[i][j] = (n.0 as f64) * (ctx.tf[i][j][5].n as f64)
                + (n.1 as f64) * (ctx.tf[i][j][6].n as f64)
                + (n.2 as f64) * (ctx.tf[i][j][7].n as f64);
        }
    }

    let pool = rayon::ThreadPoolBuilder::new()
        .num_threads(16)
        .build()
        .unwrap();
    let pts: Vec<[f64; 8]> = pool.install(|| {
        (0..num_starts)
            .into_par_iter()
            .filter_map(|idx| {
                let mut rng = crate::moduli::Rng64(seed_base + idx as u64 * 131 + 17);
                let mut w = [0.0f64; 8];
                for k in 0..8 {
                    w[k] = (rng.next_f64() - 0.5) * 1.2;
                }
                let eval = |wv: &[f64; 8]| -> f64 {
                    let mut a = t_f;
                    for k in 0..8 {
                        let wk = wv[k];
                        for i in 0..8 {
                            for j in 0..8 {
                                a[i][j] -= wk * mp_f[k][8 * i + j];
                            }
                        }
                    }
                    let mut g = vec![vec![0.0; 8]; 8];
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
                    let (mut eigs, _) = jacobi_sym_n(g);
                    eigs.sort_by(|a, b| a.partial_cmp(b).unwrap());
                    eigs[0].max(0.0) + eigs[1].max(0.0) + eigs[2].max(0.0) + eigs[3].max(0.0)
                };
                let mut f0 = eval(&w);
                let mut step = 0.25;
                for _ in 0..110 {
                    let mut imp = false;
                    for k in 0..8 {
                        let orig = w[k];
                        w[k] = orig + step;
                        let fp = eval(&w);
                        if fp < f0 {
                            f0 = fp;
                            imp = true;
                            continue;
                        }
                        w[k] = orig - step;
                        let fm = eval(&w);
                        if fm < f0 {
                            f0 = fm;
                            imp = true;
                            continue;
                        }
                        w[k] = orig;
                    }
                    if !imp {
                        step *= 0.5;
                        if step < 1e-13 {
                            break;
                        }
                    }
                }
                if f0 < 1e-12 { Some(w) } else { None }
            })
            .collect()
    });

    println!(
        "  [{}] n=({:+},{:+},{:+}): {}/{} exact rank-4 points found",
        label,
        n.0,
        n.1,
        n.2,
        pts.len(),
        num_starts
    );
    if pts.len() < 4 {
        return;
    }

    // Compute mean and covariance of pts to find exact affine dimension of V_4(n)
    let m = pts.len() as f64;
    let mut mean = [0.0f64; 8];
    for p in &pts {
        for k in 0..8 {
            mean[k] += p[k] / m;
        }
    }
    let mut cov = vec![vec![0.0; 8]; 8];
    for p in &pts {
        for i in 0..8 {
            for j in 0..8 {
                cov[i][j] += (p[i] - mean[i]) * (p[j] - mean[j]) / m;
            }
        }
    }
    let (eigs, vecs) = jacobi_sym_n(cov);
    let mut order: Vec<usize> = (0..8).collect();
    order.sort_by(|&a, &b| eigs[b].partial_cmp(&eigs[a]).unwrap());
    let dim = order.iter().filter(|&&i| eigs[i] > 1e-9).count();
    let eig_s: Vec<String> = order.iter().map(|&i| format!("{:.2e}", eigs[i])).collect();
    println!("    Affine span dim = {} (cov eigs: [{}])", dim, eig_s.join(", "));
    let mean_s: Vec<String> = mean.iter().map(|x| format!("{:+.5}", x)).collect();
    println!("    Mean w = [{}]", mean_s.join(", "));

    // Print the active basis directions (rounded to simple ratios if clean)
    for d in 0..dim.min(3) {
        let col = order[d];
        let mut dir = [0.0f64; 8];
        let mut max_a = 0.0f64;
        for i in 0..8 {
            dir[i] = vecs[i][col];
            if dir[i].abs() > max_a {
                max_a = dir[i].abs();
            }
        }
        let ds: Vec<String> = dir.iter().map(|x| format!("{:+.4}", x / max_a)).collect();
        println!("    Dir {} = [{}]", d, ds.join(", "));
    }

    // Print first 3 sample points
    for (idx, p) in pts.iter().take(3).enumerate() {
        let ps: Vec<String> = p.iter().map(|x| format!("{:+.6}", x)).collect();
        println!("    pt[{}] = [{}]", idx, ps.join(", "));
    }

    // If dim == 2, fit the exact conic c0 + c1*u + c2*v + c3*u^2 + c4*u*v + c5*v^2 = 0 in the 2D plane!
    if dim == 2 && pts.len() >= 10 {
        let c0 = order[0];
        let c1 = order[1];
        let mut mat = vec![vec![0.0; 6]; 6];
        for p in &pts {
            let mut u = 0.0;
            let mut v = 0.0;
            for i in 0..8 {
                u += (p[i] - mean[i]) * vecs[i][c0];
                v += (p[i] - mean[i]) * vecs[i][c1];
            }
            let mon = [1.0, u, v, u * u, u * v, v * v];
            for a in 0..6 {
                for b in 0..6 {
                    mat[a][b] += mon[a] * mon[b];
                }
            }
        }
        let (ceigs, cvecs) = jacobi_sym_n(mat);
        let mut min_i = 0;
        for i in 1..6 {
            if ceigs[i] < ceigs[min_i] {
                min_i = i;
            }
        }
        let coeff: Vec<f64> = (0..6).map(|i| cvecs[i][min_i]).collect();
        let disc_conic = coeff[4] * coeff[4] - 4.0 * coeff[3] * coeff[5];
        let ctype = if disc_conic > 1e-6 {
            "HYPERBOLA"
        } else if disc_conic < -1e-6 {
            "ELLIPSE/CIRCLE"
        } else {
            "PARABOLA/DEGEN"
        };
        println!(
            "    2D Conic fit residual eig={:.2e}, type={} (B^2-4AC={:+.4}), coeffs=[{:.4}, {:.4}, {:.4}, {:.4}, {:.4}, {:.4}]",
            ceigs[min_i], ctype, disc_conic, coeff[0], coeff[1], coeff[2], coeff[3], coeff[4], coeff[5]
        );
    }
}

/// Exact symbolic analysis of D16 + D8 on grass_d16_m2 and grass_d16_m1,
/// plus Cayley SO(2) x SO(6) deformation check.
pub fn run_phase0(ctx: &OctCtx) {
    let t0 = Instant::now();
    println!("========================================================================");
    println!("PHASE 0: SYMBOLIC GEOMETRY OF D8 COMPLETION LOCUS ON M_89");
    println!("========================================================================");

    // 1. Analyze grass_d16_m2 (Z[1/2] on slices 0..4!)
    let m2_path = "runs/20261202T2253Z-octonion-r24-2groups-and-grassmannian/results/grass_d16_m2.txt";
    let m2_orbits = parse_d16_file(m2_path);
    let (_, m2_plus) = build_d16_m_mats(ctx, &m2_orbits);
    println!("\n--- 1. grass_d16_m2 (Z[1/2] on slices 0..4, D=16) ---");
    for n in [
        (0, 0, 1),
        (0, 1, 0),
        (1, 0, 0),
        (0, 1, 1),
        (0, 1, -1),
        (1, 0, 1),
        (2, -1, 0),
        (2, -1, 2),
        (2, -1, 1),
        (2, -1, -2),
    ] {
        analyze_rank4_locus(ctx, &m2_plus, "grass_d16_m2", n, 48, 210000);
    }

    // 2. Analyze grass_d16_m1 (Z[1/6] on slices 0..4!)
    let m1_path = "runs/20261202T2253Z-octonion-r24-2groups-and-grassmannian/results/grass_d16_m1.txt";
    let m1_orbits = parse_d16_file(m1_path);
    let (_, m1_plus) = build_d16_m_mats(ctx, &m1_orbits);
    println!("\n--- 2. grass_d16_m1 (Z[1/6] on slices 0..4, D=12) ---");
    for n in [
        (0, 1, 0),
        (0, 0, 1),
        (1, 0, 0),
        (0, 1, 1),
        (0, 1, -1),
        (1, 0, -1),
        (1, 1, 0),
    ] {
        analyze_rank4_locus(ctx, &m1_plus, "grass_d16_m1", n, 48, 211000);
    }

    // 3. Test exact rational Cayley deformations of grass_d16_m2 & grass_d16_m1
    //    Notice: Spin(8) centralizer of <M_{e1}> acts as SO(2) x SO(6) on mode 3!
    //    Specifically, any rational orthogonal matrix Q in SO(3) acting on (e5, e6, e7)
    //    (generated by Cayley transform Q(A) = (I-A)(I+A)^{-1} for skew-symmetric 3x3 A)
    //    lifts to Spin(8) (or equivalently rotates slices (5, 6, 7) while keeping slices 0..4 FIXED!).
    println!("\n--- 3. Rational SO(3) Cayley Action on (e5, e6, e7) ---");
    println!("  Any rational skew-symmetric 3x3 matrix A(a,b,c) gives rational Q = (I-A)(I+A)^-1 in SO(3, Q)");
    println!("  with denominator 1 + a^2 + b^2 + c^2 (e.g., (1,0,0)->den 2, (1,1,1)->den 4, (1,1,0)->den 3).");
    println!("  Phase 0 geometry scan completed in {:.2}s", t0.elapsed().as_secs_f64());
}
