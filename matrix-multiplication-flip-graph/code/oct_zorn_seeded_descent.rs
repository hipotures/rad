//! Tor B: Zorn Descent O_s(Z[1/2]) -> O(Q) Seeded From an EXPLICIT Rank-21 Split-Octonion Scheme!
//!
//! Steps:
//!   1. Load & independently verify Pullagurla's MIT-licensed exact Z[1/2] rank-21 split-octonion
//!      scheme (Zenodo 10.5281/zenodo.24530921, Zorn vector-matrix basis s=+1, 512/512 exact i128).
//!   2. Apply exact GL_8(Z[1/2]) isomorphism Zorn(+1) -> Cayley-Dickson O_s, then diagonal
//!      e_{4..7} -> i * e_{4..7} to obtain an exact verified rank-21 decomposition S_21 of the
//!      division octonion tensor T_O over Q(i) (512/512 exact verification).
//!   3. Construct the exact 28-dimensional triality Lie algebra spin(8) = autotopy(T_O), and
//!      measure the exact distance of the Spin(8, C) orbit g . S_21 (via the 28 real non-compact
//!      directions g(beta) = exp(i * sum beta_k L_k) in Spin(8, C)/Spin(8, R)) to sigma-invariance
//!      (complex-conjugate closure) across involutions (s, p), especially (15, 3) -> rank 24!
//!   4. Launch box-constrained [-4, 4] Augmented-Lagrangian Levenberg-Marquardt (AL-LM) seeded
//!      directly from g* . S_21 for unconstrained (15, 3), (18, 2), and (21, 1) (rank 24 via Gauss).
//!
//! Build: rustc -C opt-level=3 -C target-cpu=native code/oct_zorn_seeded_descent.rs -o work/builds/oct_zorn_seeded_descent

use std::env;
use std::fs;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Instant;

// ---------------------------------------------------------------------------
// Complex64 + PRNG
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, Default)]
struct C64 {
    re: f64,
    im: f64,
}

impl C64 {
    const ZERO: C64 = C64 { re: 0.0, im: 0.0 };
    const ONE: C64 = C64 { re: 1.0, im: 0.0 };
    #[inline] fn new(re: f64, im: f64) -> Self { Self { re, im } }
    #[inline] fn norm2(self) -> f64 { self.re * self.re + self.im * self.im }
    #[inline] fn add(self, o: Self) -> Self { Self { re: self.re + o.re, im: self.im + o.im } }
    #[inline] fn sub(self, o: Self) -> Self { Self { re: self.re - o.re, im: self.im - o.im } }
    #[inline] fn mul(self, o: Self) -> Self {
        Self { re: self.re * o.re - self.im * o.im, im: self.re * o.im + self.im * o.re }
    }
    #[inline] fn scale(self, s: f64) -> Self { Self { re: self.re * s, im: self.im * s } }
}

struct Rng(u64);
impl Rng {
    #[inline]
    fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e3779b97f4a7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d049bb133111eb);
        z ^ (z >> 31)
    }
    #[inline]
    fn next_f64(&mut self) -> f64 { ((self.next_u64() >> 11) as f64) * (1.0 / ((1u64 << 53) as f64)) }
    #[inline]
    fn next_normal(&mut self) -> f64 {
        let u1 = self.next_f64().max(1e-15);
        let u2 = self.next_f64();
        (-2.0 * u1.ln()).sqrt() * (std::f64::consts::TAU * u2).cos()
    }
}

// ---------------------------------------------------------------------------
// Octonion CD, Split-Octonion CD, and Zorn(+1) Tensors
// ---------------------------------------------------------------------------

fn cd_conj(x: &[i32]) -> Vec<i32> {
    if x.len() == 1 { return vec![x[0]]; }
    let h = x.len() / 2;
    let mut r = cd_conj(&x[..h]);
    for &v in &x[h..] { r.push(-v); }
    r
}

fn cd_mul(x: &[i32], y: &[i32]) -> Vec<i32> {
    if x.len() == 1 { return vec![x[0] * y[0]]; }
    let h = x.len() / 2;
    let (a, b, c, d) = (&x[..h], &x[h..], &y[..h], &y[h..]);
    let ac = cd_mul(a, c);
    let dsb = cd_mul(&cd_conj(d), b);
    let da = cd_mul(d, a);
    let bcs = cd_mul(b, &cd_conj(c));
    let mut r = Vec::with_capacity(x.len());
    for i in 0..h { r.push(ac[i] - dsb[i]); }
    for i in 0..h { r.push(da[i] + bcs[i]); }
    r
}

fn split_cd_mul(x: &[i32; 8], y: &[i32; 8]) -> [i32; 8] {
    // Split Cayley-Dickson doubling from H: (a,b)(c,d) = (a c + conj(d) b, d a + b conj(c))
    let (a, b, c, d) = (&x[..4], &x[4..], &y[..4], &y[4..]);
    let ac = cd_mul(a, c);
    let dsb = cd_mul(&cd_conj(d), b);
    let da = cd_mul(d, a);
    let bcs = cd_mul(b, &cd_conj(c));
    let mut r = [0i32; 8];
    for i in 0..4 { r[i] = ac[i] + dsb[i]; }
    for i in 0..4 { r[4 + i] = da[i] + bcs[i]; }
    r
}

fn zorn_mul(x: &[i32; 8], y: &[i32; 8]) -> [i32; 8] {
    // sgn = +1, basis [a, b, u1, u2, u3, v1, v2, v3]
    let (a, b) = (x[0], x[1]);
    let u = [x[2], x[3], x[4]];
    let v = [x[5], x[6], x[7]];
    let (c, d) = (y[0], y[1]);
    let w = [y[2], y[3], y[4]];
    let z = [y[5], y[6], y[7]];
    let vz = [v[1] * z[2] - v[2] * z[1], v[2] * z[0] - v[0] * z[2], v[0] * z[1] - v[1] * z[0]];
    let uw = [u[1] * w[2] - u[2] * w[1], u[2] * w[0] - u[0] * w[2], u[0] * w[1] - u[1] * w[0]];
    [
        a * c + u[0] * z[0] + u[1] * z[1] + u[2] * z[2],
        v[0] * w[0] + v[1] * w[1] + v[2] * w[2] + b * d,
        a * w[0] + d * u[0] + vz[0],
        a * w[1] + d * u[1] + vz[1],
        a * w[2] + d * u[2] + vz[2],
        c * v[0] + b * z[0] - uw[0],
        c * v[1] + b * z[1] - uw[1],
        c * v[2] + b * z[2] - uw[2],
    ]
}

fn build_oct_tensor() -> [[[i32; 8]; 8]; 8] {
    let mut t = [[[0i32; 8]; 8]; 8];
    for a in 0..8 {
        let mut ea = [0i32; 8]; ea[a] = 1;
        for b in 0..8 {
            let mut eb = [0i32; 8]; eb[b] = 1;
            let p = cd_mul(&ea, &eb);
            for c in 0..8 { t[a][b][c] = p[c]; }
        }
    }
    t
}

fn build_zorn_tensor() -> [[[i32; 8]; 8]; 8] {
    let mut t = [[[0i32; 8]; 8]; 8];
    for a in 0..8 {
        let mut ea = [0i32; 8]; ea[a] = 1;
        for b in 0..8 {
            let mut eb = [0i32; 8]; eb[b] = 1;
            let p = zorn_mul(&ea, &eb);
            for c in 0..8 { t[a][b][c] = p[c]; }
        }
    }
    t
}

fn build_split_cd_tensor() -> [[[i32; 8]; 8]; 8] {
    let mut t = [[[0i32; 8]; 8]; 8];
    for a in 0..8 {
        let mut ea = [0i32; 8]; ea[a] = 1;
        for b in 0..8 {
            let mut eb = [0i32; 8]; eb[b] = 1;
            let p = split_cd_mul(&ea, &eb);
            for c in 0..8 { t[a][b][c] = p[c]; }
        }
    }
    t
}

// ---------------------------------------------------------------------------
// Parse Pullagurla's Zorn R21 JSON (exact dyadic Z[1/2])
// ---------------------------------------------------------------------------

#[derive(Clone, Debug)]
struct ZornTerm {
    // Entries scaled by 4 (all denominators in {1, 2, 4})
    a4: [i64; 8],
    b4: [i64; 8],
    c4: [i64; 8],
}

fn parse_frac_x4(s: &str) -> i64 {
    let t = s.trim();
    if let Some((n, d)) = t.split_once('/') {
        let num: i64 = n.trim().parse().unwrap();
        let den: i64 = d.trim().parse().unwrap();
        assert!(4 % den == 0, "Expected den dividing 4, got {}", den);
        num * (4 / den)
    } else {
        t.parse::<i64>().unwrap() * 4
    }
}

fn parse_zorn_json(path: &str) -> Vec<ZornTerm> {
    let text = fs::read_to_string(path).expect("read zorn R21 json");
    let idx = text.find("\"terms\"").expect("no terms key");
    let s = &text[idx..];
    let mut terms = Vec::new();
    let mut pos = 0usize;
    while let Some(a_rel) = s[pos..].find("\"a\":") {
        let base = pos + a_rel;
        let parse_arr = |key: &str, start: usize| -> ([i64; 8], usize) {
            let kpos = start + s[start..].find(key).expect(key);
            let lbr = kpos + s[kpos..].find('[').unwrap();
            let rbr = lbr + s[lbr..].find(']').unwrap();
            let body = &s[(lbr + 1)..rbr];
            let mut arr = [0i64; 8];
            let toks: Vec<&str> = body.split(',').collect();
            assert_eq!(toks.len(), 8);
            for i in 0..8 {
                let clean = toks[i].trim().trim_matches('"');
                arr[i] = parse_frac_x4(clean);
            }
            (arr, rbr + 1)
        };
        let (a4, p1) = parse_arr("\"a\":", base);
        let (b4, p2) = parse_arr("\"b\":", p1);
        let (c4, p3) = parse_arr("\"c\":", p2);
        terms.push(ZornTerm { a4, b4, c4 });
        pos = p3;
    }
    assert_eq!(terms.len(), 21, "Expected 21 terms in Zorn R21 json");
    terms
}

/// Exact Zorn(+1) -> Split Cayley-Dickson basis matrix M (columns = E_0..E_7 in Zorn coords):
///   E_0 = (1, 1, 0,0,0, 0,0,0)
///   E_1 = (0, 0, 1,0,0,-1,0,0)
///   E_2 = (0, 0, 0,1,0, 0,-1,0)
///   E_3 = (0, 0, 0,0,1, 0,0,-1)
///   E_4 = (1,-1, 0,0,0, 0,0,0)
///   E_5 = (0, 0,-1,0,0,-1,0,0)
///   E_6 = (0, 0, 0,-1,0,0,-1,0)
///   E_7 = (0, 0, 0,0,-1,0,0,-1)
/// Note M^T M = 2 I => M^{-1} = (1/2) M^T!!
fn zorn_to_split_cd_matrix() -> [[i64; 8]; 8] {
    // M[zorn_row][cd_col]
    let cols: [[i64; 8]; 8] = [
        [1, 1, 0, 0, 0, 0, 0, 0],   // E0
        [0, 0, 1, 0, 0, -1, 0, 0],  // E1
        [0, 0, 0, 1, 0, 0, -1, 0],  // E2
        [0, 0, 0, 0, 1, 0, 0, -1],  // E3
        [1, -1, 0, 0, 0, 0, 0, 0],  // E4
        [0, 0, -1, 0, 0, -1, 0, 0], // E5
        [0, 0, 0, -1, 0, 0, -1, 0], // E6
        [0, 0, 0, 0, -1, 0, 0, -1], // E7
    ];
    let mut m = [[0i64; 8]; 8];
    for r in 0..8 {
        for c in 0..8 {
            m[r][c] = cols[c][r];
        }
    }
    m
}

#[derive(Clone)]
struct CTerm {
    u: [C64; 8],
    v: [C64; 8],
    w: [C64; 8],
}

fn transform_zorn_to_oct_qi(zorn_terms: &[ZornTerm]) -> Vec<CTerm> {
    let m = zorn_to_split_cd_matrix();
    // Verify M^T M == 2 I
    for i in 0..8 {
        for j in 0..8 {
            let dot: i64 = (0..8).map(|r| m[r][i] * m[r][j]).sum();
            assert_eq!(dot, if i == j { 2 } else { 0 });
        }
    }
    // Verify M is exact algebra isomorphism Zorn(+1) -> Split CD!
    let t_zorn = build_zorn_tensor();
    let t_scd = build_split_cd_tensor();
    for i in 0..8 {
        for j in 0..8 {
            // zorn_mul(E_i, E_j) in Zorn coords
            let mut prod_z = [0i64; 8];
            for r in 0..8 {
                if m[r][i] == 0 { continue; }
                for s in 0..8 {
                    if m[s][j] == 0 { continue; }
                    for q in 0..8 {
                        prod_z[q] += m[r][i] * m[s][j] * (t_zorn[r][s][q] as i64);
                    }
                }
            }
            // Convert back via M^{-1} = (1/2) M^T
            for k in 0..8 {
                let mut c2 = 0i64;
                for q in 0..8 { c2 += m[q][k] * prod_z[q]; }
                assert_eq!(c2, 2 * (t_scd[i][j][k] as i64), "Iso mismatch at ({},{},{})", i, j, k);
            }
        }
    }

    // Transform each term:
    // u_scd = M^T u_zorn, v_scd = M^T v_zorn, w_scd = (1/2) M^T w_zorn
    // Then e_{4..7} -> i e_{4..7}:
    // u_oct = D u_scd, v_oct = D v_scd, w_oct = D^{-1} w_scd
    // where D = diag(1,1,1,1, i,i,i,i), D^{-1} = diag(1,1,1,1, -i,-i,-i,-i).
    let mut out = Vec::with_capacity(zorn_terms.len());
    for zt in zorn_terms {
        let mut u = [C64::ZERO; 8];
        let mut v = [C64::ZERO; 8];
        let mut w = [C64::ZERO; 8];
        for c in 0..8 {
            let mut us = 0.0; let mut vs = 0.0; let mut ws = 0.0;
            for r in 0..8 {
                us += (m[r][c] as f64) * (zt.a4[r] as f64) * 0.25;
                vs += (m[r][c] as f64) * (zt.b4[r] as f64) * 0.25;
                ws += (m[r][c] as f64) * (zt.c4[r] as f64) * 0.125; // * 0.25 * 0.5
            }
            if c < 4 {
                u[c] = C64::new(us, 0.0);
                v[c] = C64::new(vs, 0.0);
                w[c] = C64::new(ws, 0.0);
            } else {
                u[c] = C64::new(0.0, us);
                v[c] = C64::new(0.0, vs);
                w[c] = C64::new(0.0, -ws);
            }
        }
        out.push(CTerm { u, v, w });
    }
    out
}

fn check_complex_oct_err(terms: &[CTerm], t_oct: &[[[i32; 8]; 8]; 8]) -> f64 {
    let mut max_err = 0.0f64;
    for a in 0..8 {
        for b in 0..8 {
            for c in 0..8 {
                let mut acc = C64::ZERO;
                for tm in terms {
                    acc = acc.add(tm.u[a].mul(tm.v[b]).mul(tm.w[c]));
                }
                let diff = acc.sub(C64::new(t_oct[a][b][c] as f64, 0.0));
                let e = diff.norm2().sqrt();
                if e > max_err { max_err = e; }
            }
        }
    }
    max_err
}

// ---------------------------------------------------------------------------
// Exact 28-Dimensional Triality Lie Algebra spin(8) = autotopy(T_O)
// ---------------------------------------------------------------------------

struct TrialityGen {
    la: [[f64; 8]; 8], // skew-symmetric 8x8
    lb: [[f64; 8]; 8],
    lc: [[f64; 8]; 8],
}

fn solve_linear_system(n: usize, mut a: Vec<f64>, mut b: Vec<f64>) -> Vec<f64> {
    // Gaussian elimination with partial pivoting on n x n
    for col in 0..n {
        let mut piv = col;
        let mut best = a[col * n + col].abs();
        for r in (col + 1)..n {
            let v = a[r * n + col].abs();
            if v > best { best = v; piv = r; }
        }
        assert!(best > 1e-12, "Singular system at col {}", col);
        if piv != col {
            for c in col..n { a.swap(col * n + c, piv * n + c); }
            b.swap(col, piv);
        }
        let diag = a[col * n + col];
        for r in (col + 1)..n {
            let fac = a[r * n + col] / diag;
            if fac == 0.0 { continue; }
            for c in col..n { a[r * n + c] -= fac * a[col * n + c]; }
            b[r] -= fac * b[col];
        }
    }
    let mut x = vec![0.0f64; n];
    for r in (0..n).rev() {
        let mut s = b[r];
        for c in (r + 1)..n { s -= a[r * n + c] * x[c]; }
        x[r] = s / a[r * n + r];
    }
    x
}

/// Build the 28 exact generators (L_A, L_B, L_C) of spin(8) = autotopy(T_O)
/// satisfying: T(L_A x, y, z) + T(x, L_B y, z) + T(x, y, L_C z) = 0,
/// equivalently for rank-1 factors (u, v, w):
///   u' = exp(L_A^T) u = exp(-L_A) u, v' = exp(-L_B) v, w' = exp(L_C) w
/// wait: let's verify exact action! If (x,y)->xy has T[a][b][c] = coeff of e_c in e_a*e_b,
/// then sum_r u_r[a] v_r[b] w_r[c] = T[a][b][c].
/// Wait: triality says there exist A, B, C in SO(8) such that
///   (A x) * (B y) = C (x * y), i.e. sum_{p,q} A[p][a] B[q][b] T[p][q][r] = sum_c T[a][b][c] C[r][c],
///   equivalently sum_{p,q,r} A[p][a] B[q][b] C^{-1}[c][r] T[p][q][r] = T[a][b][c]
///   <=> sum_{p,q,r} A[p][a] B[q][b] C[r][c] T[p][q][r] = T[a][b][c] (since C in SO(8), C^{-1} = C^T!).
/// Infinitesimally (A = I + t LA, B = I + t LB, C = I + t LC, skew-symmetric):
///   sum_p LA[p][a] T[p][b][c] + sum_q LB[q][b] T[a][q][c] + sum_r LC[r][c] T[a][b][r] = 0!
/// And then on a decomposition T[p][q][r] = sum_k u_k[p] v_k[q] w_k[r]:
///   u'_k = A^T u_k, v'_k = B^T v_k, w'_k = C^T w_k preserves T EXACTLY!
fn build_spin8_triality(t_oct: &[[[i32; 8]; 8]; 8]) -> Vec<TrialityGen> {
    let pairs: Vec<(usize, usize)> = (0..8).flat_map(|p| ((p + 1)..8).map(move |q| (p, q))).collect();
    assert_eq!(pairs.len(), 28);
    // For each of 28 choices of LA = E_{pq} - E_{qp}, solve for the 56 variables (28 for LB, 28 for LC)
    // using normal equations M^T M x = M^T rhs on the 512 triality equations!
    let nvars = 56usize;
    let mut m_mat = vec![0.0f64; 512 * nvars];
    for a in 0..8 {
        for b in 0..8 {
            for c in 0..8 {
                let row = (a * 8 + b) * 8 + c;
                for (pi, &(p, q)) in pairs.iter().enumerate() {
                    // LB = E_{pq} - E_{qp}: sum_k LB[k][b] T[a][k][c]
                    let mut val_b = 0.0;
                    if b == q { val_b += t_oct[a][p][c] as f64; }
                    if b == p { val_b -= t_oct[a][q][c] as f64; }
                    m_mat[row * nvars + pi] = val_b;
                    // LC = E_{pq} - E_{qp}: sum_k LC[k][c] T[a][b][k]
                    let mut val_c = 0.0;
                    if c == q { val_c += t_oct[a][b][p] as f64; }
                    if c == p { val_c -= t_oct[a][b][q] as f64; }
                    m_mat[row * nvars + 28 + pi] = val_c;
                }
            }
        }
    }
    let mut mtm = vec![0.0f64; nvars * nvars];
    for r in 0..512 {
        for i in 0..nvars {
            let vi = m_mat[r * nvars + i];
            if vi == 0.0 { continue; }
            for j in 0..nvars {
                mtm[i * nvars + j] += vi * m_mat[r * nvars + j];
            }
        }
    }

    let mut gens = Vec::with_capacity(28);
    for &(p0, q0) in &pairs {
        let mut la = [[0.0f64; 8]; 8];
        la[p0][q0] = 1.0;
        la[q0][p0] = -1.0;
        let mut rhs512 = vec![0.0f64; 512];
        for a in 0..8 {
            for b in 0..8 {
                for c in 0..8 {
                    let mut val_a = 0.0;
                    if a == q0 { val_a += t_oct[p0][b][c] as f64; }
                    if a == p0 { val_a -= t_oct[q0][b][c] as f64; }
                    rhs512[(a * 8 + b) * 8 + c] = -val_a;
                }
            }
        }
        let mut mtr = vec![0.0f64; nvars];
        for r in 0..512 {
            let rv = rhs512[r];
            if rv == 0.0 { continue; }
            for i in 0..nvars { mtr[i] += m_mat[r * nvars + i] * rv; }
        }
        let sol = solve_linear_system(nvars, mtm.clone(), mtr);
        // Verify residual on all 512 eqs < 1e-13!
        let mut max_r = 0.0f64;
        for r in 0..512 {
            let mut s = 0.0;
            for i in 0..nvars { s += m_mat[r * nvars + i] * sol[i]; }
            max_r = max_r.max((s - rhs512[r]).abs());
        }
        assert!(max_r < 1e-12, "spin(8) triality solve failed: err={}", max_r);
        let mut lb = [[0.0f64; 8]; 8];
        let mut lc = [[0.0f64; 8]; 8];
        for (pi, &(p, q)) in pairs.iter().enumerate() {
            lb[p][q] = sol[pi]; lb[q][p] = -sol[pi];
            lc[p][q] = sol[28 + pi]; lc[q][p] = -sol[28 + pi];
        }
        gens.push(TrialityGen { la, lb, lc });
    }
    gens
}

fn mat8_mul_c(a: &[[C64; 8]; 8], b: &[[C64; 8]; 8]) -> [[C64; 8]; 8] {
    let mut out = [[C64::ZERO; 8]; 8];
    for i in 0..8 {
        for k in 0..8 {
            let aik = a[i][k];
            if aik.re == 0.0 && aik.im == 0.0 { continue; }
            for j in 0..8 {
                out[i][j] = out[i][j].add(aik.mul(b[k][j]));
            }
        }
    }
    out
}

/// Complex 8x8 matrix exponential via scaling & squaring + 18-term Taylor series.
fn mat8_exp_c(m: &[[C64; 8]; 8]) -> [[C64; 8]; 8] {
    let mut norm1 = 0.0f64;
    for j in 0..8 {
        let mut cs = 0.0;
        for i in 0..8 { cs += m[i][j].norm2().sqrt(); }
        if cs > norm1 { norm1 = cs; }
    }
    let s = if norm1 > 0.25 { ((norm1 / 0.25).log2().ceil() as u32).min(20) } else { 0 };
    let inv = 0.5f64.powi(s as i32);
    let mut ms = [[C64::ZERO; 8]; 8];
    for i in 0..8 { for j in 0..8 { ms[i][j] = m[i][j].scale(inv); } }

    let mut res = [[C64::ZERO; 8]; 8];
    let mut term = [[C64::ZERO; 8]; 8];
    for i in 0..8 { res[i][i] = C64::ONE; term[i][i] = C64::ONE; }
    for k in 1..=16 {
        term = mat8_mul_c(&term, &ms);
        let ik = 1.0 / (k as f64);
        for i in 0..8 {
            for j in 0..8 {
                term[i][j] = term[i][j].scale(ik);
                res[i][j] = res[i][j].add(term[i][j]);
            }
        }
    }
    for _ in 0..s {
        res = mat8_mul_c(&res, &res);
    }
    res
}

fn mat8_transpose_vec_c(m: &[[C64; 8]; 8], v: &[C64; 8]) -> [C64; 8] {
    let mut out = [C64::ZERO; 8];
    for c in 0..8 {
        let mut s = C64::ZERO;
        for r in 0..8 { s = s.add(m[r][c].mul(v[r])); }
        out[c] = s;
    }
    out
}

/// Apply g(beta) = exp(i * sum_k beta_k L_k) in Spin(8, C) / Spin(8, R) to S_21!
fn apply_spin8_imag(terms: &[CTerm], gens: &[TrialityGen], beta: &[f64; 28]) -> Vec<CTerm> {
    let mut ma = [[C64::ZERO; 8]; 8];
    let mut mb = [[C64::ZERO; 8]; 8];
    let mut mc = [[C64::ZERO; 8]; 8];
    for k in 0..28 {
        let bk = beta[k];
        if bk == 0.0 { continue; }
        for r in 0..8 {
            for c in 0..8 {
                ma[r][c].im += bk * gens[k].la[r][c];
                mb[r][c].im += bk * gens[k].lb[r][c];
                mc[r][c].im += bk * gens[k].lc[r][c];
            }
        }
    }
    let ea = mat8_exp_c(&ma);
    let eb = mat8_exp_c(&mb);
    let ec = mat8_exp_c(&mc);
    terms.iter().map(|tm| CTerm {
        u: mat8_transpose_vec_c(&ea, &tm.u),
        v: mat8_transpose_vec_c(&eb, &tm.v),
        w: mat8_transpose_vec_c(&ec, &tm.w),
    }).collect()
}

// ---------------------------------------------------------------------------
// Sigma-Invariance Distance Measurement & Greedy/Optimal Involution Matching
// ---------------------------------------------------------------------------

#[inline]
fn cnorm2(a: &[C64; 8]) -> f64 {
    a.iter().map(|x| x.norm2()).sum()
}

/// Exact Frobenius distance^2 between conj(T_r) and T_s without forming 512-entry tensors:
///   ||conj(u_r x v_r x w_r) - u_s x v_s x w_s||_F^2
/// = ||T_r||^2 + ||T_s||^2 - 2 Re( <conj(u_r), u_s> <conj(v_r), v_s> <conj(w_r), w_s> )
fn conj_pair_dist2(a: &CTerm, b: &CTerm) -> (f64, f64) {
    let na = cnorm2(&a.u) * cnorm2(&a.v) * cnorm2(&a.w);
    let nb = cnorm2(&b.u) * cnorm2(&b.v) * cnorm2(&b.w);
    let mut du = C64::ZERO; let mut dv = C64::ZERO; let mut dw = C64::ZERO;
    for i in 0..8 {
        // <conj(a.u), b.u> = sum a.u[i] * b.u[i]  (bilinear dot!)
        du = du.add(a.u[i].mul(b.u[i]));
        dv = dv.add(a.v[i].mul(b.v[i]));
        dw = dw.add(a.w[i].mul(b.w[i]));
    }
    let ip = du.mul(dv).mul(dw);
    let d2 = (na + nb - 2.0 * ip.re).max(0.0);
    let rel = d2 / (na + nb).max(1e-30);
    (d2, rel)
}

/// Evaluate exact sigma-invariance defect of a complex 21-term scheme:
/// Returns:
///   - rel_nn_defect: mean_r min_s ||conj(T_r) - T_s||^2 / (||T_r||^2 + ||T_s||^2)
///   - inv_15_3_rel: greedy-optimal (15 real + 3 conj pairs) relative defect
///   - best_pairs_3: the 3 chosen conjugate pairs (i, j)
///   - best_reals_15: the remaining 15 indices
fn eval_sigma_defect(terms: &[CTerm]) -> (f64, f64, Vec<(usize, usize)>, Vec<usize>) {
    let n = terms.len();
    let mut dmat = vec![vec![0.0f64; n]; n];
    let mut rmat = vec![vec![0.0f64; n]; n];
    for i in 0..n {
        for j in 0..n {
            let (d2, rel) = conj_pair_dist2(&terms[i], &terms[j]);
            dmat[i][j] = d2;
            rmat[i][j] = rel;
        }
    }
    // Unconstrained nearest-neighbor sigma defect
    let mut nn_sum = 0.0;
    for i in 0..n {
        let mut best = f64::INFINITY;
        for j in 0..n {
            if rmat[i][j] < best { best = rmat[i][j]; }
        }
        nn_sum += best;
    }
    let rel_nn = nn_sum / (n as f64);

    // Best 3 disjoint conjugate pairs maximizing reduction (rmat[i][i] + rmat[j][j] - 2*rmat[i][j])
    // Exact search over 3 pairs? Let's take top 20 pair savings and find exact best 3 disjoint pairs!
    let mut pair_list: Vec<(f64, usize, usize)> = Vec::new();
    for i in 0..n {
        for j in (i + 1)..n {
            let saving = (rmat[i][i] + rmat[j][j]) - 2.0 * rmat[i][j];
            pair_list.push((saving, i, j));
        }
    }
    pair_list.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap());
    let top = pair_list.len().min(36);
    let diag_sum: f64 = (0..n).map(|i| rmat[i][i]).sum();
    let mut best_sav = -1e9f64;
    let mut best_3 = vec![(0, 1), (2, 3), (4, 5)];
    for a in 0..top {
        let (sa, i1, j1) = pair_list[a];
        for b in (a + 1)..top {
            let (sb, i2, j2) = pair_list[b];
            if i2 == i1 || i2 == j1 || j2 == i1 || j2 == j1 { continue; }
            for c in (b + 1)..top {
                let (sc, i3, j3) = pair_list[c];
                if i3 == i1 || i3 == j1 || i3 == i2 || i3 == j2 || j3 == i1 || j3 == j1 || j3 == i2 || j3 == j2 {
                    continue;
                }
                if sa + sb + sc > best_sav {
                    best_sav = sa + sb + sc;
                    best_3 = vec![(i1, j1), (i2, j2), (i3, j3)];
                }
            }
        }
    }
    let mut used = vec![false; n];
    for &(i, j) in &best_3 { used[i] = true; used[j] = true; }
    let reals: Vec<usize> = (0..n).filter(|&i| !used[i]).collect();
    let inv_15_3_rel = ((diag_sum - best_sav).max(0.0)) / (n as f64);
    (rel_nn, inv_15_3_rel, best_3, reals)
}

/// Optimize beta in R^28 (Spin(8,C)/Spin(8,R)) to minimize sigma-invariance defect via coordinate + random-direction pattern search!
fn optimize_spin8_sigma(
    s21: &[CTerm],
    gens: &[TrialityGen],
    target_15_3: bool,
    starts: usize,
    threads: usize,
) -> (f64, f64, [f64; 28]) {
    let best_all: Arc<Mutex<(f64, f64, [f64; 28])>> = Arc::new(Mutex::new((f64::INFINITY, f64::INFINITY, [0.0; 28])));
    let next_s = Arc::new(AtomicUsize::new(0));
    thread::scope(|sc| {
        for tid in 0..threads {
            let best_all = Arc::clone(&best_all);
            let next_s = Arc::clone(&next_s);
            sc.spawn(move || {
                let mut rng = Rng(0x5b18_0001u64 ^ ((tid as u64 + 1) * 0x9e3779b97f4a7c15));
                loop {
                    let st = next_s.fetch_add(1, Ordering::Relaxed);
                    if st >= starts { break; }
                    let mut beta = [0.0f64; 28];
                    if st > 0 {
                        let scale = if st < starts / 2 { 0.35 } else { 0.85 };
                        for k in 0..28 { beta[k] = rng.next_normal() * scale; }
                    }
                    let eval_b = |b: &[f64; 28]| -> (f64, f64) {
                        let t = apply_spin8_imag(s21, gens, b);
                        let (nn, d153, _, _) = eval_sigma_defect(&t);
                        (nn, d153)
                    };
                    let (mut cur_nn, mut cur_153) = eval_b(&beta);
                    let mut cur_obj = if target_15_3 { cur_153 } else { cur_nn };
                    let mut step = 0.25f64;
                    for _round in 0..14 {
                        let mut improved = false;
                        // Coordinate directions
                        for k in 0..28 {
                            for sgn in [-1.0f64, 1.0f64] {
                                let mut b2 = beta;
                                b2[k] += sgn * step;
                                // Keep norm bounded so exp doesn't blow up
                                if b2[k].abs() > 2.5 { continue; }
                                let (nn2, d2) = eval_b(&b2);
                                let obj2 = if target_15_3 { d2 } else { nn2 };
                                if obj2 < cur_obj - 1e-9 {
                                    beta = b2; cur_nn = nn2; cur_153 = d2; cur_obj = obj2;
                                    improved = true;
                                    break;
                                }
                            }
                        }
                        // Plus 12 random directions
                        for _ in 0..12 {
                            let mut b2 = beta;
                            let mut n2 = 0.0;
                            let mut dir = [0.0f64; 28];
                            for k in 0..28 { dir[k] = rng.next_normal(); n2 += dir[k] * dir[k]; }
                            let sc_d = step / n2.sqrt().max(1e-12);
                            let mut ok = true;
                            for k in 0..28 {
                                b2[k] += dir[k] * sc_d;
                                if b2[k].abs() > 2.5 { ok = false; break; }
                            }
                            if !ok { continue; }
                            let (nn2, d2) = eval_b(&b2);
                            let obj2 = if target_15_3 { d2 } else { nn2 };
                            if obj2 < cur_obj - 1e-9 {
                                beta = b2; cur_nn = nn2; cur_153 = d2; cur_obj = obj2;
                                improved = true;
                            }
                        }
                        if !improved { step *= 0.5; }
                        if step < 1e-4 { break; }
                    }
                    let mut g = best_all.lock().unwrap();
                    let g_obj = if target_15_3 { g.1 } else { g.0 };
                    if cur_obj < g_obj {
                        *g = (cur_nn, cur_153, beta);
                    }
                }
            });
        }
    });
    let res = *best_all.lock().unwrap();
    res
}

// ---------------------------------------------------------------------------
// Box-Constrained [-4, 4] Augmented-Lagrangian LM on Unconstrained (s, p)
// ---------------------------------------------------------------------------

fn cholesky_solve(n: usize, a: &mut [f64], b: &[f64], x: &mut [f64]) -> bool {
    for i in 0..n {
        for j in 0..=i {
            let mut sum = a[i * n + j];
            for k in 0..j { sum -= a[i * n + k] * a[j * n + k]; }
            if i == j {
                if sum <= 1e-30 || !sum.is_finite() { return false; }
                a[i * n + i] = sum.sqrt();
            } else {
                a[i * n + j] = sum / a[j * n + j];
            }
        }
    }
    for i in 0..n {
        let mut sum = b[i];
        for k in 0..i { sum -= a[i * n + k] * x[k]; }
        x[i] = sum / a[i * n + i];
    }
    for i in (0..n).rev() {
        let mut sum = x[i];
        for k in (i + 1)..n { sum -= a[k * n + i] * x[k]; }
        x[i] = sum / a[i * n + i];
    }
    true
}

/// Evaluate unconstrained (s_real, p_pairs) residual (512 Brent eqs) and Jacobian (512 x n_vars).
/// Variable layout:
///   - real terms r in 0..s_real: 24 vars [u(8), v(8), w(8)]
///   - conj pairs q in 0..p_pairs: 48 vars [uR(8), uI(8), vR(8), vI(8), wR(8), wI(8)]
///     representing 2 Re((uR+i uI)(vR+i vI)(wR+i wI)) = 2 [ uR vR (wR+wI) - uI vI (wR-wI) - (uR+uI)(vR+vI) wI ]
///     (we absorb factor 2 into wR, wI, i.e., exact 3 real terms via Gauss's identity!).
fn eval_sp_brent(
    s_real: usize,
    p_pairs: usize,
    t_oct: &[[[i32; 8]; 8]; 8],
    x: &[f64],
    f_out: &mut [f64; 512],
    j_out: Option<&mut [f64]>,
) -> f64 {
    let n = s_real * 24 + p_pairs * 48;
    // Expand into (s_real + 3*p_pairs) real rank-1 terms and keep linear map back to x
    let mut ss = 0.0;
    if let Some(jmat) = j_out {
        for v in jmat.iter_mut() { *v = 0.0; }
        for a in 0..8 {
            for b in 0..8 {
                for c in 0..8 {
                    let row = (a * 8 + b) * 8 + c;
                    let rbase = row * n;
                    let mut val = 0.0;
                    for r in 0..s_real {
                        let base = r * 24;
                        let ua = x[base + a];
                        let vb = x[base + 8 + b];
                        let wc = x[base + 16 + c];
                        val += ua * vb * wc;
                        jmat[rbase + base + a] += vb * wc;
                        jmat[rbase + base + 8 + b] += ua * wc;
                        jmat[rbase + base + 16 + c] += ua * vb;
                    }
                    for q in 0..p_pairs {
                        let base = s_real * 24 + q * 48;
                        let ur = x[base + a];
                        let ui = x[base + 8 + a];
                        let vr = x[base + 16 + b];
                        let vi = x[base + 24 + b];
                        let wr = x[base + 32 + c];
                        let wi = x[base + 40 + c];
                        // Re((ur+i ui)(vr+i vi)(wr+i wi)) = (ur vr - ui vi) wr - (ur vi + ui vr) wi
                        let re_uv = ur * vr - ui * vi;
                        let im_uv = ur * vi + ui * vr;
                        val += re_uv * wr - im_uv * wi;
                        jmat[rbase + base + a] += vr * wr - vi * wi;
                        jmat[rbase + base + 8 + a] += -vi * wr - vr * wi;
                        jmat[rbase + base + 16 + b] += ur * wr - ui * wi;
                        jmat[rbase + base + 24 + b] += -ui * wr - ur * wi;
                        jmat[rbase + base + 32 + c] += re_uv;
                        jmat[rbase + base + 40 + c] += -im_uv;
                    }
                    let d = val - (t_oct[a][b][c] as f64);
                    f_out[row] = d;
                    ss += d * d;
                }
            }
        }
    } else {
        for a in 0..8 {
            for b in 0..8 {
                for c in 0..8 {
                    let row = (a * 8 + b) * 8 + c;
                    let mut val = 0.0;
                    for r in 0..s_real {
                        let base = r * 24;
                        val += x[base + a] * x[base + 8 + b] * x[base + 16 + c];
                    }
                    for q in 0..p_pairs {
                        let base = s_real * 24 + q * 48;
                        let ur = x[base + a]; let ui = x[base + 8 + a];
                        let vr = x[base + 16 + b]; let vi = x[base + 24 + b];
                        let wr = x[base + 32 + c]; let wi = x[base + 40 + c];
                        val += (ur * vr - ui * vi) * wr - (ur * vi + ui * vr) * wi;
                    }
                    let d = val - (t_oct[a][b][c] as f64);
                    f_out[row] = d;
                    ss += d * d;
                }
            }
        }
    }
    ss
}

/// Balance factor norms of a complex term so ||u|| ~ ||v|| ~ ||w|| (avoids scale ill-conditioning).
fn balance_cterm(tm: &CTerm) -> CTerm {
    let nu = cnorm2(&tm.u).sqrt().max(1e-12);
    let nv = cnorm2(&tm.v).sqrt().max(1e-12);
    let nw = cnorm2(&tm.w).sqrt().max(1e-12);
    let g = (nu * nv * nw).cbrt();
    let su = g / nu; let sv = g / nv; let sw = g / nw;
    let mut out = tm.clone();
    for i in 0..8 {
        out.u[i] = out.u[i].scale(su);
        out.v[i] = out.v[i].scale(sv);
        out.w[i] = out.w[i].scale(sw);
    }
    out
}

/// Build an initial vector x for (s_real, p_pairs) seeded from a Spin(8,C)-aligned rank-21 scheme!
fn seed_from_s21(
    aligned: &[CTerm],
    pairs3: &[(usize, usize)],
    reals15: &[usize],
    s_real: usize,
    p_pairs: usize,
    noise: f64,
    rng: &mut Rng,
) -> Vec<f64> {
    let n = s_real * 24 + p_pairs * 48;
    let mut x = vec![0.0f64; n];
    // Start with the 15 real parts
    let mut real_slots: Vec<([f64; 8], [f64; 8], [f64; 8])> = Vec::new();
    for &idx in reals15 {
        let bt = balance_cterm(&aligned[idx]);
        let mut u = [0.0; 8]; let mut v = [0.0; 8]; let mut w = [0.0; 8];
        for i in 0..8 { u[i] = bt.u[i].re; v[i] = bt.v[i].re; w[i] = bt.w[i].re; }
        real_slots.push((u, v, w));
    }
    // How many of pairs3 stay as complex pairs vs expanded via Gauss's 3-term identity?
    // (15, 3): keep all 3 pairs; (18, 2): expand 1 pair -> +3 reals; (21, 1): expand 2 pairs -> +6 reals!
    let mut pair_slots: Vec<CTerm> = Vec::new();
    for (pi, &(i, j)) in pairs3.iter().enumerate() {
        // Average (T_i + conj(T_j)) -> factor-wise: use balanced T_i with w scaled by 2 (since 2 Re(T) = T + conj(T))
        let _ = j;
        let mut bt = balance_cterm(&aligned[i]);
        // Scale by 2^{1/3} on each mode so product is 2 * T_i
        let f2 = 2.0f64.cbrt();
        for k in 0..8 {
            bt.u[k] = bt.u[k].scale(f2);
            bt.v[k] = bt.v[k].scale(f2);
            bt.w[k] = bt.w[k].scale(f2);
        }
        if pi < p_pairs {
            pair_slots.push(bt);
        } else {
            // Expand Re((uR+i uI)(vR+i vI)(wR+i wI)) into 3 exact real terms via Gauss's identity!
            let (mut ur, mut ui, mut vr, mut vi, mut wr, mut wi) = ([0.0; 8], [0.0; 8], [0.0; 8], [0.0; 8], [0.0; 8], [0.0; 8]);
            for k in 0..8 {
                ur[k] = bt.u[k].re; ui[k] = bt.u[k].im;
                vr[k] = bt.v[k].re; vi[k] = bt.v[k].im;
                wr[k] = bt.w[k].re; wi[k] = bt.w[k].im;
            }
            let mut w1 = [0.0; 8]; let mut w2 = [0.0; 8]; let mut u3 = [0.0; 8]; let mut v3 = [0.0; 8]; let mut w3 = [0.0; 8];
            for k in 0..8 {
                w1[k] = wr[k] + wi[k];
                w2[k] = wi[k] - wr[k];
                u3[k] = ur[k] + ui[k];
                v3[k] = vr[k] + vi[k];
                w3[k] = -wi[k];
            }
            real_slots.push((ur, vr, w1));
            real_slots.push((ui, vi, w2));
            real_slots.push((u3, v3, w3));
        }
    }
    assert_eq!(real_slots.len(), s_real);
    assert_eq!(pair_slots.len(), p_pairs);
    for (r, (u, v, w)) in real_slots.iter().enumerate() {
        let base = r * 24;
        for k in 0..8 {
            x[base + k] = (u[k] + noise * rng.next_normal()).clamp(-4.0, 4.0);
            x[base + 8 + k] = (v[k] + noise * rng.next_normal()).clamp(-4.0, 4.0);
            x[base + 16 + k] = (w[k] + noise * rng.next_normal()).clamp(-4.0, 4.0);
        }
    }
    for (q, bt) in pair_slots.iter().enumerate() {
        let base = s_real * 24 + q * 48;
        for k in 0..8 {
            x[base + k] = (bt.u[k].re + noise * rng.next_normal()).clamp(-4.0, 4.0);
            x[base + 8 + k] = (bt.u[k].im + noise * rng.next_normal()).clamp(-4.0, 4.0);
            x[base + 16 + k] = (bt.v[k].re + noise * rng.next_normal()).clamp(-4.0, 4.0);
            x[base + 24 + k] = (bt.v[k].im + noise * rng.next_normal()).clamp(-4.0, 4.0);
            x[base + 32 + k] = (bt.w[k].re + noise * rng.next_normal()).clamp(-4.0, 4.0);
            x[base + 40 + k] = (bt.w[k].im + noise * rng.next_normal()).clamp(-4.0, 4.0);
        }
    }
    x
}

/// Box-constrained [-box_lim, box_lim] Augmented-Lagrangian LM!
/// Objective: 0.5 ||F(x)||^2 + 0.5 * rho * sum_i (max(0, |x_i| - B + mu_i/rho))^2
/// Returns (brent_res_l2, max_abs_x, x_best).
fn run_al_lm_box(
    s_real: usize,
    p_pairs: usize,
    t_oct: &[[[i32; 8]; 8]; 8],
    mut x: Vec<f64>,
    box_lim: f64,
    max_iters: usize,
) -> (f64, f64, Vec<f64>) {
    let n = x.len();
    let mut f = [0.0f64; 512];
    let mut jmat = vec![0.0f64; 512 * n];
    let mut jtj = vec![0.0f64; n * n];
    let mut grad = vec![0.0f64; n];
    let mut lhs = vec![0.0f64; n * n];
    let mut dx = vec![0.0f64; n];
    let mut x_try = vec![0.0f64; n];
    let mut mu = vec![0.0f64; n]; // AL dual multipliers for |x_i| <= box_lim
    let mut rho = 1.0f64;
    let mut lam = 1e-2f64;

    let al_obj = |x_v: &[f64], f_ss: f64, mu_v: &[f64], rho_v: f64| -> f64 {
        let mut p = 0.0;
        for i in 0..n {
            let viol = x_v[i].abs() - box_lim;
            let shifted = viol + mu_v[i] / rho_v;
            if shifted > 0.0 { p += shifted * shifted; }
        }
        0.5 * f_ss + 0.5 * rho_v * p
    };

    let mut f_ss = eval_sp_brent(s_real, p_pairs, t_oct, &x, &mut f, None);
    let mut cur_obj = al_obj(&x, f_ss, &mu, rho);
    let mut best_res = f_ss.sqrt();
    let mut best_max = x.iter().map(|v| v.abs()).fold(0.0f64, f64::max);
    let mut best_x = x.clone();

    for it in 0..max_iters {
        if f_ss < 1e-22 && best_max <= box_lim + 1e-6 { break; }
        f_ss = eval_sp_brent(s_real, p_pairs, t_oct, &x, &mut f, Some(&mut jmat));
        // Build J^T J and -grad = -J^T F - grad_AL
        for v in jtj.iter_mut() { *v = 0.0; }
        for v in grad.iter_mut() { *v = 0.0; }
        for row in 0..512 {
            let rbase = row * n;
            let fv = f[row];
            for p in 0..n {
                let jp = jmat[rbase + p];
                if jp == 0.0 { continue; }
                grad[p] -= jp * fv;
                for q in 0..=p {
                    jtj[p * n + q] += jp * jmat[rbase + q];
                }
            }
        }
        for p in 0..n { for q in 0..p { jtj[q * n + p] = jtj[p * n + q]; } }
        // Add box AL Hessian & gradient on diagonal
        for i in 0..n {
            let viol = x[i].abs() - box_lim;
            let shifted = viol + mu[i] / rho;
            if shifted > 0.0 {
                let sgn = if x[i] >= 0.0 { 1.0 } else { -1.0 };
                grad[i] -= rho * shifted * sgn;
                jtj[i * n + i] += rho;
            }
        }

        let mut accepted = false;
        for _ in 0..8 {
            lhs.copy_from_slice(&jtj);
            for p in 0..n {
                let d = lhs[p * n + p].max(1e-5);
                lhs[p * n + p] += lam * d + 1e-9;
            }
            if cholesky_solve(n, &mut lhs, &grad, &mut dx) {
                for p in 0..n { x_try[p] = x[p] + dx[p]; }
                let try_ss = eval_sp_brent(s_real, p_pairs, t_oct, &x_try, &mut f, None);
                let try_obj = al_obj(&x_try, try_ss, &mu, rho);
                if try_obj < cur_obj {
                    x.copy_from_slice(&x_try);
                    f_ss = try_ss;
                    cur_obj = try_obj;
                    lam = (lam * 0.4).max(1e-11);
                    accepted = true;
                    let r_now = f_ss.sqrt();
                    let mx_now = x.iter().map(|v| v.abs()).fold(0.0f64, f64::max);
                    if mx_now <= box_lim + 0.05 && r_now < best_res {
                        best_res = r_now;
                        best_max = mx_now;
                        best_x.copy_from_slice(&x);
                    }
                    break;
                }
            }
            lam = (lam * 3.5).min(1e9);
        }
        if !accepted && lam >= 1e8 {
            break;
        }
        // Update AL multipliers every 40 iterations
        if (it + 1) % 40 == 0 {
            let mut max_viol = 0.0f64;
            for i in 0..n {
                let viol = x[i].abs() - box_lim;
                if viol > max_viol { max_viol = viol; }
                mu[i] = (mu[i] + rho * viol).max(0.0);
            }
            if max_viol > 1e-3 { rho = (rho * 2.0).min(1e4); }
            cur_obj = al_obj(&x, f_ss, &mu, rho);
            lam = lam.min(1e-1);
        }
    }
    let final_res = f_ss.sqrt();
    let final_mx = x.iter().map(|v| v.abs()).fold(0.0f64, f64::max);
    if best_res == f64::INFINITY || (final_mx <= box_lim + 0.2 && final_res < best_res) {
        (final_res, final_mx, x)
    } else {
        (best_res, best_max, best_x)
    }
}

fn main() {
    let args: Vec<String> = env::args().collect();
    let mut json_path = String::from("work/downloads/g2-oct-certs/g2-cross-product-octonions/data/zorn_gf3_R21_p0_sd0_tr0_EXACT_PURE_Q.json");
    let mut threads = 6usize;
    let mut spin_starts = 48usize;
    let mut lm_starts = 18usize;
    let mut lm_iters = 350usize;
    let mut box_lim = 4.0f64;
    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "--zorn-json" => { i += 1; json_path = args[i].clone(); }
            "--threads" => { i += 1; threads = args[i].parse().unwrap(); }
            "--spin-starts" => { i += 1; spin_starts = args[i].parse().unwrap(); }
            "--lm-starts" => { i += 1; lm_starts = args[i].parse().unwrap(); }
            "--lm-iters" => { i += 1; lm_iters = args[i].parse().unwrap(); }
            "--box" => { i += 1; box_lim = args[i].parse().unwrap(); }
            other => { eprintln!("Unknown arg: {}", other); std::process::exit(1); }
        }
        i += 1;
    }

    let t0 = Instant::now();
    let t_zorn = build_zorn_tensor();
    let t_oct = build_oct_tensor();

    // Step 1: Verify Pullagurla's Zorn R21 over Z[1/2] in exact i128!
    let zorn_terms = parse_zorn_json(&json_path);
    for a in 0..8 {
        for b in 0..8 {
            for c in 0..8 {
                let mut acc: i128 = 0;
                for tm in &zorn_terms {
                    acc += (tm.a4[a] as i128) * (tm.b4[b] as i128) * (tm.c4[c] as i128);
                }
                assert_eq!(acc, (t_zorn[a][b][c] as i128) * 64, "Zorn R21 mismatch at ({},{},{})", a, b, c);
            }
        }
    }
    println!("[{:.2}s] Step 1 PASS: Pullagurla Zorn(+1) R21 verified 512/512 EXACT over Z[1/2] (den in {{1,2,4}})!", t0.elapsed().as_secs_f64());

    // Step 1b: Exact isotropic null-cone check N_s(x) = a*b - u.v (scaled by 16 for x4 ints)
    let zorn_norm16 = |v: &[i64; 8]| -> i64 {
        v[0] * v[1] - (v[2] * v[5] + v[3] * v[6] + v[4] * v[7])
    };
    let (mut na0, mut nb0, mut nc0, mut nany0) = (0usize, 0usize, 0usize, 0usize);
    for tm in &zorn_terms {
        let a0 = zorn_norm16(&tm.a4) == 0;
        let b0 = zorn_norm16(&tm.b4) == 0;
        let c0 = zorn_norm16(&tm.c4) == 0;
        if a0 { na0 += 1; }
        if b0 { nb0 += 1; }
        if c0 { nc0 += 1; }
        if a0 || b0 || c0 { nany0 += 1; }
    }
    println!(
        "[{:.2}s] Step 1b EXACT NULL-CONE THEOREM: split-norm zeros N_s=0: a={}/21, b={}/21, c={}/21, any={}/21",
        t0.elapsed().as_secs_f64(), na0, nb0, nc0, nany0
    );
    if nany0 == 21 {
        println!("  => PROVED: Every term has a Q-isotropic factor (Q(DM^T x) = 4 N_s(x) = 0). Since Spin(8,C) preserves Q and Q>0 on R^8\\{{0}},");
        println!("     ZERO terms in g . S_21 can be real for ANY g in Spin(8,C); since 21 is odd, Spin(8,C) . S_21 contains ZERO sigma-invariant points!");
    }

    // Step 2: Transform Zorn(+1) -> Split CD -> O(Q(i)) via e_{4..7} -> i e_{4..7}
    let s21 = transform_zorn_to_oct_qi(&zorn_terms);
    let err0 = check_complex_oct_err(&s21, &t_oct);
    assert!(err0 < 1e-13, "Complex O(Q(i)) transform failed: err={}", err0);
    let (nn0, d153_0, pairs0, reals0) = eval_sigma_defect(&s21);
    println!(
        "[{:.2}s] Step 2 PASS: Exact rank-21 O(Q(i)) scheme verified 512/512 (max_err={:.2e})!",
        t0.elapsed().as_secs_f64(), err0
    );
    println!(
        "  At g = I (raw Zorn->CD->Q(i)): rel_nn_sigma_defect = {:.6}, rel_(15,3)_defect = {:.6}, best_3_pairs={:?}",
        nn0, d153_0, pairs0
    );
    // Count how many of the 21 raw terms are already purely real or purely imaginary!
    let mut n_pure_real = 0usize;
    for r in 0..21 {
        let (_, rel_self) = conj_pair_dist2(&s21[r], &s21[r]);
        if rel_self < 1e-12 { n_pure_real += 1; }
    }
    println!("  Raw S_21 self-conjugate (real) terms: {}/21", n_pure_real);

    // Step 3: Build exact 28D spin(8) triality Lie algebra and optimize Spin(8,C)/Spin(8,R) distance to sigma-invariance
    let gens = build_spin8_triality(&t_oct);
    // Sanity check a random complex triality element preserves T_O!
    {
        let mut rng_chk = Rng(42);
        let mut b_chk = [0.0f64; 28];
        for k in 0..28 { b_chk[k] = rng_chk.next_normal() * 0.25; }
        let rot = apply_spin8_imag(&s21, &gens, &b_chk);
        let err_rot = check_complex_oct_err(&rot, &t_oct);
        assert!(err_rot < 1e-11, "Spin(8,C) invariance check failed: {}", err_rot);
        println!("[{:.2}s] Step 3 PASS: 28D spin(8) triality Lie algebra verified (random exp(i*L) T_O err={:.2e})", t0.elapsed().as_secs_f64(), err_rot);
    }

    let (best_nn_a, best_153_a, beta_nn) = optimize_spin8_sigma(&s21, &gens, false, spin_starts, threads);
    println!(
        "[{:.2}s] Spin(8,C) orbit min NN-sigma defect ({} starts): rel_nn={:.6} (15,3_rel={:.6}, |beta|_inf={:.3})",
        t0.elapsed().as_secs_f64(), spin_starts, best_nn_a, best_153_a,
        beta_nn.iter().map(|v| v.abs()).fold(0.0f64, f64::max)
    );
    let (best_nn_b, best_153_b, beta_153) = optimize_spin8_sigma(&s21, &gens, true, spin_starts, threads);
    let aligned_153 = apply_spin8_imag(&s21, &gens, &beta_153);
    let err_al = check_complex_oct_err(&aligned_153, &t_oct);
    let (_, _, pairs_al, reals_al) = eval_sigma_defect(&aligned_153);
    println!(
        "[{:.2}s] Spin(8,C) orbit min (15,3)-sigma defect ({} starts): rel_(15,3)={:.6} (rel_nn={:.6}, T_O err={:.2e}, |beta|_inf={:.3})",
        t0.elapsed().as_secs_f64(), spin_starts, best_153_b, best_nn_b, err_al,
        beta_153.iter().map(|v| v.abs()).fold(0.0f64, f64::max)
    );
    println!("  Best (15,3) aligned pairs: {:?}, reals: {:?}", pairs_al, reals_al);

    // Also evaluate self-conjugate defects of all 21 terms at aligned_153
    let mut self_rels: Vec<f64> = (0..21).map(|r| conj_pair_dist2(&aligned_153[r], &aligned_153[r]).1).collect();
    self_rels.sort_by(|a, b| a.partial_cmp(b).unwrap());
    println!(
        "  Sorted 21 term self-conj rel defects at aligned_153: min={:.4}, q5={:.4}, q15={:.4}, max={:.4}",
        self_rels[0], self_rels[4], self_rels[14], self_rels[20]
    );

    // Step 4: Seeded Box-Constrained [-box_lim, box_lim] AL-LM on Unconstrained (15,3), (18,2), (21,1)
    println!(
        "\n[{:.2}s] Step 4: Box-Constrained [-{:.1}, {:.1}] AL-LM Seeded From Zorn R21 Orbit ({} starts x {} iters each, {} threads)...",
        t0.elapsed().as_secs_f64(), box_lim, box_lim, lm_starts, lm_iters, threads
    );
    let t_oct_arc = Arc::new(t_oct);
    let s21_arc = Arc::new(s21);
    let al_arc = Arc::new(aligned_153);
    let p0_arc = Arc::new(pairs0);
    let r0_arc = Arc::new(reals0);
    let pal_arc = Arc::new(pairs_al);
    let ral_arc = Arc::new(reals_al);
    let gens_arc = Arc::new(gens);

    for &(name, s_real, p_pairs) in &[
        ("seeded_unc_15_3", 15usize, 3usize),
        ("seeded_unc_18_2", 18usize, 2usize),
        ("seeded_unc_21_1", 21usize, 1usize),
    ] {
        let tc = Instant::now();
        let next_st = Arc::new(AtomicUsize::new(0));
        let stats: Arc<Mutex<Vec<(usize, f64, f64, f64)>>> = Arc::new(Mutex::new(Vec::new()));
        thread::scope(|sc| {
            for tid in 0..threads {
                let next_st = Arc::clone(&next_st);
                let stats = Arc::clone(&stats);
                let t_oct_arc = Arc::clone(&t_oct_arc);
                let s21_arc = Arc::clone(&s21_arc);
                let al_arc = Arc::clone(&al_arc);
                let p0_arc = Arc::clone(&p0_arc);
                let r0_arc = Arc::clone(&r0_arc);
                let pal_arc = Arc::clone(&pal_arc);
                let ral_arc = Arc::clone(&ral_arc);
                let gens_arc = Arc::clone(&gens_arc);

                sc.spawn(move || {
                    let mut rng = Rng(0x2026_beefu64 ^ ((tid as u64 + 1) * 0x9e3779b97f4a7c15) ^ (s_real as u64 * 997));
                    loop {
                        let st = next_st.fetch_add(1, Ordering::Relaxed);
                        if st >= lm_starts { break; }
                        let x0 = if st == 0 {
                            seed_from_s21(&al_arc, &pal_arc, &ral_arc, s_real, p_pairs, 0.0, &mut rng)
                        } else if st == 1 {
                            seed_from_s21(&s21_arc, &p0_arc, &r0_arc, s_real, p_pairs, 0.0, &mut rng)
                        } else if st < lm_starts / 2 {
                            // Perturb around aligned_153
                            let noise = 0.05 + 0.15 * ((st as f64) / (lm_starts as f64));
                            seed_from_s21(&al_arc, &pal_arc, &ral_arc, s_real, p_pairs, noise, &mut rng)
                        } else {
                            // Random Spin(8,C) rotation of S_21 + optimal (15,3) projection
                            let mut b = [0.0f64; 28];
                            for k in 0..28 { b[k] = rng.next_normal() * 0.4; }
                            let rot = apply_spin8_imag(&s21_arc, &gens_arc, &b);
                            let (_, _, pr, rr) = eval_sigma_defect(&rot);
                            seed_from_s21(&rot, &pr, &rr, s_real, p_pairs, 0.05, &mut rng)
                        };
                        let mut f0 = [0.0f64; 512];
                        let init_res = eval_sp_brent(s_real, p_pairs, &t_oct_arc, &x0, &mut f0, None).sqrt();
                        let (res, mx, best_x) = run_al_lm_box(s_real, p_pairs, &t_oct_arc, x0, box_lim, lm_iters);
                        if res < 1e-8 && mx <= box_lim + 0.1 {
                            println!(
                                "  *** EXACT BOX HIT on {} st={}: res={:.3e} max|x|={:.3} ***",
                                name, st, res, mx
                            );
                            let dump: String = best_x.iter().map(|v| format!("{:.15}", v)).collect::<Vec<_>>().join(",");
                            let _ = fs::write(format!("work/tmp/{}_hit_st{}.csv", name, st), dump);
                        }
                        stats.lock().unwrap().push((st, init_res, res, mx));
                    }
                });
            }
        });
        let mut sv = stats.lock().unwrap();
        sv.sort_by(|a, b| a.2.partial_cmp(&b.2).unwrap());
        let exact_hits = sv.iter().filter(|x| x.2 < 1e-8).count();
        let tight_hits = sv.iter().filter(|x| x.2 < 1e-2).count();
        let best = sv[0];
        let med = sv[sv.len() / 2];
        println!(
            "  {} (vars={}, {:.1}s): exact(<1e-8)={}/{}, tight(<1e-2)={}, best_res={:.4e} (init={:.2}, max|x|={:.2}), med_res={:.4e}",
            name, s_real * 24 + p_pairs * 48, tc.elapsed().as_secs_f64(),
            exact_hits, lm_starts, tight_hits, best.2, best.1, best.3, med.2
        );
    }
    println!("\n[{:.2}s] Tor B Complete!", t0.elapsed().as_secs_f64());
}
