#!/usr/bin/env python3
"""Closed-form pure-Z rank 2*C(n+2, 3) - n bilinear decomposition for ss_n, sw_n, ww_n.

Theorem (Universal Pure-Z Five-Block Decomposition):
For any n >= 2 and symmetry signs (eps_a, eps_b) in {(1,1), (1,-1), (-1,-1)}
(representing ss_n = S*S, sw_n = S*W, ww_n = W*W with free diagonals:
A_{ji} = eps_a A_{ij}, B_{ji} = eps_b B_{ij} for i < j):

Let W(r, v) = eps_b * C_{r,v} + C_{v,r} for v < r.

1. Diagonal block (n terms):
   A_{rr} B_{rr} -> C_{rr} - W(r, 0) (for r >= 1; C_{00} for r = 0).

2. Row prefix-sum telescoping block (C(n, 2) terms):
   For 1 <= r < n and 0 <= m < r:
     (A_{rr} + sum_{u=0}^m A_{ur})(B_{rr} + sum_{u=0}^m B_{ur})
       -> W(r, m) - (W(r, m+1) if m+1 < r else 0).

3. Triple block (2 * C(n, 3) terms):
   For 0 <= i < j < k < n, with a1 = b2 = (-1)^i, b1 = -eps_a*eps_b, a2 = -eps_a:
     c1 = a1*eps_b, c2 = -1, c3 = -a1*eps_b
     d1 = -eps_a,   d2 = b2*eps_b, d3 = -b2
     T1: (A_{jk} + a1 A_{ik})(B_{jk} + b1 B_{ij}) -> c1 C_{ij} + c2 C_{ki} + c3 C_{kj}
     T2: (A_{jk} + a2 A_{ij})(B_{jk} + b2 B_{ik}) -> d1 C_{ik} + d2 C_{ji} + d3 C_{jk}
   Because sum_{i=0}^{j-1} (-1)^i in {0, 1}, the pair residual block below stays strictly
   in {-1, 0, +1} for EVERY n >= 2 (pure ternary Z_T!).

4. Single-entry row-sum blocks (2 * C(n, 2) terms):
   For 0 <= x < y < n:
     A_{xy} * (residual B factor) -> C_{yx}
     (residual A factor) * B_{xy} -> C_{xy}

5. Pair residual block (C(n, 2) terms):
   For 0 <= x < y < n:
     A_{xy} * B_{xy} -> true(A_{xy}, B_{xy}) - accumulated(A_{xy}, B_{xy}).

Total rank: n + C(n,2) + 2*C(n,3) + 2*C(n,2) + C(n,2) = 2*C(n+2, 3) - n.
All coefficients are in PURE TERNARY Z_T = {-1, 0, +1} (max_abs = 1, denominators = [1])!
For n=9:  rank 321 Z_T (beats sw9 349 by -28, ww9 346 by -25, ss9 350 Z_T by -29 and Z[1/2] in ring).
For n=10: rank 430 Z_T (beats sw10 473 Q by -43 / 496 Z_T by -66, ww10 466 Z[1/2] by -36 / 492 Z_T by -62, ss10 496 Z_T by -66 and Z[1/2] in ring).
"""

from __future__ import annotations

import argparse
import random
from collections import Counter
from pathlib import Path
from typing import Dict, List, Tuple

Pair = Tuple[int, int]
Term = Tuple[Dict[Pair, int], Dict[Pair, int], Dict[Pair, int]]

OP_EPS = {
    "ss": (1, 1),
    "sw": (1, -1),
    "ws": (-1, 1),
    "ww": (-1, -1),
}


def _true_prod(pa: Pair, pb: Pair, eps_a: int, eps_b: int) -> Counter:
    out: Counter = Counter()
    i1, j1 = pa
    i2, j2 = pb
    opts_a = [(i1, j1, 1)] + ([(j1, i1, eps_a)] if i1 != j1 else [])
    opts_b = [(i2, j2, 1)] + ([(j2, i2, eps_b)] if i2 != j2 else [])
    for r1, c1, s1 in opts_a:
        for r2, c2, s2 in opts_b:
            if c1 == r2:
                out[(r1, c2)] += s1 * s2
    return out


def build_scheme(op: str, n: int, alt_i: bool = True) -> Tuple[List[Term], int, int]:
    eps_a, eps_b = OP_EPS[op]
    b1 = -eps_a * eps_b
    a2 = -eps_a

    def W(r: int, v: int) -> Dict[Pair, int]:
        return {(r, v): eps_b, (v, r): 1}

    terms: List[Term] = []

    def emit(a: Dict[Pair, int], b: Dict[Pair, int], c: Dict[Pair, int]) -> None:
        a = {k: v for k, v in a.items() if v}
        b = {k: v for k, v in b.items() if v}
        c = {k: v for k, v in c.items() if v}
        if a and b and c:
            terms.append((a, b, c))

    # 1. Diagonal block (n)
    for r in range(n):
        c: Dict[Pair, int] = {(r, r): 1}
        if r >= 1:
            for k, v in W(r, 0).items():
                c[k] = c.get(k, 0) - v
        emit({(r, r): 1}, {(r, r): 1}, c)

    # 2. Row prefix-sum telescoping block (C(n, 2))
    for r in range(1, n):
        for m in range(r):
            a: Dict[Pair, int] = {(r, r): 1}
            b: Dict[Pair, int] = {(r, r): 1}
            for u in range(m + 1):
                a[(u, r)] = 1
                b[(u, r)] = 1
            c = dict(W(r, m))
            if m + 1 < r:
                for k, v in W(r, m + 1).items():
                    c[k] = c.get(k, 0) - v
            emit(a, b, c)

    # 3. Triple block (2 * C(n, 3))
    for i in range(n):
        a1 = (-1) ** i if alt_i else 1
        b2 = (-1) ** i if alt_i else 1
        c1, c2, c3 = a1 * eps_b, -1, -a1 * eps_b
        d1, d2, d3 = -eps_a, b2 * eps_b, -b2
        for j in range(i + 1, n):
            for k in range(j + 1, n):
                emit(
                    {(j, k): 1, (i, k): a1},
                    {(j, k): 1, (i, j): b1},
                    {(i, j): c1, (k, i): c2, (k, j): c3},
                )
                emit(
                    {(j, k): 1, (i, j): a2},
                    {(j, k): 1, (i, k): b2},
                    {(i, k): d1, (j, i): d2, (j, k): d3},
                )

    got: Counter = Counter()
    for a, b, c in terms:
        for pa, va in a.items():
            for pb, vb in b.items():
                vab = va * vb
                for pc, vc in c.items():
                    got[(pa, pb, pc)] += vab * vc

    all_pairs = [(i, j) for i in range(n) for j in range(i, n)]
    sa_map: Dict[Pair, Dict[Pair, int]] = {(i, j): {} for i in range(n) for j in range(i + 1, n)}
    sb_map: Dict[Pair, Dict[Pair, int]] = {(i, j): {} for i in range(n) for j in range(i + 1, n)}

    for pa in all_pairs:
        for pb in all_pairs:
            if pa == pb:
                continue
            tp = _true_prod(pa, pb, eps_a, eps_b)
            for r in range(n):
                for c_idx in range(n):
                    diff = tp.get((r, c_idx), 0) - got[(pa, pb, (r, c_idx))]
                    if not diff:
                        continue
                    if pa[0] != pa[1] and (r, c_idx) == (pa[1], pa[0]):
                        sa_map[pa][pb] = sa_map[pa].get(pb, 0) + diff
                    elif pb[0] != pb[1] and (r, c_idx) == (pb[0], pb[1]):
                        sb_map[pb][pa] = sb_map[pb].get(pa, 0) + diff
                    else:
                        raise RuntimeError(f"Unexpected residual for {op}{n}: {pa}*{pb}->{(r,c_idx)} diff={diff}")

    # 4. Single-entry row-sum blocks (2 * C(n, 2))
    for p, bd in sa_map.items():
        emit({p: 1}, bd, {(p[1], p[0]): 1})
    for p, ad in sb_map.items():
        emit(ad, {p: 1}, {p: 1})

    # 5. Pair residual block (C(n, 2))
    for p in all_pairs:
        if p[0] == p[1]:
            continue
        tp = _true_prod(p, p, eps_a, eps_b)
        cd = {}
        for r in range(n):
            for c_idx in range(n):
                diff = tp.get((r, c_idx), 0) - got[(p, p, (r, c_idx))]
                if diff:
                    cd[(r, c_idx)] = diff
        if cd:
            emit({p: 1}, {p: 1}, cd)

    # Full exact tensor verification over Z
    full: Counter = Counter()
    for a, b, c in terms:
        for pa, va in a.items():
            for pb, vb in b.items():
                vab = va * vb
                for pc, vc in c.items():
                    full[(pa, pb, pc)] += vab * vc
    for pa in all_pairs:
        for pb in all_pairs:
            tp = _true_prod(pa, pb, eps_a, eps_b)
            for r in range(n):
                for c_idx in range(n):
                    if full[(pa, pb, (r, c_idx))] != tp.get((r, c_idx), 0):
                        raise RuntimeError(f"Exact Z verification failed at {pa}*{pb}->{(r,c_idx)}")

    nnz = sum(len(d) for t in terms for d in t)
    max_abs = max(abs(v) for t in terms for d in t for v in d.values())
    return terms, nnz, max_abs


def write_scheme(op: str, n: int, terms: List[Term], out: Path) -> None:
    sym_pairs = [(i, j) for i in range(n) for j in range(i, n)]
    sym_idx = {p: i for i, p in enumerate(sym_pairs)}
    da = len(sym_pairs)
    db = len(sym_pairs)
    dc = n * n
    rank = len(terms)
    max_abs = max(abs(v) for t in terms for d in t for v in d.values())
    nnz = sum(len(d) for t in terms for d in t)
    if max_abs == 1:
        def fmt_zt(vec: List[int]) -> str:
            return "".join("+" if x == 1 else ("-" if x == -1 else "0") for x in vec)
        lines = [
            f"# name={op}{n}_r{rank}_zt",
            f"# rank={rank}",
            "# field=ZT",
            f"# source=code/sym_skew_z_tower.py (closed-form pure-ZT 2*C(n+2,3)-n, nnz={nnz})",
            f"shape={op}{n}",
        ]
        for idx, (a, b, c) in enumerate(terms):
            va = [0] * da
            vb = [0] * db
            vc = [0] * dc
            for p, val in a.items():
                va[sym_idx[p]] = val
            for p, val in b.items():
                vb[sym_idx[p]] = val
            for (r, col), val in c.items():
                vc[r * n + col] = val
            lines.append(f"{idx}: {fmt_zt(va)} {fmt_zt(vb)} {fmt_zt(vc)}")
    else:
        lines = [
            f"# name={op}{n}_r{rank}_z",
            f"# rank={rank}",
            "# field=Q",
            "# ring=Z",
            f"# source=code/sym_skew_z_tower.py (closed-form pure-Z 2*C(n+2,3)-n, max_abs={max_abs}, nnz={nnz})",
            f"shape={op}{n}",
        ]
        for idx, (a, b, c) in enumerate(terms):
            va = [0] * da
            vb = [0] * db
            vc = [0] * dc
            for p, val in a.items():
                va[sym_idx[p]] = val
            for p, val in b.items():
                vb[sym_idx[p]] = val
            for (r, col), val in c.items():
                vc[r * n + col] = val
            lines.append(f"{idx}: {','.join(map(str, va))} | {','.join(map(str, vb))} | {','.join(map(str, vc))}")
    out.parent.mkdir(parents=True, exist_ok=True)
    out.write_text("\n".join(lines) + "\n")


def main() -> None:
    ap = argparse.ArgumentParser(description="Build exact pure-Z 2*C(n+2,3)-n scheme for ss/sw/ww.")
    ap.add_argument("--op", choices=sorted(OP_EPS), required=True)
    ap.add_argument("--n", type=int, required=True)
    ap.add_argument("--out", type=Path, required=True)
    args = ap.parse_args()

    terms, nnz, max_abs = build_scheme(args.op, args.n)
    targ = 2 * (args.n + 2) * (args.n + 1) * args.n // 6 - args.n
    assert len(terms) == targ, f"rank {len(terms)} != {targ}"
    write_scheme(args.op, args.n, terms, args.out)
    print(f"wrote {args.out}: op={args.op} n={args.n} rank={len(terms)} nnz={nnz} max_abs={max_abs} exact_Z=OK")


if __name__ == "__main__":
    main()
