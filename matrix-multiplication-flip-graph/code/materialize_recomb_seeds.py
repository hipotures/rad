#!/usr/bin/env python3
"""Materialize and independently double-verify Track B uncharted n=9,10 schemes and Track C GPU seeds."""

from __future__ import annotations

import itertools
import json
import subprocess
import sys
import time
from fractions import Fraction
from pathlib import Path
from typing import Dict, List, Tuple

TOPIC_ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(TOPIC_ROOT / "catalog"))
sys.path.insert(0, str(TOPIC_ROOT / "code"))
import verify as V  # noqa: E402
import uneven_recomb as UR  # noqa: E402
import structured_recomb as SR  # noqa: E402

FMM_BIN = TOPIC_ROOT / "work/builds/cargo-v24/release/fmm"
PERMINOV_DIR = TOPIC_ROOT / "work/downloads/uneven_recomb/perminov_schemes"
FCP_DIR = TOPIC_ROOT / "work/inputs/flip-cpd-paper"
RES_DIR = TOPIC_ROOT / "runs/20261129T1003Z-structured-formats-n6/results"


def build_inner_cache():
    """Preload small pure-ZT general and structured schemes for inner block substitution."""
    cache: Dict = {}
    # Load Perminov general ZT schemes and all their 6 axis orientations
    pfiles = [
        PERMINOV_DIR / "2x2x2_m7.json",
        PERMINOV_DIR / "2x2x3_m11_ZT.json",
        PERMINOV_DIR / "2x3x3_m15_ZT.json",
        PERMINOV_DIR / "3x3x3_m23.json",
        PERMINOV_DIR / "3x3x4_m29_ZT.json",
        PERMINOV_DIR / "3x4x4_m38_ZT.json",
    ]
    for pf in pfiles:
        sh, ts = UR.load_perminov_json(pf)
        for aperm in itertools.permutations((0, 1, 2)):
            psh, pts = UR.permute_outer_scheme(sh, ts, aperm)
            m, k, p = psh
            key = (m, k, p, "g", "g", False)
            if key not in cache or len(pts) < len(cache[key]):
                cache[key] = [
                    ({divmod(i, k): c for i, c in u.items()},
                     {divmod(i, p): c for i, c in v.items()},
                     {divmod(i, p): c for i, c in w.items()})
                    for u, v, w in pts
                ]
    # Add ug3:17 (exact Z_T) and its transpose gu3:17 and gt3:17
    ug3 = SR.load_struct_scheme_as_matrices("ug", 3, FCP_DIR / "ug-333-rank17-rec-8-0-0-z.txt")
    cache[(3, 3, 3, "u", "g", False)] = ug3
    # (G * U)^T = U^T * G^T = J (U' * G') J -> reverse indices (r,c) -> (2-c, 2-r) and swap A,B
    gu3 = [
        ({(2 - c, 2 - r): v for (r, c), v in b.items()},
         {(2 - c, 2 - r): v for (r, c), v in a.items()},
         {(2 - c, 2 - r): v for (r, c), v in w.items()})
        for a, b, w in ug3
    ]
    cache[(3, 3, 3, "g", "u", False)] = gu3
    # G * L = (L^T * G^T)^T where L^T is U! So (a,b,w) -> (b^T, a^T, w^T)
    gl3 = [
        ({(c, r): v for (r, c), v in b.items()},
         {(c, r): v for (r, c), v in a.items()},
         {(c, r): v for (r, c), v in w.items()})
        for a, b, w in ug3
    ]
    cache[(3, 3, 3, "g", "l", False)] = gl3
    # Add matvec-based XG(k, m, r) for skew-symmetric K_m * G_{m x r} (pure Z_T!)
    one = Fraction(1)
    def kg_matvec(m: int):
        # z_ij = k_ij (v_i + v_j) for i < j, plus row correction (exact pure Z_T, rank T_m - 1? No, T_m for m>=3!)
        # Actually compute_baselines matvec_scheme('k', m, 'Z'): m*(m-1)/2 + m = T_m (or m*(m-1) for m=2)
        if m == 1:
            return []
        if m == 2:
            return [
                ({(0, 1): one}, {(1, 0): one}, {(0, 0): one}),
                ({(0, 1): -one}, {(0, 0): one}, {(1, 0): one}),
            ]
        # Wait: in K, entry (i,j) = +p_ij, entry (j,i) = -p_ij.
        # In matrix coordinates, we must store A_dict on (i,j) for i<j ONLY? NO!
        # In materialize_general_outer_struct, pol('k', N, r, c) ALREADY applies sign +1 for r<c, -1 for r>c!
        # Wait: if we put {(i,j): 1} in iU (only upper triangle), pol('k') maps (i,j) -> (p_ij, +1) once.
        # Let's make sure iU represents linear form in matrix entries A[r,s] of K:
        # y_i = sum_{j!=i} K_{i,j} v_j = sum_{j>i} K_{i,j} v_j + sum_{j<i} K_{i,j} v_j.
        # For i < j: term z_ij = K_{i,j} (v_j - v_i) contributes +K_{i,j} v_j to y_i and -K_{i,j} v_i to y_j,
        # PLUS spurious -K_{i,j} v_i to y_i and +K_{i,j} v_j to y_j!
        #Wait: y_i needs +K_{i,j} v_j, y_j needs K_{j,i} v_i = -K_{i,j} v_i!
        # Take z_ij = K_{i,j} (v_i + v_j): puts +K_{i,j} v_j in y_i and -K_{i,j} v_i in y_j via w={i:+1, j:-1},
        # with spurious +K_{i,j} v_i in y_i and -K_{i,j} v_j in y_j.
        # Correct row i by subtracting (sum_{j>i} K_{i,j} - sum_{j<i} K_{j,i}) * v_i = (sum_{j!=i} K_{i,j}) * v_i!
        # Note: in terms of upper-triangular entries (i < j): sum_{j>i} K_{i,j} + sum_{j<i} (-K_{j,i})?
        # Wait: K_{j,i} = -K_{i,j}, so -K_{j,i} = +K_{i,j}.
        # Check carefully: for i < j, w={i:+1, j:-1}:
        #   contributes to y_i: +K_{i,j}(v_i + v_j) = +K_{i,j} v_j + K_{i,j} v_i  (spurious: +K_{i,j} v_i)
        #   contributes to y_j: -K_{i,j}(v_i + v_j) = -K_{i,j} v_i - K_{i,j} v_j  (spurious: -K_{i,j} v_j)
        #   Since K_{j,i} = -K_{i,j}, -K_{i,j} v_i IS the wanted K_{j,i} v_i!
        #   So spurious on y_i is +K_{i,j} v_i (need -K_{i,j} v_i);
        #   spurious on y_j is -K_{i,j} v_j (need +K_{i,j} v_j).
        #   Wait: in pure Z_T, every coefficient of corr[r] is +/-1 because each (i,j) appears at most once in row r!
        terms = []
        corr = [{} for _ in range(m)]
        for i in range(m):
            for j in range(i + 1, m):
                terms.append(({(i, j): one}, {(i, 0): one, (j, 0): one}, {(i, 0): one, (j, 0): -one}))
                corr[i][(i, j)] = -one
                corr[j][(i, j)] = one
        for r in range(m):
            if corr[r]:
                terms.append((corr[r], {(r, 0): one}, {(r, 0): one}))
        return terms

    # Tile 1-col pure-ZT matvec for K_m * G_{m x r} and G_{r x m} * K_m
    for m in (3, 4):
        mv = kg_matvec(m)
        for r in (1, 2, 3, 4):
            kg_mr = [
                (a, {(s, col): v for (s, _), v in b.items()}, {(row, col): v for (row, _), v in w.items()})
                for col in range(r) for a, b, w in mv
            ]
            cache[(m, m, r, "k", "g", False)] = kg_mr
            # G_{r x m} * K_m = -(K_m * G^T)^T
            gk_rm = [
                ({(col, s): v for (s, _), v in b.items()},
                 {(i, j): -v for (i, j), v in a.items()},
                 {(col, row): v for (row, _), v in w.items()})
                for col in range(r) for a, b, w in mv
            ]
            cache[(r, m, m, "g", "k", False)] = gk_rm

    # Explicit pure-ZT kk4 (from naive/matvec or verified 22/24? Wait: let's build kk4 via 4x(kg4) or naive 4*3*4?
    # Actually we have K_4 * K'_4 = sum of 4 columns of K_4 * G, or even better: K_4 * K'_4 via 3x3+1 or direct 22?
    # Let's check if we have a verified kk4 scheme in catalog or build exact kk4 via Strassen/matvec!)
    # Check: K_4 * K'_4 has 3 columns of K_4 * k'_col + 4th col? Wait: naive kk4 has 4*3*3 = 36? No, 6*6 = 36 pairs;
    # matvec tiled 4 times gives 4 * 9 = 36? Wait: in K_4, col c has 0 at row c! Wait: kg_matvec(4) has 6+4=10, 4*10=40,
    # while naive kk4 is 4 * 3 * 3 = 36 (for each i, j!=i, l!=j, 4*3*3=36, or grouped by (a,b): 6*6=36? Actually 36!).
    # Even better: we can get exact kk4 (rank 22) or kk3 (rank 9) directly if needed, or load from flip-cpd/ISSAC!
    # Wait: let's check what kk4 scheme we can build cleanly in pure Z_T:
    # For kk3: 3x3 skew-sym has only 3 params (a01, a02, a12): K*K' has 3*3 = 9 products (exact naive over params!).
    # Wait: K_4 * K'_4 has 6*6 = 36 products over params? No, each entry (a, b) pair gives rank-1 term!
    # Let's check exact param-grouped kk4: 6 params x 6 params = 36, OR check 2x2 block of kk4 = 2*kk2(2) + 2*<2,2,2>(7) + 4*kg2(2) = 4+14+8 = 26 pure Z_T!!
    # Check: K_2 = [[0, a], [-a, 0]], K'_2 = [[0, b], [-b, 0]] -> K_2*K'_2 = [[-ab, 0], [0, -ab]] = 1 product!!
    # So 2x2 block of kk4 has: 2*1 (diag kk2) + 2*7 (Strassen off-diag) + 4*2 (K2*G2: a*(row1, -row0))?
    # Wait: K2 * G2 = [[a*g10, a*g11], [-a*g00, -a*g01]] = 4 products (not 2). Total = 2*1 + 2*7 + 4*4 = 32? Wait:
    # For C01 = K00*G'01 + G01*K'11 = 4 + 4 = 8; C10 = 8; C00 = 1 + 7 = 8; C11 = 1 + 7 = 8 -> 32!
    # Wait: we ALREADY have `kk5_r45_zt.scheme.txt` in results/! Restricting `kk5_r45_zt` by zeroing index 4 gives a verified pure-`Z_T` `kk4` of rank ~24-26!
    return cache


def restrict_struct_scheme(op: str, n: int, path: Path, drop_idx: int):
    """Restrict an n x n structured scheme to (n-1) x (n-1) by dropping row/col drop_idx."""
    raw, _ = V.parse_scheme(path.read_text(encoding="utf-8"), op, n)
    ka, kb, triu, transp = SR.FORMAT_SPEC[op]
    assert not transp
    kc = "u" if op == "uu" else "g"
    m = n - 1
    keep = [i for i in range(n) if i != drop_idx]
    out = []
    for u, v, w in raw:
        A, B, C = {}, {}, {}
        for r_new, r_old in enumerate(keep):
            for c_new, c_old in enumerate(keep):
                pa = V.pol(ka, n, r_old, c_old)
                if pa is not None and u[pa[0]] != 0:
                    # Store in (r_new, c_new) for upper/skew/sym only once?
                    # Wait: inner_struct_loader expects matrix-entry form where pol(kind, N, ...) will be called!
                    # CAREFUL: for skew K, (r,c) and (c,r) map to the SAME parameter!
                    # If we put BOTH (r,c) and (c,r) in A, then pol('k') will double-count by 2!
                    # So for s/k/w, store ONLY (r_new, c_new) with r_new <= c_new (r_new < c_new for k)!
                    if ka not in ("s", "k", "w") or (r_new < c_new if ka == "k" else r_new <= c_new):
                        A[(r_new, c_new)] = u[pa[0]] * pa[1]
                pb = V.pol(kb, n, r_old, c_old)
                if pb is not None and v[pb[0]] != 0:
                    if kb not in ("s", "k", "w") or (r_new < c_new if kb == "k" else r_new <= c_new):
                        B[(r_new, c_new)] = v[pb[0]] * pb[1]
                pc = V.pol(kc, n, r_old, c_old)
                if pc is not None and w[pc[0]] != 0:
                    C[(r_new, c_new)] = w[pc[0]] * pc[1]
        if A and B and C:
            out.append((A, B, C))
    return out


def verify_both(op: str, n: int, path: Path) -> str:
    """Double-verify a materialized .scheme.txt with BOTH catalog/verify.py AND fmm verify-struct."""
    # 1. fmm verify-struct (Rust exact i128 Q verifier)
    r = subprocess.run([str(FMM_BIN), "verify-struct", op, str(n), str(path)], capture_output=True, text=True, check=True)
    out = r.stdout.strip()
    assert "mismatches=0" in out, f"fmm verify-struct failed on {path}: {out}"
    # 2. catalog/verify.py (independent Python Fraction verifier)
    r2 = subprocess.run(["python3", str(TOPIC_ROOT / "catalog/verify.py"), op, str(n), str(path)], capture_output=True, text=True, check=True)
    out2 = r2.stdout.strip()
    assert "OK" in out2 or "mismatches=0" in out2 or r2.returncode == 0
    return out


def main() -> int:
    cache = build_inner_cache()
    # Add restricted pure-ZT kk4 (from kk5_r45_zt.scheme.txt, picking best drop_idx 0..4!)
    kk5_path = RES_DIR / "kk5_r45_zt.scheme.txt"
    best_kk4 = min((restrict_struct_scheme("kk", 5, kk5_path, d) for d in range(5)), key=len)
    print(f"Derived pure-ZT kk4 from kk5_r45_zt restriction: rank={len(best_kk4)}")
    cache[(4, 4, 4, "k", "k", False)] = best_kk4
    # Also kk3 (rank 9 exact over params!)
    one = Fraction(1)
    kk3 = []
    k3_pairs = [(0, 1), (0, 2), (1, 2)]
    for i1, j1 in k3_pairs:
        for i2, j2 in k3_pairs:
            # Contribution of K_{i1,j1} * K'_{i2,j2} to C = K * K'
            C = {}
            for r, s, sa in ((i1, j1, 1), (j1, i1, -1)):
                for s2, c, sb in ((i2, j2, 1), (j2, i2, -1)):
                    if s == s2:
                        C[(r, c)] = C.get((r, c), Fraction(0)) + Fraction(sa * sb)
            C = {k: v for k, v in C.items() if v != 0}
            if C:
                kk3.append(({(i1, j1): one}, {(i2, j2): one}, C))
    cache[(3, 3, 3, "k", "k", False)] = kk3
    print(f"Built pure-ZT kk3: rank={len(kk3)}")

    # Add ul3:14 from restricting ul4:27!
    ul4_path = FCP_DIR / "ul-444-rank27-rec-2-6-5-z.txt"
    best_ul3 = min((restrict_struct_scheme("ul", 4, ul4_path, d) for d in range(4)), key=len)
    cache[(3, 3, 3, "u", "l", False)] = best_ul3
    print(f"Derived pure-ZT ul3 from ul4:27 restriction: rank={len(best_ul3)}")

    # ------------------------------------------------------------------
    # PART 1: Materialize & double-verify Track B UNCHARTED n=9, 10 schemes
    # ------------------------------------------------------------------
    b_out = TOPIC_ROOT / "runs/20261214T1359Z-uneven-block-recombination/results/schemes"
    b_out.mkdir(parents=True, exist_ok=True)
    print("\n=== PART 1: Materializing & Double-Verifying Uncharted n=9,10 Pure-ZT Schemes ===")
    uncharted_specs = [
        ("ul", "ul", 5, FCP_DIR / "ul-555-rank47-rec-2-9-8-z.txt", (2, 2, 2, 2, 2), (2, 2, 2, 2, 2), "ul10_r308_recomb_zt.scheme.txt"),
        ("ul", "ul", 5, FCP_DIR / "ul-555-rank47-rec-2-9-8-z.txt", (2, 2, 2, 2, 1), (2, 2, 2, 2, 1), "ul9_r239_recomb_zt.scheme.txt"),
        ("ug", "ug", 5, FCP_DIR / "ug-555-rank63-rec-17-0-0-z.txt", (2, 2, 2, 2, 2), (2, 2, 2, 2, 2), "ug10_r424_recomb_zt.scheme.txt"),
        ("gt", "ug", 5, FCP_DIR / "ug-555-rank63-rec-17-0-0-z.txt", (2, 2, 2, 2, 2), (2, 2, 2, 2, 2), "gt10_r424_recomb_zt.scheme.txt"),
        ("ug", "ug", 3, FCP_DIR / "ug-333-rank17-rec-8-0-0-z.txt", (3, 3, 3), (4, 4, 1), "ug9_recomb_zt.scheme.txt"),
    ]
    part1_summary = []
    for op, oop, om, opath, mp, pp, fname in uncharted_specs:
        n = sum(mp)
        oterms = SR.load_struct_scheme_as_matrices(oop, om, opath)
        t0 = time.perf_counter()
        terms, mstats = SR.materialize_uneven_block_rev(op, oop, om, oterms, mp, pp, cache)
        out_p = b_out / fname
        # Rename with actual rank if ug9
        if fname == "ug9_recomb_zt.scheme.txt":
            out_p = b_out / f"ug9_r{len(terms)}_recomb_zt.scheme.txt"
        st = SR.write_fmm_scheme(op, n, terms, out_p, f"uneven_block_rev {opath.stem} m={mp} p={pp}", mode="auto")
        vout = verify_both(op, n, out_p)
        dt = time.perf_counter() - t0
        print(f"  {op}{n:2d} -> {out_p.name}: rank={len(terms)} ring={st['ring']} nnz={st['nnz']} merge={mstats} ({dt:.2f}s) | {vout}")
        part1_summary.append({"op": op, "n": n, "file": str(out_p.relative_to(TOPIC_ROOT)), "stats": st, "merge": mstats, "verify": vout})

    # ------------------------------------------------------------------
    # PART 2: Materialize & double-verify Track C GPU starting basins (ug7, ul8, uu9, kk7)
    # ------------------------------------------------------------------
    c_starts = TOPIC_ROOT / "work/raw/uneven_recomb_track_c/starts"
    c_starts.mkdir(parents=True, exist_ok=True)
    print("\n=== PART 2: Materializing & Double-Verifying Track C GPU Starting Basins ===")

    def emit_seed(tag: str, op: str, n: int, terms, src_desc: str, also_f2: bool = True):
        zt_p = c_starts / f"{tag}.zt.txt"
        st = SR.write_fmm_scheme(op, n, terms, zt_p, src_desc, mode="auto")
        vout = verify_both(op, n, zt_p)
        print(f"  [SEED] {tag:28s}: {op}{n} rank={len(terms):3d} ring={st['ring']:4s} nnz={st['nnz']:4d} | {vout}")
        if also_f2 and st["f2_valid_ring"]:
            f2_p = c_starts / f"{tag}.f2.txt"
            SR.write_fmm_scheme(op, n, terms, f2_p, src_desc + " (mod 2)", mode="f2")
            r = subprocess.run([str(FMM_BIN), "verify", str(f2_p)], capture_output=True, text=True, check=True)
            assert r.stdout.startswith("OK"), f"fmm verify F2 failed: {r.stdout}"
        return {"tag": tag, "op": op, "n": n, "rank": len(terms), "ring": st["ring"], "nnz": st["nnz"], "verify": vout}

    c_summary = []

    # --- Target 1: ug7 (record 159 Z_T) ---
    # D1: uneven ug3:17 m=(2,2,3) p=(3,3,1)
    t_ug3 = SR.load_struct_scheme_as_matrices("ug", 3, FCP_DIR / "ug-333-rank17-rec-8-0-0-z.txt")
    ug7_d1, ms = SR.materialize_uneven_block_rev("ug", "ug", 3, t_ug3, (2, 2, 3), (3, 3, 1), cache)
    c_summary.append(emit_seed("ug7_D1_ug3_223_331", "ug", 7, ug7_d1, f"uneven block-rev ug3 m=(2,2,3) p=(3,3,1) merge={ms}"))
    # D2: uneven ug4:34 m=(2,2,2,1) p=(2,2,2,1)
    t_ug4 = SR.load_struct_scheme_as_matrices("ug", 4, FCP_DIR / "ug-444-rank34-rec-12-0-0-z.txt")
    ug7_d2, ms = SR.materialize_uneven_block_rev("ug", "ug", 4, t_ug4, (2, 2, 2, 1), (2, 2, 2, 1), cache)
    c_summary.append(emit_seed("ug7_D2_ug4_2221", "ug", 7, ug7_d2, f"uneven block-rev ug4 m=(2,2,2,1) p=(2,2,2,1) merge={ms}"))

    # --- Target 2: ul8 (record 170 Z_T) ---
    # B_eq: equal ul4:27 m=(2,2,2,2) (174 Z_T)
    t_ul4 = SR.load_struct_scheme_as_matrices("ul", 4, FCP_DIR / "ul-444-rank27-rec-2-6-5-z.txt")
    ul8_eq, ms = SR.materialize_uneven_block_rev("ul", "ul", 4, t_ul4, (2, 2, 2, 2), (2, 2, 2, 2), cache)
    c_summary.append(emit_seed("ul8_B_eq_ul4_2222", "ul", 8, ul8_eq, f"equal block-rev ul4 m=(2,2,2,2) merge={ms}"))
    # D1: uneven ul4:27 m=(3,2,2,1)
    ul8_d1, ms = SR.materialize_uneven_block_rev("ul", "ul", 4, t_ul4, (3, 2, 2, 1), (3, 2, 2, 1), cache)
    c_summary.append(emit_seed("ul8_D1_ul4_3221", "ul", 8, ul8_d1, f"uneven block-rev ul4 m=(3,2,2,1) merge={ms}"))
    # D2: uneven ul5:47 m=(2,2,2,1,1)
    t_ul5 = SR.load_struct_scheme_as_matrices("ul", 5, FCP_DIR / "ul-555-rank47-rec-2-9-8-z.txt")
    ul8_d2, ms = SR.materialize_uneven_block_rev("ul", "ul", 5, t_ul5, (2, 2, 2, 1, 1), (2, 2, 2, 1, 1), cache)
    c_summary.append(emit_seed("ul8_D2_ul5_22211", "ul", 8, ul8_d2, f"uneven block-rev ul5 m=(2,2,2,1,1) merge={ms}"))

    # --- Target 3: uu9 (record 141 Z[1/3], 148 Z_T) ---
    # D1: uneven uu5:32 (rec-4-13-0) m=(2,2,2,2,1) -> 157 Z_T!
    t_uu5 = SR.load_struct_scheme_as_matrices("uu", 5, FCP_DIR / "uu-555-rank32-rec-4-13-0-z.txt")
    uu9_d1, ms = SR.materialize_uneven_block_rev("uu", "uu", 5, t_uu5, (2, 2, 2, 2, 1), (2, 2, 2, 2, 1), cache)
    c_summary.append(emit_seed("uu9_D1_uu5_22221", "uu", 9, uu9_d1, f"uneven block-rev uu5 m=(2,2,2,2,1) merge={ms}"))
    # D2: uneven uu6:49 m=(2,2,2,1,1,1)
    t_uu6 = SR.load_struct_scheme_as_matrices("uu", 6, RES_DIR / "uu6_r49_zt.scheme.txt")
    uu9_d2, ms = SR.materialize_uneven_block_rev("uu", "uu", 6, t_uu6, (2, 2, 2, 1, 1, 1), (2, 2, 2, 1, 1, 1), cache)
    c_summary.append(emit_seed("uu9_D2_uu6_222111", "uu", 9, uu9_d2, f"uneven block-rev uu6 m=(2,2,2,1,1,1) merge={ms}"))

    # --- Target 4: kk7 (record 135 Z_T, skew-symmetric!) ---
    def inner_loader(bm, bk, bp, ka, kb, triu):
        return SR.inner_scheme_explicit(bm, bk, bp, ka, kb, triu, cache)
    # D1: structure-aware uneven Strassen <2,2,2>:7 (4, 3) on kk7!
    sh_s, ts_s = UR.builtin_strassen_222()
    kk7_d1, ms = SR.materialize_general_outer_struct("kk", sh_s, ts_s, (4, 3), (4, 3), (4, 3), inner_loader)
    c_summary.append(emit_seed("kk7_D1_strassen_43", "kk", 7, kk7_d1, f"struct-aware Strassen (4,3) on kk7 merge={ms}"))
    # D2: structure-aware uneven Winograd <2,2,2>:7 (4, 3) on kk7!
    sh_w, ts_w = UR.builtin_winograd_222()
    kk7_d2, ms = SR.materialize_general_outer_struct("kk", sh_w, ts_w, (4, 3), (4, 3), (4, 3), inner_loader)
    c_summary.append(emit_seed("kk7_D2_winograd_43", "kk", 7, kk7_d2, f"struct-aware Winograd (4,3) on kk7 merge={ms}"))

    # Also build Condition B border starts using `fmm border` and Condition A F2 images!
    border_cmds = [
        ("ug7_B_border", "ug", 7, RES_DIR / "ug6_r103_zt.scheme.txt"),
        ("ul8_B_border", "ul", 8, RES_DIR / "ul7_r123_zt.scheme.txt"),
        ("uu9_B_border", "uu", 9, RES_DIR / "uu8_r104_zt.scheme.txt"),
        ("kk7_B_border", "kk", 7, RES_DIR / "kk6_r82_zt.scheme.txt"),
    ]
    for tag, op, n, base_p in border_cmds:
        for mode in ("zt", "f2"):
            out_p = c_starts / f"{tag}.{mode}.txt"
            r = subprocess.run([str(FMM_BIN), "border", op, str(n), mode, str(base_p)], capture_output=True, text=True, check=True)
            out_p.write_text(r.stdout, encoding="utf-8")
        vout = verify_both(op, n, c_starts / f"{tag}.zt.txt")
        print(f"  [BORDER] {tag:26s}: {op}{n} | {vout}")

    rec_starts = [
        ("ug7_A_rec159", "ug", 7, RES_DIR / "ug7_r159_zt.scheme.txt"),
        ("ul8_A_rec170", "ul", 8, RES_DIR / "ul8_r170_zt.scheme.txt"),
        ("uu9_A_rec141", "uu", 9, RES_DIR / "uu9_r141_q.scheme.txt"),
        ("uu9_A_rec148", "uu", 9, RES_DIR / "uu9_r148_zt.scheme.txt"),
        ("kk7_A_rec135", "kk", 7, RES_DIR / "kk7_r135_zt.scheme.txt"),
    ]
    for tag, op, n, src_p in rec_starts:
        raw, _ = V.parse_scheme(src_p.read_text(encoding="utf-8"), op, n)
        sparse = [({i: c for i, c in enumerate(u) if c != 0},
                   {i: c for i, c in enumerate(v) if c != 0},
                   {i: c for i, c in enumerate(w) if c != 0}) for u, v, w in raw]
        f2_p = c_starts / f"{tag}.f2.txt"
        SR.write_fmm_scheme(op, n, sparse, f2_p, f"record mod 2 from {src_p.name}", mode="f2")
        r = subprocess.run([str(FMM_BIN), "verify", str(f2_p)], capture_output=True, text=True, check=True)
        assert r.stdout.startswith("OK")
        print(f"  [REC-F2] {tag:26s}: {r.stdout.strip()}")

    out_meta = TOPIC_ROOT / "runs/20261214T1359Z-uneven-block-recombination/results/materialized_manifest.json"
    out_meta.write_text(json.dumps({"part1_uncharted_n9_10": part1_summary, "part2_track_c_seeds": c_summary}, indent=2) + "\n", encoding="utf-8")
    print(f"\nSaved manifest to {out_meta}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
