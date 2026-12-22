#!/usr/bin/env python3
"""Exact (5, 4) pure-Z_T block builder for ul9 (U_9 * L_9).

Partition 9 = 5 + 4:
  [U11 U12] [L11  0 ] = [U11*L11 + U12*L21,  U12*L22]
  [ 0  U22] [L21 L22]   [U22*L21,            U22*L22]

Subblocks (all pure Z_T, {-1, 0, +1}):
  - U11*L11 (5x5): ul5_r47_zt                         ->  47
  - U22*L22 (4x4): ul5_r47_zt restricted at index 4   ->  29
  - U12*L21 (5x4x5): 4x4x5_r62_zt (rows 0..3) + 1x4x5 ->  62 + 20 = 82
  - U12*L22 (5x4x4): (lg4 = transpose(ug4_r34_zt)) + 1x10 -> 34 + 10 = 44
  - U22*L21 (4x4x5): ug4_r34_zt (cols 0..3) + 1x10    ->  34 + 10 = 44
Total: 47 + 29 + 82 + 44 + 44 = 246 (pure Z_T, beats ul9_r251_zt by -5).
"""

from __future__ import annotations

import argparse
import subprocess
from pathlib import Path
from typing import List, Tuple

Term = Tuple[List[int], List[int], List[int]]


def _sym_coords(n: int) -> List[Tuple[int, int]]:
    return [(i, j) for i in range(n) for j in range(i, n)]


def _sym_idx_map(n: int) -> dict[Tuple[int, int], int]:
    return {p: idx for idx, p in enumerate(_sym_coords(n))}


def load_zt_or_csv(path: Path) -> List[Term]:
    terms: List[Term] = []
    mp = {"+": 1, "-": -1, "0": 0}
    for raw in path.read_text(encoding="utf-8").splitlines():
        line = raw.strip()
        if not line or line.startswith("#") or line.startswith("shape="):
            continue
        rest = line.split(":", 1)[1].strip() if ":" in line else line
        if "|" in rest:
            a, b, c = rest.split("|")
            pv = lambda s: [int(x) for x in s.split(",")]
            terms.append((pv(a), pv(b), pv(c)))
        else:
            a, b, c = rest.split()
            pv = lambda s: [mp[ch] for ch in s]
            terms.append((pv(a), pv(b), pv(c)))
    return terms


def load_zt_text(text: str) -> List[Term]:
    terms: List[Term] = []
    mp = {"+": 1, "-": -1, "0": 0}
    for raw in text.splitlines():
        line = raw.strip()
        if not line or line.startswith("#") or line.startswith("shape="):
            continue
        rest = line.split(":", 1)[1].strip() if ":" in line else line
        a, b, c = rest.split()
        pv = lambda s: [mp[ch] for ch in s]
        terms.append((pv(a), pv(b), pv(c)))
    return terms


def build_ul9(
    ul5_path: Path,
    ug4_path: Path,
    mm445_path: Path | None = None,
    mm455_path: Path | None = None,
    ul4_path: Path | None = None,
) -> Tuple[int, int, int, List[Term]]:
    n, p, q = 9, 5, 4
    du = n * (n + 1) // 2  # 45
    dc = n * n  # 81
    sidx9 = _sym_idx_map(n)
    sc5 = _sym_coords(p)
    sc4 = _sym_coords(q)

    # Note: in fmm `structcheck.rs`, lower-triangular L is packed in symmetric order (lo <= hi)
    # where index (lo, hi) stores entry L[hi, lo]!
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

    # 1. U11 * L11 (5x5 -> rows 0..4, cols 0..4)
    for su, sv, sw in load_zt_or_csv(ul5_path):
        u, v, w = [0] * du, [0] * du, [0] * dc
        for idx, val in enumerate(su):
            if val:
                r, c = sc5[idx]
                u[u_pos(r, c)] += val
        for idx, val in enumerate(sv):
            if val:
                lo, hi = sc5[idx]
                v[l_pos(hi, lo)] += val
        for idx, val in enumerate(sw):
            if val:
                r, c = idx // p, idx % p
                w[r * n + c] += val
        emit(u, v, w)

    # 2. U22 * L22 (4x4 -> rows 5..8, cols 5..8)
    if ul4_path is not None:
        ul4_terms = load_zt_or_csv(ul4_path)
    else:
        ul4_text = subprocess.check_output(
            ["python3", "code/restrict_index_xy.py", "ul", "5", "4", str(ul5_path)],
            text=True,
            stderr=subprocess.DEVNULL,
        )
        ul4_terms = load_zt_text(ul4_text)
    for su, sv, sw in ul4_terms:
        u, v, w = [0] * du, [0] * du, [0] * dc
        for idx, val in enumerate(su):
            if val:
                r, c = sc4[idx]
                u[u_pos(p + r, p + c)] += val
        for idx, val in enumerate(sv):
            if val:
                lo, hi = sc4[idx]
                v[l_pos(p + hi, p + lo)] += val
        for idx, val in enumerate(sw):
            if val:
                r, c = idx // q, idx % q
                w[(p + r) * n + (p + c)] += val
        emit(u, v, w)

    # 3. U12 * L21 (5x4 * 4x5 -> rows 0..4, cols 0..4)
    if mm455_path is not None:
        # Cyclic permutation of <4, 5, 5> -> <5, 4, 5> (exact pure Z_T rank 76):
        # sw (4x5: m, c) -> U12[c, p+m], su (4x5: m, k) -> L21[p+m, k], sv (5x5: k, c) -> C[c, k].
        for su, sv, sw in load_zt_or_csv(mm455_path):
            u, v, w = [0] * du, [0] * du, [0] * dc
            for idx, val in enumerate(sw):
                if val:
                    m, c = idx // p, idx % p
                    u[u_pos(c, p + m)] += val
            for idx, val in enumerate(su):
                if val:
                    m, k = idx // p, idx % p
                    v[l_pos(p + m, k)] += val
            for idx, val in enumerate(sv):
                if val:
                    k, c = idx // p, idx % p
                    w[c * n + k] += val
            emit(u, v, w)
    else:
        assert mm445_path is not None
        # Rows 0..3 via 4x4x5_r62_zt; row 4 directly (1x4x5 = 20 terms).
        for su, sv, sw in load_zt_or_csv(mm445_path):
            u, v, w = [0] * du, [0] * du, [0] * dc
            for idx, val in enumerate(su):
                if val:
                    r, k = idx // q, idx % q
                    u[u_pos(r, p + k)] += val
            for idx, val in enumerate(sv):
                if val:
                    k, c = idx // p, idx % p
                    v[l_pos(p + k, c)] += val
            for idx, val in enumerate(sw):
                if val:
                    r, c = idx // p, idx % p
                    w[r * n + c] += val
            emit(u, v, w)
        for k in range(q):
            for c in range(p):
                u, v, w = [0] * du, [0] * du, [0] * dc
                u[u_pos(4, p + k)] = 1
                v[l_pos(p + k, c)] = 1
                w[4 * n + c] = 1
                emit(u, v, w)

    # 4. U12 * L22 (5x4 * 4x4_lower -> rows 0..4, cols 5..8)
    #    Note (U12 * L22)^T = L22^T * U12^T = U'_4 * G_{4x5}!
    #    First 4 cols of G_{4x5} (rows 0..3 of U12) via ug4_r34_zt; row 4 of U12 directly (10 terms).
    ug4_terms = load_zt_or_csv(ug4_path)
    for su, sv, sw in ug4_terms:
        u, v, w = [0] * du, [0] * du, [0] * dc
        # sv encodes G_{4x4}[k, r] -> U12[r, p+k]
        for idx, val in enumerate(sv):
            if val:
                k, r = idx // q, idx % q
                u[u_pos(r, p + k)] += val
        # su encodes U'_4[c, k] = L22[p+k, p+c] (with c <= k)
        for idx, val in enumerate(su):
            if val:
                c, k = sc4[idx]
                v[l_pos(p + k, p + c)] += val
        # sw encodes C'[c, r] = (U12 * L22)[r, p+c]
        for idx, val in enumerate(sw):
            if val:
                c, r = idx // q, idx % q
                w[r * n + (p + c)] += val
        emit(u, v, w)
    for c in range(q):
        for k in range(c, q):
            u, v, w = [0] * du, [0] * du, [0] * dc
            u[u_pos(4, p + k)] = 1
            v[l_pos(p + k, p + c)] = 1
            w[4 * n + (p + c)] = 1
            emit(u, v, w)

    # 5. U22 * L21 (4x4_upper * 4x5 -> rows 5..8, cols 0..4)
    #    Cols 0..3 via ug4_r34_zt; col 4 directly (10 terms).
    for su, sv, sw in ug4_terms:
        u, v, w = [0] * du, [0] * du, [0] * dc
        for idx, val in enumerate(su):
            if val:
                r, k = sc4[idx]
                u[u_pos(p + r, p + k)] += val
        for idx, val in enumerate(sv):
            if val:
                k, c = idx // q, idx % q
                v[l_pos(p + k, c)] += val
        for idx, val in enumerate(sw):
            if val:
                r, c = idx // q, idx % q
                w[(p + r) * n + c] += val
        emit(u, v, w)
    for r in range(q):
        for k in range(r, q):
            u, v, w = [0] * du, [0] * du, [0] * dc
            u[u_pos(p + r, p + k)] = 1
            v[l_pos(p + k, 4)] = 1
            w[(p + r) * n + 4] = 1
            emit(u, v, w)

    return du, du, dc, terms


def write_zt(op: str, n: int, da: int, db: int, dc: int, terms: List[Term], out_path: Path) -> None:
    mp = {1: "+", -1: "-", 0: "0"}
    lines = [
        f"# name={op}{n}_b54_r{len(terms)}_zt",
        "# field=ZT",
        f"# format={op}{n}",
        f"shape={da}x{db}x{dc} rank={len(terms)}",
    ]
    fv = lambda vec: "".join(mp[x] for x in vec)
    for i, (u, v, w) in enumerate(terms):
        lines.append(f"{i}: {fv(u)} {fv(v)} {fv(w)}")
    out_path.parent.mkdir(parents=True, exist_ok=True)
    out_path.write_text("\n".join(lines) + "\n", encoding="utf-8")


def main() -> None:
    ap = argparse.ArgumentParser()
    ap.add_argument("--ul5", type=Path, default=Path("runs/20261129T1003Z-structured-formats-n6/results/ul5_r47_zt.scheme.txt"))
    ap.add_argument("--ug4", type=Path, default=Path("runs/20261129T1003Z-structured-formats-n6/results/ug4_r34_rec12_zt.scheme.txt"))
    ap.add_argument("--mm445", type=Path, default=Path("runs/20261128T0330Z-lift-gap/results/smoke-445/4x4x5_r62_804dc0eb8695f81f_zt.scheme.txt"))
    ap.add_argument("--ul4", type=Path, default=None, help="Optional pure-Z_T ul4 scheme (rank 27 -> ul9 rank 238)")
    ap.add_argument("--mm455", type=Path, default=None, help="Optional lifted pure-Z_T 4x5x5 scheme (rank 76 -> ul9 rank 240/238)")
    ap.add_argument("--out", type=Path, required=True)
    args = ap.parse_args()

    da, db, dc, terms = build_ul9(args.ul5, args.ug4, args.mm445, args.mm455, args.ul4)
    write_zt("ul", 9, da, db, dc, terms, args.out)
    nnz = sum(sum(x != 0 for x in vec) for t in terms for vec in t)
    print(f"wrote {args.out}: op=ul n=9 rank={len(terms)} nnz={nnz}")


if __name__ == "__main__":
    main()
