//! `fmm verify-struct OP N FILE`: independent exact check of a structured scheme (port of the former
//! code/verify_struct_zt.py). The tensor is built here from the matrix definition only; nothing from
//! fmm::scheme is used, so a bug in the search code cannot hide a wrong scheme.
//!
//! OP in ut, gt, st, kt, wt (packed X X^T, flip-cpd generator.py convention) or uu (U*V, both upper
//! triangular): T[alpha, beta, gamma] = sum over j of sign(alpha-entry (i,j)) * sign(beta-entry (k,j))
//! for i <= k, gamma = packed upper index of (i,k).
//! Accepts fmm ZT text (+,-,0 strings), fmm rational `_q` text (comma-separated fractions, factors
//! split by `|`) and the published flip-cpd format (`m1 = (a1 - a2)(b3)`, `c1 = m1 + 2m3`, 1-based).

use std::collections::HashMap;
use std::ops::{Add, Mul, Neg};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Q {
    n: i128,
    d: i128,
}

fn gcd(mut a: i128, mut b: i128) -> i128 {
    a = a.abs();
    b = b.abs();
    while b != 0 {
        (a, b) = (b, a % b);
    }
    a
}

fn ck(x: Option<i128>) -> i128 {
    x.expect("i128 overflow in exact rational arithmetic")
}

impl Q {
    const ZERO: Q = Q { n: 0, d: 1 };
    const ONE: Q = Q { n: 1, d: 1 };
    fn new(n: i128, d: i128) -> Q {
        let g = gcd(n, d).max(1);
        let s = if d < 0 { -1 } else { 1 };
        Q { n: s * n / g, d: s * d / g }
    }
    fn parse(s: &str) -> Result<Q, String> {
        let s = s.trim();
        let (a, b) = s.split_once('/').unwrap_or((s, "1"));
        let n: i128 = a.trim().trim_start_matches('+').parse().map_err(|e| format!("bad number {s:?}: {e}"))?;
        let d: i128 = b.trim().parse().map_err(|e| format!("bad number {s:?}: {e}"))?;
        if d == 0 {
            return Err(format!("bad number {s:?}: zero denominator"));
        }
        Ok(Q::new(n, d))
    }
}

impl Add for Q {
    type Output = Q;
    fn add(self, o: Q) -> Q {
        let g = gcd(self.d, o.d);
        Q::new(ck(ck(self.n.checked_mul(o.d / g)).checked_add(ck(o.n.checked_mul(self.d / g)))), ck((self.d / g).checked_mul(o.d)))
    }
}

impl Neg for Q {
    type Output = Q;
    fn neg(self) -> Q {
        Q { n: -self.n, d: self.d }
    }
}

impl Mul for Q {
    type Output = Q;
    fn mul(self, o: Q) -> Q {
        let g1 = gcd(self.n, o.d).max(1);
        let g2 = gcd(o.n, self.d).max(1);
        Q::new(ck((self.n / g1).checked_mul(o.n / g2)), ck((self.d / g2).checked_mul(o.d / g1)))
    }
}

type Tensor = HashMap<(usize, usize, usize), Q>;

fn build(op: &str, n: usize) -> Result<Tensor, String> {
    let sym = |i: usize, j: usize| {
        let (lo, hi) = (i.min(j), i.max(j));
        lo * (2 * n - lo - 1) / 2 + hi
    };
    let mut t: HashMap<(usize, usize, usize), i128> = HashMap::new();
    match op {
        "ut" | "gt" | "st" | "kt" | "wt" => {
            let kind = op.as_bytes()[0];
            // (parameter index, sign) of entry (r, c) of X, or None when structurally zero.
            let pol = |r: usize, c: usize| -> Option<(usize, i128)> {
                let (lo, hi) = (r.min(c), r.max(c));
                match kind {
                    b'g' => Some((r * n + c, 1)),
                    b'u' => (c >= r).then(|| (sym(r, c), 1)),
                    b's' => Some((sym(lo, hi), 1)),
                    b'w' => Some((sym(lo, hi), if r <= c { 1 } else { -1 })),
                    _ => (r != c).then(|| (lo * (2 * n - lo - 1) / 2 + (hi - lo - 1), if r < c { 1 } else { -1 })),
                }
            };
            for i in 0..n {
                for k in i..n {
                    for j in 0..n {
                        if let (Some(pa), Some(pb)) = (pol(i, j), pol(k, j)) {
                            *t.entry((pa.0, pb.0, sym(i, k))).or_default() += pa.1 * pb.1;
                        }
                    }
                }
            }
        }
        "uu" => {
            for i in 0..n {
                for j in i..n {
                    for k in j..n {
                        *t.entry((sym(i, j), sym(j, k), sym(i, k))).or_default() += 1;
                    }
                }
            }
        }
        _ => return Err(format!("unsupported op {op:?} (ut, gt, st, kt, wt, uu)")),
    }
    Ok(t.into_iter().filter(|e| e.1 != 0).map(|(k, v)| (k, Q::new(v, 1))).collect())
}

/// Signed terms of a linear form such as `1/2a1 - a3 + 2a10` (variable letter `var`, 1-based index).
fn linear(expr: &str, var: char, dim: usize) -> Result<Vec<Q>, String> {
    let mut v = vec![Q::ZERO; dim];
    let s: String = expr.chars().filter(|c| !c.is_whitespace()).collect();
    let mut start = 0;
    let bytes = s.as_bytes();
    for p in 1..=bytes.len() {
        if p == bytes.len() || ((bytes[p] == b'+' || bytes[p] == b'-') && bytes[p - 1] != b'/') {
            let term = &s[start..p];
            start = p;
            if term.is_empty() {
                continue;
            }
            let (sign, body) = match term.as_bytes()[0] {
                b'-' => (-1, &term[1..]),
                b'+' => (1, &term[1..]),
                _ => (1, term),
            };
            let at = body.find(var).ok_or_else(|| format!("term {term:?} has no {var}"))?;
            let coef = if at == 0 { Q::ONE } else { Q::parse(&body[..at])? };
            let idx: usize = body[at + 1..].parse().map_err(|e| format!("term {term:?}: {e}"))?;
            if idx == 0 || idx > dim {
                return Err(format!("term {term:?}: index out of range 1..{dim}"));
            }
            let c = if sign < 0 { -coef } else { coef };
            v[idx - 1] = v[idx - 1] + c;
        }
    }
    Ok(v)
}

fn parse_published(text: &str, dims: [usize; 3]) -> Result<Vec<[Vec<Q>; 3]>, String> {
    let mut ms: Vec<(usize, Vec<Q>, Vec<Q>)> = Vec::new();
    let mut c_lines: Vec<(usize, &str)> = Vec::new();
    for line in text.lines() {
        let l = line.trim();
        let Some((lhs, rhs)) = l.split_once('=') else { continue };
        let lhs = lhs.trim();
        let num = |s: &str| s[1..].parse::<usize>().ok();
        if lhs.starts_with('m') && let Some(r) = num(lhs) {
            // `(A-form)(B-form)`: first group up to the first ')', second group up to the last ')'.
            let rhs = rhs.trim();
            let a_end = rhs.find(')').ok_or("missing ')'")?;
            let a = rhs[..a_end].trim().strip_prefix('(').ok_or("missing '('")?;
            let rest = rhs[a_end + 1..].trim();
            let b = rest.strip_prefix('(').and_then(|x| x.strip_suffix(')')).ok_or("bad second factor")?;
            ms.push((r, linear(a, 'a', dims[0])?, linear(b, 'b', dims[1])?));
        } else if lhs.starts_with('c') && let Some(g) = num(lhs) {
            c_lines.push((g, rhs));
        }
    }
    ms.sort_by_key(|m| m.0);
    let rank = ms.last().map_or(0, |m| m.0);
    let mut cs: HashMap<usize, Vec<Q>> = HashMap::new();
    for (g, rhs) in c_lines {
        cs.insert(g, linear(rhs, 'm', rank)?);
    }
    Ok(ms
        .into_iter()
        .map(|(r, a, b)| {
            let w = (0..dims[2]).map(|g| cs.get(&(g + 1)).and_then(|c| c.get(r - 1)).copied().unwrap_or(Q::ZERO)).collect();
            [a, b, w]
        })
        .collect())
}

fn parse_fmm(text: &str) -> Result<Vec<[Vec<Q>; 3]>, String> {
    let mut terms = Vec::new();
    for line in text.lines() {
        let l = line.trim();
        if l.is_empty() || l.starts_with('#') || l.starts_with("shape=") {
            continue;
        }
        let Some((_, rest)) = l.split_once(':') else { continue };
        let f: Vec<Vec<Q>> = if rest.contains('|') {
            rest.split('|').map(|s| s.trim().split(',').map(Q::parse).collect::<Result<_, _>>()).collect::<Result<_, _>>()?
        } else {
            rest.split_whitespace()
                .map(|s| {
                    s.chars()
                        .map(|ch| match ch {
                            '+' => Ok(Q::ONE),
                            '-' => Ok(-Q::ONE),
                            '0' => Ok(Q::ZERO),
                            _ => Err(format!("bad ZT character {ch:?}")),
                        })
                        .collect()
                })
                .collect::<Result<_, _>>()?
        };
        let [a, b, c]: [Vec<Q>; 3] = f.try_into().map_err(|_| format!("expected 3 factors: {l}"))?;
        terms.push([a, b, c]);
    }
    Ok(terms)
}

/// Returns 0 when the scheme matches the tensor, 1 otherwise (printed summary line as before).
pub fn main(args: &[String]) -> i32 {
    let [op, n, path] = args else {
        eprintln!("usage: fmm verify-struct OP N SCHEME.txt   (OP in ut, gt, st, kt, wt, uu)");
        return 2;
    };
    let run = || -> Result<i32, String> {
        let n: usize = n.parse().map_err(|e| format!("N: {e}"))?;
        let text = std::fs::read_to_string(path).map_err(|e| format!("{path}: {e}"))?;
        let s = n * (n + 1) / 2;
        let published = text.lines().any(|l| {
            let l = l.trim_start();
            l.starts_with("m1") && l[2..].trim_start().starts_with('=')
        });
        let terms = if published {
            let dims = match op.as_str() {
                "kt" => [n * (n - 1) / 2, n * (n - 1) / 2, s],
                "gt" => [n * n, n * n, s],
                _ => [s, s, s],
            };
            parse_published(&text, dims)?
        } else {
            parse_fmm(&text)?
        };
        let want = build(op, n)?;
        let mut got: Tensor = HashMap::new();
        for [a, b, c] in &terms {
            let nz = |v: &Vec<Q>| v.iter().enumerate().filter(|x| !x.1.n.eq(&0)).map(|(i, &q)| (i, q)).collect::<Vec<_>>();
            let (ia, ib, ic) = (nz(a), nz(b), nz(c));
            for &(x, vx) in &ia {
                for &(y, vy) in &ib {
                    let p = vx * vy;
                    for &(z, vz) in &ic {
                        let e = got.entry((x, y, z)).or_insert(Q::ZERO);
                        *e = *e + p * vz;
                    }
                }
            }
        }
        got.retain(|_, v| v.n != 0);
        let keys: std::collections::HashSet<_> = got.keys().chain(want.keys()).collect();
        let bad = keys.iter().filter(|k| got.get(k).copied().unwrap_or(Q::ZERO) != want.get(k).copied().unwrap_or(Q::ZERO)).count();
        let nnz: usize = terms.iter().flat_map(|t| t.iter()).map(|f| f.iter().filter(|q| q.n != 0).count()).sum();
        let mut dens: Vec<i128> = terms.iter().flat_map(|t| t.iter()).flat_map(|f| f.iter().map(|q| q.d)).collect();
        dens.sort_unstable();
        dens.dedup();
        let shown: Vec<String> = dens.iter().take(8).map(|d| d.to_string()).collect();
        println!(
            "{path}: op={op} n={n} rank={} nnz={nnz} denominators=[{}]{} mismatches={bad}",
            terms.len(),
            shown.join(", "),
            if dens.len() > 8 { "..." } else { "" }
        );
        Ok(if bad > 0 { 1 } else { 0 })
    };
    match run() {
        Ok(code) => code,
        Err(e) => {
            eprintln!("verify-struct: {e}");
            2
        }
    }
}
