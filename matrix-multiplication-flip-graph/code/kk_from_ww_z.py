#!/usr/bin/env python3
"""Exact pure-Z rank 2*C(n+2, 3) - 3n + 1 bilinear decomposition for kk_n (K_1 * K_2).

Obtained directly by restricting the universal pure-Z ww_n theorem (code/sym_skew_z_tower.py)
to zero diagonal (K_{ii} = 0):
  - All n diagonal terms vanish (-n).
  - The n-1 length-1 terms from the row prefix-sum block collapse into the existing pair
    residual terms A_{0,r} * B_{0,r} (-(n-1)).
Total exact pure-Z rank:
  kk(n) <= 2*C(n+2, 3) - 3n + 1.
    n=9:  304 Z (beats 341 Q by -37 and 368 Z_T by -64).
    n=10: 411 Z (beats 458 Q by -47 and 560 Z_T by -149).
"""

from __future__ import annotations

import argparse
from collections import Counter
from pathlib import Path
from typing import Dict, List, Tuple

import sym_skew_z_tower as ssz

Pair = Tuple[int, int]
Term = Tuple[Dict[Pair, int], Dict[Pair, int], Dict[Pair, int]]


def build_kk_scheme(n: int) -> Tuple[List[Term], int, int]:
    ww_terms, _, _ = ssz.build_scheme("ww", n)
    merged: Dict[Tuple[Tuple[Tuple[Pair, int], ...], Tuple[Tuple[Pair, int], ...]], Dict[Pair, int]] = {}
    for a, b, c in ww_terms:
        na = {k: v for k, v in a.items() if k[0] != k[1]}
        nb = {k: v for k, v in b.items() if k[0] != k[1]}
        if not na or not nb or not c:
            continue
        ka = sorted(na.items())
        sa = 1 if ka[0][1] > 0 else -1
        ca = tuple((p, v * sa) for p, v in ka)
        kb = sorted(nb.items())
        sb = 1 if kb[0][1] > 0 else -1
        cb = tuple((p, v * sb) for p, v in kb)
        key = (ca, cb)
        s_ab = sa * sb
        dst = merged.setdefault(key, {})
        for pc, vc in c.items():
            dst[pc] = dst.get(pc, 0) + s_ab * vc

    terms: List[Term] = []
    for (ca, cb), c in merged.items():
        cc = {k: v for k, v in c.items() if v}
        if cc:
            terms.append((dict(ca), dict(cb), cc))

    # Full exact tensor verification over Z for K_1 * K_2
    skew_pairs = [(i, j) for i in range(n) for j in range(i + 1, n)]
    full: Counter = Counter()
    for a, b, c in terms:
        for pa, va in a.items():
            for pb, vb in b.items():
                vab = va * vb
                for pc, vc in c.items():
                    full[(pa, pb, pc)] += vab * vc
    for pa in skew_pairs:
        for pb in skew_pairs:
            tp = ssz._true_prod(pa, pb, -1, -1)
            for r in range(n):
                for col in range(n):
                    if full[(pa, pb, (r, col))] != tp.get((r, col), 0):
                        raise RuntimeError(f"Exact Z verification failed for kk{n} at {pa}*{pb}->{(r,col)}")

    nnz = sum(len(d) for t in terms for d in t)
    max_abs = max(abs(v) for t in terms for d in t for v in d.values())
    return terms, nnz, max_abs


def write_kk_scheme(n: int, terms: List[Term], out: Path) -> None:
    skew_pairs = [(i, j) for i in range(n) for j in range(i + 1, n)]
    skew_idx = {p: i for i, p in enumerate(skew_pairs)}
    da = db = len(skew_pairs)
    dc = n * n
    rank = len(terms)
    nnz = sum(len(d) for t in terms for d in t)
    max_abs = max(abs(v) for t in terms for d in t for v in d.values())
    if max_abs == 1:
        def fmt_zt(vec: List[int]) -> str:
            return "".join("+" if x == 1 else ("-" if x == -1 else "0") for x in vec)
        lines = [
            f"# name=kk{n}_r{rank}_zt",
            f"# rank={rank}",
            "# field=ZT",
            f"# source=code/kk_from_ww_z.py (zero-diag restriction of pure-ZT ww{n} 2*C(n+2,3)-n -> 2*C(n+2,3)-3n+1, nnz={nnz})",
            f"shape=kk{n}",
        ]
        for idx, (a, b, c) in enumerate(terms):
            va = [0] * da
            vb = [0] * db
            vc = [0] * dc
            for p, val in a.items():
                va[skew_idx[p]] = val
            for p, val in b.items():
                vb[skew_idx[p]] = val
            for (r, col), val in c.items():
                vc[r * n + col] = val
            lines.append(f"{idx}: {fmt_zt(va)} {fmt_zt(vb)} {fmt_zt(vc)}")
    else:
        lines = [
            f"# name=kk{n}_r{rank}_z",
            f"# rank={rank}",
            "# field=Q",
            "# ring=Z",
            f"# source=code/kk_from_ww_z.py (zero-diag restriction of pure-Z ww{n} 2*C(n+2,3)-n -> 2*C(n+2,3)-3n+1, max_abs={max_abs}, nnz={nnz})",
            f"shape=kk{n}",
        ]
        for idx, (a, b, c) in enumerate(terms):
            va = [0] * da
            vb = [0] * db
            vc = [0] * dc
            for p, val in a.items():
                va[skew_idx[p]] = val
            for p, val in b.items():
                vb[skew_idx[p]] = val
            for (r, col), val in c.items():
                vc[r * n + col] = val
            lines.append(f"{idx}: {','.join(map(str, va))} | {','.join(map(str, vb))} | {','.join(map(str, vc))}")
    out.parent.mkdir(parents=True, exist_ok=True)
    out.write_text("\n".join(lines) + "\n")


def main() -> None:
    ap = argparse.ArgumentParser(description="Build exact pure-Z 2*C(n+2,3)-3n+1 scheme for kk_n.")
    ap.add_argument("--n", type=int, required=True)
    ap.add_argument("--out", type=Path, required=True)
    args = ap.parse_args()

    terms, nnz, max_abs = build_kk_scheme(args.n)
    targ = 2 * (args.n + 2) * (args.n + 1) * args.n // 6 - 3 * args.n + 1
    assert len(terms) == targ, f"rank {len(terms)} != {targ}"
    write_kk_scheme(args.n, terms, args.out)
    print(f"wrote {args.out}: op=kk n={args.n} rank={len(terms)} nnz={nnz} max_abs={max_abs} exact_Z=OK")


if __name__ == "__main__":
    main()
