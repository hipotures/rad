//! Construct, serialize, and independently verify the 6 ternary (Z_T) matrix multiplication records:
//!   - uk8 = 188, uk9 = 262, uk10 = 355 (U_n * K_n, general-m ternary row formula + archived ternary lower tails)
//!   - sk6 = 91,  sk7 = 147, sk8 = 216  (S_n * K_n, signed-triple hybrid with ternary edge/triple factors)
//!
//! Compile and run from `matrix-multiplication-flip-graph/`:
//!   rustc -O code/sk_uk_ternary_records.rs -o work/builds/sk_uk_ternary_records
//!   ./work/builds/sk_uk_ternary_records [--out-dir runs/20261129T1003Z-structured-formats-n6/results]

use std::collections::{BTreeSet, HashMap};
use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process;

type Term = (Vec<i8>, Vec<i8>, Vec<i8>);

#[inline]
fn ut_idx(n: usize, r: usize, c: usize) -> usize {
    debug_assert!(r <= c && c < n);
    r * n - r * (r.saturating_sub(1)) / 2 + (c - r)
}

#[inline]
fn sym_idx(n: usize, i: usize, j: usize) -> usize {
    let (lo, hi) = if i <= j { (i, j) } else { (j, i) };
    ut_idx(n, lo, hi)
}

#[inline]
fn skew_idx_sign(n: usize, i: usize, j: usize) -> Option<(usize, i8)> {
    if i == j {
        return None;
    }
    let (lo, hi, sgn) = if i < j { (i, j, 1i8) } else { (j, i, -1i8) };
    let idx = lo * (2 * n - lo - 1) / 2 + (hi - lo - 1);
    Some((idx, sgn))
}

#[inline]
fn c_idx(n: usize, i: usize, j: usize) -> usize {
    i * n + j
}

fn add_checked_i32(dst: &mut [i32], idx: usize, delta: i32) {
    dst[idx] += delta;
}

fn to_ternary_vec(v: &[i32], label: &str) -> Result<Vec<i8>, String> {
    let mut out = Vec::with_capacity(v.len());
    for (i, &x) in v.iter().enumerate() {
        if x < -1 || x > 1 {
            return Err(format!("{label}: non-ternary entry {x} at coord {i}"));
        }
        out.push(x as i8);
    }
    Ok(out)
}

/// Parse a `0,1,-1,... | ... | ...` or `0+-... 0+-... 0+-...` term line into exact ternary vectors.
fn parse_term_line_ternary(
    line: &str,
    da: usize,
    db: usize,
    dc: usize,
) -> Result<Term, String> {
    let (_, body) = line
        .split_once(':')
        .ok_or_else(|| format!("missing ':' in term line: {line}"))?;
    let body = body.trim();
    if body.contains('|') {
        let parts: Vec<&str> = body.split('|').map(str::trim).collect();
        if parts.len() != 3 {
            return Err(format!("expected 3 '|'-separated factors, got {}", parts.len()));
        }
        let parse_csv = |s: &str, expected: usize| -> Result<Vec<i8>, String> {
            let vals: Result<Vec<i8>, String> = s
                .split(',')
                .map(|tok| {
                    let t = tok.trim();
                    let v: i64 = t
                        .parse()
                        .map_err(|e| format!("bad integer token '{t}': {e}"))?;
                    if v < -1 || v > 1 {
                        return Err(format!("non-ternary token {v} in tail"));
                    }
                    Ok(v as i8)
                })
                .collect();
            let vals = vals?;
            if vals.len() != expected {
                return Err(format!("factor length {} != expected {expected}", vals.len()));
            }
            Ok(vals)
        };
        Ok((
            parse_csv(parts[0], da)?,
            parse_csv(parts[1], db)?,
            parse_csv(parts[2], dc)?,
        ))
    } else {
        let parts: Vec<&str> = body.split_whitespace().collect();
        if parts.len() != 3 {
            return Err(format!("expected 3 whitespace-separated factors, got {}", parts.len()));
        }
        let parse_str = |s: &str, expected: usize| -> Result<Vec<i8>, String> {
            if s.len() != expected {
                return Err(format!("factor length {} != expected {expected}", s.len()));
            }
            s.bytes()
                .map(|b| match b {
                    b'0' => Ok(0i8),
                    b'+' => Ok(1i8),
                    b'-' => Ok(-1i8),
                    other => Err(format!("non-ternary character '{}' in ZT factor", other as char)),
                })
                .collect()
        };
        Ok((
            parse_str(parts[0], da)?,
            parse_str(parts[1], db)?,
            parse_str(parts[2], dc)?,
        ))
    }
}

/// Load terms `start_idx..` (0-based inclusive) from an archived uk_n scheme and verify all entries are ternary
/// and touch only lower-triangle outputs (row > col).
fn load_uk_lower_tail(
    path: &Path,
    n: usize,
    start_idx: usize,
    expected_total: usize,
) -> Result<Vec<Term>, String> {
    let text = fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let da = n * (n + 1) / 2;
    let db = n * (n - 1) / 2;
    let dc = n * n;
    let term_lines: Vec<&str> = text
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && l.as_bytes()[0].is_ascii_digit())
        .collect();
    if term_lines.len() != expected_total {
        return Err(format!(
            "{}: expected {expected_total} terms, found {}",
            path.display(),
            term_lines.len()
        ));
    }
    let mut tail = Vec::with_capacity(expected_total - start_idx);
    for (offset, &line) in term_lines[start_idx..].iter().enumerate() {
        let (a, b, c) = parse_term_line_ternary(line, da, db, dc)
            .map_err(|e| format!("{} term {}: {e}", path.display(), start_idx + offset))?;
        for r in 0..n {
            for col in r..n {
                if c[c_idx(n, r, col)] != 0 {
                    return Err(format!(
                        "{} tail term {} touches upper/diag output ({r},{col})",
                        path.display(),
                        start_idx + offset
                    ));
                }
            }
        }
        tail.push((a, b, c));
    }
    Ok(tail)
}

/// General-m exact ternary upper-triangle formula for uk_n:
/// For each row i in 0..n with m = n - 1 - i neighbors j in (i+1)..n, emits C(m,2) + 2m ternary products:
///   sum_{j<k} (a_j - a_k) B_{jk} (c_j + c_k - c_0)
///   + sum_j a_j (-b_j + sum_{k!=j} B_{jk}) (c_0 - c_j)
///   + sum_j (a_0 - a_j) b_j c_j
/// Total upper products: C(n,3) + 2*C(n,2).
fn build_uk_upper_ternary(n: usize) -> Result<Vec<Term>, String> {
    let da = n * (n + 1) / 2;
    let db = n * (n - 1) / 2;
    let dc = n * n;
    let mut terms = Vec::new();

    for i in 0..n {
        let a0 = ut_idx(n, i, i);
        let c0 = c_idx(n, i, i);

        // 1. Pair terms: i < j < k < n
        for j in (i + 1)..n {
            for k in (j + 1)..n {
                let mut a = vec![0i32; da];
                let mut b = vec![0i32; db];
                let mut c = vec![0i32; dc];
                a[ut_idx(n, i, j)] += 1;
                a[ut_idx(n, i, k)] -= 1;
                let (bjk, sgn) = skew_idx_sign(n, j, k).unwrap();
                b[bjk] += sgn as i32;
                c[c_idx(n, i, j)] += 1;
                c[c_idx(n, i, k)] += 1;
                c[c0] -= 1;
                terms.push((
                    to_ternary_vec(&a, "uk_pair_a")?,
                    to_ternary_vec(&b, "uk_pair_b")?,
                    to_ternary_vec(&c, "uk_pair_c")?,
                ));
            }
        }

        // 2. Neighbor sum terms: j in (i+1)..n
        for j in (i + 1)..n {
            let mut a = vec![0i32; da];
            let mut b = vec![0i32; db];
            let mut c = vec![0i32; dc];
            a[ut_idx(n, i, j)] += 1;
            let (bij, sij) = skew_idx_sign(n, i, j).unwrap();
            b[bij] -= sij as i32;
            for k in (i + 1)..n {
                if k == j {
                    continue;
                }
                let (bjk, sjk) = skew_idx_sign(n, j, k).unwrap();
                b[bjk] += sjk as i32;
            }
            c[c0] += 1;
            c[c_idx(n, i, j)] -= 1;
            terms.push((
                to_ternary_vec(&a, "uk_row_a")?,
                to_ternary_vec(&b, "uk_row_b")?,
                to_ternary_vec(&c, "uk_row_c")?,
            ));
        }

        // 3. Diagonal-neighbor terms: j in (i+1)..n
        for j in (i + 1)..n {
            let mut a = vec![0i32; da];
            let mut b = vec![0i32; db];
            let mut c = vec![0i32; dc];
            a[a0] += 1;
            a[ut_idx(n, i, j)] -= 1;
            let (bij, sij) = skew_idx_sign(n, i, j).unwrap();
            b[bij] += sij as i32;
            c[c_idx(n, i, j)] += 1;
            terms.push((
                to_ternary_vec(&a, "uk_diag_a")?,
                to_ternary_vec(&b, "uk_diag_b")?,
                to_ternary_vec(&c, "uk_diag_c")?,
            ));
        }
    }

    Ok(terms)
}

fn build_uk_ternary(n: usize, source_z_path: &Path) -> Result<Vec<Term>, String> {
    let upper = build_uk_upper_ternary(n)?;
    let expected_upper = n * (n - 1) * (n - 2) / 6 + n * (n - 1);
    if upper.len() != expected_upper {
        return Err(format!(
            "uk{n}: upper count {} != expected {expected_upper}",
            upper.len()
        ));
    }
    let expected_total = match n {
        8 => 188,
        9 => 262,
        10 => 355,
        _ => return Err(format!("unsupported uk size {n}")),
    };
    let tail = load_uk_lower_tail(source_z_path, n, expected_upper, expected_total)?;
    let mut all = upper;
    all.extend(tail);
    Ok(all)
}

/// Canonical selected-triple sets F for sk6 (|F|=6), sk7 (|F|=14), sk8 (|F|=20).
fn selected_triples_sk(n: usize) -> Result<BTreeSet<(usize, usize, usize)>, String> {
    let norm = |a: usize, b: usize, c: usize| -> (usize, usize, usize) {
        let mut v = [a, b, c];
        v.sort_unstable();
        (v[0], v[1], v[2])
    };
    let mut f = BTreeSet::new();
    match n {
        6 => {
            // Cycle groups (0,1), (2,3), (4,5); each group with either vertex of the next.
            let groups = [(0, 1), (2, 3), (4, 5)];
            for g in 0..3 {
                let (u, v) = groups[g];
                let (w0, w1) = groups[(g + 1) % 3];
                f.insert(norm(u, v, w0));
                f.insert(norm(u, v, w1));
            }
            assert_eq!(f.len(), 6);
        }
        7 => {
            // Modulo 7: all translates of {0,1,3} and {0,1,5}.
            for t in 0..7 {
                f.insert(norm(t, (t + 1) % 7, (t + 3) % 7));
                f.insert(norm(t, (t + 1) % 7, (t + 5) % 7));
            }
            assert_eq!(f.len(), 14);
        }
        8 => {
            // Size 7 selection minus {0,1,3}, plus vertex 7 adjoined to edges of cycles (0,1,3) and (2,4,5,6).
            f = selected_triples_sk(7)?;
            assert!(f.remove(&(0, 1, 3)));
            for &(u, v) in &[(0, 1), (1, 3), (3, 0), (2, 4), (4, 5), (5, 6), (6, 2)] {
                f.insert(norm(u, v, 7));
            }
            assert_eq!(f.len(), 20);
        }
        _ => return Err(format!("unsupported sk size {n}")),
    }
    Ok(f)
}

/// Construct ternary sk_n scheme of rank 2*C(n,3) + 3*C(n,2) + |F|.
fn build_sk_ternary(n: usize) -> Result<Vec<Term>, String> {
    let da = n * (n + 1) / 2;
    let db = n * (n - 1) / 2;
    let dc = n * n;
    let f = selected_triples_sk(n)?;
    let eps = |a: usize, b: usize, c: usize| -> i32 {
        let mut v = [a, b, c];
        v.sort_unstable();
        if f.contains(&(v[0], v[1], v[2])) { -1 } else { 1 }
    };

    let add_w_row = |c_vec: &mut [i32], row: usize, sgn: i32| {
        for col in 0..n {
            c_vec[c_idx(n, row, col)] += sgn;
        }
    };
    let add_b_edge = |b_vec: &mut [i32], u: usize, v: usize, sgn: i32| {
        if let Some((idx, es)) = skew_idx_sign(n, u, v) {
            b_vec[idx] += sgn * (es as i32);
        }
    };

    let mut terms = Vec::new();

    // 1. Ordered edge products (i != j): (H_i - x_{ij}) * b_{ij} * c_{ij}
    for i in 0..n {
        for j in 0..n {
            if i == j {
                continue;
            }
            let mut a = vec![0i32; da];
            let mut b = vec![0i32; db];
            let mut c = vec![0i32; dc];
            for m in 0..n {
                if m != j {
                    add_checked_i32(&mut a, sym_idx(n, i, m), 1);
                }
            }
            add_b_edge(&mut b, i, j, 1);
            c[c_idx(n, i, j)] += 1;
            terms.push((
                to_ternary_vec(&a, "sk_ord_edge_a")?,
                to_ternary_vec(&b, "sk_ord_edge_b")?,
                to_ternary_vec(&c, "sk_ord_edge_c")?,
            ));
        }
    }

    // 2. Unordered edge products (i < j): x_{ij} * P_{ij} * (W_i - c_{ij} - W_j + c_{ji})
    //    P_{ij} = -b_{ij} + sum_{k != i,j} eps_{ijk} (b_{ij} + b_{jk} + b_{ki})
    for i in 0..n {
        for j in (i + 1)..n {
            let mut a = vec![0i32; da];
            let mut b = vec![0i32; db];
            let mut c = vec![0i32; dc];
            a[sym_idx(n, i, j)] += 1;
            add_b_edge(&mut b, i, j, -1);
            for k in 0..n {
                if k == i || k == j {
                    continue;
                }
                let e = eps(i, j, k);
                add_b_edge(&mut b, i, j, e);
                add_b_edge(&mut b, j, k, e);
                add_b_edge(&mut b, k, i, e);
            }
            add_w_row(&mut c, i, 1);
            c[c_idx(n, i, j)] -= 1;
            add_w_row(&mut c, j, -1);
            c[c_idx(n, j, i)] += 1;
            terms.push((
                to_ternary_vec(&a, &format!("sk{n}_unord_edge_{i}_{j}_a"))?,
                to_ternary_vec(&b, &format!("sk{n}_unord_edge_{i}_{j}_b"))?,
                to_ternary_vec(&c, &format!("sk{n}_unord_edge_{i}_{j}_c"))?,
            ));
        }
    }

    // 3. Triple products (0 <= i < j < k < n)
    for i in 0..n {
        for j in (i + 1)..n {
            for k in (j + 1)..n {
                let mut t_b = vec![0i32; db];
                add_b_edge(&mut t_b, i, j, 1);
                add_b_edge(&mut t_b, j, k, 1);
                add_b_edge(&mut t_b, k, i, 1);
                let t_b_ter = to_ternary_vec(&t_b, "sk_triple_T")?;

                let rot = [(i, j, k), (j, k, i), (k, i, j)];

                if !f.contains(&(i, j, k)) {
                    // Ordinary triple: -T d_0 (U_0 - U_2) - T d_1 (U_1 - U_2)
                    // Equivalently: (+d_0) * T * (U_2 - U_0) + (+d_1) * T * (U_2 - U_1)
                    let mut u_vec = [vec![0i32; dc], vec![0i32; dc], vec![0i32; dc]];
                    for (h, &(r0, r1, r2)) in rot.iter().enumerate() {
                        add_w_row(&mut u_vec[h], r0, 1);
                        u_vec[h][c_idx(n, r0, r1)] -= 1;
                        u_vec[h][c_idx(n, r0, r2)] -= 1;
                    }
                    for h in 0..2 {
                        let (r0, r1, r2) = rot[h];
                        let mut a = vec![0i32; da];
                        a[sym_idx(n, r0, r1)] += 1;
                        a[sym_idx(n, r0, r2)] -= 1;
                        let mut c = vec![0i32; dc];
                        for idx in 0..dc {
                            c[idx] = u_vec[2][idx] - u_vec[h][idx];
                        }
                        terms.push((
                            to_ternary_vec(&a, "sk_ord_tri_a")?,
                            t_b_ter.clone(),
                            to_ternary_vec(&c, "sk_ord_tri_c")?,
                        ));
                    }
                } else {
                    // Selected triple: sum_{h=0}^2 (X_{h+1} + X_{h+2}) * T * (L_{h+1} + L_{h+2} - L_h)/2
                    let mut l_vec = [vec![0i32; dc], vec![0i32; dc], vec![0i32; dc]];
                    for (h, &(r0, r1, r2)) in rot.iter().enumerate() {
                        // L_h = W_{r0} - c_{r0,r1} + c_{r0,r2} - W_{r1} + c_{r1,r0} - c_{r1,r2}
                        add_w_row(&mut l_vec[h], r0, 1);
                        l_vec[h][c_idx(n, r0, r1)] -= 1;
                        l_vec[h][c_idx(n, r0, r2)] += 1;
                        add_w_row(&mut l_vec[h], r1, -1);
                        l_vec[h][c_idx(n, r1, r0)] += 1;
                        l_vec[h][c_idx(n, r1, r2)] -= 1;
                    }
                    let x_edges = [
                        sym_idx(n, i, j),
                        sym_idx(n, j, k),
                        sym_idx(n, k, i),
                    ];
                    for h in 0..3 {
                        let h1 = (h + 1) % 3;
                        let h2 = (h + 2) % 3;
                        let mut a = vec![0i32; da];
                        a[x_edges[h1]] += 1;
                        a[x_edges[h2]] += 1;
                        let mut c = vec![0i32; dc];
                        for idx in 0..dc {
                            let num = l_vec[h1][idx] + l_vec[h2][idx] - l_vec[h][idx];
                            if num % 2 != 0 {
                                return Err(format!("sk{n} selected triple odd numerator {num}"));
                            }
                            c[idx] = num / 2;
                        }
                        terms.push((
                            to_ternary_vec(&a, "sk_sel_tri_a")?,
                            t_b_ter.clone(),
                            to_ternary_vec(&c, "sk_sel_tri_c")?,
                        ));
                    }
                }
            }
        }
    }

    Ok(terms)
}

fn fmt_zt_vec(v: &[i8]) -> String {
    v.iter()
        .map(|&x| match x {
            0 => '0',
            1 => '+',
            -1 => '-',
            _ => unreachable!("non-ternary value"),
        })
        .collect()
}

fn serialize_zt_scheme(op: &str, n: usize, terms: &[Term], source: &str) -> String {
    let mut out = format!(
        "# name={op}{n}_r{}_zt\n# rank={}\n# field=ZT\n# ring=ZT\n# source={source}\nshape={op}{n}\n",
        terms.len(),
        terms.len()
    );
    for (idx, (a, b, c)) in terms.iter().enumerate() {
        out.push_str(&format!(
            "{idx}: {} {} {}\n",
            fmt_zt_vec(a),
            fmt_zt_vec(b),
            fmt_zt_vec(c)
        ));
    }
    out
}

/// Build the exact target tensor directly from matrix multiplication C = A * B over Z.
fn build_target_tensor(op: &str, n: usize) -> HashMap<(usize, usize, usize), i64> {
    let mut want: HashMap<(usize, usize, usize), i64> = HashMap::new();
    for i in 0..n {
        for m in 0..n {
            let a_entry = match op {
                "uk" => {
                    if i <= m {
                        Some((ut_idx(n, i, m), 1i64))
                    } else {
                        None
                    }
                }
                "sk" => Some((sym_idx(n, i, m), 1i64)),
                _ => panic!("unsupported op {}", op),
            };
            let Some((alpha, sa)) = a_entry else { continue };
            for j in 0..n {
                let Some((beta, sb)) = skew_idx_sign(n, m, j) else {
                    continue;
                };
                let gamma = c_idx(n, i, j);
                *want.entry((alpha, beta, gamma)).or_insert(0) += sa * (sb as i64);
            }
        }
    }
    want.retain(|_, v| *v != 0);
    want
}

/// Re-read a serialized Z_T scheme file from disk and strictly verify:
///   1. Header / shape / line numbering
///   2. Strictly ternary alphabet {'0', '+', '-'} on every factor entry
///   3. Exact tensor reconstruction over Z across all coordinates (0 mismatches)
fn verify_serialized_zt_file(
    path: &Path,
    op: &str,
    n: usize,
    expected_rank: usize,
) -> Result<(usize, usize, usize), String> {
    let text = fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let da = n * (n + 1) / 2;
    let db = n * (n - 1) / 2;
    let dc = n * n;

    let mut saw_shape = false;
    let mut terms = Vec::new();
    let mut nnz = 0usize;

    for raw in text.lines() {
        let s = raw.trim();
        if s.is_empty() || s.starts_with('#') {
            continue;
        }
        if let Some(sh) = s.strip_prefix("shape=") {
            if sh != format!("{op}{n}") {
                return Err(format!("{}: bad shape={sh}", path.display()));
            }
            saw_shape = true;
            continue;
        }
        let (idx_s, body) = s
            .split_once(':')
            .ok_or_else(|| format!("{}: malformed line '{s}'", path.display()))?;
        let idx: usize = idx_s
            .trim()
            .parse()
            .map_err(|e| format!("{}: bad index '{idx_s}': {e}", path.display()))?;
        if idx != terms.len() {
            return Err(format!(
                "{}: expected term index {}, got {idx}",
                path.display(),
                terms.len()
            ));
        }
        let parts: Vec<&str> = body.split_whitespace().collect();
        if parts.len() != 3 {
            return Err(format!(
                "{}: term {idx} has {} factors (expected 3)",
                path.display(),
                parts.len()
            ));
        }
        let parse_strict = |tok: &str, exp_len: usize| -> Result<Vec<(usize, i64)>, String> {
            if tok.len() != exp_len {
                return Err(format!(
                    "{}: term {idx} factor len {} != {exp_len}",
                    path.display(),
                    tok.len()
                ));
            }
            let mut nz = Vec::new();
            for (pos, b) in tok.bytes().enumerate() {
                match b {
                    b'0' => {}
                    b'+' => nz.push((pos, 1i64)),
                    b'-' => nz.push((pos, -1i64)),
                    other => {
                        return Err(format!(
                            "{}: term {idx} invalid char '{}' (not in 0/+/-)",
                            path.display(),
                            other as char
                        ));
                    }
                }
            }
            Ok(nz)
        };
        let a = parse_strict(parts[0], da)?;
        let b = parse_strict(parts[1], db)?;
        let c = parse_strict(parts[2], dc)?;
        nnz += a.len() + b.len() + c.len();
        terms.push((a, b, c));
    }

    if !saw_shape {
        return Err(format!("{}: missing shape={op}{n}", path.display()));
    }
    if terms.len() != expected_rank {
        return Err(format!(
            "{}: rank {} != expected {expected_rank}",
            path.display(),
            terms.len()
        ));
    }

    let mut acc: HashMap<(usize, usize, usize), i64> = HashMap::new();
    for (a, b, c) in &terms {
        for &(i, va) in a {
            for &(j, vb) in b {
                let p = va * vb;
                for &(k, vc) in c {
                    *acc.entry((i, j, k)).or_insert(0) += p * vc;
                }
            }
        }
    }
    acc.retain(|_, v| *v != 0);

    let want = build_target_tensor(op, n);
    let mut mismatches = 0usize;
    for (k, &v) in &want {
        if acc.get(k).copied().unwrap_or(0) != v {
            mismatches += 1;
        }
    }
    for (k, &v) in &acc {
        if want.get(k).copied().unwrap_or(0) != v {
            mismatches += 1;
        }
    }
    if mismatches != 0 {
        return Err(format!(
            "{}: exact Z verification failed with {mismatches} mismatches",
            path.display()
        ));
    }
    Ok((terms.len(), nnz, want.len()))
}

fn main() {
    let args: Vec<String> = env::args().collect();
    let mut out_dir = PathBuf::from("runs/20261129T1003Z-structured-formats-n6/results");
    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "--out-dir" => {
                i += 1;
                out_dir = PathBuf::from(args.get(i).expect("missing value for --out-dir"));
            }
            other => {
                eprintln!("unknown argument: {other}");
                process::exit(2);
            }
        }
        i += 1;
    }

    let res_dir = PathBuf::from("runs/20261129T1003Z-structured-formats-n6/results");

    let specs: Vec<(&str, usize, usize, String, Result<Vec<Term>, String>)> = vec![
        (
            "uk",
            8,
            188,
            "code/sk_uk_ternary_records.rs (general-m ternary upper row formula 112 + archived ternary lower tail 76 from uk8_r188_z.scheme.txt)".to_string(),
            build_uk_ternary(8, &res_dir.join("uk8_r188_z.scheme.txt")),
        ),
        (
            "uk",
            9,
            262,
            "code/sk_uk_ternary_records.rs (general-m ternary upper row formula 156 + archived ternary lower tail 106 from uk9_r262_z.scheme.txt)".to_string(),
            build_uk_ternary(9, &res_dir.join("uk9_r262_z.scheme.txt")),
        ),
        (
            "uk",
            10,
            355,
            "code/sk_uk_ternary_records.rs (general-m ternary upper row formula 210 + archived ternary lower tail 145 from uk10_r355_z.scheme.txt)".to_string(),
            build_uk_ternary(10, &res_dir.join("uk10_r355_z.scheme.txt")),
        ),
        (
            "sk",
            6,
            91,
            "code/sk_uk_ternary_records.rs (signed-triple ternary hybrid, |F|=6 cyclic pair-groups)".to_string(),
            build_sk_ternary(6),
        ),
        (
            "sk",
            7,
            147,
            "code/sk_uk_ternary_records.rs (signed-triple ternary hybrid, |F|=14 mod-7 translates of {0,1,3} and {0,1,5})".to_string(),
            build_sk_ternary(7),
        ),
        (
            "sk",
            8,
            216,
            "code/sk_uk_ternary_records.rs (signed-triple ternary hybrid, |F|=20 size-7 minus {0,1,3} plus vertex 7 on cycles (0,1,3) and (2,4,5,6))".to_string(),
            build_sk_ternary(8),
        ),
    ];

    fs::create_dir_all(&out_dir).expect("create out_dir");

    for (op, n, expected_rank, source, built) in specs {
        let terms = match built {
            Ok(t) => t,
            Err(e) => {
                eprintln!("FAIL build {op}{n}: {e}");
                process::exit(1);
            }
        };
        let filename = format!("{op}{n}_r{expected_rank}_zt.scheme.txt");
        let path = out_dir.join(&filename);
        let content = serialize_zt_scheme(op, n, &terms, &source);
        fs::write(&path, content).expect("write scheme file");

        match verify_serialized_zt_file(&path, op, n, expected_rank) {
            Ok((rank, nnz, target_nz)) => {
                println!(
                    "OK {filename}: op={op} n={n} rank={rank} nnz={nnz} target_nz={target_nz} alphabet={{-1,0,1}} mismatches=0"
                );
            }
            Err(e) => {
                eprintln!("FAIL verify {filename}: {e}");
                process::exit(1);
            }
        }
    }
}
