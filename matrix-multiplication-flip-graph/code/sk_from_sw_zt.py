#!/usr/bin/env python3
"""Pure-Z_T sk_n (S_n * K_n) construction via zero-B-diagonal restriction of sw_n.

Restricting the universal pure-Z_T sw_n scheme (code/sym_skew_z_tower.py, alt_i=True,
rank 2*C(n+2,3) - n) to B_{ii} = 0 eliminates all n DIAG terms and yields exact sk_n
in pure Z_T ({-1, 0, +1}, denominators=[1]):

    rank(sk_n) = 2*C(n+2, 3) - 2*n

Values vs previous Z_T records:
    n=7:  154 (was 156,  -2 Z_T)
    n=8:  224 (was 226,  -2 Z_T)
    n=9:  312 (was 335, -23 Z_T)
    n=10: 420 (was 480, -60 Z_T)
"""

from __future__ import annotations

import argparse
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import sym_skew_z_tower as sst


def write_sk_zt(path: Path, n: int) -> tuple[int, int]:
    sw_terms, _, _ = sst.build_scheme("sw", n, alt_i=True)
    terms = []
    for a, b, c in sw_terms:
        b2 = {k: v for k, v in b.items() if k[0] != k[1]}
        if b2:
            terms.append((a, b2, c))
    max_abs = max(abs(v) for t in terms for m in t for v in m.values())
    if max_abs > 1:
        raise RuntimeError(f"sk{n}: expected pure Z_T, got max_abs={max_abs}")

    s_coords = [(i, j) for i in range(n) for j in range(i, n)]
    k_coords = [(i, j) for i in range(n) for j in range(i + 1, n)]
    s_idx = {p: i for i, p in enumerate(s_coords)}
    k_idx = {p: i for i, p in enumerate(k_coords)}
    da, db, dc = len(s_coords), len(k_coords), n * n
    ch = {-1: "-", 0: "0", 1: "+"}
    lines = [
        f"# name=sk{n}_r{len(terms)}_zt",
        f"# rank={len(terms)}",
        "# field=ZT",
        "# source=code/sk_from_sw_zt.py (zero-B-diagonal restriction of pure-Z_T sw_n)",
        f"shape={da}x{db}x{dc}",
    ]
    nnz = 0
    for idx, (a, b, c) in enumerate(terms):
        va = [0] * da
        vb = [0] * db
        vc = [0] * dc
        for p, val in a.items():
            va[s_idx[p]] = val
        for p, val in b.items():
            vb[k_idx[p]] = val
        for (r, col), val in c.items():
            vc[r * n + col] = val
        nnz += len(a) + len(b) + len(c)
        lines.append(
            f"{idx}: {''.join(ch[x] for x in va)} {''.join(ch[x] for x in vb)} {''.join(ch[x] for x in vc)}"
        )
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text("\n".join(lines) + "\n", encoding="utf-8")
    return len(terms), nnz


def main() -> None:
    ap = argparse.ArgumentParser()
    ap.add_argument("--n", type=int, required=True)
    ap.add_argument("--out", type=Path, required=True)
    args = ap.parse_args()
    rank, nnz = write_sk_zt(args.out, args.n)
    print(f"wrote {args.out}: sk{args.n} rank={rank} nnz={nnz}")


if __name__ == "__main__":
    main()
