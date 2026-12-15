//! Systematic enumeration of finite subgroups H < Spin(8) \ G_2 (and
//! mode-coupled triality subgroups in Spin(8) x| S_3^mode) and their
//! equivariant rank-23 and rank-24 ansatze.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

use crate::oct::{
    ActiveEq, Ansatz, CanonKey, OctTables, OrbitType, SP, SymElem, close_group, compute_active_eqs,
    find_orbit_types, verify_t_invariance,
};

pub struct GroupInfo {
    pub name: String,
    pub desc: String,
    pub order: usize,
    pub elems: Vec<SymElem>,
    pub active_eqs: Vec<ActiveEq>,
    pub orbit_types: Vec<OrbitType>,
}

fn gcd_usize(mut a: usize, mut b: usize) -> usize {
    while b != 0 {
        let t = a % b;
        a = b;
        b = t;
    }
    a
}

pub fn build_candidate_groups(oct: &OctTables) -> Vec<GroupInfo> {
    let k_conj = SP::diag([1, -1, -1, -1, -1, -1, -1, -1]);
    let tau = SymElem::new(k_conj, SP::ID, k_conj, [2, 0, 1]);
    let rho = SymElem::new(k_conj, k_conj, k_conj, [1, 0, 2]);

    let s123 = SymElem::diag_g2([1, 1, 1, 1, -1, -1, -1, -1]);
    let s145 = SymElem::diag_g2([1, 1, -1, -1, 1, 1, -1, -1]);
    let s246 = SymElem::diag_g2([1, -1, 1, -1, 1, -1, 1, -1]);

    let p3_sp = SP {
        pi: [0, 1, 4, 5, 6, 7, 2, 3],
        s: [1, 1, 1, 1, 1, -1, 1, -1],
    };
    let p2_sp = SP {
        pi: [0, 1, 2, 3, 6, 7, 4, 5],
        s: [1, 1, -1, -1, -1, 1, -1, 1],
    };
    let p3 = SymElem::new(p3_sp, p3_sp, p3_sp, [0, 1, 2]);
    let p2 = SymElem::new(p2_sp, p2_sp, p2_sp, [0, 1, 2]);

    let m1 = SymElem::moufang(1, oct);
    let m2 = SymElem::moufang(2, oct);

    // Real involutions in Spin(8) \ G_2 (square to +I on all 3 modes -> real fixed terms!)
    let n1 = s246.mul(m1);
    let n2 = s145.mul(m2);
    // Mode-swapping Moufang involutions (square to +I -> real fixed terms!)
    let rm1 = rho.mul(m1);
    let rn1 = rho.mul(n1);

    let all_gens = [
        ("TAU", tau),
        ("RHO", rho),
        ("S123", s123),
        ("S145", s145),
        ("S246", s246),
        ("P3", p3),
        ("P2", p2),
        ("M1", m1),
        ("M2", m2),
        ("N1", n1),
        ("N2", n2),
        ("RM1", rm1),
        ("RN1", rn1),
    ];
    for &(name, g) in &all_gens {
        assert!(
            verify_t_invariance(g, oct),
            "Generator {} failed 512/512 exact T_O invariance!",
            name
        );
    }

    let candidates: Vec<(&str, &str, Vec<SymElem>)> = vec![
        // Order 2
        ("C2_N1", "Order-2 real Spin(8)\\G2 involution N1 = S246*M1", vec![n1]),
        ("C2_RM1", "Order-2 mode-swap Moufang involution RHO*M1", vec![rm1]),
        ("C2_RN1", "Order-2 mode-swap involution RHO*N1", vec![rn1]),
        ("C2_RHO", "Order-2 pure mode-swap RHO (U<->V)", vec![rho]),
        ("C2_M1", "Order-2 Moufang involution M1 (M_89 group; even rank only)", vec![m1]),
        // Order 3
        ("C3_TAU", "Order-3 mode-coupled triality TAU", vec![tau]),
        ("C3_TAU_S123", "Order-6 twisted mode-triality <TAU*S123>", vec![tau.mul(s123)]),
        // Order 4
        ("V4_N1_S123", "Order-4 V4 = <N1, S123> in Spin(8)\\G2", vec![n1, s123]),
        ("V4_N1_N2", "Order-4 <N1, N2> in Spin(8)\\G2", vec![n1, n2]),
        ("V4_N1_RM1", "Order-4 <N1, RHO*M1> mode-coupled", vec![n1, rm1]),
        ("V4_M1_S246", "Order-4 <M1, S246> in Spin(8)\\G2", vec![m1, s246]),
        ("V4_M1_S123", "Order-4 <M1, S123> (M_77 group; even rank only)", vec![m1, s123]),
        ("V4_M1_M2", "Order-4 <M1, M2> in Spin(8)\\G2", vec![m1, m2]),
        ("V4_M1_RHO", "Order-4 <M1, RHO> mode-coupled", vec![m1, rho]),
        ("V4_RM1_S123", "Order-4 <RHO*M1, S123> mode-coupled", vec![rm1, s123]),
        ("V4_RM1_S246", "Order-4 <RHO*M1, S246> mode-coupled", vec![rm1, s246]),
        ("C4_M1_P2", "Order-4 <M1, P2> in Spin(8)\\G2", vec![m1, p2]),
        ("V4_N1_P2", "Order-4 <N1, P2> in Spin(8)\\G2", vec![n1, p2]),
        // Order 6 / 12 / 24
        ("S3_MODE", "Order-6 S3^mode = <TAU, RHO>", vec![tau, rho]),
        ("C6_P3_M1", "Order-6 C6 = <P3, M1> in Spin(8)\\G2", vec![p3, m1]),
        ("S3_P3_RM1", "Order-6 <P3, RHO*M1> mode-coupled", vec![p3, rm1]),
        ("G_P3_N1", "Order-6 <P3, N1> in Spin(8)\\G2", vec![p3, n1]),
        ("G_TAU_M1", "Order-12 <TAU, M1> mode-coupled triality", vec![tau, m1]),
        // Order 8
        ("C23_N1_S123_S145", "Order-8 C2^3 = <N1, S123, S145> in Spin(8)\\G2", vec![n1, s123, s145]),
        ("G_N1_S123_RM1", "Order-8 <N1, S123, RHO*M1>", vec![n1, s123, rm1]),
        ("G_M1_S123_RHO", "Order-8 <M1, S123, RHO>", vec![m1, s123, rho]),
        ("G_M1_M2_S123", "Order-8 <M1, M2, S123> in Spin(8)\\G2", vec![m1, m2, s123]),
        ("G_M1_M2_RHO", "Order-8 <M1, M2, RHO>", vec![m1, m2, rho]),
    ];

    let mut groups = Vec::new();
    let mut seen_groups: BTreeSet<Vec<CanonKey>> = BTreeSet::new();

    for (name, desc, gens) in candidates {
        let Some(elems) = close_group(&gens, 24) else {
            continue;
        };
        if elems.iter().all(|e| e.is_in_g2()) {
            continue;
        }
        let mut gkey: Vec<CanonKey> = elems.iter().map(|e| e.canon_key()).collect();
        gkey.sort();
        if !seen_groups.insert(gkey) {
            continue;
        }
        let active_eqs = compute_active_eqs(&elems, oct);
        let orbit_types = find_orbit_types(&elems);
        groups.push(GroupInfo {
            name: name.to_string(),
            desc: desc.to_string(),
            order: elems.len(),
            elems,
            active_eqs,
            orbit_types,
        });
    }
    groups
}

fn dfs_partitions(
    idx: usize,
    rem: usize,
    avail: &[usize],
    group_order: usize,
    cur: &mut BTreeMap<usize, usize>,
    out: &mut Vec<BTreeMap<usize, usize>>,
) {
    if rem == 0 {
        out.push(cur.clone());
        return;
    }
    if idx == avail.len() {
        return;
    }
    let sz = avail[idx];
    let mut max_cnt = rem / sz;
    if sz == 1 {
        max_cnt = max_cnt.min(8);
    } else if sz == 2 && group_order >= 4 {
        max_cnt = max_cnt.min(6);
    }
    for c in (0..=max_cnt).rev() {
        if c > 0 {
            cur.insert(sz, c);
        } else {
            cur.remove(&sz);
        }
        dfs_partitions(idx + 1, rem - c * sz, avail, group_order, cur, out);
    }
    cur.remove(&sz);
}

pub fn enumerate_partitions_for_rank(
    group: &GroupInfo,
    target_rank: usize,
    max_per_group: usize,
) -> Vec<Ansatz> {
    let mut avail_set = BTreeSet::new();
    for ot in &group.orbit_types {
        avail_set.insert(ot.orbit_size);
    }
    let avail: Vec<usize> = avail_set.into_iter().rev().collect();
    if avail.is_empty() {
        return Vec::new();
    }
    let g_all = avail.iter().copied().reduce(gcd_usize).unwrap();
    if target_rank % g_all != 0 {
        return Vec::new();
    }

    let free_ot = group
        .orbit_types
        .iter()
        .find(|ot| ot.orbit_size == group.order)
        .unwrap();
    let mut nonfree_by_size: BTreeMap<usize, Vec<&OrbitType>> = BTreeMap::new();
    for ot in &group.orbit_types {
        if ot.orbit_size < group.order {
            nonfree_by_size.entry(ot.orbit_size).or_default().push(ot);
        }
    }
    for list in nonfree_by_size.values_mut() {
        list.sort_by(|a, b| {
            let da = a.n_vars as i32 - a.n_gauges as i32;
            let db = b.n_vars as i32 - b.n_gauges as i32;
            db.cmp(&da)
        });
    }

    let mut size_parts = Vec::new();
    let mut cur = BTreeMap::new();
    dfs_partitions(0, target_rank, &avail, group.order, &mut cur, &mut size_parts);

    let n_eqs = group.active_eqs.len() as i32;
    let mut ansatze = Vec::new();
    let mut seen_names = BTreeSet::new();

    for sp in size_parts {
        let mut opts_per_size: Vec<Vec<Vec<(&OrbitType, usize)>>> = Vec::new();
        for (&sz, &cnt) in &sp {
            if sz == group.order {
                opts_per_size.push(vec![vec![(free_ot, cnt)]]);
                continue;
            }
            let cands = &nonfree_by_size[&sz];
            let mut opts = Vec::new();
            // Homogeneous top-3 character types
            for &ct in cands.iter().take(3) {
                opts.push(vec![(ct, cnt)]);
            }
            // Balanced split across top 2..4 character types when cnt >= 2
            if cnt >= 2 && cands.len() >= 2 {
                let k = cnt.min(cands.len()).min(4);
                let base = cnt / k;
                let rem = cnt % k;
                let bal: Vec<(&OrbitType, usize)> = (0..k)
                    .map(|i| (cands[i], base + if i < rem { 1 } else { 0 }))
                    .collect();
                opts.push(bal);
            }
            opts_per_size.push(opts);
        }

        // Cartesian product over opts_per_size
        let mut combos: Vec<Vec<(&OrbitType, usize)>> = vec![Vec::new()];
        for opts in &opts_per_size {
            let mut next = Vec::new();
            for c in &combos {
                for opt in opts {
                    let mut c2 = c.clone();
                    c2.extend_from_slice(opt);
                    next.push(c2);
                }
            }
            combos = next;
        }

        let part_str = sp
            .iter()
            .rev()
            .map(|(sz, cnt)| format!("{}xo{}", cnt, sz))
            .collect::<Vec<_>>()
            .join("+");

        for sel in combos {
            let n_vars: usize = sel.iter().map(|(ot, c)| ot.n_vars * c).sum();
            let n_gauges: usize = sel.iter().map(|(ot, c)| ot.n_gauges * c).sum();
            let exp_dim = n_vars as i32 - n_gauges as i32 - n_eqs;
            if exp_dim < -14 {
                continue;
            }
            let sel_str = sel
                .iter()
                .map(|(ot, c)| format!("{}x{}", c, ot.label))
                .collect::<Vec<_>>()
                .join("_");
            let aname = format!("{}_R{}_{}", group.name, target_rank, sel_str);
            if !seen_names.insert(aname.clone()) {
                continue;
            }
            if let Some(ans) = Ansatz::build(
                aname,
                group.name.clone(),
                group.order,
                part_str.clone(),
                &sel,
                &group.elems,
                group.active_eqs.clone(),
            ) {
                ansatze.push(ans);
            }
        }
    }

    ansatze.sort_by(|a, b| {
        let fa = if a.expected_dim >= -10 { 0 } else { 1 };
        let fb = if b.expected_dim >= -10 { 0 } else { 1 };
        fa.cmp(&fb)
            .then(b.expected_dim.cmp(&a.expected_dim))
            .then(a.active_eqs.len().cmp(&b.active_eqs.len()))
            .then(a.name.cmp(&b.name))
    });
    ansatze.truncate(max_per_group);
    ansatze
}

fn json_escape(s: &str) -> String {
    s.replace('\\', "\\\\").replace('"', "\\\"")
}

pub fn write_manifest_json(
    path: &str,
    groups: &[GroupInfo],
    cal_r24: &[Ansatz],
    r23: &[Ansatz],
    branch_b_r24: &[Ansatz],
) {
    if let Some(parent) = Path::new(path).parent() {
        fs::create_dir_all(parent).unwrap();
    }
    let mut out = String::new();
    out.push_str("{\n");
    out.push_str(&format!("  \"n_groups_enumerated\": {},\n", groups.len()));
    out.push_str(&format!("  \"n_calibration_r24\": {},\n", cal_r24.len()));
    out.push_str(&format!("  \"n_r23_ansatze\": {},\n", r23.len()));
    out.push_str(&format!("  \"n_branch_b_r24\": {},\n", branch_b_r24.len()));

    out.push_str("  \"groups\": [\n");
    for (i, g) in groups.iter().enumerate() {
        let osizes: Vec<usize> = g
            .orbit_types
            .iter()
            .map(|o| o.orbit_size)
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect();
        let comma = if i + 1 < groups.len() { "," } else { "" };
        out.push_str(&format!(
            "    {{\"name\": \"{}\", \"desc\": \"{}\", \"order\": {}, \"n_active_eqs\": {}, \"orbit_sizes\": {:?}}}{}\n",
            json_escape(&g.name),
            json_escape(&g.desc),
            g.order,
            g.active_eqs.len(),
            osizes,
            comma
        ));
    }
    out.push_str("  ],\n");

    let write_ans_arr = |out: &mut String, key: &str, arr: &[Ansatz], trailing_comma: bool| {
        out.push_str(&format!("  \"{}\": [\n", key));
        for (i, a) in arr.iter().enumerate() {
            let comma = if i + 1 < arr.len() { "," } else { "" };
            out.push_str(&format!(
                "    {{\"name\": \"{}\", \"group\": \"{}\", \"order\": {}, \"rank\": {}, \"partition\": \"{}\", \"n_active_eqs\": {}, \"n_vars\": {}, \"n_gauge_dofs\": {}, \"expected_dim\": {}}}{}\n",
                json_escape(&a.name),
                json_escape(&a.group_name),
                a.group_order,
                a.rank,
                json_escape(&a.partition_str),
                a.active_eqs.len(),
                a.n_vars,
                a.n_gauge_dofs,
                a.expected_dim,
                comma
            ));
        }
        out.push_str(if trailing_comma { "  ],\n" } else { "  ]\n" });
    };

    write_ans_arr(&mut out, "calibration_r24", cal_r24, true);
    write_ans_arr(&mut out, "r23_ansatze", r23, true);
    write_ans_arr(&mut out, "branch_b_r24", branch_b_r24, false);
    out.push_str("}\n");

    fs::write(path, out).unwrap();
}
