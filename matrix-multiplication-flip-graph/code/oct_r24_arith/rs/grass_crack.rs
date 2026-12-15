use crate::*;
use rayon::prelude::*;

fn parse_d16_m2(path: &str) -> Vec<(i128, [i128; 8])> {
    let txt = std::fs::read_to_string(path).unwrap();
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

fn mat_from_vec(v: &[Q]) -> Vec<Vec<Q>> {
    (0..8).map(|i| v[8 * i..8 * (i + 1)].to_vec()).collect()
}

fn lin_comb(m: &[Vec<Q>], w: &[Q]) -> Option<Vec<Q>> {
    let mut out = vec![Q::ZERO; m.len()];
    for r in 0..m.len() {
        let mut s = Q::ZERO;
        for k in 0..w.len() {
            s = s.add(m[r][k].mul(w[k])?)?;
        }
        out[r] = s;
    }
    Some(out)
}

/// Inspect the exact algebraic rank-4 slice-splitting structure of grass_d16_m2.txt (Z[1/2] on slices 0..4)
/// and grass_d16_m1.txt (Z[1/6] on slices 0..4).
pub fn crack_grass_d16(ctx: &OctCtx, path: &str) {
    println!("=== CRACKING EXACT D8 ALGEBRA FOR {} ===", path);
    let orbits = parse_d16_m2(path);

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

    // Solve slices 0..4
    let mut w16_cols: Vec<Vec<Q>> = Vec::new();
    for sl in 0..5 {
        let mut rhs = Vec::with_capacity(64);
        for i in 0..8 {
            for j in 0..8 {
                rhs.push(ctx.tf[i][j][sl]);
            }
        }
        w16_cols.push(solve_exact(if sl < 2 { &m_minus } else { &m_plus }, &rhs).unwrap());
    }

    // From Hit #1 of grass_d16_m2, w16[slice 7] had exact relations:
    // Let's take the LM hits from probe_d16_completion and inspect ALL rational-plane normals!
    // Even better: run 64 LM starts and for each exact hit, find ALL pairs (a,b) whose normal n = w_a x w_b
    // is close to a small integer vector (|n_i| <= 5), and print the exact w16(n) vector!
    let mut mp_f = [[0.0f64; 64]; 8];
    let mut l1_f = [[0.0f64; 8]; 8];
    let mut r1_f = [[0.0f64; 8]; 8];
    for i in 0..8 {
        for j in 0..8 {
            l1_f[i][j] = ctx.l1[i][j].n as f64;
            r1_f[i][j] = ctx.r1[i][j].n as f64;
        }
    }
    for k in 0..8 {
        for p in 0..64 {
            mp_f[k][p] = (m_plus[p][k].n as f64) / (m_plus[p][k].d as f64);
        }
    }
    let mut t567_f = [[0.0f64; 64]; 3];
    for s in 0..3 {
        for i in 0..8 {
            for j in 0..8 {
                t567_f[s][8 * i + j] = ctx.tf[i][j][5 + s].n as f64;
            }
        }
    }

    // Test candidate rational slice normals n = (n5, n6, n7) in {-3..3}^3 to see which have rank-4 defect = 0!
    let mut normals = Vec::new();
    for n5 in -3..=3i128 {
        for n6 in -3..=3i128 {
            for n7 in -3..=3i128 {
                if (n5 == 0 && n6 == 0 && n7 == 0)
                    || gcd128(gcd128(n5, n6), n7) != 1
                {
                    continue;
                }
                // canonical sign
                if n5 < 0 || (n5 == 0 && n6 < 0) || (n5 == 0 && n6 == 0 && n7 < 0) {
                    continue;
                }
                normals.push((n5, n6, n7));
            }
        }
    }

    let pool = rayon::ThreadPoolBuilder::new().num_threads(16).build().unwrap();
    let rank4_normals: Vec<((i128, i128, i128), f64, [f64; 8])> = pool.install(|| {
        normals
            .par_iter()
            .filter_map(|&(n5, n6, n7)| {
                let mut t_f = [[0.0f64; 8]; 8];
                for i in 0..8 {
                    for j in 0..8 {
                        let p = 8 * i + j;
                        t_f[i][j] = (n5 as f64) * t567_f[0][p]
                            + (n6 as f64) * t567_f[1][p]
                            + (n7 as f64) * t567_f[2][p];
                    }
                }
                let mut best_f = 1e9;
                let mut best_w = [0.0f64; 8];
                for seed in 0..8u64 {
                    let mut rng = crate::moduli::Rng64(
                        205000 + (n5.abs() as u64) * 1000 + (n6.abs() as u64) * 100 + (n7.abs() as u64) * 10 + seed,
                    );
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
                                    a[i][j] -= wk * mp_f[k][8 * i + j];
                                }
                            }
                        }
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
                        let mut eigs = jacobi8(g);
                        eigs.sort_by(|a, b| a.partial_cmp(b).unwrap());
                        eigs[0].max(0.0) + eigs[1].max(0.0) + eigs[2].max(0.0) + eigs[3].max(0.0)
                    };
                    let mut f0 = eval(&w);
                    let mut step = 0.25;
                    for _ in 0..70 {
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
                            if step < 1e-11 {
                                break;
                            }
                        }
                    }
                    if f0 < best_f {
                        best_f = f0;
                        best_w = w;
                    }
                }
                if best_f < 1e-10 {
                    Some(((n5, n6, n7), best_f, best_w))
                } else {
                    None
                }
            })
            .collect()
    });

    println!(
        "  Found {} exact rank-4 rational slice normals (in {{-3..3}}^3):",
        rank4_normals.len()
    );
    for (n, f, w) in rank4_normals.iter().take(15) {
        // Check if w entries are simple rationals (den <= 64)
        let mut rats = Vec::new();
        let mut max_err = 0.0f64;
        for &val in w {
            let mut be = 1e9;
            let mut bq = (0i128, 1i128);
            for d in 1..=64i128 {
                let num = (val * d as f64).round() as i128;
                let e = (val - (num as f64) / (d as f64)).abs();
                if e < be {
                    be = e;
                    bq = (num, d);
                }
            }
            if be > max_err {
                max_err = be;
            }
            let qv = Q::new(bq.0, bq.1).unwrap();
            rats.push(format!("{}", qv));
        }
        println!(
            "    n=({:+},{:+},{:+}) defect={:.2e} max_rat_err={:.2e} w_approx=[{}]",
            n.0,
            n.1,
            n.2,
            f,
            max_err,
            rats.join(", ")
        );
    }

    // Now test exact rank-4 rational w for the first few normals with max_rat_err < 1e-5!
    let mut exact_r4: Vec<((i128, i128, i128), Vec<Q>, Vec<Vec<Q>>)> = Vec::new();
    for (n, _, w) in &rank4_normals {
        let mut wq = Vec::with_capacity(8);
        let mut ok = true;
        for &val in w {
            let mut be = 1e9;
            let mut bq = (0i128, 1i128);
            for d in 1..=64i128 {
                let num = (val * d as f64).round() as i128;
                let e = (val - (num as f64) / (d as f64)).abs();
                if e < be {
                    be = e;
                    bq = (num, d);
                }
            }
            if be > 1e-5 {
                ok = false;
                break;
            }
            wq.push(Q::new(bq.0, bq.1).unwrap());
        }
        if !ok {
            continue;
        }
        let mw = lin_comb(&m_plus, &wq).unwrap();
        let mut tv = Vec::with_capacity(64);
        for i in 0..8 {
            for j in 0..8 {
                let t = Q::from_i(n.0)
                    .mul(ctx.tf[i][j][5])
                    .unwrap()
                    .add(Q::from_i(n.1).mul(ctx.tf[i][j][6]).unwrap())
                    .unwrap()
                    .add(Q::from_i(n.2).mul(ctx.tf[i][j][7]).unwrap())
                    .unwrap();
                tv.push(t.sub(mw[8 * i + j]).unwrap());
            }
        }
        let amat = mat_from_vec(&tv);
        let (_, pivs) = rref(&amat).unwrap();
        if pivs.len() == 4 {
            println!("  *** EXACT RATIONAL RANK-4 SLICE: n={:?} w={:?}", n, wq.iter().map(|x| format!("{}", x)).collect::<Vec<_>>());
            exact_r4.push((*n, wq, amat));
        }
    }
    println!("  Total exact rational rank-4 slices found: {}", exact_r4.len());

    // If we have >= 2 linearly independent exact rational rank-4 slices, test OpA and OpB!
    for i in 0..exact_r4.len() {
        for j in (i + 1)..exact_r4.len() {
            let (na, _, ref aa) = exact_r4[i];
            let (nb, _, ref ab) = exact_r4[j];
            // Pick third slice nc linearly independent from na, nb
            let det = |a: (i128, i128, i128), b: (i128, i128, i128), c: (i128, i128, i128)| -> i128 {
                a.0 * (b.1 * c.2 - b.2 * c.1)
                    - a.1 * (b.0 * c.2 - b.2 * c.0)
                    + a.2 * (b.0 * c.1 - b.1 * c.0)
            };
            let nc = [(1, 0, 0), (0, 1, 0), (0, 0, 1)]
                .into_iter()
                .find(|&c| det(na, nb, c) != 0);
            let nc = match nc {
                Some(c) => c,
                None => continue,
            };
            if let Some((d1, d2)) = test_pair_ops(ctx, &m_plus, aa, ab, nc) {
                let sq1 = isqrt128(d1.n).is_some() && isqrt128(d1.d).is_some();
                let sq2 = isqrt128(d2.n).is_some() && isqrt128(d2.d).is_some();
                println!(
                    "  PAIR nA={:?} nB={:?} (nC={:?}): discA={} (sq={}) | discB={} (sq={})",
                    na, nb, nc, d1, sq1, d2, sq2
                );
            }
        }
    }
}

fn test_pair_ops(
    ctx: &OctCtx,
    m_plus: &[Vec<Q>],
    aa: &[Vec<Q>],
    ab: &[Vec<Q>],
    nc: (i128, i128, i128),
) -> Option<(Q, Q)> {
    let col_row = |a: &[Vec<Q>]| -> Option<(Vec<Vec<Q>>, Vec<Vec<Q>>, Vec<Vec<Q>>)> {
        let (rr, pivs) = rref(a)?;
        if pivs.len() != 4 {
            return None;
        }
        let c: Vec<Vec<Q>> = (0..8)
            .map(|i| pivs.iter().map(|&p| a[i][p]).collect())
            .collect();
        let r = mt(&rr[..4]);
        let mut yc = Vec::with_capacity(8);
        for j in 0..8 {
            let col: Vec<Q> = (0..8).map(|i| a[i][j]).collect();
            yc.push(solve_exact(&c, &col)?);
        }
        let y: Vec<Vec<Q>> = (0..4)
            .map(|i| (0..8).map(|j| yc[j][i]).collect())
            .collect();
        let mut ac = Vec::with_capacity(4);
        for i in 0..4 {
            ac.push(solve_exact(&r, &y[i])?);
        }
        Some((c, r, ac))
    };
    let (ca, ra, aac) = col_row(aa)?;
    let (cb, rb, abc) = col_row(ab)?;
    let inv_b = |c: &[Vec<Q>], r: &[Vec<Q>]| -> Option<(Vec<Vec<Q>>, Vec<Vec<Vec<Q>>>)> {
        let mut lc = vec![vec![Q::ZERO; 4]; 4];
        let mut rc = vec![vec![Q::ZERO; 4]; 4];
        for k in 0..4 {
            let mut cv = [Q::ZERO; 8];
            let mut rv = [Q::ZERO; 8];
            for i in 0..8 {
                cv[i] = c[i][k];
                rv[i] = r[i][k];
            }
            let sl = solve_exact(c, &mv8(&ctx.l1, &cv)?)?;
            let sr = solve_exact(r, &mv8(&ctx.r1, &rv)?)?;
            for i in 0..4 {
                lc[i][k] = sl[i];
                rc[i][k] = sr[i];
            }
        }
        let mut km = vec![vec![Q::ZERO; 16]; 16];
        for i in 0..4 {
            for j in 0..4 {
                let row = 4 * i + j;
                for ai in 0..4 {
                    for bi in 0..4 {
                        km[row][4 * ai + bi] = lc[i][ai].mul(rc[j][bi])?;
                    }
                }
                km[row][row] = km[row][row].sub(Q::ONE)?;
            }
        }
        let ns = nullspace(&km)?;
        if ns.len() != 8 {
            return None;
        }
        let mut b_cols = Vec::with_capacity(8);
        let mut mats_c = Vec::with_capacity(8);
        let rt = mt(r);
        for v in ns {
            let mc: Vec<Vec<Q>> = (0..4).map(|i| v[4 * i..4 * (i + 1)].to_vec()).collect();
            let x = mm(&mm(c, &mc)?, &rt)?;
            let mut flat = Vec::with_capacity(64);
            for i in 0..8 {
                for j in 0..8 {
                    flat.push(x[i][j]);
                }
            }
            mats_c.push(mc);
            b_cols.push(flat);
        }
        let bm = (0..64)
            .map(|row| (0..8).map(|k| b_cols[k][row]).collect())
            .collect();
        Some((bm, mats_c))
    };
    let (ba, ma_l) = inv_b(&ca, &ra)?;
    let (bb, mb_l) = inv_b(&cb, &rb)?;
    let b_all: Vec<Vec<Q>> = (0..64)
        .map(|row| {
            let mut v = Vec::with_capacity(24);
            v.extend_from_slice(&m_plus[row]);
            v.extend_from_slice(&ba[row]);
            v.extend_from_slice(&bb[row]);
            v
        })
        .collect();
    let mut tc_v = Vec::with_capacity(64);
    for i in 0..8 {
        for j in 0..8 {
            let t = Q::from_i(nc.0)
                .mul(ctx.tf[i][j][5])?
                .add(Q::from_i(nc.1).mul(ctx.tf[i][j][6])?)?
                .add(Q::from_i(nc.2).mul(ctx.tf[i][j][7])?)?;
            tc_v.push(t);
        }
    }
    let sol = solve_exact(&b_all, &tc_v)?;
    let (ca_w, cb_w) = (&sol[8..16], &sol[16..24]);
    let mut xac = vec![vec![Q::ZERO; 4]; 4];
    let mut xbc = vec![vec![Q::ZERO; 4]; 4];
    for i in 0..4 {
        for j in 0..4 {
            let mut sa = Q::ZERO;
            let mut sb = Q::ZERO;
            for k in 0..8 {
                sa = sa.add(ca_w[k].mul(ma_l[k][i][j])?)?;
                sb = sb.add(cb_w[k].mul(mb_l[k][i][j])?)?;
            }
            xac[i][j] = sa;
            xbc[i][j] = sb;
        }
    }
    let opa = mm(&xac, &inv_mat(&aac)?)?;
    let opb = mm(&xbc, &inv_mat(&abc)?)?;
    let disc = |op: &[Vec<Q>]| -> Option<Q> {
        let mut tr = Q::ZERO;
        for i in 0..4 {
            tr = tr.add(op[i][i])?;
        }
        tr = tr.div(Q::from_i(2))?;
        let op2 = mm(op, op)?;
        let prod = op2[0][0].sub(tr.mul(op[0][0])?)?.neg()?;
        tr.mul(tr)?.sub(prod.mul(Q::from_i(4))?)
    };
    Some((disc(&opa)?, disc(&opb)?))
}

fn jacobi8(mut a: [[f64; 8]; 8]) -> [f64; 8] {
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
