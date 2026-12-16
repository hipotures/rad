//! Track 1: 150-digit pure-Rust Newton polish, Spin(8) x (R^x)^48 invariant
//! fingerprinting & orbit equivalence test, LLL/PSLQ number-field finder, and
//! 100% exact checked_i128 Krawczyk contraction certification for rigid M_76
//! (and any newly discovered rigid/low-moduli rank-24 components).

use std::fs;
use std::path::Path;
use std::time::Instant;

use crate::mp::{Fp, find_minpoly_lll, solve_linear_fp};
use crate::oct::{Ansatz, OctTables};

/// Minimal zero-dependency parser for the `"x":[...]` float array in our hit JSON files.
pub fn load_hit_x_from_json(path: &str) -> Vec<f64> {
    let txt = fs::read_to_string(path).unwrap_or_else(|e| panic!("failed to read {}: {}", path, e));
    let key = "\"x\":[";
    let start = txt.find(key).expect("missing \"x\":[ in hit json") + key.len();
    let end = txt[start..].find(']').expect("missing closing ] for x") + start;
    txt[start..end]
        .split(',')
        .map(|s| s.trim().parse::<f64>().expect("invalid float in hit json"))
        .collect()
}

/// Evaluate reduced active equations F(x) (length m) and reduced Jacobian J(x) (m x n) in Fp.
fn eval_reduced_f_and_j_fp(
    ans: &Ansatz,
    x: &[Fp],
) -> (Vec<Fp>, Vec<Vec<Fp>>) {
    let r = ans.rank;
    let m = ans.active_eqs.len();
    let n = ans.n_vars;

    // Precompute factor vectors u_k, v_k, w_k in Fp
    let mut fac = vec![[[Fp::ZERO; 8]; 3]; r];
    for (ti, t) in ans.terms.iter().enumerate() {
        for mode in 0..3 {
            for i in 0..8 {
                let mut s = Fp::ZERO;
                for &(var, c) in &t.m[mode][i] {
                    let ci = c.round() as i64;
                    if ci == 1 {
                        s += x[var];
                    } else if ci == -1 {
                        s -= x[var];
                    } else if ci != 0 {
                        s += Fp::from_i64(ci) * x[var];
                    }
                }
                fac[ti][mode][i] = s;
            }
        }
    }

    let mut f = vec![Fp::ZERO; m];
    let mut jac = vec![vec![Fp::ZERO; n]; m];
    for (ei, eq) in ans.active_eqs.iter().enumerate() {
        let a = eq.a;
        let b = eq.b;
        let c = eq.c;
        let mut val = -Fp::from_i64(eq.rhs as i64);
        for (ti, t) in ans.terms.iter().enumerate() {
            let ua = fac[ti][0][a];
            let vb = fac[ti][1][b];
            let wc = fac[ti][2][c];
            val += ua * vb * wc;

            let vw = vb * wc;
            if !vw.is_zero() {
                for &(var, coef) in &t.m[0][a] {
                    let ci = coef.round() as i64;
                    if ci == 1 {
                        jac[ei][var] += vw;
                    } else if ci == -1 {
                        jac[ei][var] -= vw;
                    } else if ci != 0 {
                        jac[ei][var] += Fp::from_i64(ci) * vw;
                    }
                }
            }
            let uw = ua * wc;
            if !uw.is_zero() {
                for &(var, coef) in &t.m[1][b] {
                    let ci = coef.round() as i64;
                    if ci == 1 {
                        jac[ei][var] += uw;
                    } else if ci == -1 {
                        jac[ei][var] -= uw;
                    } else if ci != 0 {
                        jac[ei][var] += Fp::from_i64(ci) * uw;
                    }
                }
            }
            let uv = ua * vb;
            if !uv.is_zero() {
                for &(var, coef) in &t.m[2][c] {
                    let ci = coef.round() as i64;
                    if ci == 1 {
                        jac[ei][var] += uv;
                    } else if ci == -1 {
                        jac[ei][var] -= uv;
                    } else if ci != 0 {
                        jac[ei][var] += Fp::from_i64(ci) * uv;
                    }
                }
            }
        }
        f[ei] = val;
    }
    (f, jac)
}

/// Evaluate full 512 equations in Fp and return (max_abs_res, factors_fp).
pub fn eval_full_512_fp(ans: &Ansatz, x: &[Fp], oct: &OctTables) -> (Fp, Vec<[[Fp; 8]; 3]>) {
    let r = ans.rank;
    let mut fac = vec![[[Fp::ZERO; 8]; 3]; r];
    for (ti, t) in ans.terms.iter().enumerate() {
        for mode in 0..3 {
            for i in 0..8 {
                let mut s = Fp::ZERO;
                for &(var, c) in &t.m[mode][i] {
                    let ci = c.round() as i64;
                    if ci == 1 {
                        s += x[var];
                    } else if ci == -1 {
                        s -= x[var];
                    } else if ci != 0 {
                        s += Fp::from_i64(ci) * x[var];
                    }
                }
                fac[ti][mode][i] = s;
            }
        }
    }
    let mut max_err = Fp::ZERO;
    for a in 0..8 {
        for b in 0..8 {
            for c in 0..8 {
                let mut s = -Fp::from_i64(oct.t[a][b][c] as i64);
                for ti in 0..r {
                    s += fac[ti][0][a] * fac[ti][1][b] * fac[ti][2][c];
                }
                let e = s.abs();
                if e > max_err {
                    max_err = e;
                }
            }
        }
    }
    (max_err, fac)
}

/// Select a well-conditioned square submatrix (pivot_rows, pivot_cols) of the reduced Jacobian
/// in f64 via complete-pivoting Gaussian elimination.
pub(crate) fn select_square_pivots(ans: &Ansatz, x_f64: &[f64]) -> (Vec<usize>, Vec<usize>, Vec<usize>) {
    let m = ans.active_eqs.len();
    let n = ans.n_vars;
    let fac = ans.eval_factors(x_f64);
    let mut a = vec![vec![0.0f64; n]; m];
    for (ei, eq) in ans.active_eqs.iter().enumerate() {
        for (ti, t) in ans.terms.iter().enumerate() {
            let ua = fac[ti][0][eq.a];
            let vb = fac[ti][1][eq.b];
            let wc = fac[ti][2][eq.c];
            let vw = vb * wc;
            for &(var, c) in &t.m[0][eq.a] {
                a[ei][var] += c * vw;
            }
            let uw = ua * wc;
            for &(var, c) in &t.m[1][eq.b] {
                a[ei][var] += c * uw;
            }
            let uv = ua * vb;
            for &(var, c) in &t.m[2][eq.c] {
                a[ei][var] += c * uv;
            }
        }
    }

    let mut row_perm: Vec<usize> = (0..m).collect();
    let mut col_perm: Vec<usize> = (0..n).collect();
    let mut rank = 0usize;
    let lim = m.min(n);
    for k in 0..lim {
        let mut best_v = 0.0f64;
        let mut br = k;
        let mut bc = k;
        for i in k..m {
            for j in k..n {
                let v = a[i][j].abs();
                if v > best_v {
                    best_v = v;
                    br = i;
                    bc = j;
                }
            }
        }
        if best_v < 1e-8 {
            break;
        }
        a.swap(k, br);
        row_perm.swap(k, br);
        for i in 0..m {
            a[i].swap(k, bc);
        }
        col_perm.swap(k, bc);
        let piv = a[k][k];
        for i in (k + 1)..m {
            let f = a[i][k] / piv;
            if f == 0.0 {
                continue;
            }
            for j in (k + 1)..n {
                a[i][j] -= f * a[k][j];
            }
        }
        rank += 1;
    }

    let mut piv_rows = row_perm[..rank].to_vec();
    let mut piv_cols = col_perm[..rank].to_vec();
    let mut fixed_cols = col_perm[rank..].to_vec();
    piv_rows.sort_unstable();
    piv_cols.sort_unstable();
    fixed_cols.sort_unstable();
    (piv_rows, piv_cols, fixed_cols)
}

pub struct PolishedSolution {
    pub x_fp: Vec<Fp>,
    pub piv_rows: Vec<usize>,
    pub piv_cols: Vec<usize>,
    pub fixed_cols: Vec<usize>,
    pub reduced_rank: usize,
    pub full_512_log10_err: f64,
    pub fac_fp: Vec<[[Fp; 8]; 3]>,
}

/// Polish an f64 hit on `ans` to ~150 decimal digits using exact Fp Newton-Raphson.
/// Pins the `n_vars - reduced_rank` gauge variables to exact dyadic rationals `round(x * 2^10) / 2^10`
/// so the fixed coordinates are exact dyadic rationals (enabling 100% exact Krawczyk certification!).
pub fn polish_150_digits(ans: &Ansatz, x_f64: &[f64], oct: &OctTables) -> PolishedSolution {
    let (piv_rows, piv_cols, fixed_cols) = select_square_pivots(ans, x_f64);
    let mut x_fp: Vec<Fp> = x_f64.iter().map(|&v| Fp::from_f64(v)).collect();
    // Snap fixed gauge variables to clean exact dyadic rationals (multiple of 2^-10)
    // that are within ~5e-4 of x_f64 so Newton stays comfortably in the quadratic basin!
    for &c in &fixed_cols {
        let q = (x_f64[c] * 1024.0).round() as i64;
        x_fp[c] = Fp::from_i64(q).shl(-10);
    }

    polish_square(ans, x_fp, piv_rows, piv_cols, fixed_cols, oct)
}

pub fn perturb_gauge(ans: &Ansatz, sol: &PolishedSolution, col: usize, bits: i32, oct: &OctTables) -> PolishedSolution {
    assert!(sol.fixed_cols.contains(&col));
    let mut x = sol.x_fp.clone();
    x[col] += Fp::ONE.shl(-bits);
    polish_square(ans, x, sol.piv_rows.clone(), sol.piv_cols.clone(), sol.fixed_cols.clone(), oct)
}

pub(crate) fn polish_square(ans: &Ansatz, mut x_fp: Vec<Fp>, piv_rows: Vec<usize>, piv_cols: Vec<usize>, fixed_cols: Vec<usize>, oct: &OctTables) -> PolishedSolution {
    let r_rk = piv_rows.len();
    for iter in 0..10 {
        let (f, j_full) = eval_reduced_f_and_j_fp(ans, &x_fp);
        let mut max_f = Fp::ZERO;
        for &ri in &piv_rows {
            let e = f[ri].abs();
            if e > max_f {
                max_f = e;
            }
        }
        if iter >= 1 && max_f.log10_abs() < -145.0 {
            break;
        }
        let mut a_sq = vec![vec![Fp::ZERO; r_rk]; r_rk];
        let mut rhs = vec![Fp::ZERO; r_rk];
        for (i, &ri) in piv_rows.iter().enumerate() {
            rhs[i] = -f[ri];
            for (j, &cj) in piv_cols.iter().enumerate() {
                a_sq[i][j] = j_full[ri][cj];
            }
        }
        let dx = solve_linear_fp(a_sq, rhs).expect("singular square Jacobian during Fp Newton");
        let mut max_dx = Fp::ZERO;
        for (j, &cj) in piv_cols.iter().enumerate() {
            x_fp[cj] += dx[j];
            let ad = dx[j].abs();
            if ad > max_dx {
                max_dx = ad;
            }
        }
        if max_dx.log10_abs() < -148.0 {
            break;
        }
    }

    let (full_err, fac_fp) = eval_full_512_fp(ans, &x_fp, oct);
    PolishedSolution {
        x_fp,
        piv_rows,
        piv_cols,
        fixed_cols,
        reduced_rank: r_rk,
        full_512_log10_err: full_err.log10_abs(),
        fac_fp,
    }
}

/// Strictly Spin(8) x (R^x)^48-invariant 150-digit fingerprint of a rank-R decomposition.
pub struct InvariantFingerprint {
    pub lambda_sq: Vec<Fp>,       // sorted ||u_k||^2 ||v_k||^2 ||w_k||^2 (len R)
    pub gram_u_sq: Vec<Fp>,       // sorted G_U(i,j)^2 for i<j (len R(R-1)/2)
    pub gram_v_sq: Vec<Fp>,       // sorted G_V(i,j)^2 for i<j
    pub gram_w_sq: Vec<Fp>,       // sorted G_W(i,j)^2 for i<j
}

pub fn compute_fingerprint_fp(fac: &[[[Fp; 8]; 3]]) -> InvariantFingerprint {
    let r = fac.len();
    let dot8 = |a: &[Fp; 8], b: &[Fp; 8]| -> Fp {
        let mut s = Fp::ZERO;
        for i in 0..8 {
            s += a[i] * b[i];
        }
        s
    };

    let mut nu2 = vec![Fp::ZERO; r];
    let mut nv2 = vec![Fp::ZERO; r];
    let mut nw2 = vec![Fp::ZERO; r];
    let mut lambda_sq = Vec::with_capacity(r);
    for k in 0..r {
        nu2[k] = dot8(&fac[k][0], &fac[k][0]);
        nv2[k] = dot8(&fac[k][1], &fac[k][1]);
        nw2[k] = dot8(&fac[k][2], &fac[k][2]);
        lambda_sq.push(nu2[k] * nv2[k] * nw2[k]);
    }
    lambda_sq.sort();

    let mut gram_u_sq = Vec::with_capacity(r * (r - 1) / 2);
    let mut gram_v_sq = Vec::with_capacity(r * (r - 1) / 2);
    let mut gram_w_sq = Vec::with_capacity(r * (r - 1) / 2);
    for i in 0..r {
        for j in (i + 1)..r {
            let du = dot8(&fac[i][0], &fac[j][0]);
            let dv = dot8(&fac[i][1], &fac[j][1]);
            let dw = dot8(&fac[i][2], &fac[j][2]);
            gram_u_sq.push((du * du) / (nu2[i] * nu2[j]));
            gram_v_sq.push((dv * dv) / (nv2[i] * nv2[j]));
            gram_w_sq.push((dw * dw) / (nw2[i] * nw2[j]));
        }
    }
    gram_u_sq.sort();
    gram_v_sq.sort();
    gram_w_sq.sort();

    InvariantFingerprint {
        lambda_sq,
        gram_u_sq,
        gram_v_sq,
        gram_w_sq,
    }
}

pub fn max_diff_log10(a: &[Fp], b: &[Fp]) -> f64 {
    let mut md = Fp::ZERO;
    for (x, y) in a.iter().zip(b.iter()) {
        let d = (*x - *y).abs();
        if d > md {
            md = d;
        }
    }
    md.log10_abs()
}

/// 100% exact checked_i128 Krawczyk contraction certificate for a square reduced system
/// (piv_rows.len() == piv_cols.len() == ans.active_eqs.len() so F_sub(z) = 0 implies 512/512).
/// Zero floating-point trust in the verification step!
pub struct KrawczykCertResult {
    pub verified: bool,
    pub r_dim: usize,
    pub scale_bits: u32,
    pub y_scale_bits: u32,
    pub eta_f64: f64,
    pub alpha_f64: f64,
    pub lip_f64: f64,
    pub rho_f64: f64,
    pub k_bound_f64: f64,
    pub cert_path: String,
    pub root_center: Vec<i128>,
    pub root_center_bits: u32,
    pub root_radius_56: u128,
}

pub(crate) fn invert_f64_matrix(mut a: Vec<Vec<f64>>) -> Option<Vec<Vec<f64>>> {
    let n = a.len();
    let mut inv = vec![vec![0.0f64; n]; n];
    for i in 0..n {
        inv[i][i] = 1.0;
    }
    for k in 0..n {
        let mut piv = k;
        let mut best = a[k][k].abs();
        for i in (k + 1)..n {
            if a[i][k].abs() > best {
                best = a[i][k].abs();
                piv = i;
            }
        }
        if best < 1e-12 {
            return None;
        }
        a.swap(k, piv);
        inv.swap(k, piv);
        let d = 1.0 / a[k][k];
        for j in 0..n {
            a[k][j] *= d;
            inv[k][j] *= d;
        }
        for i in 0..n {
            if i == k {
                continue;
            }
            let f = a[i][k];
            if f == 0.0 {
                continue;
            }
            for j in 0..n {
                a[i][j] -= f * a[k][j];
                inv[i][j] -= f * inv[k][j];
            }
        }
    }
    Some(inv)
}

#[inline]
fn cadd(a: i128, b: i128) -> i128 {
    a.checked_add(b).expect("checked_i128 overflow in add")
}

#[inline]
fn csub(a: i128, b: i128) -> i128 {
    a.checked_sub(b).expect("checked_i128 overflow in sub")
}

#[inline]
fn cmul(a: i128, b: i128) -> i128 {
    a.checked_mul(b).expect("checked_i128 overflow in mul")
}

#[inline]
fn ceil_div_u128(a: u128, b: u128) -> u128 {
    if a == 0 { 0 } else { (a - 1) / b + 1 }
}

pub fn build_and_verify_krawczyk_cert(
    ans: &Ansatz,
    sol: &PolishedSolution,
    cert_path: &str,
) -> KrawczykCertResult {
    build_krawczyk_witness(ans, sol, cert_path, false)
}

pub fn build_krawczyk_witness(
    ans: &Ansatz,
    sol: &PolishedSolution,
    cert_path: &str,
    full_witness: bool,
) -> KrawczykCertResult {
    let r_dim = sol.reduced_rank;
    assert_eq!(
        r_dim,
        ans.active_eqs.len(),
        "Krawczyk requires full active_eqs rank ({} vs {}) so F_sub=0 => 512/512",
        r_dim,
        ans.active_eqs.len()
    );

    // Check all ansatz coefficients are exact integers
    for t in &ans.terms {
        for mode in 0..3 {
            for i in 0..8 {
                for &(_v, c) in &t.m[mode][i] {
                    assert!((c - c.round()).abs() < 1e-12, "non-integer ansatz coeff");
                }
            }
        }
    }

    // Scale S = 2^28 for x0, Y_SCALE = 2^28 for approximate inverse Y
    let s_bits: u32 = 28;
    let y_bits: u32 = 28;
    let s_val: i128 = 1i128 << s_bits;
    let y_val: i128 = 1i128 << y_bits;

    // Quantize x0 to exact integers in units of 2^-28 (fixed gauge vars are already exact multiples of 2^-10)
    let x0_int: Vec<i128> = sol.x_fp.iter().map(|v| v.shl(s_bits as i32).round_i128()).collect();

    // Compute approximate inverse Y of DF_sub(x0) in f64, then quantize to exact integers in units of 2^-28
    let x0_f64: Vec<f64> = x0_int.iter().map(|&v| (v as f64) / (s_val as f64)).collect();
    let fac_f64 = ans.eval_factors(&x0_f64);
    let mut j_f64 = vec![vec![0.0f64; r_dim]; r_dim];
    let mut var_to_piv = vec![None; ans.n_vars];
    for (j, &cj) in sol.piv_cols.iter().enumerate() {
        var_to_piv[cj] = Some(j);
    }
    for (i, &ri) in sol.piv_rows.iter().enumerate() {
        let eq = &ans.active_eqs[ri];
        for (ti, t) in ans.terms.iter().enumerate() {
            let ua = fac_f64[ti][0][eq.a];
            let vb = fac_f64[ti][1][eq.b];
            let wc = fac_f64[ti][2][eq.c];
            for &(v, c) in &t.m[0][eq.a] {
                if let Some(j) = var_to_piv[v] {
                    j_f64[i][j] += c * vb * wc;
                }
            }
            for &(v, c) in &t.m[1][eq.b] {
                if let Some(j) = var_to_piv[v] {
                    j_f64[i][j] += c * ua * wc;
                }
            }
            for &(v, c) in &t.m[2][eq.c] {
                if let Some(j) = var_to_piv[v] {
                    j_f64[i][j] += c * ua * vb;
                }
            }
        }
    }
    let y_f64 = invert_f64_matrix(j_f64).expect("failed to invert reduced Jacobian");
    let y_int: Vec<Vec<i128>> = y_f64
        .iter()
        .map(|row| row.iter().map(|&v| (v * (y_val as f64)).round() as i128).collect())
        .collect();

    let bounds = verify_krawczyk_witness(ans, &sol.piv_rows, &sol.piv_cols, &x0_int, &y_int);
    let KrawczykBounds { verified, eta_56, alpha_28, l_28, rho_56, k_56 } = bounds;
    let one_56 = 1u128 << 56;
    let refined: Vec<_> = sol.x_fp.iter().map(|x| x.shl(36).round_i128()).collect();
    let (root_center, root_center_bits, root_radius_56) = if full_witness && verified {
        let radius = refine_krawczyk_box(ans, &sol.piv_rows, &sol.piv_cols, &x0_int, &y_int, &refined, &bounds);
        (refined, 36, radius)
    } else {
        (x0_int.clone(), 28, rho_56)
    };

    let eta_f64 = (eta_56 as f64) * 2.0f64.powi(-56);
    let alpha_f64 = (alpha_28 as f64) * 2.0f64.powi(-28);
    let lip_f64 = (l_28 as f64) * 2.0f64.powi(-28);
    let rho_f64 = (rho_56 as f64) * 2.0f64.powi(-56);
    let k_bound_f64 = (k_56 as f64) * 2.0f64.powi(-56);

    if let Some(parent) = Path::new(cert_path).parent() {
        let _ = fs::create_dir_all(parent);
    }
    let mut cert = String::new();
    cert.push_str("# Exact checked_i128 Krawczyk Contraction Certificate (Zero Floating-Point Trust)\n");
    cert.push_str(&format!("ansatz: {}\n", ans.name));
    cert.push_str(&format!("group: {} (order {})\n", ans.group_name, ans.group_order));
    cert.push_str(&format!("rank: {}\n", ans.rank));
    cert.push_str(&format!("reduced_square_dim: {} (all {} active eqs => 512/512 by exact {}-equivariance)\n", r_dim, ans.active_eqs.len(), ans.group_name));
    cert.push_str(&format!("scale_bits: {}\n", s_bits));
    cert.push_str(&format!("y_scale_bits: {}\n", y_bits));
    cert.push_str(&format!("eta_56_int: {}\n", eta_56));
    cert.push_str(&format!("alpha_28_int: {}\n", alpha_28));
    cert.push_str(&format!("lip_28_int: {}\n", l_28));
    cert.push_str(&format!("rho_56_int: {}\n", rho_56));
    cert.push_str(&format!("k_56_int: {} (1.0 = {})\n", k_56, one_56));
    cert.push_str(&format!("eta_upper: {:.6e}\n", eta_f64));
    cert.push_str(&format!("alpha_upper: {:.6e}\n", alpha_f64));
    cert.push_str(&format!("lip_upper: {:.6e}\n", lip_f64));
    cert.push_str(&format!("rho: {:.6e}\n", rho_f64));
    cert.push_str(&format!("K_upper: {:.6e}\n", k_bound_f64));
    cert.push_str(&format!("VERIFIED_EXACT_I128: {}\n", verified));
    cert.push_str(&format!("piv_cols: {:?}\n", sol.piv_cols));
    cert.push_str(&format!("fixed_cols: {:?}\n", sol.fixed_cols));
    cert.push_str(&format!("x0_int_scale_2p{}: {:?}\n", s_bits, x0_int));
    if full_witness {
        cert.push_str(&format!("root_center_36: {root_center:?}\nroot_radius_56: {root_radius_56}\n"));
        cert.push_str(&format!("piv_rows: {:?}\n", sol.piv_rows));
        for row in &y_int {
            cert.push_str(&format!("y_int_row: {row:?}\n"));
        }
    }
    fs::write(cert_path, cert).expect("failed to write Krawczyk cert");

    KrawczykCertResult {
        verified,
        r_dim,
        scale_bits: s_bits,
        y_scale_bits: y_bits,
        eta_f64,
        alpha_f64,
        lip_f64,
        rho_f64,
        k_bound_f64,
        cert_path: cert_path.to_string(),
        root_center, root_center_bits, root_radius_56,
    }

}

pub struct KrawczykBounds {
    pub verified: bool,
    pub eta_56: u128,
    pub alpha_28: u128,
    pub l_28: u128,
    pub rho_56: u128,
    pub k_56: u128,
}

pub fn verify_krawczyk_witness(
    ans: &Ansatz, rows: &[usize], cols: &[usize], x0_int: &[i128], y_int: &[Vec<i128>],
) -> KrawczykBounds {
    let r_dim = ans.active_eqs.len();
    assert_eq!(rows.len(), r_dim);
    assert_eq!(cols.len(), r_dim);
    assert_eq!(x0_int.len(), ans.n_vars);
    assert_eq!(y_int.len(), r_dim);
    assert!(y_int.iter().all(|row| row.len() == r_dim));
    assert_eq!(rows.iter().copied().collect::<std::collections::BTreeSet<_>>(), (0..r_dim).collect());
    let mut var_to_piv = vec![None; ans.n_vars];
    for (j, &col) in cols.iter().enumerate() {
        assert!(var_to_piv[col].replace(j).is_none());
    }
    let s_bits = 28;
    let y_bits = 28;
    let s3_val = 1i128 << (3 * s_bits);

    // 1. Evaluate factors at x0_int (exact in units of 2^-28)
    let r = ans.rank;
    let mut fac_int = vec![[[0i128; 8]; 3]; r];
    for (ti, t) in ans.terms.iter().enumerate() {
        for mode in 0..3 {
            for idx in 0..8 {
                let mut s = 0i128;
                for &(v, c) in &t.m[mode][idx] {
                    s = cadd(s, cmul(c.round() as i128, x0_int[v]));
                }
                fac_int[ti][mode][idx] = s;
            }
        }
    }

    // 2. Exact F_sub(x0) in units of S^-3 = 2^-84, and exact DF_sub(x0) in units of S^-2 = 2^-56
    let mut f0_int = vec![0i128; r_dim];
    let mut df0_int = vec![vec![0i128; r_dim]; r_dim];
    for (i, &ri) in rows.iter().enumerate() {
        let eq = &ans.active_eqs[ri];
        let mut fval = cmul(-(eq.rhs as i128), s3_val);
        for (ti, t) in ans.terms.iter().enumerate() {
            let ua = fac_int[ti][0][eq.a];
            let vb = fac_int[ti][1][eq.b];
            let wc = fac_int[ti][2][eq.c];
            fval = cadd(fval, cmul(cmul(ua, vb), wc));

            let vw = cmul(vb, wc);
            for &(v, c) in &t.m[0][eq.a] {
                if let Some(j) = var_to_piv[v] {
                    df0_int[i][j] = cadd(df0_int[i][j], cmul(c.round() as i128, vw));
                }
            }
            let uw = cmul(ua, wc);
            for &(v, c) in &t.m[1][eq.b] {
                if let Some(j) = var_to_piv[v] {
                    df0_int[i][j] = cadd(df0_int[i][j], cmul(c.round() as i128, uw));
                }
            }
            let uv = cmul(ua, vb);
            for &(v, c) in &t.m[2][eq.c] {
                if let Some(j) = var_to_piv[v] {
                    df0_int[i][j] = cadd(df0_int[i][j], cmul(c.round() as i128, uv));
                }
            }
        }
        f0_int[i] = fval;
    }

    // 3. Exact eta = ||Y * F_sub(x0)||_inf in units of 2^{-(y_bits + 3*s_bits)} = 2^-112
    let mut eta_num: u128 = 0;
    for k in 0..r_dim {
        let mut s = 0i128;
        for i in 0..r_dim {
            s = cadd(s, cmul(y_int[k][i], f0_int[i]));
        }
        let a = s.unsigned_abs();
        if a > eta_num {
            eta_num = a;
        }
    }
    // Scale eta into units of 2^-56 (ceiling) so it's easy to combine with rho
    let eta_56: u128 = ceil_div_u128(eta_num, 1u128 << 56);

    // 4. Exact alpha = ||I - Y * DF_sub(x0)||_inf in units of 2^{-(y_bits + 2*s_bits)} = 2^-84
    let id_84: i128 = 1i128 << (y_bits + 2 * s_bits);
    let mut alpha_num: u128 = 0;
    for k in 0..r_dim {
        let mut row_sum: u128 = 0;
        for j in 0..r_dim {
            let mut dot = 0i128;
            for i in 0..r_dim {
                dot = cadd(dot, cmul(y_int[k][i], df0_int[i][j]));
            }
            let diff = if k == j { csub(id_84, dot) } else { csub(0, dot) };
            row_sum = row_sum.checked_add(diff.unsigned_abs()).expect("alpha overflow");
        }
        if row_sum > alpha_num {
            alpha_num = row_sum;
        }
    }
    let alpha_28: u128 = ceil_div_u128(alpha_num, 1u128 << 56); // units of 2^-28

    // 5. Exact Lipschitz bound for ||Y * (DF(z) - DF(x0))||_inf on ||z - x0||_inf <= rho.
    // Choose rho = max(16 * eta_56, 2^28) in units of 2^-56 (i.e. rho ~ 2^-24..2^-20).
    // Even simpler: choose rho_28 = max(ceil(16 * eta_56 / 2^28), 16) in units of 2^-28 (so rho >= 2^-24).
    // Wait: eta ~ 2^-28..2^-24, so let's pick rho_56 = max(eta_56 * 16, 1u128 << 32) (so rho >= 2^-24).
    let rho_56: u128 = eta_56.checked_mul(16).unwrap().max(1u128 << 32); // rho = rho_56 * 2^-56
    let rho_28: u128 = ceil_div_u128(rho_56, 1u128 << 28); // upper bound on rho in units of 2^-28

    // For any z with ||z - x0||_inf <= rho:
    // Each factor entry f_m(z) = sum_v c_v z_v satisfies:
    //   |f_m(z) - f_m(x0)| <= L1(t, m, idx) * rho
    //   |f_m(z)| <= |f_m(x0)| + L1(t, m, idx) * rho
    // where L1(t, m, idx) = sum_{v in piv_cols} |c_v| (exact integer!).
    // For a bilinear product A(z)*B(z) - A(x0)*B(x0) = (A(z)-A(x0))*B(z) + A(x0)*(B(z)-B(x0)):
    //   |A(z)B(z) - A(x0)B(x0)| <= (L1_A * (|B0| + L1_B * rho) + |A0| * L1_B) * rho.
    // Summing over the 3 modes and all terms gives an exact upper bound M_i (in units of 2^-28)
    // such that sum_j |DF_{i,j}(z) - DF_{i,j}(x0)| <= M_i * rho!
    // Then ||Y * (DF(z) - DF(x0))||_inf <= max_k (sum_i |Y_{k,i}| * M_i) * rho!
    let mut l1_fac = vec![[[0u128; 8]; 3]; r];
    for (ti, t) in ans.terms.iter().enumerate() {
        for mode in 0..3 {
            for idx in 0..8 {
                let mut s = 0u128;
                for &(v, c) in &t.m[mode][idx] {
                    if var_to_piv[v].is_some() {
                        s += (c.round() as i128).unsigned_abs();
                    }
                }
                l1_fac[ti][mode][idx] = s;
            }
        }
    }

    // M_i in units of 2^-28
    let mut m_row_28 = vec![0u128; r_dim];
    for (i, &ri) in rows.iter().enumerate() {
        let eq = &ans.active_eqs[ri];
        let mut mi = 0u128;
        for ti in 0..r {
            let u0 = fac_int[ti][0][eq.a].unsigned_abs(); // units 2^-28
            let v0 = fac_int[ti][1][eq.b].unsigned_abs();
            let w0 = fac_int[ti][2][eq.c].unsigned_abs();
            let lu = l1_fac[ti][0][eq.a];
            let lv = l1_fac[ti][1][eq.b];
            let lw = l1_fac[ti][2][eq.c];

            let _u_max = u0 + lu * rho_28; // units 2^-28
            let v_max = v0 + lv * rho_28;
            let w_max = w0 + lw * rho_28;

            // d(vw) bound: lv * w_max + v0 * lw, multiplied by lu (since sum_j |c_{u,j}| = lu)
            let d_vw = lv * w_max + v0 * lw;
            let d_uw = lu * w_max + u0 * lw;
            let d_uv = lu * v_max + u0 * lv;

            mi = mi
                .checked_add(lu * d_vw + lv * d_uw + lw * d_uv)
                .expect("M_i overflow");
        }
        m_row_28[i] = mi;
    }

    // L_56 = max_k sum_i |Y_{k,i}| * M_i (in units of 2^-56, since Y is 2^-28 and M_i is 2^-28)
    let mut l_56: u128 = 0;
    for k in 0..r_dim {
        let mut s = 0u128;
        for i in 0..r_dim {
            let yi = y_int[k][i].unsigned_abs();
            s = s.checked_add(yi.checked_mul(m_row_28[i]).expect("L mul overflow")).expect("L add overflow");
        }
        if s > l_56 {
            l_56 = s;
        }
    }
    // L_28 = ceil(L_56 / 2^28) (units of 2^-28)
    let l_28 = ceil_div_u128(l_56, 1u128 << 28);

    // K_56 = alpha_28 * 2^28 + L_28 * rho_28 (in units of 2^-56)
    let k_56 = alpha_28.checked_mul(1 << 28).unwrap()
        .checked_add(l_28.checked_mul(rho_28).expect("K mul overflow"))
        .expect("K add overflow");
    let one_56: u128 = 1u128 << 56;

    // Exact Krawczyk contraction checks (zero floating point!):
    // 1) K < 1  <==>  k_56 < one_56
    // 2) eta + K * rho <= rho  <==>  eta_56 * 2^56 + k_56 * rho_56 <= rho_56 * 2^56
    //    Equivalently: eta_56 + ceil(k_56 * rho_56 / 2^56) <= rho_56
    //    To avoid u128 overflow in k_56 * rho_56, use k_28 = ceil(k_56 / 2^28) and check:
    //    eta_56 + ceil(k_28 * rho_56 / 2^28) <= rho_56!
    let k_28 = ceil_div_u128(k_56, 1u128 << 28);
    let k_times_rho_56 = ceil_div_u128(
        k_28.checked_mul(rho_56).expect("k*rho overflow"),
        1u128 << 28,
    );
    let verified = k_56 < one_56 && eta_56.checked_add(k_times_rho_56).map_or(false, |lhs| lhs <= rho_56);

    KrawczykBounds { verified, eta_56, alpha_28, l_28, rho_56, k_56 }
}



/// Run the full Track 1 pipeline on both M_76 hits (`V4_N1_S123` and `V4_N1_P2`).
pub fn run_track1_m76(
    ans_s123: &Ansatz,
    ans_p2: &Ansatz,
    oct: &OctTables,
) {
    let t0 = Instant::now();
    println!("=== Track 1: 150-Digit Polish, Spin(8) Orbit Test, LLL/PSLQ & Exact Krawczyk Cert for M_76 ===");

    let x_s123 = load_hit_x_from_json("runs/20261216-octonion-r23-spin8-sweep/results/V4_N1_S123_R24_6xfree_o4_hit.json");
    let x_p2 = load_hit_x_from_json("runs/20261216-octonion-r23-spin8-sweep/results/V4_N1_P2_R24_6xfree_o4_hit.json");

    println!("\n[1/4] Polishing V4_N1_S123 and V4_N1_P2 to ~150 decimal digits in pure-Rust Fp...");
    let sol1 = polish_150_digits(ans_s123, &x_s123, oct);
    println!(
        "  V4_N1_S123: reduced_J_rk={}/{} (n_vars={}, fixed_gauge={}) | full_512_err = 10^({:.2})",
        sol1.reduced_rank, ans_s123.active_eqs.len(), ans_s123.n_vars, sol1.fixed_cols.len(), sol1.full_512_log10_err
    );
    let sol2 = polish_150_digits(ans_p2, &x_p2, oct);
    println!(
        "  V4_N1_P2  : reduced_J_rk={}/{} (n_vars={}, fixed_gauge={}) | full_512_err = 10^({:.2})",
        sol2.reduced_rank, ans_p2.active_eqs.len(), ans_p2.n_vars, sol2.fixed_cols.len(), sol2.full_512_log10_err
    );

    println!("\n[2/4] Computing 150-digit Spin(8) x (R^x)^48 invariant fingerprints...");
    let fp1 = compute_fingerprint_fp(&sol1.fac_fp);
    let fp2 = compute_fingerprint_fp(&sol2.fac_fp);

    let d_lam = max_diff_log10(&fp1.lambda_sq, &fp2.lambda_sq);
    let d_gu = max_diff_log10(&fp1.gram_u_sq, &fp2.gram_u_sq);
    let d_gv = max_diff_log10(&fp1.gram_v_sq, &fp2.gram_v_sq);
    let d_gw = max_diff_log10(&fp1.gram_w_sq, &fp2.gram_w_sq);

    println!("  Orbit comparison (V4_N1_S123 vs V4_N1_P2):");
    println!("    max |lambda_sq_1 - lambda_sq_2| = 10^({:.2})", d_lam);
    println!("    max |G_U^2_1     - G_U^2_2    | = 10^({:.2})", d_gu);
    println!("    max |G_V^2_1     - G_V^2_2    | = 10^({:.2})", d_gv);
    println!("    max |G_W^2_1     - G_W^2_2    | = 10^({:.2})", d_gw);
    let same_orbit = d_lam < -100.0 && d_gu < -100.0 && d_gv < -100.0 && d_gw < -100.0;
    println!(
        "  VERDICT: {}",
        if same_orbit {
            "SAME Spin(8) x (R^x)^48 ORBIT (M_76 is a single rigid component!)"
        } else {
            "DISTINCT Spin(8) x (R^x)^48 ORBITS (M_76a vs M_76b — TWO distinct rigid components!)"
        }
    );

    // Print unique lambda_sq values (6 orbits of size 4 => 6 distinct lambda_sq values!)
    println!("\n  Distinct lambda_k^2 values (V4_N1_S123, 30 digits):");
    let mut uniq_l1: Vec<Fp> = Vec::new();
    for &v in &fp1.lambda_sq {
        if uniq_l1.last().map_or(true, |&prev| (v - prev).abs().log10_abs() > -80.0) {
            uniq_l1.push(v);
        }
    }
    for (i, &v) in uniq_l1.iter().enumerate() {
        println!("    lam1[{}] = {}", i, v.to_dec_string(32));
    }
    if !same_orbit {
        println!("  Distinct lambda_k^2 values (V4_N1_P2, 30 digits):");
        let mut uniq_l2: Vec<Fp> = Vec::new();
        for &v in &fp2.lambda_sq {
            if uniq_l2.last().map_or(true, |&prev| (v - prev).abs().log10_abs() > -80.0) {
                uniq_l2.push(v);
            }
        }
        for (i, &v) in uniq_l2.iter().enumerate() {
            println!("    lam2[{}] = {}", i, v.to_dec_string(32));
        }
    }

    // Quick sanity self-test of LLL/PSLQ minpoly finder on sqrt(2) and sqrt(2)+sqrt(3)
    let s2 = Fp::from_i64(2).sqrt();
    let s3 = Fp::from_i64(3).sqrt();
    let mp_s2 = find_minpoly_lll(s2, 6, 1000).expect("PSLQ failed on sqrt(2)");
    assert_eq!(mp_s2.0, 2, "LLL wrong deg on sqrt(2)");
    let mp_s23 = find_minpoly_lll(s2 + s3, 6, 1000).expect("LLL failed on sqrt(2)+sqrt(3)");
    assert_eq!(mp_s23.0, 4, "LLL wrong deg on sqrt(2)+sqrt(3)");
    println!("  LLL self-test PASS: sqrt(2)->deg {}, sqrt(2)+sqrt(3)->deg {}", mp_s2.0, mp_s23.0);

    // Gauge-perturbation rigidity test: perturb one fixed gauge var of S123 by +1/256 and re-polish
    let mut x_s123_pert = x_s123.clone();
    x_s123_pert[sol1.fixed_cols[0]] += 1.0 / 256.0;
    let sol1_pert = polish_150_digits(ans_s123, &x_s123_pert, oct);
    let fp1_pert = compute_fingerprint_fp(&sol1_pert.fac_fp);
    let d_rig = max_diff_log10(&fp1.lambda_sq, &fp1_pert.lambda_sq);
    let d_rig_gu = max_diff_log10(&fp1.gram_u_sq, &fp1_pert.gram_u_sq);
    println!(
        "  Rigidity check (perturb fixed gauge col {} by +1/256, re-polish err=10^{:.1}): max|d_lam|=10^({:.1}), max|d_GU|=10^({:.1})",
        sol1.fixed_cols[0], sol1_pert.full_512_log10_err, d_rig, d_rig_gu
    );

    // Also test symmetric invariants: sum(lam1), sum(lam2), and P2's lam2[0..5]
    let sum_l1: Fp = uniq_l1.iter().copied().fold(Fp::ZERO, |a, b| a + b);
    let mp_sum1 = find_minpoly_lll(sum_l1, 12, 10_000_000_000_000);
    println!("  S123 sum(lam1) = {} -> minpoly: {:?}", sum_l1.to_dec_string(24), mp_sum1);

    let mut uniq_l2: Vec<Fp> = Vec::new();
    for &v in &fp2.lambda_sq {
        if uniq_l2.last().map_or(true, |&prev| (v - prev).abs().log10_abs() > -80.0) {
            uniq_l2.push(v);
        }
    }
    let sum_l2: Fp = uniq_l2.iter().copied().fold(Fp::ZERO, |a, b| a + b);
    let mp_sum2 = find_minpoly_lll(sum_l2, 12, 10_000_000_000_000);
    println!("  P2   sum(lam2) = {} -> minpoly: {:?}", sum_l2.to_dec_string(24), mp_sum2);
    for (i, &v) in uniq_l2.iter().enumerate() {
        let mp = find_minpoly_lll(v, 12, 10_000_000_000_000);
        if let Some((deg, ref coeffs, log_r)) = mp {
            println!("  P2   lam[{}]: FOUND deg={} coeffs={:?} (res=10^{:.1})", i, deg, coeffs, log_r);
        }
    }

    println!("\n[3/4] Running pure-Rust 150-digit LLL/PSLQ minimal polynomial search (deg 1..12)...");
    let mut summary_json = String::new();
    summary_json.push_str("{\n");
    summary_json.push_str(&format!("  \"same_orbit\": {},\n", same_orbit));
    summary_json.push_str(&format!("  \"s123_full_512_log10_err\": {:.2},\n", sol1.full_512_log10_err));
    summary_json.push_str(&format!("  \"p2_full_512_log10_err\": {:.2},\n", sol2.full_512_log10_err));
    summary_json.push_str("  \"minpolys_s123_lambda_sq\": [\n");
    for (i, &v) in uniq_l1.iter().enumerate() {
        let mp = find_minpoly_lll(v, 12, 10_000_000_000_000);
        match mp {
            Some((deg, ref coeffs, log_r)) => {
                println!("  S123 lam[{}]: FOUND deg={} coeffs={:?} (res=10^{:.1})", i, deg, coeffs, log_r);
                let comma = if i + 1 < uniq_l1.len() { "," } else { "" };
                summary_json.push_str(&format!(
                    "    {{\"idx\": {}, \"deg\": {}, \"coeffs\": {:?}, \"log10_res\": {:.1}}}{}\n",
                    i, deg, coeffs, log_r, comma
                ));
            }
            None => {
                println!("  S123 lam[{}]: no minpoly found for deg <= 12, max_coeff <= 1e13", i);
                let comma = if i + 1 < uniq_l1.len() { "," } else { "" };
                summary_json.push_str(&format!("    {{\"idx\": {}, \"deg\": null}}{}\n", i, comma));
            }
        }
    }
    summary_json.push_str("  ],\n");

    // Also test non-trivial Gram^2 values (first 6 distinct values in (0.001, 0.999))
    let mut uniq_g1: Vec<Fp> = Vec::new();
    for &v in &fp1.gram_u_sq {
        let vf = v.to_f64();
        if vf > 1e-4 && vf < 0.9999 {
            if uniq_g1.last().map_or(true, |&prev| (v - prev).abs().log10_abs() > -80.0) {
                uniq_g1.push(v);
            }
        }
    }
    println!("  Testing first {} distinct non-trivial G_U^2 values (deg 1..12)...", uniq_g1.len().min(6));
    summary_json.push_str("  \"minpolys_s123_gram_u_sq\": [\n");
    let ng = uniq_g1.len().min(6);
    for i in 0..ng {
        let v = uniq_g1[i];
        let mp = find_minpoly_lll(v, 12, 10_000_000_000_000);
        let comma = if i + 1 < ng { "," } else { "" };
        match mp {
            Some((deg, ref coeffs, log_r)) => {
                println!("  S123 G_U^2[{}] ({}): FOUND deg={} coeffs={:?} (res=10^{:.1})", i, v.to_dec_string(18), deg, coeffs, log_r);
                summary_json.push_str(&format!(
                    "    {{\"idx\": {}, \"val\": \"{}\", \"deg\": {}, \"coeffs\": {:?}, \"log10_res\": {:.1}}}{}\n",
                    i, v.to_dec_string(24), deg, coeffs, log_r, comma
                ));
            }
            None => {
                println!("  S123 G_U^2[{}] ({}): no minpoly deg<=12", i, v.to_dec_string(18));
                summary_json.push_str(&format!(
                    "    {{\"idx\": {}, \"val\": \"{}\", \"deg\": null}}{}\n",
                    i, v.to_dec_string(24), comma
                ));
            }
        }
    }
    summary_json.push_str("  ],\n");

    println!("\n[4/4] Building & verifying 100% exact checked_i128 Krawczyk contraction certificates...");
    let c1 = build_and_verify_krawczyk_cert(
        ans_s123,
        &sol1,
        "runs/20261216-octonion-m76-census-border/results/m76_s123_krawczyk_cert.txt",
    );
    println!(
        "  S123 Krawczyk: VERIFIED={} | dim={} | eta={:.3e} alpha={:.3e} L={:.3e} rho={:.3e} K={:.3e}",
        c1.verified, c1.r_dim, c1.eta_f64, c1.alpha_f64, c1.lip_f64, c1.rho_f64, c1.k_bound_f64
    );
    let c2 = build_and_verify_krawczyk_cert(
        ans_p2,
        &sol2,
        "runs/20261216-octonion-m76-census-border/results/m76_p2_krawczyk_cert.txt",
    );
    println!(
        "  P2   Krawczyk: VERIFIED={} | dim={} | eta={:.3e} alpha={:.3e} L={:.3e} rho={:.3e} K={:.3e}",
        c2.verified, c2.r_dim, c2.eta_f64, c2.alpha_f64, c2.lip_f64, c2.rho_f64, c2.k_bound_f64
    );

    summary_json.push_str(&format!(
        "  \"krawczyk_s123\": {{\"verified\": {}, \"dim\": {}, \"eta\": {:.6e}, \"alpha\": {:.6e}, \"lip\": {:.6e}, \"rho\": {:.6e}, \"K\": {:.6e}}},\n",
        c1.verified, c1.r_dim, c1.eta_f64, c1.alpha_f64, c1.lip_f64, c1.rho_f64, c1.k_bound_f64
    ));
    summary_json.push_str(&format!(
        "  \"krawczyk_p2\": {{\"verified\": {}, \"dim\": {}, \"eta\": {:.6e}, \"alpha\": {:.6e}, \"lip\": {:.6e}, \"rho\": {:.6e}, \"K\": {:.6e}}},\n",
        c2.verified, c2.r_dim, c2.eta_f64, c2.alpha_f64, c2.lip_f64, c2.rho_f64, c2.k_bound_f64
    ));
    summary_json.push_str(&format!("  \"elapsed_s\": {:.2}\n}}\n", t0.elapsed().as_secs_f64()));

    fs::write(
        "runs/20261216-octonion-m76-census-border/results/m76_track1_summary.json",
        summary_json,
    )
    .expect("failed to write m76_track1_summary.json");
    println!("\nTrack 1 finished in {:.2}s. Summary written to runs/20261216-octonion-m76-census-border/results/m76_track1_summary.json", t0.elapsed().as_secs_f64());
}

/// Bound the distance from a finer center to the same fixed point using the
/// original contraction and an exact residual at the finer dyadic center.
pub fn refine_krawczyk_box(
    ans: &Ansatz, rows: &[usize], cols: &[usize], center: &[i128], inverse: &[Vec<i128>],
    refined: &[i128], bounds: &KrawczykBounds,
) -> u128 {
    assert!(bounds.verified);
    assert_eq!(center.len(), refined.len());
    for (i, (&x, &y)) in center.iter().zip(refined).enumerate() {
        let delta_36 = csub(cmul(x, 1 << 8), y).unsigned_abs();
        assert!(delta_36 == 0 || cols.contains(&i));
        assert!(delta_36.checked_mul(1 << 20).unwrap() <= bounds.rho_56);
    }
    let factors: Vec<[[i128; 8]; 3]> = ans.terms.iter().map(|t| {
        std::array::from_fn(|m| std::array::from_fn(|i| {
            t.m[m][i].iter().fold(0, |sum, &(v, c)| cadd(sum, cmul(c as i128, refined[v])))
        }))
    }).collect();
    let residual: Vec<_> = rows.iter().map(|&row| {
        let eq = &ans.active_eqs[row];
        factors.iter().fold(cmul(-i128::from(eq.rhs), 1 << 108), |s, f| {
            cadd(s, cmul(cmul(f[0][eq.a], f[1][eq.b]), f[2][eq.c]))
        })
    }).collect();
    let correction = inverse.iter().map(|row| {
        row.iter().zip(&residual).fold(0, |s, (&y, &f)| cadd(s, cmul(y, f))).unsigned_abs()
    }).max().unwrap();
    // correction is in 2^-(28 + 3*36) units. Round it up to 2^-56,
    // then divide by the exact lower bound on 1 - K and round up again.
    let eta_56 = correction.div_ceil(1 << 80);
    eta_56.checked_mul(1 << 56).unwrap().div_ceil((1 << 56) - bounds.k_56)
}
