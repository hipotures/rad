//! Matrix multiplication formats and F2 schemes.
//!
//! Convention (identical to the ALENEX 2027 artifact of Medley et al., generalised to
//! rectangular formats): for `<m,n,p>` (A is m x n, B is n x p, C = AB is m x p) a scheme is a
//! list of rank-one terms `(a, b, c)` of bitmasks, with bit `i*n+j` of `a` the coefficient of
//! `A[i,j]`, bit `j*p+k` of `b` that of `B[j,k]`, and bit `i*p+k` of `c` that of `C[i,k]`.
//! The scheme is valid over F2 iff `sum_t a_t (x) b_t (x) c_t` equals the tensor with ones at
//! `(i*n+j, j*p+k, i*p+k)` for all i, j, k. (No transposition of C.)

use std::fmt;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Format {
    pub m: usize,
    pub n: usize,
    pub p: usize,
}

impl Format {
    pub fn new(m: usize, n: usize, p: usize) -> Result<Self, String> {
        let f = Format { m, n, p };
        if m == 0 || n == 0 || p == 0 {
            return Err(format!("format {f} has a zero dimension"));
        }
        if f.dims().iter().any(|&d| d > 64) {
            return Err(format!("format {f}: each matrix must have at most 64 entries (u64 masks)"));
        }
        Ok(f)
    }

    /// Parses `MxNxP` (also accepts `M,N,P` and `<M,N,P>`).
    pub fn parse(s: &str) -> Result<Self, String> {
        let t = s.trim().trim_start_matches('<').trim_end_matches('>');
        let v: Vec<usize> = t
            .split(['x', ','])
            .map(|x| x.trim().parse::<usize>().map_err(|e| format!("bad format {s:?}: {e}")))
            .collect::<Result<_, _>>()?;
        if v.len() != 3 {
            return Err(format!("bad format {s:?}: expected MxNxP"));
        }
        Format::new(v[0], v[1], v[2])
    }

    /// Number of entries of A, B and C.
    pub fn dims(&self) -> [usize; 3] {
        [self.m * self.n, self.n * self.p, self.m * self.p]
    }

    pub fn masks(&self) -> [u64; 3] {
        self.dims().map(|d| if d == 64 { u64::MAX } else { (1u64 << d) - 1 })
    }

    pub fn naive_rank(&self) -> usize {
        self.m * self.n * self.p
    }
}

impl fmt::Display for Format {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}x{}x{}", self.m, self.n, self.p)
    }
}

pub type Term = [u64; 3];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Scheme {
    pub fmt: Format,
    pub terms: Vec<Term>,
}

fn bits(mut x: u64) -> impl Iterator<Item = usize> {
    std::iter::from_fn(move || {
        if x == 0 {
            None
        } else {
            let b = x.trailing_zeros() as usize;
            x &= x - 1;
            Some(b)
        }
    })
}

impl Scheme {
    /// The standard algorithm: one term per (i, j, k).
    pub fn naive(fmt: Format) -> Self {
        let (m, n, p) = (fmt.m, fmt.n, fmt.p);
        let mut terms = Vec::with_capacity(fmt.naive_rank());
        for i in 0..m {
            for j in 0..n {
                for k in 0..p {
                    terms.push([1u64 << (i * n + j), 1u64 << (j * p + k), 1u64 << (i * p + k)]);
                }
            }
        }
        Scheme { fmt, terms }
    }

    pub fn rank(&self) -> usize {
        self.terms.len()
    }

    /// Number of tensor entries (over F2) where the scheme differs from `<m,n,p>`.
    /// Zero means the Brent equations hold mod 2.
    pub fn residual(&self) -> usize {
        let [da, db, _] = self.fmt.dims();
        // t[a * db + b] = mask over C-indices
        let mut t = vec![0u64; da * db];
        for &[a, b, c] in &self.terms {
            for ia in bits(a) {
                for ib in bits(b) {
                    t[ia * db + ib] ^= c;
                }
            }
        }
        let (m, n, p) = (self.fmt.m, self.fmt.n, self.fmt.p);
        for i in 0..m {
            for j in 0..n {
                for k in 0..p {
                    t[(i * n + j) * db + j * p + k] ^= 1u64 << (i * p + k);
                }
            }
        }
        t.iter().map(|x| x.count_ones() as usize).sum()
    }

    /// Full structural and Brent-equation check over F2.
    pub fn verify(&self) -> Result<(), String> {
        let masks = self.fmt.masks();
        for (t, term) in self.terms.iter().enumerate() {
            for d in 0..3 {
                if term[d] == 0 {
                    return Err(format!("term {t} has a zero factor"));
                }
                if term[d] & !masks[d] != 0 {
                    return Err(format!("term {t} has bits outside the {} format", self.fmt));
                }
            }
        }
        let r = self.residual();
        if r != 0 {
            return Err(format!("Brent equations fail mod 2 at {r} tensor entries"));
        }
        Ok(())
    }

    /// Parses the artifact text format. Lines starting with `#` other than `# shape=` are ignored.
    pub fn parse(text: &str) -> Result<Self, String> {
        let mut fmt = None;
        let mut terms = Vec::new();
        for (ln, line) in text.lines().enumerate() {
            let l = line.trim().trim_start_matches('#').trim();
            if let Some(s) = l.strip_prefix("shape=") {
                fmt = Some(Format::parse(s)?);
                continue;
            }
            if line.trim_start().starts_with('#') || l.is_empty() {
                continue;
            }
            let Some((_, rest)) = l.split_once(':') else {
                return Err(format!("line {}: expected `idx: hexA hexB hexC`", ln + 1));
            };
            let v: Vec<u64> = rest
                .split_whitespace()
                .map(|h| u64::from_str_radix(h, 16).map_err(|e| format!("line {}: {e}", ln + 1)))
                .collect::<Result<_, _>>()?;
            if v.len() != 3 {
                return Err(format!("line {}: expected three hex masks", ln + 1));
            }
            terms.push([v[0], v[1], v[2]]);
        }
        let fmt = fmt.ok_or("no shape= line")?;
        Ok(Scheme { fmt, terms })
    }

    pub fn to_text(&self, name: &str, source: &str) -> String {
        let mut s = format!(
            "# name={name}\n# rank={}\n# field=F2\n# source={source}\nshape={}\n",
            self.rank(),
            self.fmt
        );
        for (i, [a, b, c]) in self.terms.iter().enumerate() {
            s.push_str(&format!("{i}: {a:x} {b:x} {c:x}\n"));
        }
        s
    }

    /// Order-independent 64-bit fingerprint (for file names / deduplication of identical term sets).
    pub fn fingerprint(&self) -> u64 {
        let mut terms = self.terms.clone();
        terms.sort_unstable();
        let mut h: u64 = 0xcbf2_9ce4_8422_2325;
        for t in terms.iter().flatten() {
            h = (h ^ t).wrapping_mul(0x0000_0100_0000_01B3).rotate_left(17);
        }
        h
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn naive_is_valid() {
        for (m, n, p) in [(2, 2, 2), (3, 4, 5), (4, 4, 4), (8, 8, 8), (2, 8, 4)] {
            let s = Scheme::naive(Format::new(m, n, p).unwrap());
            assert_eq!(s.rank(), m * n * p);
            s.verify().unwrap();
        }
    }

    #[test]
    fn strassen_is_valid() {
        // A = [a0 a1; a2 a3], B = [b0 b1; b2 b3], C = [c0 c1; c2 c3] (row-major bits)
        let t = |a: &[usize], b: &[usize], c: &[usize]| {
            let m = |v: &[usize]| v.iter().fold(0u64, |acc, &i| acc | 1 << i);
            [m(a), m(b), m(c)]
        };
        let s = Scheme {
            fmt: Format::new(2, 2, 2).unwrap(),
            terms: vec![
                t(&[0, 3], &[0, 3], &[0, 3]),
                t(&[2, 3], &[0], &[2, 3]),
                t(&[0], &[1, 3], &[1, 3]),
                t(&[3], &[2, 0], &[0, 2]),
                t(&[0, 1], &[3], &[0, 1]),
                t(&[2, 0], &[0, 1], &[3]),
                t(&[1, 3], &[2, 3], &[0]),
            ],
        };
        s.verify().unwrap();
        let mut bad = s.clone();
        bad.terms.pop();
        assert!(bad.verify().is_err());
    }

    #[test]
    fn text_roundtrip() {
        let s = Scheme::naive(Format::new(3, 4, 5).unwrap());
        let back = Scheme::parse(&s.to_text("t", "test")).unwrap();
        assert_eq!(s, back);
    }
}
