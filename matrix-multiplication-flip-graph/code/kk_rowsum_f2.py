#!/usr/bin/env python3
"""Closed-form F_2 row-sum triple decomposition for kk_n (K_n * K_n) of rank n(n-1)(2n+5)/6.

Theorem (Exact F_2 Row-Sum Theorem for Skew-Symmetric Multiplication):
For every n >= 3 over F_2 (char = 2), K_n * K_n admits an exact bilinear decomposition
of rank:
  2*C(n, 3) + C(n, 2) + n(n - 1) = n(n - 1)(2n + 5) / 6.
    n=6:   85
    n=7:  133
    n=8:  196
    n=9:  276
    n=10: 375

Obstruction note (char != 2):
For the single-row-sum basis U_{r,a,b} = W_r - Z_{ra} - Z_{rb}, the residual forces
eps = -s_a (+1 for skew-symmetric s_a = -1). The output coupling matrix
  W = [[1, eps, 0], [1, 0, eps], [0, 1, eps]]
has det(W) = -eps*(1 + eps) = -2, so rank(W) = 2 over F_2 and rank(W) = 3 over every
field of characteristic != 2. Thus this exact construction holds in char = 2 only.
(By contrast, mixed-symmetry sk_n has s_a = +1, eps = -1, det(W) = 0, so it holds over Z.)
"""

from __future__ import annotations

import argparse
import random
from collections import defaultdict
from pathlib import Path
from typing import Dict, List, Tuple


def _skew_coords(n: int) -> List[Tuple[int, int]]:
    return [(i, j) for i in range(n) for j in range(i + 1, n)]


def build_kk_f2_terms(n: int) -> List[Tuple[List[int], List[int], List[int]]]:
    if n < 3:
        raise ValueError(f"n must be >= 3, got {n}")
    kc = _skew_coords(n)
    k_idx = {p: i for i, p in enumerate(kc)}
    da = db = len(kc)
    dc = n * n

    def add_row(w: Dict[Tuple[int, int], int], r: int) -> None:
        for c in range(n):
            w[(r, c)] = w.get((r, c), 0) ^ 1

    def add_c(w: Dict[Tuple[int, int], int], r: int, c: int) -> None:
        w[(r, c)] = w.get((r, c), 0) ^ 1

    dterms = []
    pb: Dict[Tuple[int, int], Dict[Tuple[int, int], int]] = defaultdict(lambda: defaultdict(int))
    for i in range(n):
        for j in range(i + 1, n):
            for k in range(j + 1, n):
                Bn = {(i, j): 1, (i, k): 1, (j, k): 1}
                w1: Dict[Tuple[int, int], int] = {}
                add_row(w1, i)
                add_c(w1, i, j)
                add_c(w1, i, k)
                add_row(w1, j)
                add_c(w1, j, i)
                add_c(w1, j, k)
                dterms.append(({(i, j): 1, (j, k): 1}, dict(Bn), w1))

                w2: Dict[Tuple[int, int], int] = {}
                add_row(w2, i)
                add_c(w2, i, j)
                add_c(w2, i, k)
                add_row(w2, k)
                add_c(w2, k, i)
                add_c(w2, k, j)
                dterms.append(({(i, k): 1, (j, k): 1}, dict(Bn), w2))

                for kp, kc_ in Bn.items():
                    pb[(i, j)][kp] ^= kc_
                    pb[(i, k)][kp] ^= kc_
                    pb[(j, k)][kp] ^= kc_

    for i in range(n):
        for j in range(i + 1, n):
            pb[(i, j)][(i, j)] ^= 1

    for (i, j), bdict in sorted(pb.items()):
        w = {}
        add_row(w, i)
        add_c(w, i, j)
        add_row(w, j)
        add_c(w, j, i)
        bc = {k: v for k, v in bdict.items() if v}
        if bc:
            dterms.append(({(i, j): 1}, bc, w))

    pi = [(i + 1) % n for i in range(n)]
    for i in range(n):
        u = {(min(i, m), max(i, m)): 1 for m in range(n) if m != i}
        v = {(min(i, j), max(i, j)): 1 for j in range(n) if j != i}
        dterms.append((u, v, {(i, pi[i]): 1}))
    for i in range(n):
        for j in range(n):
            if j == i or j == pi[i]:
                continue
            u = {(min(i, m), max(i, m)): 1 for m in range(n) if m != i and m != j}
            v = {(min(i, j), max(i, j)): 1}
            dterms.append((u, v, {(i, j): 1, (i, pi[i]): 1}))

    terms: List[Tuple[List[int], List[int], List[int]]] = []
    for u, v, w in dterms:
        nw = dict(w)
        for i in range(n):
            d = w.get((i, i), 0)
            if d:
                nw[(i, pi[i])] = nw.get((i, pi[i]), 0) ^ d
        uv = [0] * da
        vv = [0] * db
        wv = [0] * dc
        for p, val in u.items():
            uv[k_idx[p]] ^= val
        for p, val in v.items():
            vv[k_idx[p]] ^= val
        for (r, c), val in nw.items():
            wv[r * n + c] ^= val
        if any(uv) and any(vv) and any(wv):
            terms.append((uv, vv, wv))
    return terms


def verify_f2_random(n: int, terms: List[Tuple[List[int], List[int], List[int]]], trials: int = 5, seed: int = 20261222) -> int:
    rng = random.Random(seed)
    kc = _skew_coords(n)
    mism = 0
    for _ in range(trials):
        va = [rng.randint(0, 1) for _ in range(len(kc))]
        vb = [rng.randint(0, 1) for _ in range(len(kc))]
        A = [[0] * n for _ in range(n)]
        B = [[0] * n for _ in range(n)]
        for x, (i, j) in zip(va, kc):
            A[i][j] = A[j][i] = x
        for x, (i, j) in zip(vb, kc):
            B[i][j] = B[j][i] = x
        Ct = [[sum(A[i][m] * B[m][j] for m in range(n)) % 2 for j in range(n)] for i in range(n)]
        Cg = [[0] * n for _ in range(n)]
        for u, v, w in terms:
            pu = sum(a * b for a, b in zip(u, va)) % 2
            pv = sum(a * b for a, b in zip(v, vb)) % 2
            if pu & pv:
                for k, val in enumerate(w):
                    if val:
                        Cg[k // n][k % n] ^= 1
        mism += sum(1 for i in range(n) for j in range(n) if Ct[i][j] != Cg[i][j])
    return mism


def main() -> None:
    ap = argparse.ArgumentParser(description="Generate exact F_2 row-sum kk_n schemes (rank n(n-1)(2n+5)/6).")
    ap.add_argument("--n", required=True, type=int)
    ap.add_argument("--out", type=Path, required=True)
    args = ap.parse_args()

    terms = build_kk_f2_terms(args.n)
    mism = verify_f2_random(args.n, terms)
    if mism != 0:
        raise SystemExit(f"Verification failed: {mism} mismatches for kk{args.n} over F_2")

    def bits_to_hex(bits: List[int]) -> str:
        val = 0
        for idx, b in enumerate(bits):
            if b:
                val |= 1 << idx
        return f"{val:x}"

    lines = [
        f"# name=kk{args.n}_rowsum_r{len(terms)}_f2",
        "# field=F2",
        f"# format=kk{args.n}",
        f"# rank={len(terms)}",
        f"shape=kk{args.n}",
    ]
    for i, (u, v, w) in enumerate(terms):
        lines.append(f"{i}: {bits_to_hex(u)} {bits_to_hex(v)} {bits_to_hex(w)}")
    args.out.parent.mkdir(parents=True, exist_ok=True)
    args.out.write_text("\n".join(lines) + "\n", encoding="utf-8")
    print(f"wrote {args.out}: op=kk n={args.n} rank={len(terms)} mism_f2={mism}")


if __name__ == "__main__":
    main()
