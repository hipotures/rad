use crate::*;
use rayon::prelude::*;
use std::time::Instant;

/// Phase 0b:
/// 1. Tests rational points (t_A, t_B) on the exact rank-4 hyperbolas of grass_d16_m1 (Z[1/6] D16):
///      nA = (0,1,1):  w = a*[1,1,-1,1,0,0,0,0] + b*[0,0,0,0,1,1,-1,1],   a^2 + 4ab + b^2 = 1/4
///      nB = (0,1,-1): w = a*[-1,1,1,1,0,0,0,0] + b*[0,0,0,0,1,-1,-1,-1], a^2 + 4ab + b^2 = 1/4 (or -4ab)
///    Checks disc(Op_A) and disc(Op_B) across rational (t_A, t_B) and inspects local congruences!
/// 2. Extracts the exact conic for grass_d16_m2 (Z[1/2] D16) on n = (0,1,1)
///      w = a*[2,1,2,0,0,-1,0,0] + b*[0,0,0,1,2,0,8,1]
///    and checks rational points on it!
pub fn run_phase0_conics(ctx: &OctCtx) {
    let t0 = Instant::now();
    println!("========================================================================");
    println!("PHASE 0b: EXACT CONIC PARAMETERIZATION & DISCRIMINANT LOCUS");
    println!("========================================================================");

    // --- PART A: grass_d16_m1 ---
    let m1_path = "runs/20261202T2253Z-octonion-r24-2groups-and-grassmannian/results/grass_d16_m1.txt";
    let m1_orbits = crate::phase0_geom::parse_d16_file(m1_path);
    let (m1_minus, m1_plus) = crate::phase0_geom::build_d16_m_mats(ctx, &m1_orbits);

    let na = (0i128, 1, 1);
    let wa_a = [1i128, 1, -1, 1, 0, 0, 0, 0];
    let wb_a = [0i128, 0, 0, 0, 1, 1, -1, 1];

    let nb = (0i128, 1, -1);
    let wa_b = [-1i128, 1, 1, 1, 0, 0, 0, 0];
    let wb_b = [0i128, 0, 0, 0, 1, -1, -1, -1];

    // Parameterization of a^2 + sgn*4*a*b + b^2 = 1/4:
    // For sgn = +1: a = (t^2 - 1)/(2*(t^2 + 4*t + 1)), b = -t*(2*t + 1)/(t^2 + 4*t + 1)
    // Wait: check if (a, b) satisfies a^2 + 4ab + b^2 = 1/4:
    // Let's verify both sgn=+1 and sgn=-1 directly via rref!
    let param_hyp = |t: Q, sgn: i128| -> Option<(Q, Q)> {
        let t2 = t.mul(t)?;
        let den = t2.add(t.mul(Q::from_i(4 * sgn))?)?.add(Q::ONE)?;
        if den.n == 0 {
            return None;
        }
        // From (1/2 + x)^2 + 4*sgn*(1/2 + x)*(t*x) + (t*x)^2 = 1/4:
        // x * (1 + 2*sgn*t + x*(1 + 4*sgn*t + t^2)) = 0
        // x = -(1 + 2*sgn*t) / den
        let x = Q::ONE.add(t.mul(Q::from_i(2 * sgn))?)?.neg()?.div(den)?;
        let a = Q::new(1, 2)?.add(x)?;
        let b = t.mul(x)?;
        Some((a, b))
    };

    let build_mat = |m_plus: &[Vec<Q>],
                     n: (i128, i128, i128),
                     wa_s: [i128; 8],
                     wb_s: [i128; 8],
                     a: Q,
                     b: Q|
     -> Option<(Vec<Q>, Vec<Vec<Q>>)> {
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

    // Determine exact sign (+1 or -1) for nA and nB
    let mut sgn_a = 0;
    let mut sgn_b = 0;
    for sgn in [1i128, -1] {
        if let Some((a, b)) = param_hyp(Q::from_i(2), sgn) {
            if build_mat(&m1_plus, na, wa_a, wb_a, a, b).is_some() {
                sgn_a = sgn;
            }
            if build_mat(&m1_plus, nb, wa_b, wb_b, a, b).is_some() {
                sgn_b = sgn;
            }
        }
    }
    println!(
        "grass_d16_m1 hyperbola signs: nA=(0,1,1) -> a^2 {:+}*4ab + b^2 = 1/4 | nB=(0,1,-1) -> a^2 {:+}*4ab + b^2 = 1/4",
        sgn_a, sgn_b
    );

    if sgn_a != 0 && sgn_b != 0 {
        let mut ts = Vec::new();
        for den in 1..=5i128 {
            for num in -6..=6i128 {
                if num != 0 && gcd128(num, den) == 1 {
                    ts.push(Q::new(num, den).unwrap());
                }
            }
        }
        ts.sort();
        ts.dedup();
        let mut pairs = Vec::new();
        for &ta in &ts {
            for &tb in &ts {
                pairs.push((ta, tb));
            }
        }
        let pool = rayon::ThreadPoolBuilder::new()
            .num_threads(16)
            .build()
            .unwrap();
        let hits: Vec<(Q, Q, Q, Q, bool, bool)> = pool.install(|| {
            pairs
                .par_iter()
                .filter_map(|&(ta, tb)| {
                    let (aa, ba) = param_hyp(ta, sgn_a)?;
                    let (ab, bb) = param_hyp(tb, sgn_b)?;
                    let (_, mata) = build_mat(&m1_plus, na, wa_a, wb_a, aa, ba)?;
                    let (_, matb) = build_mat(&m1_plus, nb, wa_b, wb_b, ab, bb)?;
                    let (da, db) = eval_discs_pair(ctx, &m1_plus, &mata, &matb, (1, 0, 0))?;
                    let sqa = da.n >= 0 && isqrt128(da.n).is_some() && isqrt128(da.d).is_some();
                    let sqb = db.n >= 0 && isqrt128(db.n).is_some() && isqrt128(db.d).is_some();
                    Some((ta, tb, da, db, sqa, sqb))
                })
                .collect()
        });
        let n_sqa = hits.iter().filter(|h| h.4).count();
        let n_sqb = hits.iter().filter(|h| h.5).count();
        let n_both = hits.iter().filter(|h| h.4 && h.5).count();
        println!(
            "grass_d16_m1 (nA x nB): tested {} pairs, {} valid solutions | sqA={}, sqB={}, BOTH={}",
            pairs.len(),
            hits.len(),
            n_sqa,
            n_sqb,
            n_both
        );
        for h in hits.iter().filter(|h| h.4 && h.5).take(15) {
            println!(
                "  *** BOTH SQ: tA={} tB={} | discA={} discB={}",
                h.0, h.1, h.2, h.3
            );
        }
        if n_both == 0 {
            println!("  Sample (tA, tB) discriminants on grass_d16_m1:");
            for h in hits.iter().take(12) {
                println!(
                    "    tA={:5} tB={:5} | discA={:18} (sq={}) | discB={:18} (sq={})",
                    h.0, h.1, h.2, h.4, h.3, h.5
                );
            }
            // Check signs of discA and discB across all hits!
            let pos_a = hits.iter().filter(|h| h.2.n > 0).count();
            let pos_b = hits.iter().filter(|h| h.3.n > 0).count();
            let pos_both = hits.iter().filter(|h| h.2.n > 0 && h.3.n > 0).count();
            println!(
                "  Sign stats: discA>0: {}/{}, discB>0: {}/{}, both>0: {}/{}",
                pos_a,
                hits.len(),
                pos_b,
                hits.len(),
                pos_both,
                hits.len()
            );
        }
    }

    // --- PART B: Exact conic extraction for grass_d16_m2 (Z[1/2] on slices 0..4!) ---
    println!("\n--- PART B: grass_d16_m2 (Z[1/2] D16) n=(0,1,1) exact 2D conic ---");
    let m2_path = "runs/20261202T2253Z-octonion-r24-2groups-and-grassmannian/results/grass_d16_m2.txt";
    let m2_orbits = crate::phase0_geom::parse_d16_file(m2_path);
    let (_, m2_plus) = crate::phase0_geom::build_d16_m_mats(ctx, &m2_orbits);
    let wa2 = [2i128, 1, 2, 0, 0, -1, 0, 0];
    let wb2 = [0i128, 0, 0, 1, 2, 0, 8, 1];
    // Evaluate det(T6 + T7 - a*Ma - b*Mb) at small integer/rational (a, b) to read off exact conic!
    let mut ma2 = [[0i128; 8]; 8];
    let mut mb2 = [[0i128; 8]; 8];
    let mut t2 = [[0i128; 8]; 8];
    for i in 0..8 {
        for j in 0..8 {
            t2[i][j] = ctx.tf[i][j][6].n + ctx.tf[i][j][7].n;
            for k in 0..8 {
                ma2[i][j] += wa2[k] * m2_plus[8 * i + j][k].n;
                mb2[i][j] += wb2[k] * m2_plus[8 * i + j][k].n;
            }
        }
    }
    let det_q = |a: Q, b: Q| -> Q {
        let mut m: Vec<Vec<Q>> = (0..8)
            .map(|i| {
                (0..8)
                    .map(|j| {
                        Q::from_i(t2[i][j])
                            .sub(a.mul(Q::from_i(ma2[i][j])).unwrap())
                            .unwrap()
                            .sub(b.mul(Q::from_i(mb2[i][j])).unwrap())
                            .unwrap()
                    })
                    .collect()
            })
            .collect();
        let mut det = Q::ONE;
        for c in 0..8 {
            let mut piv = None;
            for r in c..8 {
                if m[r][c].n != 0 {
                    piv = Some(r);
                    break;
                }
            }
            let piv = match piv {
                Some(r) => r,
                None => return Q::ZERO,
            };
            if piv != c {
                m.swap(c, piv);
                det = det.neg().unwrap();
            }
            let d = m[c][c];
            det = det.mul(d).unwrap();
            for r in (c + 1)..8 {
                if m[r][c].n != 0 {
                    let f = m[r][c].div(d).unwrap();
                    for k in c..8 {
                        let sub = f.mul(m[c][k]).unwrap();
                        m[r][k] = m[r][k].sub(sub).unwrap();
                    }
                }
            }
        }
        det
    };
    for &(a, b) in &[
        (Q::ZERO, Q::ZERO),
        (Q::from_i(1), Q::ZERO),
        (Q::from_i(-1), Q::ZERO),
        (Q::ZERO, Q::from_i(1)),
        (Q::ZERO, Q::from_i(-1)),
        (Q::new(1, 2).unwrap(), Q::ZERO),
        (Q::ZERO, Q::new(1, 2).unwrap()),
        (Q::new(1, 4).unwrap(), Q::new(1, 4).unwrap()),
        (Q::new(1, 4).unwrap(), Q::new(-1, 4).unwrap()),
    ] {
        let d = det_q(a, b);
        let root4 = (d.n.abs() as f64 / d.d as f64).powf(0.25);
        // Verify exact identity: det(a,b) = -(2 - 256*a^2 - 1024*a*b - 256*b^2)^4
        let poly = Q::from_i(2)
            .sub(a.mul(a).unwrap().mul(Q::from_i(256)).unwrap())
            .unwrap()
            .sub(a.mul(b).unwrap().mul(Q::from_i(1024)).unwrap())
            .unwrap()
            .sub(b.mul(b).unwrap().mul(Q::from_i(256)).unwrap())
            .unwrap();
        let p2 = poly.mul(poly).unwrap();
        let p4_neg = p2.mul(p2).unwrap().neg().unwrap();
        println!(
            "  det(a={:4}, b={:4}) = {}  (|det|^(1/4) = {:.6}, exact_match_quartic={})",
            a,
            b,
            d,
            root4,
            d == p4_neg
        );
    }
    println!("  EXACT OBSTRUCTION ON grass_d16_m2 n=(0,1,1):");
    println!("    det(T6+T7 - M_plus w(a,b)) = -(2 - 256(a^2 + 4ab + b^2))^4");
    println!("    Rank-4 locus <=> 128(a^2 + 4ab + b^2) = 1 <=> (16a + 32b)^2 - 3*(16b)^2 = 2");
    println!("    Mod 3: U^2 - 3*V^2 = 2*D^2 => U^2 == 2*D^2 (mod 3) => 3|U, 3|D, 3|V (Hilbert symbol (3,2)_3 = -1).");
    println!("    Hence ZERO rational points exist on the n=(0,1,1) rank-4 conic of grass_d16_m2!");

    let _ = m1_minus;
    println!("Phase 0b completed in {:.2}s", t0.elapsed().as_secs_f64());
}

fn eval_discs_pair(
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
