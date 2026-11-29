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

/// Packed index of the pair (i, j) in the upper triangle including the diagonal (row-major).
fn sym_idx(n: usize, i: usize, j: usize) -> usize {
    let (lo, hi) = (i.min(j), i.max(j));
    lo * (2 * n - lo - 1) / 2 + hi
}

/// (parameter index, sign) of entry (r, c) of the structured matrix X of kind g/u/s/w/k, or None when
/// structurally zero (flip-cpd generator.py convention).
fn pol(kind: u8, n: usize, r: usize, c: usize) -> Option<(usize, i128)> {
    let (lo, hi) = (r.min(c), r.max(c));
    match kind {
        b'g' => Some((r * n + c, 1)),
        b'u' => (c >= r).then(|| (sym_idx(n, r, c), 1)),
        b'l' => (c <= r).then(|| (sym_idx(n, lo, hi), 1)),
        b's' => Some((sym_idx(n, lo, hi), 1)),
        b'w' => Some((sym_idx(n, lo, hi), if r <= c { 1 } else { -1 })),
        _ => (r != c).then(|| (lo * (2 * n - lo - 1) / 2 + (hi - lo - 1), if r < c { 1 } else { -1 })),
    }
}

fn build(op: &str, n: usize) -> Result<Tensor, String> {
    let sym = |i: usize, j: usize| sym_idx(n, i, j);
    let mut t: HashMap<(usize, usize, usize), i128> = HashMap::new();
    match op {
        "ut" | "gt" | "st" | "kt" | "wt" => {
            let kind = op.as_bytes()[0];
            let pol = |r: usize, c: usize| pol(kind, n, r, c);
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
        s if s.len() == 2 && s.bytes().all(|b| matches!(b, b'g' | b'u' | b'l' | b's' | b'k' | b'w')) => {
            let (ka, kb) = (s.as_bytes()[0], s.as_bytes()[1]);
            for i in 0..n {
                for j in 0..n {
                    if let Some((a, sa)) = pol(ka, n, i, j) {
                        for k in 0..n {
                            if let Some((b, sb)) = pol(kb, n, j, k) {
                                *t.entry((a, b, i * n + k)).or_default() += sa * sb;
                            }
                        }
                    }
                }
            }
        }
        _ => return Err(format!("unsupported op {op:?}")),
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

/// `fmm struct-symmetry OP N`: lists the signed-permutation symmetries of a structured tensor whose three
/// modes all have the packed pair basis {(x,y): x <= y} (ops st, ut, wt, uu). A candidate is
/// (sigma, pi, d): sigma permutes the three modes, pi permutes the matrix indices 0..n-1, d in {+-1}^n;
/// basis pair (x,y) maps to sorted(pi x, pi y) with sign d_x d_y in every mode. The candidate is a
/// symmetry when the transformed entry set equals the tensor exactly. Exhaustive: 6 * n! * 2^n candidates.
pub fn symmetry_main(args: &[String]) -> i32 {
    let [op, n] = args else {
        eprintln!("usage: fmm struct-symmetry OP N   (OP in st, ut, wt, uu)");
        return 2;
    };
    if !["st", "ut", "wt", "uu"].contains(&op.as_str()) {
        eprintln!("struct-symmetry: OP must be st, ut, wt or uu (all modes in the packed pair basis)");
        return 2;
    }
    let n: usize = match n.parse() {
        Ok(v) if (2..=7).contains(&v) => v,
        _ => {
            eprintln!("struct-symmetry: N must be 2..7");
            return 2;
        }
    };
    let t = match build(op, n) {
        Ok(t) => t,
        Err(e) => {
            eprintln!("struct-symmetry: {e}");
            return 2;
        }
    };
    let sym = |i: usize, j: usize| {
        let (lo, hi) = (i.min(j), i.max(j));
        lo * (2 * n - lo - 1) / 2 + hi
    };
    let pairs: Vec<(usize, usize)> = (0..n).flat_map(|i| (i..n).map(move |j| (i, j))).collect();
    let entries: Vec<([usize; 3], i128)> = t.iter().map(|(&(a, b, c), q)| ([a, b, c], q.n)).collect();
    assert!(t.values().all(|q| q.d == 1), "tensor entries must be integers");
    let sigmas: [[usize; 3]; 6] = [[0, 1, 2], [1, 2, 0], [2, 0, 1], [1, 0, 2], [0, 2, 1], [2, 1, 0]];
    let names = ["id", "cyc(012)", "cyc(021)", "swap01", "swap12", "swap02"];
    // all permutations of 0..n
    let mut perms: Vec<Vec<usize>> = Vec::new();
    let mut p: Vec<usize> = (0..n).collect();
    loop {
        perms.push(p.clone());
        let Some(i) = (0..n - 1).rev().find(|&i| p[i] < p[i + 1]) else { break };
        let j = (i + 1..n).rev().find(|&j| p[j] > p[i]).unwrap();
        p.swap(i, j);
        p[i + 1..].reverse();
    }
    let mut found: Vec<(usize, Vec<usize>, u32)> = Vec::new();
    let mut count_by_sigma = [0usize; 6];
    let mut map = vec![(0usize, 0i128); pairs.len()];
    for perm in &perms {
        for dmask in 0u32..(1 << n) {
            let d = |x: usize| if dmask >> x & 1 == 1 { -1i128 } else { 1 };
            for (k, &(x, y)) in pairs.iter().enumerate() {
                map[k] = (sym(perm[x], perm[y]), d(x) * d(y));
            }
            for (si, s) in sigmas.iter().enumerate() {
                let ok = entries.iter().all(|(idx, v)| {
                    let mut new = [0usize; 3];
                    let mut sign = *v;
                    for m in 0..3 {
                        let (to, sg) = map[idx[m]];
                        new[s[m]] = to;
                        sign *= sg;
                    }
                    t.get(&(new[0], new[1], new[2])).is_some_and(|q| q.n == sign)
                });
                if ok {
                    count_by_sigma[si] += 1;
                    found.push((si, perm.clone(), dmask));
                }
            }
        }
    }
    let total = found.len();
    println!(
        "{op}{n}: nnz={} candidates={} symmetries={total} (as (sigma,pi,d) triples; d and -d act identically, so the acting group has order {})",
        entries.len(),
        6 * perms.len() * (1 << n),
        total / 2
    );
    for (si, name) in names.iter().enumerate() {
        println!("  sigma={name:9} count={}", count_by_sigma[si]);
    }
    let mut shown = 0;
    for (si, perm, dmask) in &found {
        if *dmask & 1 == 0 && !(perm.iter().enumerate().all(|(i, &v)| i == v) && *si == 0) && shown < 24 {
            let signs: String = (0..n).map(|x| if dmask >> x & 1 == 1 { '-' } else { '+' }).collect();
            println!("  example: sigma={} pi={:?} d={signs}", names[*si], perm);
            shown += 1;
        }
    }
    0
}

/// `fmm koszul-bound OP N [MAXDIM]`: Koszul-Young flattening lower bounds (Landsberg-Ottaviani) for the
/// border rank (hence the rank) over C of a structured tensor, or of the n x n matrix multiplication
/// tensor (OP = mm, sanity check: M_2 gives 6). Mode A is projected by a random integer map
/// phi: A -> C^(2p+1); the matrix T_A^{^p}: L^p C^(2p+1) (x) B* -> L^(p+1) C^(2p+1) (x) C has
/// rank <= R * binom(2p,p) for a tensor of rank R, so R >= ceil(rank / binom(2p,p)). The rank is computed
/// modulo the prime 4294967291; a rank mod p never exceeds the rank over Q, so the bound stays valid.
pub fn koszul_main(args: &[String]) -> i32 {
    if args.len() < 2 {
        eprintln!("usage: fmm koszul-bound OP N [MAXDIM]   (OP in ut, gt, st, kt, wt, uu, mm)");
        return 2;
    }
    let op = args[0].as_str();
    let n: usize = args[1].parse().unwrap_or(0);
    let maxdim: usize = args.get(2).and_then(|s| s.parse().ok()).unwrap_or(3000);
    let ent: Vec<([usize; 3], i128)> = if op == "mm" {
        let mut v = Vec::new();
        for i in 0..n {
            for j in 0..n {
                for k in 0..n {
                    v.push(([i * n + j, j * n + k, k * n + i], 1));
                }
            }
        }
        v
    } else {
        match build(op, n) {
            Ok(t) => t.iter().map(|(&(a, b, c), q)| ([a, b, c], q.n)).collect(),
            Err(e) => {
                eprintln!("koszul-bound: {e}");
                return 2;
            }
        }
    };
    const P: u64 = 4_294_967_291;
    let md = |v: i128| (v.rem_euclid(P as i128)) as u64;
    let dims: Vec<usize> = (0..3).map(|m| ent.iter().map(|e| e.0[m] + 1).max().unwrap_or(0)).collect();
    let binom = |a: usize, b: usize| -> usize { (0..b).fold(1usize, |acc, i| acc * (a - i) / (i + 1)) };
    let mut rng: u64 = 0x9E37_79B9_7F4A_7C15;
    let mut next = || {
        rng ^= rng << 13;
        rng ^= rng >> 7;
        rng ^= rng << 17;
        rng % P
    };
    let mut best = 0usize;
    println!("{op}{n}: dims={dims:?} nnz={}", ent.len());
    for ma in 0..3 {
        let (mb, mc) = ((ma + 1) % 3, (ma + 2) % 3);
        let (da, db, dc) = (dims[ma], dims[mb], dims[mc]);
        let mut p = 0;
        while 2 * p + 1 <= da && binom(2 * p + 1, p) * db.max(dc) <= maxdim {
            let k = 2 * p + 1;
            let subs = |q: usize| -> Vec<u32> { (0u32..1 << k).filter(|s| s.count_ones() as usize == q).collect() };
            let (sp, sq) = (subs(p), subs(p + 1));
            let mut idx = vec![0usize; 1 << k];
            for (i, &s) in sq.iter().enumerate() {
                idx[s as usize] = i;
            }
            let mut rank = 0;
            for _trial in 0..2 {
                let phi: Vec<Vec<u64>> = (0..k).map(|_| (0..da).map(|_| next()).collect()).collect();
                let mut sl = vec![vec![0u64; db * dc]; k];
                for (e, v) in &ent {
                    let v = md(*v);
                    for j in 0..k {
                        let x = &mut sl[j][e[mb] * dc + e[mc]];
                        *x = (*x + phi[j][e[ma]] * v % P) % P;
                    }
                }
                let (rows, cols) = (sq.len() * dc, sp.len() * db);
                let mut m = vec![vec![0u64; cols]; rows];
                for (si, &s) in sp.iter().enumerate() {
                    for j in 0..k {
                        if s >> j & 1 == 1 {
                            continue;
                        }
                        let neg = (s & ((1 << j) - 1)).count_ones() % 2 == 1;
                        let t = idx[(s | 1 << j) as usize];
                        for b in 0..db {
                            for c in 0..dc {
                                let v = sl[j][b * dc + c];
                                let v = if neg { (P - v) % P } else { v };
                                let x = &mut m[t * dc + c][si * db + b];
                                *x = (*x + v) % P;
                            }
                        }
                    }
                }
                rank = rank.max(rank_mod(m, P));
            }
            let den = binom(2 * p, p);
            let bound = rank.div_ceil(den);
            best = best.max(bound);
            println!("  modeA={ma} p={p} matrix={}x{} rank={rank} /binom={den} -> bound {bound}", sq.len() * dc, sp.len() * db);
            p += 1;
        }
    }
    println!("{op}{n}: best Koszul-Young lower bound (border rank over C) = {best}");
    0
}

fn rank_mod(mut m: Vec<Vec<u64>>, p: u64) -> usize {
    let pw = |mut b: u64, mut e: u64| {
        let mut r = 1u64;
        while e > 0 {
            if e & 1 == 1 {
                r = r * b % p;
            }
            b = b * b % p;
            e >>= 1;
        }
        r
    };
    let (rows, cols) = (m.len(), m.first().map_or(0, |r| r.len()));
    let mut r = 0;
    for c in 0..cols {
        let Some(piv) = (r..rows).find(|&i| m[i][c] != 0) else { continue };
        m.swap(r, piv);
        let inv = pw(m[r][c], p - 2);
        let prow: Vec<u64> = m[r].iter().map(|&x| x * inv % p).collect();
        for i in r + 1..rows {
            let f = m[i][c];
            if f != 0 {
                for (x, &y) in m[i][c..].iter_mut().zip(&prow[c..]) {
                    *x = (*x + (p - f) * y) % p;
                }
            }
        }
        r += 1;
        if r == rows {
            break;
        }
    }
    r
}

fn kind_dim(k: u8, n: usize) -> usize {
    match k {
        b'g' => n * n,
        b'k' => n * (n - 1) / 2,
        _ => n * (n + 1) / 2,
    }
}

fn mode_dims(op: &str, n: usize) -> [usize; 3] {
    let s = n * (n + 1) / 2;
    let b = op.as_bytes();
    if op == "uu" {
        [s, s, s]
    } else if b.len() == 2 && b[1] == b't' {
        let d = kind_dim(b[0], n);
        [d, d, s]
    } else if b.len() == 2 {
        [kind_dim(b[0], n), kind_dim(b[1], n), n * n]
    } else {
        [s, s, s]
    }
}

/// Parses an fmm (ZT or `_q`) or published flip-cpd scheme text into rank-one terms [u, v, w].
fn load_terms(op: &str, n: usize, text: &str) -> Result<Vec<[Vec<Q>; 3]>, String> {
    let published = text.lines().any(|l| {
        let l = l.trim_start();
        l.starts_with("m1") && l[2..].trim_start().starts_with('=')
    });
    if published { parse_published(text, mode_dims(op, n)) } else { parse_fmm(text) }
}

fn lcm(a: i128, b: i128) -> i128 {
    ck((a / gcd(a, b)).checked_mul(b))
}

/// `fmm emit-lean OP N SCHEME.txt NAME`: prints a Lean 4 module (core library only, no Mathlib) for the
/// `StructuredMM` library of github.com/hipotures/conjectures. Each rational term u (x) v (x) w is written
/// as c * U (x) V (x) W with integer U = du*u, V = dv*v, W = dw*w (du, dv, dw = lcm of the factor's
/// denominators) and c = D / (du*dv*dw), D = lcm over terms of du*dv*dw. The module states, and the kernel
/// checks by `decide`, that the sum of the terms equals D * T, where T (StructuredMM.Basic) is built from
/// the matrix definition alone. Nothing from this program enters the statement except the term list.
pub fn lean_main(args: &[String]) -> i32 {
    let [op, n, path, name] = args else {
        eprintln!("usage: fmm emit-lean OP N SCHEME.txt LEAN_NAME   (OP in st, ut, wt, kt, gt, uu)");
        return 2;
    };
    let run = || -> Result<String, String> {
        let n: usize = n.parse().map_err(|e| format!("N: {e}"))?;
        let text = std::fs::read_to_string(path).map_err(|e| format!("{path}: {e}"))?;
        let terms = load_terms(op, n, &text)?;
        let [da, db, dc] = mode_dims(op, n);
        for t in &terms {
            if t[0].len() != da || t[1].len() != db || t[2].len() != dc {
                return Err(format!("factor lengths {}/{}/{} do not match modes {da}/{db}/{dc}", t[0].len(), t[1].len(), t[2].len()));
            }
        }
        let (kind, tr) = match op.as_str() {
            "st" => (".symm", true),
            "ut" => (".upper", true),
            "uu" => (".upper", false),
            "wt" => (".skewDiag", true),
            "kt" => (".skew", true),
            "gt" => (".general", true),
            _ => return Err(format!("unsupported op {op:?}")),
        };
        let den = |f: &Vec<Q>| f.iter().fold(1i128, |acc, q| lcm(acc, q.d));
        let dens: Vec<[i128; 3]> = terms.iter().map(|t| [den(&t[0]), den(&t[1]), den(&t[2])]).collect();
        let d_all = dens.iter().fold(1i128, |acc, d| lcm(acc, ck(ck(d[0].checked_mul(d[1])).checked_mul(d[2]))));
        let sparse = |f: &Vec<Q>, d: i128| -> String {
            let e: Vec<String> = f
                .iter()
                .enumerate()
                .filter(|(_, q)| q.n != 0)
                .map(|(i, q)| format!("({i}, {})", ck(q.n.checked_mul(d / q.d))))
                .collect();
            format!("[{}]", e.join(", "))
        };
        let rank = terms.len();
        let file = std::path::Path::new(path).file_name().map_or(path.clone(), |f| f.to_string_lossy().into_owned());
        let ring = if d_all == 1 { "ℤ".to_string() } else { format!("ℤ[1/{d_all}]") };
        let mut o = format!(
            "import StructuredMM.Basic\n\n/-!\n# `{op}{n}`: rank {rank} over {ring}\n\nGenerated by `fmm emit-lean {op} {n} {file} {name}`.\nThe sum of the {rank} integer terms `c • u ⊗ v ⊗ w` below equals `{d_all} • T`, so over ℚ\n`T = ∑ (c / {d_all}) • u ⊗ v ⊗ w` has rank at most {rank}. The kernel checks every entry.\n-/\n\nnamespace StructuredMM\n\n/-- The {rank} terms `⟨c, u, v, w⟩` (sparse factors: `(index, coefficient)`). -/\ndef {name} : List Term := [\n"
        );
        let rows: Vec<String> = terms
            .iter()
            .zip(&dens)
            .map(|(t, d)| {
                let c = d_all / ck(ck(d[0].checked_mul(d[1])).checked_mul(d[2]));
                format!("  ⟨{c}, {}, {}, {}⟩", sparse(&t[0], d[0]), sparse(&t[1], d[1]), sparse(&t[2], d[2]))
            })
            .collect();
        o += &rows.join(",\n");
        // One kernel check per output entry gamma keeps the kernel's reduction cache (peak memory) small.
        o += "]\n\n";
        for g in 0..dc {
            o += &format!(
                "theorem {name}_out{g} : ∀ α, α < {da} → ∀ β, β < {db} →\n    eval {name} α β {g} = {d_all} * T {n} {kind} {tr} α β {g} := by decide +kernel\n\n"
            );
        }
        let cases: String = (0..dc).map(|g| format!("  | {g}, _ => exact {name}_out{g}\n")).collect();
        o += &format!(
            "theorem {name}_isScheme : IsScheme {n} {kind} {tr} {da} {db} {dc} {d_all} {name} := by\n  refine ⟨by decide +kernel, ?_⟩\n  intro γ hγ\n  match γ, hγ with\n{cases}  | _ + {dc}, h => exact absurd h (by omega)\n\ntheorem"
        );
        o += &format!(
            " {op}{n}_rank_le_{rank} :\n    ∃ s : List Term, s.length = {rank} ∧ IsScheme {n} {kind} {tr} {da} {db} {dc} {d_all} s :=\n  ⟨{name}, rfl, {name}_isScheme⟩\n\nend StructuredMM\n"
        );
        Ok(o)
    };
    match run() {
        Ok(s) => {
            print!("{s}");
            0
        }
        Err(e) => {
            eprintln!("emit-lean: {e}");
            2
        }
    }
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
        let terms = load_terms(op, n, &text)?;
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
