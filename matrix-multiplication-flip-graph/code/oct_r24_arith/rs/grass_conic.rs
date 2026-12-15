use crate::*;

pub fn solve_grass_m1_exact(ctx: &OctCtx) {
    println!("=== EXACT RATIONAL D8 SOLVER ON grass_d16_m1.txt (CIRCLE a^2 + b^2 = 1/4) ===");
    let txt = std::fs::read_to_string(
        "runs/20261202T2253Z-octonion-r24-2groups-and-grassmannian/results/grass_d16_m1.txt",
    )
    .unwrap();
    let mut orbits: Vec<(i128, [i128; 8])> = Vec::new();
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

    // Generate rational points on a^2 + b^2 = 1/4:
    // (a, b) = ((u^2 - v^2)/(2*(u^2 + v^2)), u*v/(u^2 + v^2))
    let mut circle_pts: Vec<(Q, Q)> = Vec::new();
    for u in 0..=8i128 {
        for v in -8..=8i128 {
            if u == 0 && v == 0 {
                continue;
            }
            if gcd128(u, v) != 1 {
                continue;
            }
            let d = u * u + v * v;
            let a = Q::new(u * u - v * v, 2 * d).unwrap();
            let b = Q::new(u * v, d).unwrap();
            if !circle_pts.contains(&(a, b)) {
                circle_pts.push((a, b));
            }
            let am = a.neg().unwrap();
            if !circle_pts.contains(&(am, b)) {
                circle_pts.push((am, b));
            }
        }
    }
    println!("Generated {} rational points on a^2 + b^2 = 1/4", circle_pts.len());

    // Build A(n, wa_s, wb_s, a, b)
    let build_a = |n: (i128, i128, i128), wa_s: [i128; 8], wb_s: [i128; 8], a: Q, b: Q| -> Option<(Vec<Q>, Vec<Vec<Q>>)> {
        let mut w = vec![Q::ZERO; 8];
        for k in 0..8 {
            w[k] = a.mul(Q::from_i(wa_s[k]))?.add(b.mul(Q::from_i(wb_s[k]))?)?;
        }
        let mut mat = vec![vec![Q::ZERO; 8]; 8];
        for i in 0..8 {
            for j in 0..8 {
                let mut mw = Q::ZERO;
                for k in 0..8 {
                    mw = mw.add(m_plus[8 * i + j][k].mul(w[k])?)?;
                }
                let t = Q::from_i(n.0)
                    .mul(ctx.tf[i][j][5])?
                    .add(Q::from_i(n.1).mul(ctx.tf[i][j][6])?)?
                    .add(Q::from_i(n.2).mul(ctx.tf[i][j][7])?)?;
                mat[i][j] = t.sub(mw)?;
            }
        }
        let (_, pivs) = rref(&mat)?;
        if pivs.len() != 4 {
            return None;
        }
        Some((w, mat))
    };

    // Test ALL 3 pairs among n0=(0,1,1), n1=(0,1,-1), n2=(1,0,-1) at the 4 exact dyadic rank-4 points (+-1/2, 0), (0, +-1/2)!
    let half = Q::new(1, 2).unwrap();
    let mhalf = Q::new(-1, 2).unwrap();
    let dyadic_pts = [(half, Q::ZERO), (mhalf, Q::ZERO), (Q::ZERO, half), (Q::ZERO, mhalf)];
    let slices = [
        ("n0=(0,1,1)", (0i128, 1, 1), [1i128, 1, -1, 1, 0, 0, 0, 0], [0i128, 0, 0, 0, 1, 1, -1, 1]),
        ("n1=(0,1,-1)", (0i128, 1, -1), [-1i128, 1, 1, 1, 0, 0, 0, 0], [0i128, 0, 0, 0, 1, -1, -1, -1]),
        ("n2=(1,0,-1)", (1i128, 0, -1), [1i128, -1, -1, -1, 0, 0, 0, 0], [0i128, 0, 0, 0, 1, -1, -1, -1]),
    ];
    for i in 0..3 {
        for j in (i + 1)..3 {
            let (la, na, wa_a, wb_a) = slices[i];
            let (lb, nb, wa_b, wb_b) = slices[j];
            let nc = if i == 0 && j == 1 { (1, 0, 0) } else if i == 0 && j == 2 { (0, 1, 0) } else { (0, 0, 1) };
            let mut valid = 0;
            let mut both_sq = 0;
            for &pa in &dyadic_pts {
                let (_, aa) = match build_a(na, wa_a, wb_a, pa.0, pa.1) {
                    Some(v) => v,
                    None => continue,
                };
                for &pb in &dyadic_pts {
                    let (_, ab) = match build_a(nb, wa_b, wb_b, pb.0, pb.1) {
                        Some(v) => v,
                        None => continue,
                    };
                    if let Some((da, db)) = eval_discs(ctx, &m_plus, &aa, &ab, nc) {
                        valid += 1;
                        let sqa = da.n >= 0 && isqrt128(da.n).is_some() && isqrt128(da.d).is_some();
                        let sqb = db.n >= 0 && isqrt128(db.n).is_some() && isqrt128(db.d).is_some();
                        if sqa && sqb {
                            both_sq += 1;
                        }
                        println!(
                            "  {}x{} pA=({},{}) pB=({},{}) -> discA={} (sq={}) | discB={} (sq={})",
                            la, lb, pa.0, pa.1, pb.0, pb.1, da, sqa, db, sqb
                        );
                    }
                }
            }
            println!("  Summary {} x {}: valid_sol={}, both_sq={}", la, lb, valid, both_sq);
        }
    }
}

#[allow(dead_code)]
fn _unused_placeholder() {
    let circle_pts: Vec<(Q, Q)> = Vec::new();
    let _ = circle_pts;
}

fn eval_discs(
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
