//! Search the alternating slice span using decomposable bivectors over F3.
use super::{arithmetic, Model, OctCtx, Rng};
use serde_json::{json, Value};
use std::collections::{BTreeMap, HashMap};

const WEDGE: usize = 28;
const FULL: u32 = (1 << WEDGE) - 1;

#[derive(Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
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
    initial: &[usize],
    rng: &mut Rng,
) -> (Option<[Plane; 12]>, usize) {
    let mut wedge_basis = [Trits::default(); WEDGE];
    let mut quotient_basis = [Trits::default(); WEDGE];
    let mut selection = Vec::with_capacity(12);
    let mut selected_groups = Vec::new();
    let (mut rank, mut quotient_rank) = (0, 0);
    for step in 0..initial.len().max(7) {
        let group = if step < initial.len() {
            initial[step]
        } else {
            let Some(g) = (0..24).find_map(|_| {
                let g = rng.next_u64() as usize % groups.len();
                (!selected_groups.contains(&g)).then_some(g)
            }) else {
                break;
            };
            g
        };
        let (start, end) = groups[group];
        let mut next_basis = wedge_basis;
        let additions: Vec<_> = rows[start..end]
            .iter()
            .filter_map(|row| add_independent(row.1.wedge, &mut next_basis).then_some(row.1))
            .collect();
        if selection.len() + additions.len() > 11 {
            continue;
        }
        selection.extend(additions);
        rank = selection.len();
        wedge_basis = next_basis;
        quotient_rank += usize::from(add_independent(rows[start].0, &mut quotient_basis));
        selected_groups.push(group);
        if rank - quotient_rank == 7 {
            break;
        }
    }
    let dimension = rank - quotient_rank;
    if dimension != 7 {
        return (None, dimension);
    }
    while selection.len() < 12 {
        let row = rows[rng.next_u64() as usize % rows.len()];
        if !row.2 && !selection.iter().any(|plane| plane.wedge == row.1.wedge) {
            selection.push(row.1);
        }
    }
    (selection.try_into().ok(), dimension)
}

fn full_flat(
    rows: &[(Trits, Plane, bool)],
    initial: [Trits; 4],
    rng: &mut Rng,
) -> (Option<[Plane; 12]>, usize) {
    let vectors: Vec<_> = (1..81)
        .filter_map(|mut code| {
            let coefficients = std::array::from_fn::<_, 4, _>(|_| {
                let digit = code % 3;
                code /= 3;
                digit
            });
            if coefficients.iter().find(|&&x| x != 0) != Some(&1) {
                return None;
            }
            let key = coefficients.into_iter().zip(initial).fold(
                Trits::default(),
                |sum, (c, v)| match c {
                    1 => sum.subtract(v.negated()),
                    2 => sum.subtract(v),
                    _ => sum,
                },
            );
            let key = key.normalized().0;
            if key.pivot() >= WEDGE {
                return None;
            }
            let start = rows.partition_point(|row| row.0 < key);
            let end = start + rows[start..].partition_point(|row| row.0 == key);
            Some(&rows[start..end])
        })
        .flatten()
        .collect();
    let mut wedge_basis = [Trits::default(); WEDGE];
    let mut quotient_basis = [Trits::default(); WEDGE];
    let mut planes = Vec::new();
    let mut quotient_rank = 0;
    for (key, plane, isotropic) in vectors {
        if add_independent(plane.wedge, &mut wedge_basis) {
            planes.push((*plane, *isotropic));
            quotient_rank += usize::from(add_independent(*key, &mut quotient_basis));
        }
    }
    let dimension = planes.len() - quotient_rank;
    if dimension != 7 {
        return (None, dimension);
    }
    while planes.len() < 12 {
        let row = rows[rng.next_u64() as usize % rows.len()];
        if !row.2 && !planes.iter().any(|(plane, _)| plane.wedge == row.1.wedge) {
            planes.push((row.1, false));
        }
    }
    (
        planes
            .into_iter()
            .map(|(plane, _)| plane)
            .collect::<Vec<_>>()
            .try_into()
            .ok(),
        dimension,
    )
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
    let mut max_clifford_intersection = 0;
    let mut max_flat_intersection = 0;
    let mut full_flats = 0;
    let mut line_histogram = [0; 5];
    let mut plane_histogram = [0; 14];
    let index: HashMap<_, _> = groups
        .iter()
        .enumerate()
        .map(|(i, &(s, _))| (rows[s].0, i))
        .collect();
    let mut witness = None;
    for i in 0..attempts {
        let a = rng.next_u64() as usize % groups.len();
        let b = rng.next_u64() as usize % groups.len();
        if a == b {
            continue;
        }
        let x = rows[groups[a].0].0;
        let y = rows[groups[b].0].0;
        let mut line = vec![a, b];
        for residue in [x.subtract(y), x.subtract(y.negated())] {
            if let Some(&group) = index.get(&residue.normalized().0) {
                line.push(group);
            }
        }
        line_histogram[line.len()] += 1;
        if line.len() < 3 {
            continue;
        }
        let third = rows[groups[rng.next_u64() as usize % groups.len()].0].0;
        let mut flat = line;
        let along = |a, b| {
            [
                Trits::default(),
                a,
                a.negated(),
                b,
                b.negated(),
                a.subtract(b),
                a.subtract(b.negated()),
                b.subtract(a),
                a.negated().subtract(b),
            ]
        };
        for translation in along(x, y) {
            let projected = third.subtract(translation).normalized().0;
            if let Some(&group) = index.get(&projected) {
                if !flat.contains(&group) {
                    flat.push(group);
                }
            }
        }
        plane_histogram[flat.len()] += 1;
        let (planes, dimension) = select(&rows, &groups, &flat, &mut rng);
        max_clifford_intersection = max_clifford_intersection.max(dimension);
        let planes = planes.or_else(|| {
            let fourth = rows[groups[rng.next_u64() as usize % groups.len()].0].0;
            let (planes, dimension) = full_flat(&rows, [x, y, third, fourth], &mut rng);
            max_flat_intersection = max_flat_intersection.max(dimension);
            full_flats += usize::from(planes.is_some());
            planes
        });
        let Some(planes) = planes else {
            continue;
        };
        full_clifford += 1;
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
        "collision_line_histogram":line_histogram,"collision_plane_histogram":plane_histogram,
        "max_clifford_intersection":max_clifford_intersection,
        "max_flat_intersection":max_flat_intersection,"full_flats":full_flats,
        "completion_witness":witness})
}
