//! Search the alternating slice span using decomposable bivectors over F3.
use super::{arithmetic, Model, OctCtx, Rng};
use serde_json::{json, Value};
use std::collections::BTreeMap;

const WEDGE: usize = 28;
const FULL: u32 = (1 << WEDGE) - 1;

#[derive(Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord)]
struct Trits {
    one: u32,
    two: u32,
}

impl Trits {
    fn from_digits(digits: impl Iterator<Item = u8>) -> Self {
        digits.enumerate().fold(Self::default(), |mut acc, (i, d)| {
            acc.one |= u32::from(d == 1) << i;
            acc.two |= u32::from(d == 2) << i;
            acc
        })
    }

    fn subtract(self, other: Self) -> Self {
        let zero = !(self.one | self.two);
        let other_zero = !(other.one | other.two);
        Self {
            one: (self.one & other_zero) | (self.two & other.one) | (zero & other.two),
            two: (self.two & other_zero) | (zero & other.one) | (self.one & other.two),
        }
    }

    fn negated(self) -> Self {
        Self {
            one: self.two,
            two: self.one,
        }
    }

    fn pivot(self) -> usize {
        ((self.one | self.two) & FULL).trailing_zeros() as usize
    }

    fn normalized(self) -> (Self, bool) {
        let low = (self.one | self.two) & (self.one | self.two).wrapping_neg();
        if self.one & low != 0 {
            (self, false)
        } else {
            (self.negated(), true)
        }
    }
}

#[derive(Clone, Copy)]
struct Plane {
    u: [u8; 8],
    v: [u8; 8],
    wedge: Trits,
}

fn f3(x: crate::Q) -> u8 {
    assert_ne!(x.d % 3, 0);
    (x.n.rem_euclid(3) * (x.d % 3) % 3) as u8
}

fn quotient(mut wedge: Trits, clifford: &[Trits; WEDGE]) -> Trits {
    for (i, &basis) in clifford.iter().enumerate() {
        let bit = 1 << i;
        if basis.one == 0 {
            continue;
        }
        if wedge.one & bit != 0 {
            wedge = wedge.subtract(basis);
        } else if wedge.two & bit != 0 {
            wedge = wedge.subtract(basis.negated());
        }
    }
    wedge
}

fn add_independent(mut v: Trits, basis: &mut [Trits; WEDGE]) -> bool {
    loop {
        let pivot = v.pivot();
        if pivot >= WEDGE {
            return false;
        }
        let (normalized, _) = v.normalized();
        if basis[pivot].one == 0 {
            basis[pivot] = normalized;
            return true;
        }
        v = normalized.subtract(basis[pivot]);
    }
}

fn clifford_basis(model: &Model) -> [Trits; WEDGE] {
    assert_eq!(model.name, "C2_RHO");
    let mut basis = [Trits::default(); WEDGE];
    for k in 1..8 {
        let coefficients = (0..8).flat_map(|i| {
            (i + 1..8).map(move |j| {
                let eq = model
                    .equations
                    .iter()
                    .find(|eq| eq.first == [i, j + 8, k + 16])
                    .unwrap();
                f3(eq.target)
            })
        });
        assert!(add_independent(
            Trits::from_digits(coefficients),
            &mut basis
        ));
    }
    basis
}

fn dot(a: &[u8; 8], b: &[u8; 8]) -> u8 {
    a.iter().zip(b).map(|(&x, &y)| x * y).sum::<u8>() % 3
}

fn enumerate_planes(model: &Model) -> Vec<(Trits, Plane, bool)> {
    let clifford = clifford_basis(model);
    let mut rows = Vec::new();
    for a in 0..8 {
        for b in a + 1..8 {
            let free_u = 6 - a;
            let free_v = 7 - b;
            for k in 0..3_usize.pow((free_u + free_v) as u32) {
                let mut n = k;
                let mut u = [0; 8];
                let mut v = [0; 8];
                u[a] = 1;
                v[b] = 1;
                for i in a + 1..8 {
                    if i != b {
                        u[i] = (n % 3) as u8;
                        n /= 3;
                    }
                }
                for i in b + 1..8 {
                    v[i] = (n % 3) as u8;
                    n /= 3;
                }
                let wedge =
                    Trits::from_digits((0..8).flat_map(|i| {
                        (i + 1..8).map(move |j| (u[i] * v[j] + 9 - u[j] * v[i]) % 3)
                    }));
                let residue = quotient(wedge, &clifford);
                assert!(
                    residue.pivot() < WEDGE,
                    "A rank-two form lies in the Clifford subspace"
                );
                let (residue, negated) = residue.normalized();
                let (u, wedge) = if negated {
                    (u.map(|x| (3 - x) % 3), wedge.negated())
                } else {
                    (u, wedge)
                };
                let isotropic = dot(&u, &u) == 0 && dot(&v, &v) == 0 && dot(&u, &v) == 0;
                rows.push((residue, Plane { u, v, wedge }, isotropic));
            }
        }
    }
    rows.sort_unstable_by_key(|row| row.0);
    rows
}

fn select(
    rows: &[(Trits, Plane, bool)],
    groups: &[(usize, usize)],
    rng: &mut Rng,
) -> Option<([Plane; 12], usize)> {
    let mut basis = [Trits::default(); WEDGE];
    let mut selection = Vec::with_capacity(12);
    let mut selected_groups = Vec::new();
    let mut dimension = 0;
    for _ in 0..4 {
        let group = (0..32).find_map(|_| {
            let g = rng.next_u64() as usize % groups.len();
            (!selected_groups.contains(&g)).then_some(g)
        })?;
        selected_groups.push(group);
        let (start, end) = groups[group];
        let anchor = rows[start].1;
        let mut picked = false;
        for &(_, plane, _) in &rows[start + 1..end] {
            if add_independent(plane.wedge.subtract(anchor.wedge), &mut basis) {
                if !picked {
                    selection.push(anchor);
                    picked = true;
                }
                selection.push(plane);
                dimension += 1;
            }
        }
        if dimension == 7 {
            break;
        }
    }
    if dimension < 7 {
        return None;
    }
    let from_collisions = selection.len();
    while selection.len() < 12 {
        let row = rows[rng.next_u64() as usize % rows.len()];
        if !row.2 && !selection.iter().any(|plane| plane.wedge == row.1.wedge) {
            selection.push(row.1);
        }
    }
    Some((selection.try_into().ok()?, from_collisions))
}

fn solve_symmetric(model: &Model, selection: &[Plane; 12]) -> Option<[[[i128; 8]; 2]; 12]> {
    let mut system = [[0i32; 37]; 36];
    let mut row = 0;
    for i in 0..8 {
        for j in i..8 {
            for (p, plane) in selection.iter().enumerate() {
                let (u, v) = (plane.u, plane.v);
                system[row][3 * p] = i32::from(u[i] * u[j]) % 3;
                system[row][3 * p + 1] = i32::from(u[i] * v[j] + v[i] * u[j]) % 3;
                system[row][3 * p + 2] = i32::from(v[i] * v[j]) % 3;
            }
            let target = model
                .equations
                .iter()
                .find(|eq| eq.first == [i, j + 8, 16])
                .unwrap()
                .target;
            system[row][36] = i32::from(f3(target));
            row += 1;
        }
    }
    let mut solution = [0; 36];
    let mut pivots = [0; 36];
    let mut rank = 0;
    for c in 0..36 {
        let Some(p) = (rank..36).find(|&r| system[r][c] != 0) else {
            continue;
        };
        system.swap(rank, p);
        let inverse = system[rank][c];
        for i in c..37 {
            system[rank][i] = (system[rank][i] * inverse) % 3;
        }
        for r in 0..36 {
            if r == rank {
                continue;
            }
            let factor = system[r][c];
            for i in c..37 {
                system[r][i] = (system[r][i] - factor * system[rank][i]).rem_euclid(3);
            }
        }
        pivots[rank] = c;
        rank += 1;
    }
    if system[rank..].iter().any(|row| row[36] != 0) {
        return None;
    }
    for r in 0..rank {
        solution[pivots[r]] = system[r][36];
    }
    let mut transformed = [[[0; 8]; 2]; 12];
    for (r, plane) in selection.iter().enumerate() {
        let a = solution[3 * r];
        let b = solution[3 * r + 1];
        let c = solution[3 * r + 2];
        let coefficients = if [a, b, c] == [0, 0, 0] {
            [1, 0, 0, 1]
        } else {
            if (a * c - b * b).rem_euclid(3) != 2 {
                return None;
            }
            (0i32..81)
                .map(|mut n| {
                    std::array::from_fn::<_, 4, _>(|_| {
                        let v = n % 3;
                        n /= 3;
                        v
                    })
                })
                .find(|&[p, q, x, y]| {
                    (p * y - q * x).rem_euclid(3) != 0
                        && (2 * p * x) % 3 == a
                        && (p * y + q * x) % 3 == b
                        && (2 * q * y) % 3 == c
                })?
        };
        let [p, q, x, y] = coefficients;
        transformed[r] = std::array::from_fn(|mode| {
            let (a, b) = if mode == 0 { (p, q) } else { (x, y) };
            std::array::from_fn(|i| {
                i128::from(a * i32::from(plane.u[i]) + b * i32::from(plane.v[i])) % 3
            })
        });
    }
    Some(transformed)
}

pub fn audit(ctx: &OctCtx, attempts: usize, seed: u64) -> Value {
    let models = super::models(ctx);
    let model = &models[0];
    let rows = enumerate_planes(model);
    let mut classes = BTreeMap::new();
    let mut groups = Vec::new();
    let mut isotropic = 0;
    let mut start = 0;
    while start < rows.len() {
        let end = start + rows[start..].partition_point(|row| row.0 == rows[start].0);
        *classes.entry(end - start).or_insert(0_u32) += 1;
        isotropic += rows[start..end].iter().filter(|row| row.2).count();
        if end - start >= 2 {
            groups.push((start, end));
        }
        start = end;
    }
    let completion = arithmetic::Completion::new(model);
    let mut rng = Rng(seed);
    let mut full_clifford = 0;
    let mut max_collision_planes = 0;
    let mut witness = None;
    for i in 0..attempts {
        let Some((planes, from_collisions)) = select(&rows, &groups, &mut rng) else {
            continue;
        };
        full_clifford += 1;
        max_collision_planes = max_collision_planes.max(from_collisions);
        let Some(inputs) = solve_symmetric(model, &planes) else {
            continue;
        };
        let ranks = completion.modular(&inputs, 3);
        assert!(ranks.iter().all(|&(_, consistent)| consistent));
        witness = Some(json!({"trial":i,"inputs":inputs,"ranks":ranks}));
        break;
    }
    json!({"model":model.name,"seed":seed,"attempts":attempts,"planes":rows.len(),"isotropic_planes":isotropic,
        "quotient_classes":classes,"full_clifford_selections":full_clifford,
        "max_collision_planes":max_collision_planes,"completion_witness":witness})
}
