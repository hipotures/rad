#!/usr/bin/env python3
"""Universal pure-Z_T closed-form construction for st_n (S*S^T) and wt_n (W*W^T).

For every n >= 2 and eps in {+1 (st), -1 (wt)}, computes C_{i,j} = sum_k A_{i,k} B_{j,k}
(0 <= i <= j < n), where A_{r,c} = eps * A_{c,r} for r > c, in rank:

    R(n) = C(n+2, 3) + C(n, 2) = C(n, 3) + 3*C(n, 2) + n

with ALL entries strictly in {-1, 0, +1} (pure Z_T, zero denominators).

Five blocks:
  1. TRIPLE   (C(n,3)): for i < j < k, with a1 = (-1)^j, b1 = -1:
       (a1*A_{ij} + A_{ik}) (b1*B_{ik} + B_{jk}) -> C_{ij} + a1*eps*C_{ik} + a1*b1*C_{jk}
     Covers all 3*C(n,3) off-diagonal triple pairs exactly.
  2. SA       (C(n,2)): for i < j, A_{ij} * B_res(i,j) -> C_{ij}
     Absorbs spurious (A_{ij}, B_*, C_{ij}) terms plus true (A_{ij}, B_{ii}/B_{jj}, C_{ij}).
  3. SB       (C(n,2)): for i < j, A_res(i,j) * B_{ij} -> C_{ij}
     Absorbs spurious (A_*, B_{ij}, C_{ij}) terms plus true (A_{ii}/A_{jj}, B_{ij}, C_{ij}).
  4. DIAG     (n):      A_{ii} * B_{ii} -> C_{ii}.
  5. PAIR_RES (C(n,2)): for i < j, A_{ij} * B_{ij} -> true - got.
     Because a1 = (-1)^j alternates, every coefficient in PAIR_RES lies in {-1, 0, +1}.
"""

from __future__ import annotations

import argparse
from collections import defaultdict
from pathlib import Path
from typing import Dict, List, Tuple

Pair = Tuple[int, int]
Vec = Dict[Pair, int]
Term = Tuple[Vec, Vec, Vec]


def sym_coords(n: int) -> List[Pair]:
    return [(i, j) for i in range(n) for j in range(i, n)]


def pol(eps: int, i: int, j: int) -> Tuple[Pair, int]:
    return ((i, j), 1) if i <= j else ((j, i), eps)


def build_true(n: int, eps: int) -> Dict[Tuple[Pair, Pair, Pair], int]:
    true: Dict[Tuple[Pair, Pair, Pair], int] = defaultdict(int)
    for i in range(n):
        for j in range(i, n):
            for k in range(n):
                pa, sa = pol(eps, i, k)
                pb, sb = pol(eps, j, k)
                true[(pa, pb, (i, j))] += sa * sb
    return {k: v for k, v in true.items() if v != 0}


def residual(true: Dict[Tuple[Pair, Pair, Pair], int], terms: List[Term]) -> Dict[Tuple[Pair, Pair, Pair], int]:
    got: Dict[Tuple[Pair, Pair, Pair], int] = defaultdict(int)
    for a, b, c in terms:
        for pa, va in a.items():
            for pb, vb in b.items():
                p = va * vb
                if p:
                    for pc, vc in c.items():
                        got[(pa, pb, pc)] += p * vc
    res: Dict[Tuple[Pair, Pair, Pair], int] = {}
    for k in set(true) | set(got):
        d = true.get(k, 0) - got.get(k, 0)
        if d:
            res[k] = d
    return res


def build_st_wt_zt(n: int, op: str) -> List[Term]:
    if op not in ("st", "wt"):
        raise ValueError(f"unsupported op {op!r}; expected 'st' or 'wt'")
    eps = 1 if op == "st" else -1
    true = build_true(n, eps)
    terms: List[Term] = []

    # 1. C(n, 3) triples
    for i in range(n):
        for j in range(i + 1, n):
            a1 = -1 if (j & 1) else 1
            b1 = -1
            c1, c2, c3 = 1, a1 * eps, a1 * b1
            for k in range(j + 1, n):
                terms.append((
                    {(i, j): a1, (i, k): 1},
                    {(i, k): b1, (j, k): 1},
                    {(i, j): c1, (i, k): c2, (j, k): c3},
                ))

    # 2. SA and 3. SB
    res = residual(true, terms)
    sa: Dict[Pair, Vec] = defaultdict(dict)
    sb: Dict[Pair, Vec] = defaultdict(dict)
    for (pa, pb, pc), d in res.items():
        if pc[0] < pc[1] and pa != pb:
            if pa == pc:
                sa[pc][pb] = sa[pc].get(pb, 0) + d
            elif pb == pc:
                sb[pc][pa] = sb[pc].get(pa, 0) + d
            else:
                raise RuntimeError(f"unexpected non-factoring residual {(pa, pb, pc)}: {d}")

    for i in range(n):
        for j in range(i + 1, n):
            pc = (i, j)
            va = {k: v for k, v in sa[pc].items() if v}
            vb = {k: v for k, v in sb[pc].items() if v}
            if va:
                terms.append(({pc: 1}, va, {pc: 1}))
            if vb:
                terms.append((vb, {pc: 1}, {pc: 1}))

    # 4. DIAG
    for i in range(n):
        terms.append(({(i, i): 1}, {(i, i): 1}, {(i, i): 1}))

    # 5. PAIR_RES
    res2 = residual(true, terms)
    by_pair: Dict[Pair, Vec] = defaultdict(dict)
    for (pa, pb, pc), d in res2.items():
        if pa != pb:
            raise RuntimeError(f"unexpected non-diagonal residual {(pa, pb, pc)}: {d}")
        by_pair[pa][pc] = d
    for pa in sorted(by_pair):
        terms.append(({pa: 1}, {pa: 1}, by_pair[pa]))

    # Exact self-check and pure Z_T check
    final_res = residual(true, terms)
    if final_res:
        raise RuntimeError(f"{op}{n}: non-zero final residual ({len(final_res)} entries)")
    max_abs = max(abs(v) for t in terms for m in t for v in m.values())
    if max_abs > 1:
        raise RuntimeError(f"{op}{n}: non-ternary entry |v|={max_abs}")
    return terms


def write_zt_scheme(path: Path, op: str, n: int, terms: List[Term]) -> None:
    coords = sym_coords(n)
    idx = {p: i for i, p in enumerate(coords)}
    dim = len(coords)
    ch = {-1: "-", 0: "0", 1: "+"}
    lines = [
        f"# name={op}{n}_r{len(terms)}_zt",
        f"# rank={len(terms)}",
        "# field=ZT",
        "# source=code/st_wt_zt_tower.py (universal pure-Z_T C(n+2,3)+C(n,2) theorem)",
        f"shape={dim}x{dim}x{dim}",
    ]
    for k, (a, b, c) in enumerate(terms):
        def enc(d: Vec) -> str:
            v = [0] * dim
            for p, val in d.items():
                v[idx[p]] = val
            return "".join(ch[x] for x in v)
        lines.append(f"{k}: {enc(a)} {enc(b)} {enc(c)}")
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text("\n".join(lines) + "\n", encoding="utf-8")


def main() -> None:
    ap = argparse.ArgumentParser()
    ap.add_argument("--op", choices=["st", "wt"], required=True)
    ap.add_argument("--n", type=int, required=True)
    ap.add_argument("--out", type=Path, required=True)
    args = ap.parse_args()
    terms = build_st_wt_zt(args.n, args.op)
    write_zt_scheme(args.out, args.op, args.n, terms)
    nnz = sum(len(m) for t in terms for m in t)
    print(f"wrote {args.out}: op={args.op} n={args.n} rank={len(terms)} nnz={nnz}")


if __name__ == "__main__":
    main()
