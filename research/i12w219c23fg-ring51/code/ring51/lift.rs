//! Sign bits encode -1. Modulo four, a product is 1 minus twice
//! the XOR of its sign bits. This gives linear necessary constraints.
use crate::{Model, Row};

type Bits = [u64; 10];
const RHS: usize = 621;
fn bit(v: &Bits, i: usize) -> bool {
    v[i / 64] >> (i % 64) & 1 != 0
}
fn toggle(v: &mut Bits, i: usize) {
    v[i / 64] ^= 1 << (i % 64)
}
fn xor(v: &mut Bits, w: &Bits) {
    for (a, b) in v.iter_mut().zip(w) {
        *a ^= b
    }
}
fn pivot(v: &Bits) -> Option<usize> {
    v.iter()
        .enumerate()
        .find(|(_, x)| **x != 0)
        .map(|(i, x)| 64 * i + x.trailing_zeros() as usize)
}
fn index(l: usize, m: usize, k: usize) -> usize {
    207 * l + 9 * m + k
}
fn rhs(a: usize, b: usize, c: usize) -> i32 {
    i32::from(a % 3 == b / 3 && c == 3 * (a / 3) + b % 3)
}

pub fn valid(x: &Model) -> bool {
    for a in 0..9 {
        for b in 0..9 {
            for c in 0..9 {
                let sum: i32 = (0..23).map(|m| x[0][m][a] * x[1][m][b] * x[2][m][c]).sum();
                if sum != rhs(a, b, c) {
                    return false;
                }
            }
        }
    }
    true
}

fn insert(rows: &mut [Bits], mut eq: Bits) -> Result<(), String> {
    while let Some(p) = pivot(&eq) {
        if p == RHS {
            return Err("inconsistent mod-4 equations".into());
        }
        if rows[p] == [0; 10] {
            rows[p] = eq;
            break;
        }
        xor(&mut eq, &rows[p]);
    }
    Ok(())
}

pub struct Space {
    support: Vec<usize>,
    rows: Vec<Bits>,
    gauges: Vec<Bits>,
    free: Vec<usize>,
}

impl Space {
    pub fn new(input: &str) -> Result<Self, String> {
        let b = input.trim().as_bytes();
        if b.len() != 621 || b.iter().any(|x| !matches!(x, b'0' | b'1')) {
            return Err("expected 621 binary digits".into());
        }
        let support: Vec<_> = (0..621).filter(|&i| b[i] == b'1').collect();
        let mut rows = vec![[0; 10]; 621];
        let mut first = [[0; 23]; 2];
        for (l, leg) in b.chunks(207).enumerate() {
            for (m, r) in leg.chunks(9).enumerate() {
                let k = r.iter().position(|&x| x == b'1').ok_or("zero row")?;
                if l < 2 {
                    let p = index(l, m, k);
                    first[l][m] = p;
                    toggle(&mut rows[p], p)
                }
            }
        }
        for a in 0..9 {
            for bb in 0..9 {
                for c in 0..9 {
                    let mut eq = [0; 10];
                    let mut n = 0;
                    for m in 0..23 {
                        let t = [index(0, m, a), index(1, m, bb), index(2, m, c)];
                        if t.iter().all(|&i| b[i] == b'1') {
                            n += 1;
                            for i in t {
                                toggle(&mut eq, i)
                            }
                        }
                    }
                    let delta = n - rhs(a, bb, c);
                    if delta % 2 != 0 {
                        return Err("invalid binary multiplication tensor".into());
                    }
                    if delta % 4 != 0 {
                        toggle(&mut eq, RHS)
                    }
                    insert(&mut rows, eq)?;
                }
            }
        }
        // Generate the nine diagonal axis flips, restoring A/B sign normalization.
        let mut basis = vec![[0; 10]; 621];
        for axis in 0..9 {
            let flip = |i: usize| {
                let (u, v) = [(0, 3), (3, 6), (0, 6)][i / 207];
                axis == u + i % 9 / 3 || axis == v + i % 3
            };
            let mut g = [0; 10];
            for &i in &support {
                let m = i % 207 / 9;
                if flip(i)
                    ^ (i / 207 != 1 && flip(first[0][m]))
                    ^ (i / 207 != 0 && flip(first[1][m]))
                {
                    toggle(&mut g, i)
                }
            }
            insert(&mut basis, g)?;
        }
        let gauges: Vec<_> = basis.into_iter().filter(|g| pivot(g).is_some()).collect();
        for g in &gauges {
            let mut eq = [0; 10];
            toggle(&mut eq, pivot(g).unwrap());
            insert(&mut rows, eq)?;
        }
        let free: Vec<_> = support
            .iter()
            .copied()
            .filter(|&i| rows[i] == [0; 10])
            .collect();
        if free.len() > 20 {
            return Err("more than 20 free bits after gauge reduction".into());
        }
        Ok(Self {
            support,
            rows,
            gauges,
            free,
        })
    }
    pub fn multiplicity(&self) -> usize {
        1 << self.gauges.len()
    }
    pub fn models(&self) -> Vec<Model> {
        let mut out = vec![];
        for mask in 0..1usize << self.free.len() {
            let mut x = [0; 10];
            toggle(&mut x, RHS);
            for (j, &i) in self.free.iter().enumerate() {
                if mask >> j & 1 != 0 {
                    toggle(&mut x, i)
                }
            }
            for &i in self.support.iter().rev() {
                let parity = self.rows[i]
                    .iter()
                    .zip(x)
                    .fold(0, |p, (a, b)| p ^ (a & b).count_ones());
                if parity & 1 != 0 {
                    toggle(&mut x, i)
                }
            }
            let mut model = [[Row::default(); 23]; 3];
            for &i in &self.support {
                model[i / 207][i % 207 / 9][i % 9] = if bit(&x, i) { -1 } else { 1 }
            }
            if valid(&model) {
                out.push(model)
            }
        }
        out
    }
    #[cfg(test)]
    pub fn canonical(&self, mut model: Model) -> Model {
        for g in &self.gauges {
            let p = pivot(g).unwrap();
            if model[p / 207][p % 207 / 9][p % 9] < 0 {
                for &i in &self.support {
                    if bit(g, i) {
                        model[i / 207][i % 207 / 9][i % 9] *= -1
                    }
                }
            }
        }
        model
    }
}
