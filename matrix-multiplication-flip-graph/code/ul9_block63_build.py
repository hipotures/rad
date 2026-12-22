#!/usr/bin/env python3
"""Exact (6, 3) pure-Z_T block builder for ul9 (U_9 * L_9), rank 237 (-1 vs ul9_r238_zt).

Partition 9 = 6 + 3:
  [U11 U12] [L11  0 ] = [U11*L11 + U12*L21,  U12*L22]
  [ 0  U22] [L21 L22]   [U22*L21,            U22*L22]

Subblocks (all pure Z_T, {-1, 0, +1}):
  - U11*L11 (6x6): ul6_r76_zt                                  ->  76
  - U22*L22 (3x3): 6 naive + Strassen(2,2,2)                   ->  13
  - U12*L21 (6x3x6): cyclic permutation of 3x6x6_r82_zt        ->  82
  - U12*L22 (6x3x3 lower): (lg(3,6) = ug(3,6)^T) = 12 + 3*7    ->  33
  - U22*L21 (3x3 upper x 3x6): ug(3,6) = 12 + 3*7              ->  33

Total: 76 + 13 + 82 + 33 + 33 = 237 (pure Z_T, beats ul9_r238_zt by -1).
"""

from __future__ import annotations

import argparse
import sys
from pathlib import Path
from typing import List, Tuple

sys.path.insert(0, str(Path(__file__).resolve().parent))
import uk_rowsum_hybrid_build as ukh
import ul9_block54_build as ub

Term = Tuple[List[int], List[int], List[int]]


def _sym_coords(n: int) -> List[Tuple[int, int]]:
    return [(i, j) for i in range(n) for j in range(i, n)]


def _strassen_2x2() -> List[Tuple[List[List[int]], List[List[int]], List[List[int]]]]:
    """Standard pure-Z_T Strassen 2x2x2 (7 terms): C[r][c] = sum_k A[r][k] * B[k][c]."""
    return [
        ([[1, 0], [0, 1]], [[1, 0], [0, 1]], [[1, 0], [0, 1]]),
        ([[0, 0], [1, 1]], [[1, 0], [0, 0]], [[0, 0], [1, -1]]),
        ([[1, 0], [0, 0]], [[0, 1], [0, -1]], [[0, 1], [0, 1]]),
        ([[0, 0], [0, 1]], [[-1, 0], [1, 0]], [[1, 0], [1, 0]]),
        ([[1, 1], [0, 0]], [[0, 0], [0, 1]], [[-1, 1], [0, 0]]),
        ([[-1, 0], [1, 0]], [[1, 1], [0, 0]], [[0, 0], [0, 1]]),
        ([[0, 1], [0, -1]], [[0, 0], [1, 1]], [[1, 0], [0, 0]]),
    ]


def build_ul9_r237() -> Tuple[int, int, int, List[Term]]:
    n, p, q = 9, 6, 3
    du = n * (n + 1) // 2  # 45
    dc = n * n  # 81
    sidx9 = {pair: idx for idx, pair in enumerate(_sym_coords(n))}
    sc6 = _sym_coords(p)
    str7 = _strassen_2x2()

    # In fmm structcheck.rs, lower-triangular L is packed in symmetric order (lo <= hi)
    # where index (lo, hi) stores L[hi, lo].
    def u_pos(r: int, c: int) -> int:
        assert r <= c
        return sidx9[(r, c)]

    def l_pos(r: int, c: int) -> int:
        assert r >= c
        return sidx9[(c, r)]

    terms: List[Term] = []

    def emit(u: List[int], v: List[int], w: List[int]) -> None:
        if any(u) and any(v) and any(w):
            terms.append((u, v, w))

    # 1. U11 * L11 (6x6 -> rows 0..5, cols 0..5): ul6_r76_zt (76)
    ul6 = ub.load_zt_or_csv(Path("runs/20261129T1003Z-structured-formats-n6/results/ul6_r76_zt.scheme.txt"))
    for su, sv, sw in ul6:
        u, v, w = [0] * du, [0] * du, [0] * dc
        for idx, val in enumerate(su):
            if val:
                r, c = sc6[idx]
                u[u_pos(r, c)] += val
        for idx, val in enumerate(sv):
            if val:
                lo, hi = sc6[idx]
                v[l_pos(hi, lo)] += val
        for idx, val in enumerate(sw):
            if val:
                r, c = idx // p, idx % p
                w[r * n + c] += val
        emit(u, v, w)

    # 2. U22 * L22 (3x3 -> rows 6..8, cols 6..8): 6 naive + Strassen(2,2,2) (13)
    #   Corner terms: (0,0,0), (0,2,2), (1,2,2), (2,0,2), (2,1,2), (2,2,2)
    for r, c, k in [(0, 0, 0), (0, 2, 2), (1, 2, 2), (2, 0, 2), (2, 1, 2), (2, 2, 2)]:
        u, v, w = [0] * du, [0] * du, [0] * dc
        u[u_pos(p + r, p + k)] = 1
        v[l_pos(p + k, p + c)] = 1
        w[(p + r) * n + (p + c)] = 1
        emit(u, v, w)
    #   2x2x2 interior: r in {0,1}, k in {1,2}, c in {0,1}
    for sa, sb, sc in str7:
        u, v, w = [0] * du, [0] * du, [0] * dc
        for r in range(2):
            for k in range(2):
                if sa[r][k]:
                    u[u_pos(p + r, p + 1 + k)] += sa[r][k]
                if sb[r][k]:
                    v[l_pos(p + 1 + r, p + k)] += sb[r][k]
                if sc[r][k]:
                    w[(p + r) * n + (p + k)] += sc[r][k]
        emit(u, v, w)

    # 3. U12 * L21 (6x3 * 3x6 -> rows 0..5, cols 0..5): 3x6x6_r82_zt (82)
    #   su (3x6: m, r) -> U12[r, p+m], sw (3x6: m, c) -> L21[p+m, c], sv (6x6: r, c) -> C[r, c]
    mm366 = ukh.load_rect_from_fmm(Path("runs/20261222-uk-ul9-rect-records/fixtures/3x6x6_r82_zt.scheme.txt"))
    assert ukh.verify_mm_terms(3, 6, 6, mm366) == 0
    for su, sv, sw in mm366:
        u, v, w = [0] * du, [0] * du, [0] * dc
        for idx, val in enumerate(su):
            if val:
                m, r = idx // p, idx % p
                u[u_pos(r, p + m)] += val
        for idx, val in enumerate(sw):
            if val:
                m, c = idx // p, idx % p
                v[l_pos(p + m, c)] += val
        for idx, val in enumerate(sv):
            if val:
                r, c = idx // p, idx % p
                w[r * n + c] += val
        emit(u, v, w)

    # 4. U12 * L22 (6x3 * 3x3_lower -> rows 0..5, cols 6..8): lg(3,6) = ug(3,6)^T (12 + 21 = 33)
    #   (U12 * L22)[r, p+c] = sum_{k=c..2} U12[r, p+k] * L22[p+k, p+c]
    #   For each r in 0..5: (k=0,c=0) naive + (k=2,c=2) naive; then 3x Strassen on (c in {0,1}, k in {1,2})
    for r in range(p):
        for c, k in [(0, 0), (2, 2)]:
            u, v, w = [0] * du, [0] * du, [0] * dc
            u[u_pos(r, p + k)] = 1
            v[l_pos(p + k, p + c)] = 1
            w[r * n + (p + c)] = 1
            emit(u, v, w)
    for rb in range(0, p, 2):
        for sa, sb, sc in str7:
            u, v, w = [0] * du, [0] * du, [0] * dc
            for rr in range(2):
                for cc in range(2):
                    if sa[rr][cc]:
                        # A[rr][cc] = L22^T[rr, 1+cc] = L22[p+1+cc, p+rr] (with 1+cc >= rr always!)
                        v[l_pos(p + 1 + cc, p + rr)] += sa[rr][cc]
                    if sb[rr][cc]:
                        # B[rr][cc] = U12^T[1+rr, rb+cc] = U12[rb+cc, p+1+rr]
                        u[u_pos(rb + cc, p + 1 + rr)] += sb[rr][cc]
                    if sc[rr][cc]:
                        # C'[rr][cc] = C[rb+cc, p+rr]
                        w[(rb + cc) * n + (p + rr)] += sc[rr][cc]
            emit(u, v, w)

    # 5. U22 * L21 (3x3_upper * 3x6 -> rows 6..8, cols 0..5): ug(3,6) (12 + 21 = 33)
    for c in range(p):
        for r, k in [(0, 0), (2, 2)]:
            u, v, w = [0] * du, [0] * du, [0] * dc
            u[u_pos(p + r, p + k)] = 1
            v[l_pos(p + k, c)] = 1
            w[(p + r) * n + c] = 1
            emit(u, v, w)
    for cb in range(0, p, 2):
        for sa, sb, sc in str7:
            u, v, w = [0] * du, [0] * du, [0] * dc
            for rr in range(2):
                for cc in range(2):
                    if sa[rr][cc]:
                        u[u_pos(p + rr, p + 1 + cc)] += sa[rr][cc]
                    if sb[rr][cc]:
                        v[l_pos(p + 1 + rr, cb + cc)] += sb[rr][cc]
                    if sc[rr][cc]:
                        w[(p + rr) * n + (cb + cc)] += sc[rr][cc]
            emit(u, v, w)

    return du, du, dc, terms


def main() -> None:
    ap = argparse.ArgumentParser()
    ap.add_argument("--out", type=Path, required=True)
    args = ap.parse_args()

    du, db, dc, terms = build_ul9_r237()
    assert all(x in (-1, 0, 1) for t in terms for vec in t for x in vec), "not pure Z_T!"
    ch = {1: "+", -1: "-", 0: "0"}
    lines = [
        f"# name=ul9_r{len(terms)}_zt",
        "# field=ZT",
        "# format=ul9",
        "# source=code/ul9_block63_build.py (6+3 partition: ul6=76 + ul3=13 + 3x6x6=82 + 2*ug(3,6)=66)",
        f"shape={du}x{db}x{dc} rank={len(terms)}",
    ]
    for i, (u, v, w) in enumerate(terms):
        lines.append(f"{i}: {''.join(ch[x] for x in u)} {''.join(ch[x] for x in v)} {''.join(ch[x] for x in w)}")
    args.out.parent.mkdir(parents=True, exist_ok=True)
    args.out.write_text("\n".join(lines) + "\n", encoding="utf-8")
    nnz = sum(sum(x != 0 for x in vec) for t in terms for vec in t)
    print(f"wrote {args.out}: op=ul n=9 rank={len(terms)} nnz={nnz}")


if __name__ == "__main__":
    main()
