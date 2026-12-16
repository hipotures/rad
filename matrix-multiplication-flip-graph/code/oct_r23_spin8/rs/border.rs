//! Track 3: Direct Exact Real Border-Rank Attack R_underline_R(T_O) <= 23 (and <= 22)
//! via bounded-coefficient Segre-tangent (d=1, border rank 2 per pair) and
//! osculating-triple (d=2, border rank 3 per triple) equivariant & unconstrained
//! templates, with mandatory calibration at R_underline = 24 and automatic
//! 150-digit polish + 100% exact checked_i128 Krawczyk certification on any hit.

use std::collections::BTreeMap;

use crate::oct::{ActiveEq, Ansatz, LinTerm, LinVec, OctTables, SP, SymElem};
use crate::subgroups::GroupInfo;

fn apply_sp_lin(sp: SP, v: &LinVec) -> LinVec {
    let mut out: [BTreeMap<usize, f64>; 8] = std::array::from_fn(|_| BTreeMap::new());
    for j in 0..8 {
        let dst = sp.pi[j];
        let sj = sp.s[j] as f64;
        for &(var, coef) in &v[j] {
            *out[dst].entry(var).or_insert(0.0) += sj * coef;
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

fn apply_sym_term(g: SymElem, t: &LinTerm) -> LinTerm {
    LinTerm {
        m: [
            apply_sp_lin(g.m[0], &t.m[g.mp[0]]),
            apply_sp_lin(g.m[1], &t.m[g.mp[1]]),
            apply_sp_lin(g.m[2], &t.m[g.mp[2]]),
        ],
    }
}

/// Exact integer basis of the `sign` (+1 or -1) eigenspace of a signed-permutation involution `sp`
/// (with `sp^2 = I`). Each basis vector has integer entries in {-1, 0, +1} so Krawczyk stays 100% integer!
fn sp_involution_eigenspace_int(sp: SP, sign: i32) -> Vec<[i32; 8]> {
    let mut basis = Vec::new();
    let mut seen = [false; 8];
    for j in 0..8 {
        if seen[j] {
            continue;
        }
        let k = sp.pi[j];
        if k == j {
            seen[j] = true;
            if sp.s[j] == sign {
                let mut v = [0i32; 8];
                v[j] = 1;
                basis.push(v);
            }
        } else {
            seen[j] = true;
            seen[k] = true;
            // sp(e_j) = s_j e_k, sp(e_k) = s_j e_j (since sp^2 = I)
            // v = e_j + (sign * s_j) * e_k satisfies sp(v) = sign * v!
            let mut v = [0i32; 8];
            v[j] = 1;
            v[k] = sign * sp.s[j];
            basis.push(v);
        }
    }
    basis
}

fn linvec_from_int_basis(basis: &[[i32; 8]], var_off: &mut usize) -> LinVec {
    let mut lv: LinVec = std::array::from_fn(|_| Vec::new());
    for (bi, b) in basis.iter().enumerate() {
        for i in 0..8 {
            if b[i] != 0 {
                lv[i].push((*var_off + bi, b[i] as f64));
            }
        }
    }
    *var_off += basis.len();
    lv
}

fn free_linvec(var_off: &mut usize) -> LinVec {
    let off = *var_off;
    *var_off += 8;
    std::array::from_fn(|i| vec![(off + i, 1.0)])
}

/// Metadata describing a border-rank template's true border rank `r_border` and degree `deg`.
pub struct BorderTemplate {
    pub ans: Ansatz,
    pub border_rank: usize,
    pub border_deg: usize,
    pub n_singular_terms: usize,
    pub desc: String,
}

/// Build an order-2 `C2_N1` (mode-preserving involution `g^2 = +I`) border-rank template:
/// - `n_free`: regular free orbits (2 terms each)
/// - `tan_signs`: list of self-paired antisymmetric tangent pairs `(s_u, s_v, s_w)` with `s_u*s_v*s_w = -1`
///   (exact border rank 2, deg 1, 24 vars each, F^(0) = 0 identically!)
/// - `osc_signs`: list of self-paired osculating triples `(s_u, s_v, s_w)` with `s_u*s_v*s_w = +1`
///   (exact border rank 3, deg 2, 36 vars each, F^(0) = F^(1) = 0 identically!)
/// - `fix_signs`: list of regular fixed terms `(s_u, s_v, s_w)` with `s_u*s_v*s_w = +1` (1 term, 12 vars each)
fn build_c2_involution_border(
    name: String,
    grp: &GroupInfo,
    n_free: usize,
    tan_signs: &[[i32; 3]],
    osc_signs: &[[i32; 3]],
    fix_signs: &[[i32; 3]],
) -> BorderTemplate {
    assert_eq!(grp.order, 2);
    let g = grp.elems[1];
    assert_eq!(g.mp, [0, 1, 2]);

    let mut terms = Vec::new();
    let mut var_off = 0usize;
    let mut n_gauges = 0usize;

    // 1. Regular free orbits (2 terms each)
    for _ in 0..n_free {
        let base = LinTerm {
            m: [free_linvec(&mut var_off), free_linvec(&mut var_off), free_linvec(&mut var_off)],
        };
        n_gauges += 2;
        terms.push(base.clone());
        terms.push(apply_sym_term(g, &base));
    }

    // 2. Self-paired antisymmetric tangent pairs (d=1, border rank 2 each -> 3 LinTerms)
    for &s in tan_signs {
        assert_eq!(s[0] * s[1] * s[2], -1);
        let u0 = linvec_from_int_basis(&sp_involution_eigenspace_int(g.m[0], s[0]), &mut var_off);
        let v0 = linvec_from_int_basis(&sp_involution_eigenspace_int(g.m[1], s[1]), &mut var_off);
        let w0 = linvec_from_int_basis(&sp_involution_eigenspace_int(g.m[2], s[2]), &mut var_off);
        let u1 = linvec_from_int_basis(&sp_involution_eigenspace_int(g.m[0], -s[0]), &mut var_off);
        let v1 = linvec_from_int_basis(&sp_involution_eigenspace_int(g.m[1], -s[1]), &mut var_off);
        let w1 = linvec_from_int_basis(&sp_involution_eigenspace_int(g.m[2], -s[2]), &mut var_off);
        terms.push(LinTerm { m: [u1, v0.clone(), w0.clone()] });
        terms.push(LinTerm { m: [u0.clone(), v1, w0.clone()] });
        terms.push(LinTerm { m: [u0, v0, w1] });
        n_gauges += 4;
    }

    // 3. Self-paired osculating triples (d=2, border rank 3 each -> 6 LinTerms)
    for &s in osc_signs {
        assert_eq!(s[0] * s[1] * s[2], 1);
        let u0 = linvec_from_int_basis(&sp_involution_eigenspace_int(g.m[0], s[0]), &mut var_off);
        let v0 = linvec_from_int_basis(&sp_involution_eigenspace_int(g.m[1], s[1]), &mut var_off);
        let w0 = linvec_from_int_basis(&sp_involution_eigenspace_int(g.m[2], s[2]), &mut var_off);
        let u1 = linvec_from_int_basis(&sp_involution_eigenspace_int(g.m[0], -s[0]), &mut var_off);
        let v1 = linvec_from_int_basis(&sp_involution_eigenspace_int(g.m[1], -s[1]), &mut var_off);
        let w1 = linvec_from_int_basis(&sp_involution_eigenspace_int(g.m[2], -s[2]), &mut var_off);
        let u2 = linvec_from_int_basis(&sp_involution_eigenspace_int(g.m[0], s[0]), &mut var_off);
        let v2 = linvec_from_int_basis(&sp_involution_eigenspace_int(g.m[1], s[1]), &mut var_off);
        let w2 = linvec_from_int_basis(&sp_involution_eigenspace_int(g.m[2], s[2]), &mut var_off);
        terms.push(LinTerm { m: [u2, v0.clone(), w0.clone()] });
        terms.push(LinTerm { m: [u0.clone(), v2, w0.clone()] });
        terms.push(LinTerm { m: [u0.clone(), v0.clone(), w2] });
        terms.push(LinTerm { m: [u1.clone(), v1.clone(), w0] });
        terms.push(LinTerm { m: [u1, v0, w1.clone()] });
        terms.push(LinTerm { m: [u0, v1, w1] });
        n_gauges += 6;
    }

    // 4. Regular fixed terms (1 term each)
    for &s in fix_signs {
        assert_eq!(s[0] * s[1] * s[2], 1);
        let u = linvec_from_int_basis(&sp_involution_eigenspace_int(g.m[0], s[0]), &mut var_off);
        let v = linvec_from_int_basis(&sp_involution_eigenspace_int(g.m[1], s[1]), &mut var_off);
        let w = linvec_from_int_basis(&sp_involution_eigenspace_int(g.m[2], s[2]), &mut var_off);
        terms.push(LinTerm { m: [u, v, w] });
        n_gauges += 2;
    }

    let border_rank = 2 * n_free + 2 * tan_signs.len() + 3 * osc_signs.len() + fix_signs.len();
    let n_singular = 2 * tan_signs.len() + 3 * osc_signs.len();
    let border_deg = if !osc_signs.is_empty() { 2 } else { 1 };
    let rank = terms.len();
    let exp_dim = var_off as i32 - n_gauges as i32 - grp.active_eqs.len() as i32;

    let ans = Ansatz {
        name: name.clone(),
        group_name: grp.name.clone(),
        group_order: grp.order,
        rank,
        n_vars: var_off,
        n_gauge_dofs: n_gauges,
        expected_dim: exp_dim,
        partition_str: format!(
            "br{}_d{}_{}f_{}t_{}o_{}x",
            border_rank,
            border_deg,
            n_free,
            tan_signs.len(),
            osc_signs.len(),
            fix_signs.len()
        ),
        terms,
        active_eqs: grp.active_eqs.clone(),
    };
    ans.verify_equivariance(&grp.elems);

    BorderTemplate {
        ans,
        border_rank,
        border_deg,
        n_singular_terms: n_singular,
        desc: format!(
            "{} br={} d={} (free={}, tan_pairs={}, osc_triples={}, fix={})",
            grp.name,
            border_rank,
            border_deg,
            n_free,
            tan_signs.len(),
            osc_signs.len(),
            fix_signs.len()
        ),
    }
}

/// Build an order-2 mode-swap (`RHO`, `RM1`, `RN1`) border-rank template:
/// - `n_free`: regular free orbits (2 terms each)
/// - `n_tan`: self-paired mode-swap tangent pairs (exact border rank 2, deg 1, 24 vars each!)
/// - `n_osc`: self-paired mode-swap osculating triples (exact border rank 3, deg 2, 36 vars each!)
/// - `n_fix`: regular mode-swap fixed terms (1 term, 12 vars each, w in +1 eigenspace of g_2)
fn build_c2_modeswap_border(
    name: String,
    grp: &GroupInfo,
    n_free: usize,
    n_tan: usize,
    n_osc: usize,
    n_fix: usize,
) -> BorderTemplate {
    assert_eq!(grp.order, 2);
    let g = grp.elems[1];
    assert_eq!(g.mp, [1, 0, 2]);

    let mut terms = Vec::new();
    let mut var_off = 0usize;
    let mut n_gauges = 0usize;

    for _ in 0..n_free {
        let base = LinTerm {
            m: [free_linvec(&mut var_off), free_linvec(&mut var_off), free_linvec(&mut var_off)],
        };
        n_gauges += 2;
        terms.push(base.clone());
        terms.push(apply_sym_term(g, &base));
    }

    let neg_linvec = |lv: &LinVec| -> LinVec {
        std::array::from_fn(|i| lv[i].iter().map(|&(v, c)| (v, -c)).collect())
    };

    // Self-paired mode-swap tangent pair:
    // u0 free (8), v0 = g_1 u0, w0 in (-1)-eigenspace of g_2 (4)
    // u1 free (8), v1 = -g_1 u1, w1 in (+1)-eigenspace of g_2 (4)
    // T_+(eps) = (u0 + eps u1) x (v0 + eps v1) x (w0 + eps w1)
    // g(T_+(eps)) = -(u0 - eps u1) x (v0 - eps v1) x (w0 - eps w1)
    // Limit (T_+ + g(T_+))/(2 eps) = u1 x v0 x w0 + u0 x v1 x w0 + u0 x v0 x w1 (exact G-invariant!)
    // Check sign of g.m[0] * g.m[1] (either +I or -I since g^2 = id projectively)
    let prod01 = g.m[0].mul(g.m[1]);
    let s01 = prod01.s[0]; // +1 or -1
    assert_eq!(prod01.pi, [0, 1, 2, 3, 4, 5, 6, 7], "mode-swap g_0*g_1 not scalar");
    // For T = u0 x (g_1 u0) x w0: g(T) = (g_0 g_1 u0) x (g_1 u0) x (g_2 w0) = s01 * u0 x v0 x (g_2 w0).
    // So T is anti-invariant (g(T) = -T) iff g_2 w0 = (-s01) * w0, and invariant (g(T) = +T) iff g_2 w0 = (+s01) * w0!
    let w_minus = sp_involution_eigenspace_int(g.m[2], -s01);
    let w_plus = sp_involution_eigenspace_int(g.m[2], s01);

    for _ in 0..n_tan {
        let u0 = free_linvec(&mut var_off);
        let v0 = apply_sp_lin(g.m[1], &u0);
        let w0 = linvec_from_int_basis(&w_minus, &mut var_off);
        let u1 = free_linvec(&mut var_off);
        let v1 = neg_linvec(&apply_sp_lin(g.m[1], &u1));
        let w1 = linvec_from_int_basis(&w_plus, &mut var_off);
        terms.push(LinTerm { m: [u1, v0.clone(), w0.clone()] });
        terms.push(LinTerm { m: [u0.clone(), v1, w0.clone()] });
        terms.push(LinTerm { m: [u0, v0, w1] });
        n_gauges += 3;
    }

    // Self-paired mode-swap osculating triple (d=2, border rank 3, 36 vars):
    // u0 free (8), v0 = g_1 u0, w0 in (+1)-eigenspace of g_2 (4)
    // u1 free (8), v1 = -g_1 u1, w1 in (-1)-eigenspace of g_2 (4)
    // u2 free (8), v2 = g_1 u2, w2 in (+1)-eigenspace of g_2 (4)
    // g(T(+eps)) = T(-eps), g(T(0)) = T(0) -> (T(+eps) - 2 T(0) + T(-eps)) / (2 eps^2) is G-invariant!
    for _ in 0..n_osc {
        let u0 = free_linvec(&mut var_off);
        let v0 = apply_sp_lin(g.m[1], &u0);
        let w0 = linvec_from_int_basis(&w_plus, &mut var_off);
        let u1 = free_linvec(&mut var_off);
        let v1 = neg_linvec(&apply_sp_lin(g.m[1], &u1));
        let w1 = linvec_from_int_basis(&w_minus, &mut var_off);
        let u2 = free_linvec(&mut var_off);
        let v2 = apply_sp_lin(g.m[1], &u2);
        let w2 = linvec_from_int_basis(&w_plus, &mut var_off);
        terms.push(LinTerm { m: [u2, v0.clone(), w0.clone()] });
        terms.push(LinTerm { m: [u0.clone(), v2, w0.clone()] });
        terms.push(LinTerm { m: [u0.clone(), v0.clone(), w2] });
        terms.push(LinTerm { m: [u1.clone(), v1.clone(), w0] });
        terms.push(LinTerm { m: [u1, v0, w1.clone()] });
        terms.push(LinTerm { m: [u0, v1, w1] });
        n_gauges += 5;
    }

    for _ in 0..n_fix {
        let u = free_linvec(&mut var_off);
        let v = apply_sp_lin(g.m[1], &u);
        let w = linvec_from_int_basis(&w_plus, &mut var_off);
        terms.push(LinTerm { m: [u, v, w] });
        n_gauges += 1;
    }

    let border_rank = 2 * n_free + 2 * n_tan + 3 * n_osc + n_fix;
    let n_singular = 2 * n_tan + 3 * n_osc;
    let border_deg = if n_osc > 0 { 2 } else { 1 };
    let rank = terms.len();
    let exp_dim = var_off as i32 - n_gauges as i32 - grp.active_eqs.len() as i32;

    let ans = Ansatz {
        name: name.clone(),
        group_name: grp.name.clone(),
        group_order: grp.order,
        rank,
        n_vars: var_off,
        n_gauge_dofs: n_gauges,
        expected_dim: exp_dim,
        partition_str: format!("br{}_d{}_{}f_{}t_{}o_{}x", border_rank, border_deg, n_free, n_tan, n_osc, n_fix),
        terms,
        active_eqs: grp.active_eqs.clone(),
    };
    ans.verify_equivariance(&grp.elems);

    BorderTemplate {
        ans,
        border_rank,
        border_deg,
        n_singular_terms: n_singular,
        desc: format!(
            "{} br={} d={} (free={}, tan_pairs={}, osc_triples={}, fix={})",
            grp.name, border_rank, border_deg, n_free, n_tan, n_osc, n_fix
        ),
    }
}

/// Build a general `G`-orbit border-rank template (works for ANY group `G`, e.g., `C2_M1`, `V4_N1_S123`,
/// `V4_M1_S123`, `V4_N1_P2`, `C3_TAU`, or trivial `TRIVIAL`):
/// - `n_free_orbits`: regular free orbits of `G` (`|G|` terms each)
/// - `n_tan_orbits`: `G`-orbits of tangent pairs (`2 |G|` border rank, `3 |G|` LinTerms, 48 vars each)
/// - `n_osc_orbits`: `G`-orbits of osculating triples (`3 |G|` border rank, `6 |G|` LinTerms, 72 vars each)
fn build_group_orbit_border(
    name: String,
    grp_name: &str,
    g_elems: &[SymElem],
    active_eqs: Vec<ActiveEq>,
    n_free_orbits: usize,
    n_tan_orbits: usize,
    n_osc_orbits: usize,
) -> BorderTemplate {
    let ord = g_elems.len();
    let mut terms = Vec::new();
    let mut var_off = 0usize;
    let mut n_gauges = 0usize;

    for _ in 0..n_free_orbits {
        let base = LinTerm {
            m: [free_linvec(&mut var_off), free_linvec(&mut var_off), free_linvec(&mut var_off)],
        };
        n_gauges += 2;
        for &g in g_elems {
            terms.push(apply_sym_term(g, &base));
        }
    }

    for _ in 0..n_tan_orbits {
        let u0 = free_linvec(&mut var_off);
        let v0 = free_linvec(&mut var_off);
        let w0 = free_linvec(&mut var_off);
        let u1 = free_linvec(&mut var_off);
        let v1 = free_linvec(&mut var_off);
        let w1 = free_linvec(&mut var_off);
        let b1 = LinTerm { m: [u1, v0.clone(), w0.clone()] };
        let b2 = LinTerm { m: [u0.clone(), v1, w0.clone()] };
        let b3 = LinTerm { m: [u0, v0, w1] };
        n_gauges += 4;
        for &g in g_elems {
            terms.push(apply_sym_term(g, &b1));
            terms.push(apply_sym_term(g, &b2));
            terms.push(apply_sym_term(g, &b3));
        }
    }

    for _ in 0..n_osc_orbits {
        let u0 = free_linvec(&mut var_off);
        let v0 = free_linvec(&mut var_off);
        let w0 = free_linvec(&mut var_off);
        let u1 = free_linvec(&mut var_off);
        let v1 = free_linvec(&mut var_off);
        let w1 = free_linvec(&mut var_off);
        let u2 = free_linvec(&mut var_off);
        let v2 = free_linvec(&mut var_off);
        let w2 = free_linvec(&mut var_off);
        let bs = [
            LinTerm { m: [u2, v0.clone(), w0.clone()] },
            LinTerm { m: [u0.clone(), v2, w0.clone()] },
            LinTerm { m: [u0.clone(), v0.clone(), w2] },
            LinTerm { m: [u1.clone(), v1.clone(), w0] },
            LinTerm { m: [u1, v0, w1.clone()] },
            LinTerm { m: [u0, v1, w1] },
        ];
        n_gauges += 6;
        for &g in g_elems {
            for b in &bs {
                terms.push(apply_sym_term(g, b));
            }
        }
    }

    let border_rank = ord * (n_free_orbits + 2 * n_tan_orbits + 3 * n_osc_orbits);
    let n_singular = ord * (2 * n_tan_orbits + 3 * n_osc_orbits);
    let border_deg = if n_osc_orbits > 0 { 2 } else { 1 };
    let rank = terms.len();
    let exp_dim = var_off as i32 - n_gauges as i32 - active_eqs.len() as i32;

    let ans = Ansatz {
        name: name.clone(),
        group_name: grp_name.to_string(),
        group_order: ord,
        rank,
        n_vars: var_off,
        n_gauge_dofs: n_gauges,
        expected_dim: exp_dim,
        partition_str: format!("br{}_d{}_{}f_{}t_{}o", border_rank, border_deg, n_free_orbits, n_tan_orbits, n_osc_orbits),
        terms,
        active_eqs,
    };
    ans.verify_equivariance(g_elems);

    BorderTemplate {
        ans,
        border_rank,
        border_deg,
        n_singular_terms: n_singular,
        desc: format!(
            "{} br={} d={} (free_orb={}, tan_orb={}, osc_orb={})",
            grp_name, border_rank, border_deg, n_free_orbits, n_tan_orbits, n_osc_orbits
        ),
    }
}

/// Build calibration templates (known exact border-rank <= 24) and the full R_underline = 23 & 22 suite!
pub fn build_border_catalog(
    groups: &[GroupInfo],
    oct: &OctTables,
) -> (Vec<BorderTemplate>, Vec<BorderTemplate>, Vec<BorderTemplate>) {
    let find_g = |name: &str| -> &GroupInfo {
        groups
            .iter()
            .find(|g| g.name == name)
            .unwrap_or_else(|| panic!("missing group {}", name))
    };

    let g_n1 = find_g("C2_N1");
    let g_rm1 = find_g("C2_RM1");
    let g_rn1 = find_g("C2_RN1");
    let g_rho = find_g("C2_RHO");
    let g_m1 = find_g("C2_M1");
    let g_v4_s123 = find_g("V4_N1_S123");
    let g_v4_m1 = find_g("V4_M1_S123");
    let g_v4_p2 = find_g("V4_N1_P2");

    // 1. Mandatory Calibration Templates at R_underline = 24 (should hit res_linf < 1e-12 in seconds!)
    let cal_r24 = vec![
        build_c2_modeswap_border("CAL_C2_RHO_BR24_d1_11f_1t".into(), g_rho, 11, 1, 0, 0),
        build_c2_modeswap_border("CAL_C2_RM1_BR24_d1_11f_1t".into(), g_rm1, 11, 1, 0, 0),
        build_group_orbit_border(
            "CAL_C2_M1_BR24_d1_10f_1t".into(),
            &g_m1.name,
            &g_m1.elems,
            g_m1.active_eqs.clone(),
            10,
            1,
            0,
        ),
    ];

    // 2. Track 3 R_underline = 23 Templates (d=1 tangent pairs & d=2 osculating triples!)
    let mut r23 = Vec::new();

    // C2_N1 d=1: 1..5 self-paired antisymmetric tangent pairs + regular free orbits + 1 fixed term
    let t_mpp = [-1, 1, 1];
    let t_pmp = [1, -1, 1];
    let t_ppm = [1, 1, -1];
    let t_mmm = [-1, -1, -1];
    let f_ppp = [1, 1, 1];
    let f_pmm = [1, -1, -1];

    r23.push(build_c2_involution_border("C2_N1_BR23_d1_10f_1t_mpp_1xppp".into(), g_n1, 10, &[t_mpp], &[], &[f_ppp]));
    r23.push(build_c2_involution_border("C2_N1_BR23_d1_10f_1t_mmm_1xppp".into(), g_n1, 10, &[t_mmm], &[], &[f_ppp]));
    r23.push(build_c2_involution_border("C2_N1_BR23_d1_10f_1t_mpp_1xpmm".into(), g_n1, 10, &[t_mpp], &[], &[f_pmm]));
    r23.push(build_c2_involution_border("C2_N1_BR23_d1_9f_2t_bal_1xppp".into(), g_n1, 9, &[t_mpp, t_pmp], &[], &[f_ppp]));
    r23.push(build_c2_involution_border("C2_N1_BR23_d1_8f_3t_bal_1xppp".into(), g_n1, 8, &[t_mpp, t_pmp, t_ppm], &[], &[f_ppp]));
    r23.push(build_c2_involution_border("C2_N1_BR23_d1_7f_4t_bal_1xppp".into(), g_n1, 7, &[t_mpp, t_pmp, t_ppm, t_mmm], &[], &[f_ppp]));
    r23.push(build_c2_involution_border("C2_N1_BR23_d1_6f_5t_bal_1xppp".into(), g_n1, 6, &[t_mpp, t_pmp, t_ppm, t_mmm, t_mpp], &[], &[f_ppp]));
    // C2_N1 d=2: 1..3 osculating triples!
    r23.push(build_c2_involution_border("C2_N1_BR23_d2_10f_1o_ppp".into(), g_n1, 10, &[], &[f_ppp], &[]));
    r23.push(build_c2_involution_border("C2_N1_BR23_d2_10f_1o_pmm".into(), g_n1, 10, &[], &[f_pmm], &[]));
    r23.push(build_c2_involution_border("C2_N1_BR23_d2_9f_1t_1o".into(), g_n1, 9, &[t_mpp], &[f_ppp], &[]));
    r23.push(build_c2_involution_border("C2_N1_BR23_d2_7f_2t_1o_2x".into(), g_n1, 7, &[t_mpp, t_pmp], &[f_ppp], &[f_ppp, f_pmm]));

    // Mode-swap groups at R_underline = 23 (C2_RN1, C2_RM1, C2_RHO) — d=1 tangent pairs & d=2 osculating!
    for (tag, g) in [("C2_RN1", g_rn1), ("C2_RM1", g_rm1), ("C2_RHO", g_rho)] {
        r23.push(build_c2_modeswap_border(format!("{}_BR23_d1_10f_1t_1x", tag), g, 10, 1, 0, 1));
        r23.push(build_c2_modeswap_border(format!("{}_BR23_d1_9f_2t_1x", tag), g, 9, 2, 0, 1));
        r23.push(build_c2_modeswap_border(format!("{}_BR23_d1_8f_3t_1x", tag), g, 8, 3, 0, 1));
        r23.push(build_c2_modeswap_border(format!("{}_BR23_d1_7f_4t_1x", tag), g, 7, 4, 0, 1));
        r23.push(build_c2_modeswap_border(format!("{}_BR23_d2_10f_1o", tag), g, 10, 0, 1, 0));
        r23.push(build_c2_modeswap_border(format!("{}_BR23_d2_9f_1t_1o", tag), g, 9, 1, 1, 0));
    }

    // Unconstrained R_underline = 23 with s = 2, 4, 6, 8, 12 singular terms (d=1) and s = 3, 6 (d=2)!
    let mut unc_eqs = Vec::with_capacity(512);
    for a in 0..8 {
        for b in 0..8 {
            for c in 0..8 {
                unc_eqs.push(ActiveEq {
                    a,
                    b,
                    c,
                    rhs: oct.t[a][b][c],
                    orbit_size: 1,
                });
            }
        }
    }
    let id_elem = [SymElem::ID];
    r23.push(build_group_orbit_border("UNC_BR23_d1_21f_1t".into(), "TRIVIAL", &id_elem, unc_eqs.clone(), 21, 1, 0));
    r23.push(build_group_orbit_border("UNC_BR23_d1_19f_2t".into(), "TRIVIAL", &id_elem, unc_eqs.clone(), 19, 2, 0));
    r23.push(build_group_orbit_border("UNC_BR23_d1_15f_4t".into(), "TRIVIAL", &id_elem, unc_eqs.clone(), 15, 4, 0));
    r23.push(build_group_orbit_border("UNC_BR23_d2_20f_1o".into(), "TRIVIAL", &id_elem, unc_eqs.clone(), 20, 0, 1));

    // 3. Track 3 R_underline = 22 Templates (for bonus/if 23 falls, AND tests V4 / C2_M1 even border rank 22!)
    let mut r22 = Vec::new();
    r22.push(build_group_orbit_border("C2_M1_BR22_d1_9f_1t".into(), &g_m1.name, &g_m1.elems, g_m1.active_eqs.clone(), 9, 1, 0));
    r22.push(build_group_orbit_border("C2_M1_BR22_d1_7f_2t".into(), &g_m1.name, &g_m1.elems, g_m1.active_eqs.clone(), 7, 2, 0));
    r22.push(build_group_orbit_border("C2_M1_BR22_d2_8f_1o".into(), &g_m1.name, &g_m1.elems, g_m1.active_eqs.clone(), 8, 0, 1));
    r22.push(build_c2_modeswap_border("C2_RHO_BR22_d1_10f_1t".into(), g_rho, 10, 1, 0, 0));
    r22.push(build_c2_modeswap_border("C2_RHO_BR22_d1_9f_2t".into(), g_rho, 9, 2, 0, 0));
    r22.push(build_c2_modeswap_border("C2_RM1_BR22_d1_10f_1t".into(), g_rm1, 10, 1, 0, 0));
    r22.push(build_c2_modeswap_border("C2_RM1_BR22_d1_9f_2t".into(), g_rm1, 9, 2, 0, 0));
    r22.push(build_c2_involution_border("C2_N1_BR22_d1_10f_1t".into(), g_n1, 10, &[t_mpp], &[], &[]));
    r22.push(build_c2_involution_border("C2_N1_BR22_d1_9f_2t".into(), g_n1, 9, &[t_mpp, t_pmp], &[], &[]));
    // Also V4 groups at R_underline = 20 (5 orbits) and R_underline = 24 with tangent pairs (check M_76/M_77 boundary!)
    r22.push(build_group_orbit_border("V4_N1_S123_BR20_d1_3f_1t".into(), &g_v4_s123.name, &g_v4_s123.elems, g_v4_s123.active_eqs.clone(), 3, 1, 0));
    r22.push(build_group_orbit_border("V4_M1_S123_BR20_d1_3f_1t".into(), &g_v4_m1.name, &g_v4_m1.elems, g_v4_m1.active_eqs.clone(), 3, 1, 0));
    r22.push(build_group_orbit_border("V4_N1_P2_BR20_d1_3f_1t".into(), &g_v4_p2.name, &g_v4_p2.elems, g_v4_p2.active_eqs.clone(), 3, 1, 0));

    (cal_r24, r23, r22)
}
