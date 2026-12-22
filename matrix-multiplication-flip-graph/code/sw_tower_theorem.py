#!/usr/bin/env python3
"""Closed-form Z[1/2] alternating-tower decomposition for sw_n (S_n * W_n).

Theorem (Mixed-Symmetry Alternating Tower, denominators in {1, 2}):
For any n >= 3, let S be symmetric (S_{ji} = S_{ij}) and W skew off-diagonal with free
diagonal (W_{ji} = -W_{ij} for i != j).

1. Upper and lower 1D alternating towers (2n^2 - n terms):
   Same telescoping structure as code/tower_theorem.py, with s_a = +1, s_b = -1.

2. Triple collapse (2*C(n, 3) terms):
   For each 0 <= i < j < k < n, let p = (-1)^{k-j-1}:
     (p S_{ij} - S_{ik}) (-W_{ik} + W_{jk}) -> C_{ij} + p C_{ik} - p C_{jk}
     (-S_{ik} - S_{jk})  (p W_{ij} + W_{ik}) -> C_{ji} + p C_{ki} - p C_{kj}

3. Pair residual correction (C(n, 2) terms):
   For each 0 <= i < k < n, a single rank-1 term S_{ik} * W_{ik} -> w_{ik} absorbs both
   the triple-collapse residual and the mixed-sign diagonal/off-diagonal residual from the
   alternating towers.

Total exact rank over Z[1/2]:
  sw(n) <= 2n^2 - n + 2*C(n, 3) + C(n, 2) = (n^3 + 3n^2 - 2n) / 3 + n(n-1)/2.
    n=10: 475 (nnz=5040, vs 8218 for sk_rowsum + n^2; beats 496 Z_T by -21).
"""

from __future__ import annotations

import argparse
import random
from fractions import Fraction
from pathlib import Path
from typing import Dict, List, Tuple

import tower_theorem as tt

Vec = List[Fraction]
Term = Tuple[Vec, Vec, Vec]


def build_sw_tower_scheme(n: int) -> Tuple[int, int, int, List[Term]]:
    if n < 3:
        raise ValueError(f"n must be >= 3, got {n}")
    da = n * (n + 1) // 2
    db = n * (n + 1) // 2
    dc = n * n

    def add_e(vec: Vec, kind: str, i: int, j: int, val: Fraction) -> None:
        p, s = tt._idx_packed(kind, n, i, j)
        if p is not None and val != 0:
            vec[p] += s * val

    terms: List[Term] = []

    def emit(u: Vec, v: Vec, w: Vec) -> None:
        if any(u) and any(v) and any(w):
            terms.append((u, v, w))

    # 1. Upper & lower alternating towers (2n^2 - n terms)
    for is_lower in (False, True):
        for k in range(n):
            for j in range(n):
                if is_lower and j == k:
                    continue
                u, v, w = [Fraction(0)] * da, [Fraction(0)] * db, [Fraction(0)] * dc
                if not is_lower:
                    add_e(u, "s", j, k, Fraction(1))
                    for t in range(j):
                        add_e(u, "s", t, k, Fraction(2))
                    add_e(v, "w", k, j, Fraction(1))
                    for s in range(j + 1, n):
                        sgn = Fraction(1) if (s - j) % 2 == 0 else Fraction(-1)
                        add_e(v, "w", k, s, 2 * sgn)
                    if j < k:
                        for t in range(j, k + 1):
                            sgn = Fraction(1) if (k - t) % 2 == 0 else Fraction(-1)
                            w[t * n + k] += (Fraction(1, 2) if t == j else Fraction(1)) * sgn
                    elif j == k:
                        w[k * n + k] += Fraction(1)
                    else:
                        for s in range(k, j + 1):
                            w[k * n + s] += (Fraction(1, 2) if s == j else Fraction(1))
                else:
                    add_e(v, "w", k, j, Fraction(1))
                    for t in range(j):
                        add_e(v, "w", k, t, Fraction(2))
                    add_e(u, "s", j, k, Fraction(1))
                    for s in range(j + 1, n):
                        sgn = Fraction(1) if (s - j) % 2 == 0 else Fraction(-1)
                        add_e(u, "s", s, k, 2 * sgn)
                    if j < k:
                        for t in range(j, k):
                            sgn = Fraction(1) if (k - t) % 2 == 0 else Fraction(-1)
                            w[k * n + t] += (Fraction(1, 2) if t == j else Fraction(1)) * sgn
                    else:
                        for s in range(k + 1, j + 1):
                            w[s * n + k] += (Fraction(1, 2) if s == j else Fraction(1))
                emit(u, v, w)

    # 2. Triple collapse (2*C(n, 3) terms)
    for i in range(n):
        for j in range(i + 1, n):
            for k in range(j + 1, n):
                p = Fraction(1) if (k - j - 1) % 2 == 0 else Fraction(-1)

                u1, v1, w1 = [Fraction(0)] * da, [Fraction(0)] * db, [Fraction(0)] * dc
                add_e(u1, "s", i, j, p)
                add_e(u1, "s", i, k, Fraction(-1))
                add_e(v1, "w", i, k, Fraction(-1))
                add_e(v1, "w", j, k, Fraction(1))
                w1[i * n + j], w1[i * n + k], w1[j * n + k] = Fraction(1), p, -p
                emit(u1, v1, w1)

                u2, v2, w2 = [Fraction(0)] * da, [Fraction(0)] * db, [Fraction(0)] * dc
                add_e(u2, "s", i, k, Fraction(-1))
                add_e(u2, "s", j, k, Fraction(-1))
                add_e(v2, "w", i, j, p)
                add_e(v2, "w", i, k, Fraction(1))
                w2[j * n + i], w2[k * n + i], w2[k * n + j] = Fraction(1), p, -p
                emit(u2, v2, w2)

    # 3. Exact pair residuals S_{ik} * W_{ik} -> w_{ik} (0 <= i < k < n)
    #    Computed directly by evaluating the residual on basis pair (S=E_{ik}+E_{ki}, W=E_{ik}-E_{ki}).
    def eval_terms_on_basis(i0: int, k0: int) -> Vec:
        pa, sa = tt._idx_packed("s", n, i0, k0)
        pb, sb = tt._idx_packed("w", n, i0, k0)
        assert pa is not None and pb is not None
        out = [Fraction(0)] * dc
        # True product S * W for S = E_{ik} + E_{ki}, W = E_{ik} - E_{ki}:
        #   (S*W)_{ii} = -1, (S*W)_{kk} = +1, all other entries 0.
        out[i0 * n + i0] = Fraction(-1)
        out[k0 * n + k0] = Fraction(1)
        for u, v, w in terms:
            pr = (u[pa] * sa) * (v[pb] * sb)
            if pr:
                for r, val in enumerate(w):
                    if val:
                        out[r] -= pr * val
        return out

    pair_terms: List[Term] = []
    for i in range(n):
        for k in range(i + 1, n):
            w_res = eval_terms_on_basis(i, k)
            if any(w_res):
                u = [Fraction(0)] * da
                v = [Fraction(0)] * db
                add_e(u, "s", i, k, Fraction(1))
                add_e(v, "w", i, k, Fraction(1))
                pair_terms.append((u, v, w_res))
    terms.extend(pair_terms)
    return da, db, dc, terms


def main() -> None:
    ap = argparse.ArgumentParser(description="Generate closed-form Z[1/2] sw_n alternating-tower scheme.")
    ap.add_argument("--n", required=True, type=int)
    ap.add_argument("--out", type=Path, required=True)
    args = ap.parse_args()

    da, db, dc, terms = build_sw_tower_scheme(args.n)
    # Verify exact over Q with 3 random trials
    rng = random.Random(20261222)
    mism = 0
    for _ in range(3):
        va = [Fraction(rng.randint(-7, 7)) for _ in range(da)]
        vb = [Fraction(rng.randint(-7, 7)) for _ in range(db)]
        A = [[Fraction(0)] * args.n for _ in range(args.n)]
        B = [[Fraction(0)] * args.n for _ in range(args.n)]
        idx_ = 0
        for i in range(args.n):
            for j in range(i, args.n):
                A[i][j] = A[j][i] = va[idx_]
                B[i][j] = vb[idx_]
                if i != j:
                    B[j][i] = -vb[idx_]
                idx_ += 1
        Ct = [[sum(A[i][m] * B[m][j] for m in range(args.n)) for j in range(args.n)] for i in range(args.n)]
        Cg = [[Fraction(0)] * args.n for _ in range(args.n)]
        for u, v, w in terms:
            pr = sum(u[p] * va[p] for p in range(da)) * sum(v[q] * vb[q] for q in range(db))
            for r, val in enumerate(w):
                if val:
                    Cg[r // args.n][r % args.n] += pr * val
        mism += sum(1 for i in range(args.n) for j in range(args.n) if Ct[i][j] != Cg[i][j])
    if mism != 0:
        raise SystemExit(f"Verification failed: {mism} mismatches for sw{args.n}")
    tt.write_scheme("sw", args.n, da, db, dc, terms, args.out)
    nnz = sum(sum(x != 0 for x in vec) for t in terms for vec in t)
    print(f"wrote {args.out}: op=sw n={args.n} rank={len(terms)} nnz={nnz} rand_mism={mism}")


if __name__ == "__main__":
    main()
