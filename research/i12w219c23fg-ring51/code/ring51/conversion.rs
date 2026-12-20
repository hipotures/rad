//! Minimize the sum of row weights minus nine, at fixed leg budgets.
//! Enumerate the forms first. Every useful helper is itself an additional
//! target in the completed chain. This permits rank pruning before basis search.
use super::{Cert, close, graph, replay, selected, targets, unimodular};
use crate::Row;
use rayon::prelude::*;

pub fn cost(c: &Cert) -> usize {
    c.basis.iter().flatten().filter(|&&x| x != 0).count() - 9
}

fn rank(rows: &[u32]) -> usize {
    let mut pivots = [0; 32];
    let mut n = 0;
    for &row in rows {
        let mut r = row;
        while r != 0 {
            let slot = &mut pivots[r.trailing_zeros() as usize];
            if *slot == 0 {
                *slot = r;
                n += 1;
                break;
            }
            r ^= *slot;
        }
    }
    n
}

// The relation for each addition has a fresh output coordinate. In
// production order these rows are independent even modulo two.
fn visit(forms: &[Row], targets: usize, units: usize, helpers: usize, incumbent: &mut Cert) {
    let (rules, candidates) = graph(forms);
    let need = forms.len() - 9;
    if rank(&rules) >= need {
        let done = (1u32 << forms.len()) - 1;
        let required = ((1u32 << units) - 1) << targets;
        let mut subset = (1u32 << (9 - units)) - 1;
        let weights: Vec<_> = forms
            .iter()
            .map(|r| r.iter().filter(|&&x| x != 0).count() - 1)
            .collect();
        let mut best = cost(incumbent);
        while subset < 1 << targets {
            let basis = subset | required;
            let mut mask = subset;
            let mut price = 0;
            while mask != 0 && price < best {
                price += weights[mask.trailing_zeros() as usize];
                mask &= mask - 1;
            }
            if price < best
                && close(basis, &rules, &[]) == done
                && unimodular(&selected(forms, basis))
            {
                *incumbent = replay(forms, basis, &[]);
                best = price;
            }
            let low = 1u32 << subset.trailing_zeros();
            let next = subset + low;
            subset = next | (((subset ^ next) >> 2) / low);
        }
    }
    if helpers == 0 {
        return;
    }
    for h in candidates {
        // Adding h creates exactly one possible triple per generating pair.
        // On the last level even their combined rank must reach need+1.
        if helpers == 1 && rules.len() + h.pairs.len() < need + 1 {
            continue;
        }
        let mut ext = forms.to_vec();
        ext.push(h.value);
        visit(&ext, targets, units, helpers - 1, incumbent);
    }
}

pub fn minimize(rows: &[Row], limit: usize, seed: &Cert) -> Option<Cert> {
    let t = targets(rows);
    let slack = (limit + 9).checked_sub(t.len())?;
    if slack > 2 || t.len() < 9 {
        return None;
    }
    let missing: Vec<_> = (0..9)
        .map(|k| std::array::from_fn(|j| i32::from(j == k)))
        .filter(|r| !t.contains(r))
        .collect();
    // A unit already in the target set is counted as a target. Any useful
    // extra unit is included in the initial basis and consumes one slack.
    (0..1usize << missing.len())
        .into_par_iter()
        .filter(|mask| mask.count_ones() as usize <= slack)
        .map(|mask| {
            let units = mask.count_ones() as usize;
            let mut forms = t.clone();
            forms.extend(selected(&missing, mask as u32));
            let mut best = seed.clone();
            visit(&forms, t.len(), units, slack - units, &mut best);
            best
        })
        .min_by_key(|c| (cost(c), c.basis.clone(), c.steps.clone()))
}

pub fn allowed(r: &Row, t: &[Row]) -> bool {
    t.contains(r) || (r.iter().all(|&x| matches!(x, 0 | 1)) && r.iter().sum::<i32>() == 1)
}
