#!/usr/bin/env python3
"""Exact mod-4 ternary sign-lift for rectangular ug(p, c) = U_p * G_{p x c} over F_2.

Reads an F_2 decomposition in `small_fg` format (`u|v|w` comma-separated 0/1 rows)
and solves the linear GF(2) Hensel mod-4 sign system:
    sign(x) = (-1)^s = 1 - 2s (mod 4)
so that the lifted ternary scheme in {-1, 0, +1} satisfies T_got == T_target over Z.

Verified pure-Z_T results discovered with work/tmp/small_fg:
  - ug(3, 2): naive 12 -> 11 Z_T (matches corner-drop 2*2 + M(2,2,2) = 11)
  - ug(4, 2): naive 20 -> 18 Z_T (beats corner-drop 2*2 + M(3,3,2) = 19 by -1)
  - ug(4, 3): naive 30 -> 27 Z_T (beats corner-drop 2*3 + M(3,3,3) = 29 by -2)
"""

from __future__ import annotations

import argparse
from collections import defaultdict
from pathlib import Path
from typing import Dict, List, Tuple

Term = Tuple[List[int], List[int], List[int]]


def sym_coords(p: int) -> List[Tuple[int, int]]:
    return [(i, j) for i in range(p) for j in range(i, p)]


def ug_target_tensor(p: int, c: int) -> Tuple[int, int, int, Dict[Tuple[int, int, int], int]]:
    sc = sym_coords(p)
    da, db, dc = len(sc), p * c, p * c
    td: Dict[Tuple[int, int, int], int] = defaultdict(int)
    for ai, (r, k) in enumerate(sc):
        for col in range(c):
            td[(ai, k * c + col, r * c + col)] += 1
    return da, db, dc, dict(td)


def parse_small_fg_out(path: Path) -> Tuple[int, int, int, List[Term]]:
    lines = [l.strip() for l in path.read_text(encoding="utf-8").splitlines() if l.strip()]
    hdr = lines[0]
    shape_tok = [tok for tok in hdr.split() if tok.startswith("shape=")][0]
    da, db, dc = (int(x) for x in shape_tok.split("=", 1)[1].split("x"))
    terms: List[Term] = []
    for l in lines[1:]:
        parts = l.split("|")
        u, v, w = ([int(x) for x in part.split(",")] for part in parts)
        assert len(u) == da and len(v) == db and len(w) == dc
        terms.append((u, v, w))
    return da, db, dc, terms


def verify_ug_z(p: int, c: int, terms: List[Term]) -> int:
    da, db, dc, td = ug_target_tensor(p, c)
    tz: Dict[Tuple[int, int, int], int] = defaultdict(int)
    for u, v, w in terms:
        ua = [(i, x) for i, x in enumerate(u) if x]
        vb = [(i, x) for i, x in enumerate(v) if x]
        wc = [(i, x) for i, x in enumerate(w) if x]
        for a, va in ua:
            for b, vv in vb:
                ab = va * vv
                for ci, vc in wc:
                    tz[(a, b, ci)] += ab * vc
    return sum(1 for k in set(td) | set(tz) if td.get(k, 0) != tz.get(k, 0))


def mod4_sign_lift(p: int, c: int, f2_terms: List[Term]) -> List[Term]:
    da, db, dc, td = ug_target_tensor(p, c)
    vars_idx: Dict[Tuple[int, int, int], int] = {}
    tc: Dict[Tuple[int, int, int], int] = defaultdict(int)
    tri_map: Dict[Tuple[int, int, int], List[int]] = defaultdict(list)

    for ti, (u, v, w) in enumerate(f2_terms):
        for mi, vec in enumerate((u, v, w)):
            for idx, val in enumerate(vec):
                if val:
                    vars_idx[(ti, mi, idx)] = len(vars_idx)
        ua = [i for i, x in enumerate(u) if x]
        vb = [i for i, x in enumerate(v) if x]
        wc = [i for i, x in enumerate(w) if x]
        for a in ua:
            for b in vb:
                for ci in wc:
                    k = (a, b, ci)
                    tc[k] += 1
                    tri_map[k].append(ti)

    piv: Dict[int, Tuple[int, int]] = {}
    for k in set(td) | set(tc):
        diff = tc.get(k, 0) - td.get(k, 0)
        if diff % 2 != 0:
            raise ValueError(f"input is not valid mod 2 at {k}: diff={diff}")
        rhs = (diff // 2) & 1
        row = 0
        for ti in tri_map.get(k, []):
            row ^= 1 << vars_idx[(ti, 0, k[0])]
            row ^= 1 << vars_idx[(ti, 1, k[1])]
            row ^= 1 << vars_idx[(ti, 2, k[2])]
        while row:
            b = row.bit_length() - 1
            if b in piv:
                pr, prhs = piv[b]
                row ^= pr
                rhs ^= prhs
            else:
                piv[b] = (row, rhs)
                break
        else:
            if rhs:
                raise ValueError(f"mod-4 sign lift inconsistent for ug({p},{c})")

    x = [0] * len(vars_idx)
    for b in sorted(piv):
        row, rhs = piv[b]
        val = rhs
        r = row ^ (1 << b)
        while r:
            lb = (r & -r).bit_length() - 1
            val ^= x[lb]
            r ^= 1 << lb
        x[b] = val

    lifted: List[Term] = []
    for ti, (u, v, w) in enumerate(f2_terms):
        su = [(-1 if x[vars_idx[(ti, 0, i)]] else 1) if val else 0 for i, val in enumerate(u)]
        sv = [(-1 if x[vars_idx[(ti, 1, i)]] else 1) if val else 0 for i, val in enumerate(v)]
        sw = [(-1 if x[vars_idx[(ti, 2, i)]] else 1) if val else 0 for i, val in enumerate(w)]
        lifted.append((su, sv, sw))
    return lifted


def write_zt(path: Path, p: int, c: int, terms: List[Term]) -> None:
    da, db, dc, _ = ug_target_tensor(p, c)
    ch = {-1: "-", 0: "0", 1: "+"}
    lines = [
        f"# name=ug_{p}x{c}_r{len(terms)}_zt",
        "# field=ZT",
        f"# format=ug({p},{c})",
        f"shape={da}x{db}x{dc} rank={len(terms)}",
    ]
    for i, (u, v, w) in enumerate(terms):
        lines.append(
            f"{i}: {''.join(ch[val] for val in u)} {''.join(ch[val] for val in v)} {''.join(ch[val] for val in w)}"
        )
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text("\n".join(lines) + "\n", encoding="utf-8")


def main() -> None:
    ap = argparse.ArgumentParser()
    ap.add_argument("--p", type=int, required=True)
    ap.add_argument("--c", type=int, required=True)
    ap.add_argument("--f2-in", type=Path, required=True)
    ap.add_argument("--out", type=Path, required=True)
    args = ap.parse_args()

    da, db, dc, f2_terms = parse_small_fg_out(args.f2_in)
    exp_da, exp_db, exp_dc = args.p * (args.p + 1) // 2, args.p * args.c, args.p * args.c
    assert (da, db, dc) == (exp_da, exp_db, exp_dc), f"shape mismatch {(da,db,dc)} != {(exp_da,exp_db,exp_dc)}"
    lifted = mod4_sign_lift(args.p, args.c, f2_terms)
    mism = verify_ug_z(args.p, args.c, lifted)
    if mism != 0:
        raise RuntimeError(f"mod-4 solution did not lift exactly over Z: mism={mism}")
    max_abs = max(abs(val) for t in lifted for vec in t for val in vec)
    assert max_abs == 1, f"expected pure Z_T, got max_abs={max_abs}"
    write_zt(args.out, args.p, args.c, lifted)
    nnz = sum(sum(val != 0 for val in vec) for t in lifted for vec in t)
    print(f"wrote {args.out}: ug({args.p},{args.c}) rank={len(lifted)} nnz={nnz} max_abs={max_abs} mism={mism}")


if __name__ == "__main__":
    main()
