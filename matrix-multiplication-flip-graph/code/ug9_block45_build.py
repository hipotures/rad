#!/usr/bin/env python3
"""Exact (4, 5) pure-Z_T block builder for ug9 (U_9 * G_9) and gt9 (G_9 * G_9^T).

Partition 9 = 4 + 5:
  [U11 U12] [G1] = [U11*G1 + U12*G2]
  [ 0  U22] [G2]   [U22*G2         ]

Subblocks (all pure Z_T, {-1, 0, +1}):
  - U11*G1 (4x4 upper x 4x9):
      cols 0..3 via ug4_r34_rec12_zt -> 34
      cols 4..7 via ug4_r34_rec12_zt -> 34
      col 8 naive (4x5/2 = 10)       -> 10   (subtotal 78)
  - U22*G2 (5x5 upper x 5x9):
      cols 0..4 via ug5_r63_zt       -> 63
      cols 5..8: split U22 = 4+1 (cols 5..8):
        top-left 4x4 via ug4_r34     -> 34
        top-right 4x1 x 1x4 naive    -> 16
        bot-right 1x1 x 1x4 naive    ->  4   (subtotal 117)
  - U12*G2 (4x5 x 5x9):
      cols 0..4 via 4x5x5_r76_zt     -> 76
      cols 5..8 via 4x4x5_r61_zt     -> 61   (subtotal 137)

Total: 78 + 117 + 137 = 332 (pure Z_T, beats ug9/gt9 = 339 by -7 each = -14 total).
gt9 is obtained identically by swapping modes A <-> C (u <-> w).
"""

from __future__ import annotations

import argparse
import sys
from pathlib import Path
from typing import List, Tuple

sys.path.insert(0, str(Path(__file__).resolve().parent))
import sk_rowsum_theorem as srt
import uk_rowsum_hybrid_build as ukh
import ul9_block54_build as ub

Term = Tuple[List[int], List[int], List[int]]


def build_ug9() -> Tuple[int, int, int, List[Term]]:
    n, p, q = 9, 4, 5
    du, dg, dc = n * (n + 1) // 2, n * n, n * n
    sidx9 = {pair: idx for idx, pair in enumerate(srt._sym_coords(n))}
    sc4 = srt._sym_coords(4)
    sc5 = srt._sym_coords(5)

    terms: List[Term] = []

    def emit(u: List[int], v: List[int], w: List[int]) -> None:
        if any(u) and any(v) and any(w):
            terms.append((u, v, w))

    res = Path("runs/20261129T1003Z-structured-formats-n6/results")
    fix = Path("runs/20261222-uk-ul9-rect-records/fixtures")
    ug4 = ub.load_zt_or_csv(res / "ug4_r34_rec12_zt.scheme.txt")
    ug5 = ub.load_zt_or_csv(res / "ug5_r63_zt.scheme.txt")
    mm455 = ukh.load_rect_from_fmm(fix / "4x5x5_r76_zt.scheme.txt")
    mm445 = ukh.load_rect_from_fmm(fix / "4x4x5_r61_zt.scheme.txt")
    # Permute (4, 4, 5) -> (4, 5, 4) via dst_order=(1, 2, 0)
    sh454, mm454 = ukh.permute_rect(mm445, (4, 4, 5), (1, 2, 0))
    assert sh454 == (4, 5, 4) and ukh.verify_mm_terms(4, 5, 4, mm454) == 0
    assert ukh.verify_mm_terms(4, 5, 5, mm455) == 0

    def embed_ug_block(block_terms: List[Term], sc, r0: int, c0: int, m: int) -> None:
        for su, sv, sw in block_terms:
            u, v, w = [0] * du, [0] * dg, [0] * dc
            for idx, val in enumerate(su):
                if val:
                    ri, ki = sc[idx]
                    u[sidx9[(r0 + ri, r0 + ki)]] += val
            for idx, val in enumerate(sv):
                if val:
                    ki, ci = idx // m, idx % m
                    v[(r0 + ki) * n + (c0 + ci)] += val
            for idx, val in enumerate(sw):
                if val:
                    ri, ci = idx // m, idx % m
                    w[(r0 + ri) * n + (c0 + ci)] += val
            emit(u, v, w)

    # 1. U11 * G1 (rows 0..3, k 0..3): cols 0..3 (34), cols 4..7 (34), col 8 (10)
    embed_ug_block(ug4, sc4, 0, 0, 4)
    embed_ug_block(ug4, sc4, 0, 4, 4)
    for r in range(4):
        for k in range(r, 4):
            u, v, w = [0] * du, [0] * dg, [0] * dc
            u[sidx9[(r, k)]] = 1
            v[k * n + 8] = 1
            w[r * n + 8] = 1
            emit(u, v, w)

    # 2. U22 * G2 (rows 4..8, k 4..8): cols 0..4 (63), cols 5..8 (34 + 16 + 4)
    embed_ug_block(ug5, sc5, 4, 0, 5)
    embed_ug_block(ug4, sc4, 4, 5, 4)
    # Remaining rows 4..7, k=8, cols 5..8 (16) and row 8, k=8, cols 5..8 (4)
    for r in range(4, 9):
        for c in range(5, 9):
            u, v, w = [0] * du, [0] * dg, [0] * dc
            u[sidx9[(r, 8)]] = 1
            v[8 * n + c] = 1
            w[r * n + c] = 1
            emit(u, v, w)

    # 3. U12 * G2 (rows 0..3, k 4..8): cols 0..4 via 4x5x5 (76), cols 5..8 via 4x5x4 (61)
    for su, sv, sw in mm455:
        u, v, w = [0] * du, [0] * dg, [0] * dc
        for idx, val in enumerate(su):
            if val:
                ri, ki = idx // 5, idx % 5
                u[sidx9[(ri, 4 + ki)]] += val
        for idx, val in enumerate(sv):
            if val:
                ki, ci = idx // 5, idx % 5
                v[(4 + ki) * n + ci] += val
        for idx, val in enumerate(sw):
            if val:
                ri, ci = idx // 5, idx % 5
                w[ri * n + ci] += val
        emit(u, v, w)

    for su, sv, sw in mm454:
        u, v, w = [0] * du, [0] * dg, [0] * dc
        for idx, val in enumerate(su):
            if val:
                ri, ki = idx // 5, idx % 5
                u[sidx9[(ri, 4 + ki)]] += val
        for idx, val in enumerate(sv):
            if val:
                ki, ci = idx // 4, idx % 4
                v[(4 + ki) * n + (5 + ci)] += val
        for idx, val in enumerate(sw):
            if val:
                ri, ci = idx // 4, idx % 4
                w[ri * n + (5 + ci)] += val
        emit(u, v, w)

    return du, dg, dc, terms


def write_zt(name: str, fmt: str, terms: List[Term], out_path: Path) -> None:
    ch = {1: "+", -1: "-", 0: "0"}
    lines = [
        f"# name={name}",
        "# field=ZT",
        f"# format={fmt}",
        f"shape={fmt}",
    ]
    for i, (u, v, w) in enumerate(terms):
        lines.append(
            f"{i}: {''.join(ch[x] for x in u)} {''.join(ch[x] for x in v)} {''.join(ch[x] for x in w)}"
        )
    out_path.parent.mkdir(parents=True, exist_ok=True)
    out_path.write_text("\n".join(lines) + "\n", encoding="utf-8")


def main() -> None:
    ap = argparse.ArgumentParser(description="Build exact pure-Z_T ug9 and gt9 (rank 332).")
    ap.add_argument("--out-ug", type=Path, required=True)
    ap.add_argument("--out-gt", type=Path, required=True)
    args = ap.parse_args()

    du, dg, dc, terms = build_ug9()
    assert all(x in (-1, 0, 1) for t in terms for vec in t for x in vec), "not pure Z_T!"
    write_zt(f"ug9_block45_r{len(terms)}_zt", "ug9", terms, args.out_ug)
    gt_terms = [(w, v, u) for u, v, w in terms]
    write_zt(f"gt9_block45_r{len(terms)}_zt", "gt9", gt_terms, args.out_gt)
    nnz = sum(sum(x != 0 for x in vec) for t in terms for vec in t)
    print(f"wrote {args.out_ug} and {args.out_gt}: rank={len(terms)} nnz={nnz}")


if __name__ == "__main__":
    main()
