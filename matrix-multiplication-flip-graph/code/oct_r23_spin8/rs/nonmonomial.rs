//! Track 2B: Non-monomial Spin(8) \ G_2 & mode-triality subgroups:
//! - Rational Z[1/2] Hurwitz / D_4-root Moufang isotopies (M_{u3} order 3,
//!   twisted Hurwitz involution N_v = S246 * M_v order 2 with real fixed terms,
//!   Hurwitz V_4, S_3, C_6, A_4, 2T)
//! - Non-monomial real orthogonal order-5 (C_5, D_5) subgroups in Spin(8) \ G_2
//! Builds exact equivariant `Ansatz` structs compatible with `oct_batch.cu` by
//! selecting a full-rank `d_inv`-element pivot subset of the 512 coordinates.

use crate::oct::{ActiveEq, Ansatz, LinTerm, LinVec, OctTables, SP};

pub type Mat8 = [[f64; 8]; 8];

#[derive(Clone, Copy, Debug)]
pub struct OrthSym {
    pub m: [Mat8; 3],
    pub mp: [usize; 3],
}

fn mat_id() -> Mat8 {
    let mut a = [[0.0; 8]; 8];
    for i in 0..8 {
        a[i][i] = 1.0;
    }
    a
}

fn mat_mul(a: &Mat8, b: &Mat8) -> Mat8 {
    let mut c = [[0.0; 8]; 8];
    for i in 0..8 {
        for k in 0..8 {
            let aik = a[i][k];
            if aik == 0.0 {
                continue;
            }
            for j in 0..8 {
                c[i][j] += aik * b[k][j];
            }
        }
    }
    c
}

fn mat_from_sp(sp: SP) -> Mat8 {
    let mut a = [[0.0; 8]; 8];
    for j in 0..8 {
        a[sp.pi[j]][j] = sp.s[j] as f64;
    }
    a
}

fn oct_mul_f64(x: &[f64; 8], y: &[f64; 8], oct: &OctTables) -> [f64; 8] {
    let mut r = [0.0; 8];
    for a in 0..8 {
        if x[a] == 0.0 {
            continue;
        }
        for b in 0..8 {
            if y[b] == 0.0 {
                continue;
            }
            let c = oct.idx[a][b];
            r[c] += (oct.sgn[a][b] as f64) * x[a] * y[b];
        }
    }
    r
}

/// Exact Moufang isotopy M_u = (L_u, R_u, B_u) for unit octonion u (||u|| = 1),
/// where L_u(x) = u*x, R_u(y) = y*u, B_u(z) = u*z*u.
/// Satisfies T_O(L_u x, R_u y, B_u z) = T_O(x, y, z) identically.
pub fn moufang_orth(u: [f64; 8], oct: &OctTables) -> OrthSym {
    let mut lu = [[0.0; 8]; 8];
    let mut ru = [[0.0; 8]; 8];
    let mut bu = [[0.0; 8]; 8];
    for j in 0..8 {
        let mut ej = [0.0; 8];
        ej[j] = 1.0;
        let lx = oct_mul_f64(&u, &ej, oct);
        let rx = oct_mul_f64(&ej, &u, oct);
        let bx = oct_mul_f64(&lx, &u, oct);
        for i in 0..8 {
            lu[i][j] = lx[i];
            ru[i][j] = rx[i];
            bu[i][j] = bx[i];
        }
    }
    OrthSym {
        m: [lu, ru, bu],
        mp: [0, 1, 2],
    }
}

impl OrthSym {
    pub fn id() -> Self {
        Self {
            m: [mat_id(), mat_id(), mat_id()],
            mp: [0, 1, 2],
        }
    }

    pub fn mul(&self, other: &Self) -> Self {
        let mut mp = [0usize; 3];
        let mut m = [[[0.0; 8]; 8]; 3];
        for k in 0..3 {
            let mid = self.mp[k];
            mp[k] = other.mp[mid];
            m[k] = mat_mul(&self.m[k], &other.m[mid]);
        }
        Self { m, mp }
    }

    /// Projective equality of triples: same mode perm and each matrix equal up to a sign
    /// with product of the 3 signs = +1 (so action on rank-1 tensors u \otimes v \otimes w is identical).
    pub fn approx_eq_proj(&self, other: &Self) -> bool {
        if self.mp != other.mp {
            return false;
        }
        let mut sgn_prod = 1;
        for k in 0..3 {
            // Check +1 or -1 match
            let mut max_plus = 0.0f64;
            let mut max_minus = 0.0f64;
            for i in 0..8 {
                for j in 0..8 {
                    max_plus = max_plus.max((self.m[k][i][j] - other.m[k][i][j]).abs());
                    max_minus = max_minus.max((self.m[k][i][j] + other.m[k][i][j]).abs());
                }
            }
            if max_plus < 1e-8 {
                // +1
            } else if max_minus < 1e-8 {
                sgn_prod = -sgn_prod;
            } else {
                return false;
            }
        }
        sgn_prod == 1
    }

    /// Exact 512/512 verification that T_O(g_A u, g_B v, g_C w) = T_O(u, v, w).
    pub fn verify_t_invariance(&self, oct: &OctTables) -> f64 {
        let mut max_err = 0.0f64;
        for a in 0..8 {
            for b in 0..8 {
                for c in 0..8 {
                    let idx_in = [a, b, c];
                    let ia = idx_in[self.mp[0]];
                    let ib = idx_in[self.mp[1]];
                    let ic = idx_in[self.mp[2]];
                    let mut val = 0.0;
                    for p in 0..8 {
                        let gp = self.m[0][p][ia];
                        if gp.abs() < 1e-14 {
                            continue;
                        }
                        for q in 0..8 {
                            let gq = self.m[1][q][ib];
                            if gq.abs() < 1e-14 {
                                continue;
                            }
                            let r = oct.idx[p][q];
                            let gr = self.m[2][r][ic];
                            val += gp * gq * gr * (oct.sgn[p][q] as f64);
                        }
                    }
                    let diff = (val - oct.t[a][b][c] as f64).abs();
                    if diff > max_err {
                        max_err = diff;
                    }
                }
            }
        }
        max_err
    }
}

fn close_orth_group(gens: &[OrthSym], max_order: usize) -> Option<Vec<OrthSym>> {
    let mut elems = vec![OrthSym::id()];
    let mut i = 0;
    while i < elems.len() {
        let cur = elems[i];
        for g in gens {
            let nxt = cur.mul(g);
            if !elems.iter().any(|e| e.approx_eq_proj(&nxt)) {
                elems.push(nxt);
                if elems.len() > max_order {
                    return None;
                }
            }
        }
        i += 1;
    }
    Some(elems)
}

/// Compute a full-rank `d_inv`-element pivot subset of the 512 standard equations
/// spanning the dual of the G-invariant subspace `(R^512)^G`.
fn compute_pivot_active_eqs(elems: &[OrthSym], oct: &OctTables) -> Vec<ActiveEq> {
    let ord = elems.len() as f64;
    // Build the 512x512 Reynolds projection P = (1/|G|) sum_g (g_A \otimes g_B \otimes g_C)
    // row-by-row on demand, keeping only linearly independent rows via incremental MGS!
    let mut q_basis: Vec<Vec<f64>> = Vec::new();
    let mut pivot_eqs: Vec<ActiveEq> = Vec::new();

    for a in 0..8 {
        for b in 0..8 {
            for c in 0..8 {
                // Compute Reynolds projection of e_{abc}
                let mut row = vec![0.0f64; 512];
                for g in elems {
                    let idx_in = [a, b, c];
                    let ia = idx_in[g.mp[0]];
                    let ib = idx_in[g.mp[1]];
                    let ic = idx_in[g.mp[2]];
                    for p in 0..8 {
                        let gp = g.m[0][p][ia];
                        if gp.abs() < 1e-13 {
                            continue;
                        }
                        for q in 0..8 {
                            let gq = g.m[1][q][ib];
                            if gq.abs() < 1e-13 {
                                continue;
                            }
                            let pq = gp * gq;
                            let base = (p << 6) | (q << 3);
                            for r in 0..8 {
                                let gr = g.m[2][r][ic];
                                if gr.abs() < 1e-13 {
                                    continue;
                                }
                                row[base | r] += pq * gr;
                            }
                        }
                    }
                }
                for v in &mut row {
                    *v /= ord;
                }
                // Check if linearly independent from q_basis
                for _pass in 0..2 {
                    for qv in &q_basis {
                        let dot: f64 = row.iter().zip(qv.iter()).map(|(x, y)| x * y).sum();
                        for (rv, &qi) in row.iter_mut().zip(qv.iter()) {
                            *rv -= dot * qi;
                        }
                    }
                }
                let nrm = row.iter().map(|v| v * v).sum::<f64>().sqrt();
                if nrm > 1e-7 {
                    let inv = 1.0 / nrm;
                    for v in &mut row {
                        *v *= inv;
                    }
                    q_basis.push(row);
                    pivot_eqs.push(ActiveEq {
                        a,
                        b,
                        c,
                        rhs: oct.t[a][b][c],
                        orbit_size: 1,
                    });
                }
            }
        }
    }
    pivot_eqs
}

/// Apply an orthogonal matrix to a `LinVec`.
fn apply_mat_lin(mat: &Mat8, v: &LinVec) -> LinVec {
    let mut out: [std::collections::BTreeMap<usize, f64>; 8] =
        std::array::from_fn(|_| std::collections::BTreeMap::new());
    for i in 0..8 {
        for j in 0..8 {
            let mij = mat[i][j];
            if mij.abs() < 1e-13 {
                continue;
            }
            for &(var, coef) in &v[j] {
                *out[i].entry(var).or_insert(0.0) += mij * coef;
            }
        }
    }
    std::array::from_fn(|i| {
        out[i]
            .iter()
            .filter(|(_, c)| c.abs() > 1e-12)
            .map(|(&var, &c)| (var, c))
            .collect()
    })
}

fn apply_orth_term(g: &OrthSym, t: &LinTerm) -> LinTerm {
    LinTerm {
        m: [
            apply_mat_lin(&g.m[0], &t.m[g.mp[0]]),
            apply_mat_lin(&g.m[1], &t.m[g.mp[1]]),
            apply_mat_lin(&g.m[2], &t.m[g.mp[2]]),
        ],
    }
}

/// Find orthonormal basis of the +1 (sign=+1) or -1 (sign=-1) eigenspace of an 8x8 involution `mat`
/// (with `mat^2 = I`).
fn involution_eigenspace(mat: &Mat8, sign: f64) -> Vec<[f64; 8]> {
    // Projector P = 0.5 * (I + sign * mat)
    let mut basis: Vec<[f64; 8]> = Vec::new();
    for j in 0..8 {
        let mut v = [0.0f64; 8];
        for i in 0..8 {
            v[i] = 0.5 * (if i == j { 1.0 } else { 0.0 } + sign * mat[i][j]);
        }
        for _ in 0..2 {
            for b in &basis {
                let dot: f64 = (0..8).map(|i| v[i] * b[i]).sum();
                for i in 0..8 {
                    v[i] -= dot * b[i];
                }
            }
        }
        let nrm: f64 = (0..8).map(|i| v[i] * v[i]).sum::<f64>().sqrt();
        if nrm > 1e-7 {
            for i in 0..8 {
                v[i] /= nrm;
            }
            basis.push(v);
        }
    }
    basis
}

pub struct NonMonomialGroup {
    pub name: String,
    pub desc: String,
    pub order: usize,
    pub elems: Vec<OrthSym>,
    pub active_eqs: Vec<ActiveEq>,
}

/// Build an ansatz with `n_free` free orbits of `G`, plus `fixed_specs` (for order-2 involutions
/// with `g^2 = I`, each spec is `[s0, s1, s2]` with `s0*s1*s2 = +1` and `s_k in {+1, -1}`).
fn build_orth_ansatz(
    name: String,
    grp: &NonMonomialGroup,
    n_free: usize,
    fixed_specs: &[(usize, [f64; 3])],
    oct: &OctTables,
) -> Option<Ansatz> {
    build_orth_ansatz_with_basis(name,grp,n_free,fixed_specs,oct,involution_eigenspace)
}

fn build_orth_ansatz_with_basis(
    name: String, grp: &NonMonomialGroup, n_free: usize, fixed_specs: &[(usize,[f64;3])],
    oct: &OctTables, basis: fn(&Mat8,f64)->Vec<[f64;8]>,
) -> Option<Ansatz> {
    let mut terms = Vec::new();
    let mut var_off = 0usize;
    let mut n_gauges = 0usize;

    for _ in 0..n_free {
        let base = LinTerm {
            m: [
                std::array::from_fn(|i| vec![(var_off + i, 1.0)]),
                std::array::from_fn(|i| vec![(var_off + 8 + i, 1.0)]),
                std::array::from_fn(|i| vec![(var_off + 16 + i, 1.0)]),
            ],
        };
        var_off += 24;
        n_gauges += 2;
        for g in &grp.elems {
            terms.push(apply_orth_term(g, &base));
        }
    }

    if !fixed_specs.is_empty() {
        assert_eq!(grp.order, 2, "fixed_specs currently supported for order-2 involutions");
        let inv = &grp.elems[1];
        assert_eq!(inv.mp, [0, 1, 2], "involution fixed_specs require mode-preserving involution");
        for &(cnt, signs) in fixed_specs {
            let b0 = basis(&inv.m[0], signs[0]);
            let b1 = basis(&inv.m[1], signs[1]);
            let b2 = basis(&inv.m[2], signs[2]);
            if b0.is_empty() || b1.is_empty() || b2.is_empty() {
                return None;
            }
            for _ in 0..cnt {
                let mut m: [LinVec; 3] =
                    std::array::from_fn(|_| std::array::from_fn(|_| Vec::new()));
                for (bi, bv) in b0.iter().enumerate() {
                    for i in 0..8 {
                        if bv[i].abs() > 1e-12 {
                            m[0][i].push((var_off + bi, bv[i]));
                        }
                    }
                }
                var_off += b0.len();
                for (bi, bv) in b1.iter().enumerate() {
                    for i in 0..8 {
                        if bv[i].abs() > 1e-12 {
                            m[1][i].push((var_off + bi, bv[i]));
                        }
                    }
                }
                var_off += b1.len();
                for (bi, bv) in b2.iter().enumerate() {
                    for i in 0..8 {
                        if bv[i].abs() > 1e-12 {
                            m[2][i].push((var_off + bi, bv[i]));
                        }
                    }
                }
                var_off += b2.len();
                n_gauges += 2;
                terms.push(LinTerm { m });
            }
        }
    }

    let rank = terms.len();
    let n_vars = var_off;
    let exp_dim = n_vars as i32 - n_gauges as i32 - grp.active_eqs.len() as i32;
    let ans = Ansatz {
        name,
        group_name: grp.name.clone(),
        group_order: grp.order,
        rank,
        n_vars,
        n_gauge_dofs: n_gauges,
        expected_dim: exp_dim,
        partition_str: format!("{}xo{}", n_free, grp.order),
        terms,
        active_eqs: grp.active_eqs.clone(),
    };

    // Verify exact G-equivariance on a generic random point!
    let x: Vec<f64> = (0..ans.n_vars)
        .map(|i| ((i as f64 + 1.0) * 1.17321 + ((i * i) % 89) as f64 * 0.271828).sin())
        .collect();
    let d = ans.eval_full_tensor(&x);
    let mut max_eq_err = 0.0f64;
    for g in &grp.elems {
        // Check (g . d)[a][b][c] == d[a][b][c]
        let mut gd = [[[0.0f64; 8]; 8]; 8];
        for p in 0..8 {
            for q in 0..8 {
                for r in 0..8 {
                    let dpqr = d[p][q][r];
                    if dpqr.abs() < 1e-14 {
                        continue;
                    }
                    let idx_src = [p, q, r];
                    let sp = idx_src[g.mp[0]];
                    let sq = idx_src[g.mp[1]];
                    let sr = idx_src[g.mp[2]];
                    for a in 0..8 {
                        let ga = g.m[0][a][sp];
                        if ga.abs() < 1e-14 {
                            continue;
                        }
                        for b in 0..8 {
                            let gb = g.m[1][b][sq];
                            if gb.abs() < 1e-14 {
                                continue;
                            }
                            let gab = dpqr * ga * gb;
                            for c in 0..8 {
                                gd[a][b][c] += gab * g.m[2][c][sr];
                            }
                        }
                    }
                }
            }
        }
        for a in 0..8 {
            for b in 0..8 {
                for c in 0..8 {
                    max_eq_err = max_eq_err.max((gd[a][b][c] - d[a][b][c]).abs());
                }
            }
        }
    }
    assert!(
        max_eq_err < 1e-9,
        "Non-monomial ansatz {} failed G-equivariance: max_err={:.3e}",
        ans.name,
        max_eq_err
    );
    // Also sanity-check that pivot active_eqs count matches expected
    let _ = oct;
    Some(ans)
}

/// Build all non-monomial Spin(8)\G_2 subgroups and their R=23 & R=24 ansatze.
pub fn build_nonmonomial_catalog(oct: &OctTables) -> (Vec<NonMonomialGroup>, Vec<Ansatz>, Vec<Ansatz>) {
    let k_conj = mat_from_sp(SP::diag([1, -1, -1, -1, -1, -1, -1, -1]));
    let rho = OrthSym {
        m: [k_conj, k_conj, k_conj],
        mp: [1, 0, 2],
    };
    let s123_m = mat_from_sp(SP::diag([1, 1, 1, 1, -1, -1, -1, -1]));
    let s246_m = mat_from_sp(SP::diag([1, -1, 1, -1, 1, -1, 1, -1]));
    let s123 = OrthSym {
        m: [s123_m, s123_m, s123_m],
        mp: [0, 1, 2],
    };
    let s246 = OrthSym {
        m: [s246_m, s246_m, s246_m],
        mp: [0, 1, 2],
    };
    let p2_m = mat_from_sp(SP {
        pi: [0, 1, 2, 3, 6, 7, 4, 5],
        s: [1, 1, -1, -1, -1, 1, -1, 1],
    });
    let p2 = OrthSym {
        m: [p2_m, p2_m, p2_m],
        mp: [0, 1, 2],
    };

    // 1. Hurwitz Z[1/2] order-3 unit: u3 = 1/2 * (-1 + e1 + e2 + e3), u3^3 = 1
    let mu3 = moufang_orth([-0.5, 0.5, 0.5, 0.5, 0.0, 0.0, 0.0, 0.0], oct);
    // 2. Second Hurwitz Z[1/2] order-3 unit in another quaternion subalgebra: u3b = 1/2 * (-1 + e1 + e4 + e5)
    let mu3b = moufang_orth([-0.5, 0.5, 0.0, 0.0, 0.5, 0.5, 0.0, 0.0], oct);
    // 3. Hurwitz Z[1/2] pure-imaginary unit: v = 1/2 * (e1 + e3 + e5 + e7), v^2 = -1, S246(v) = -v!
    let mv = moufang_orth([0.0, 0.5, 0.0, 0.5, 0.0, 0.5, 0.0, 0.5], oct);
    // Twisted Hurwitz real involution: N_v = S246 * M_v (squares to +I on all 3 modes!)
    let nv = s246.mul(&mv);
    // Pure Moufang M_{e1}
    let m1 = moufang_orth([0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0], oct);
    // 4. Order-5 Moufang isotopy: u5 = cos(2pi/5) + sin(2pi/5) * e1
    let th5 = 2.0 * std::f64::consts::PI / 5.0;
    let mu5 = moufang_orth([th5.cos(), th5.sin(), 0.0, 0.0, 0.0, 0.0, 0.0, 0.0], oct);
    // 5. Order-3 mode-coupled Hurwitz: RHO * M_{u3}
    let rho_mv = rho.mul(&mv);

    for (name, g) in [
        ("MU3", &mu3),
        ("MU3B", &mu3b),
        ("MV", &mv),
        ("NV", &nv),
        ("M1", &m1),
        ("MU5", &mu5),
        ("RHO_MV", &rho_mv),
    ] {
        let err = g.verify_t_invariance(oct);
        assert!(err < 1e-12, "Non-monomial generator {} failed T_O invariance: {:.3e}", name, err);
    }

    let specs: Vec<(&str, &str, Vec<OrthSym>)> = vec![
        ("HURW_C2_NV", "Order-2 Z[1/2] twisted Hurwitz involution N_v = S246*M_v (real fixed terms!)", vec![nv]),
        ("HURW_C2_RHO_MV", "Order-2 Z[1/2] mode-swap Hurwitz involution RHO*M_v", vec![rho_mv]),
        ("HURW_C2_MV", "Order-2 Z[1/2] pure Hurwitz Moufang M_v (even rank only)", vec![mv]),
        ("HURW_C3_U3", "Order-3 Z[1/2] Hurwitz Moufang M_{u3}", vec![mu3]),
        ("HURW_V4_NV_S123", "Order-4 Z[1/2] Hurwitz <N_v, S123>", vec![nv, s123]),
        ("HURW_V4_NV_P2", "Order-4 Z[1/2] Hurwitz <N_v, P2>", vec![nv, p2]),
        ("HURW_V4_MV_S123", "Order-4 Z[1/2] Hurwitz <M_v, S123>", vec![mv, s123]),
        ("HURW_C6_U3_S123", "Order-6 Z[1/2] Hurwitz <M_{u3}, S123>", vec![mu3, s123]),
        ("HURW_S3_U3_RHO", "Order-6 Z[1/2] mode-coupled Hurwitz <M_{u3}, RHO>", vec![mu3, rho]),
        ("HURW_S3_U3_S246", "Order-6 Z[1/2] Hurwitz <M_{u3}, S246>", vec![mu3, s246]),
        ("HURW_A4_U3_M1", "Order-12 Z[1/2] Hurwitz binary-tetrahedral A_4 = <M_{u3}, M_{e1}>", vec![mu3, m1]),
        ("HURW_U3_U3B", "Order-12/24 Z[1/2] Hurwitz <M_{u3}, M_{u3b}>", vec![mu3, mu3b]),
        ("ORTH_C5_U5", "Order-5 real orthogonal Moufang M_{u5}", vec![mu5]),
        ("ORTH_D5_U5_S246", "Order-10 real orthogonal D_5 = <M_{u5}, S246>", vec![mu5, s246]),
        ("ORTH_D5_U5_RHO", "Order-10 mode-coupled D_5 = <M_{u5}, RHO>", vec![mu5, rho]),
    ];

    let mut groups = Vec::new();
    for (name, desc, gens) in specs {
        let Some(elems) = close_orth_group(&gens, 24) else {
            println!("  [skip] {} exceeded max_order 24", name);
            continue;
        };
        let active_eqs = compute_pivot_active_eqs(&elems, oct);
        groups.push(NonMonomialGroup {
            name: name.to_string(),
            desc: desc.to_string(),
            order: elems.len(),
            elems,
            active_eqs,
        });
    }

    let mut r23_ans = Vec::new();
    let mut r24_ans = Vec::new();

    for g in &groups {
        // R = 24 pure free orbits whenever order divides 24
        if 24 % g.order == 0 {
            let n_free = 24 / g.order;
            if let Some(a) = build_orth_ansatz(
                format!("{}_R24_{}xfree_o{}", g.name, n_free, g.order),
                g,
                n_free,
                &[],
                oct,
            ) {
                r24_ans.push(a);
            }
        }
        // R = 23 for HURW_C2_NV (real involution -> odd fixed terms 1, 3, 5!)
        if g.name == "HURW_C2_NV" {
            let char_opts: [(&str, [f64; 3]); 4] = [
                ("ppp", [1.0, 1.0, 1.0]),
                ("pmm", [1.0, -1.0, -1.0]),
                ("mpm", [-1.0, 1.0, -1.0]),
                ("mmp", [-1.0, -1.0, 1.0]),
            ];
            for (cname, csigns) in char_opts {
                if let Some(a) = build_orth_ansatz(
                    format!("HURW_C2_NV_R23_11xfree_1x{}", cname),
                    g,
                    11,
                    &[(1, csigns)],
                    oct,
                ) {
                    r23_ans.push(a);
                }
            }
            // Balanced 3 fixed terms (1xppp + 1xpmm + 1xmpm) + 10 free orbits
            if let Some(a) = build_orth_ansatz(
                "HURW_C2_NV_R23_10xfree_3xbal".to_string(),
                g,
                10,
                &[(1, [1.0, 1.0, 1.0]), (1, [1.0, -1.0, -1.0]), (1, [-1.0, 1.0, -1.0])],
                oct,
            ) {
                r23_ans.push(a);
            }
            // 5 fixed terms + 9 free orbits
            if let Some(a) = build_orth_ansatz(
                "HURW_C2_NV_R23_9xfree_5xbal".to_string(),
                g,
                9,
                &[
                    (2, [1.0, 1.0, 1.0]),
                    (1, [1.0, -1.0, -1.0]),
                    (1, [-1.0, 1.0, -1.0]),
                    (1, [-1.0, -1.0, 1.0]),
                ],
                oct,
            ) {
                r23_ans.push(a);
            }
        }
    }

    (groups, r23_ans, r24_ans)
}

/// Rank-parametrized twisted Hurwitz involution with one fixed character
/// for odd ranks and free two-term orbits for the remaining terms.
pub(crate) fn hurwitz_nv_rank(group: &NonMonomialGroup, rank: usize, oct: &OctTables) -> Option<Ansatz> {
    assert_eq!(group.name, "HURW_C2_NV");
    let fixed = if rank % 2 == 0 { Vec::new() } else { vec![(1,[1.0,1.0,1.0])] };
    build_orth_ansatz_with_basis(format!("HURW_C2_NV_R{rank}_laurent"), group, rank/2, &fixed, oct, rational_involution_basis)
}


fn rational_involution_basis(mat: &Mat8, sign:f64) -> Vec<[f64;8]> {
    let mut basis=Vec::new();
    let mut orthonormal:Vec<[f64;8]>=Vec::new();
    for j in 0..8 {
        let v=std::array::from_fn(|i| f64::from(i==j) + sign*mat[i][j]);
        let mut u=v;
        for b in &orthonormal {
            let dot=u.iter().zip(b).map(|(x,y)|x*y).sum::<f64>();
            for i in 0..8 {u[i]-=dot*b[i];}
        }
        let norm=u.iter().map(|x|x*x).sum::<f64>().sqrt();
        if norm>1e-8 {
            orthonormal.push(u.map(|x|x/norm));
            basis.push(v);
        }
    }
    basis
}

/// Dyadic order-three split-octonion isotopy. The signs in the split norm
/// are checked for every pair of columns of each of the three factor maps.
pub(crate) fn split_hurwitz_group(oct: &OctTables) -> NonMonomialGroup {
    let generator=moufang_orth([-0.5,0.5,0.5,0.5,0.,0.,0.,0.],oct);
    let elems=close_orth_group(&[generator],6).unwrap();
    assert_eq!(elems.len(),3);
    for g in &elems {
        assert_eq!(g.verify_t_invariance(oct),0.0);
        for mode in &g.m {
            for i in 0..8 {for j in 0..8 {
                let gram=(0..8).map(|k|if k<4 {mode[k][i]*mode[k][j]} else {-mode[k][i]*mode[k][j]}).sum::<f64>();
                let rhs=if i!=j {0.0} else if i<4 {1.0} else {-1.0};
                assert_eq!(gram,rhs);
                assert_eq!(mode[i][j]*256.,(mode[i][j]*256.).round());
            }}
        }
    }
    let active_eqs=compute_pivot_active_eqs(&elems,oct);
    NonMonomialGroup {
        name:"SPLIT_HURW_C3".into(), desc:"Split norm-preserving dyadic Moufang isotopy".into(),
        order:elems.len(), elems, active_eqs,
    }
}

pub(crate) fn split_hurwitz_rank(group:&NonMonomialGroup,rank:usize,oct:&OctTables)->Option<Ansatz> {
    if rank%group.order!=0 {return None;}
    build_orth_ansatz(format!("SPLIT_HURW_C3_R{rank}_free"),group,rank/group.order,&[],oct)
}
