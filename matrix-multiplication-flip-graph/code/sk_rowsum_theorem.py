#!/usr/bin/env python3
"""Closed-form pure-Z row-sum theorem for sk_n (S_n * K_n) and sw_n (S_n * W_n).

Theorem (Pure-Z Row-Sum Triple Decomposition for sk_n, valid over every commutative ring):
For any n >= 3, let S be symmetric (S_{ji} = S_{ij}) and K skew-symmetric (K_{ji} = -K_{ij},
K_{ii} = 0). Fix any derangement pi(i) = (i + 1) mod n. Define:
  r_i(S) = sum_m S_{im},   r_i(K) = sum_{m != i} K_{im},
  W_r(Z) = sum_c Z_{rc},   U_{r, a, b}(Z) = W_r(Z) - Z_{ra} - Z_{rb}.

1. 2*C(n, 3) triple terms (for each 0 <= i < j < k < n, B = -K_{ij} + K_{ik} - K_{jk}):
     (S_{ij} - S_{ik}) * B * (U_{i, j, k} - U_{k, i, j})
     (S_{ij} - S_{jk}) * B * (U_{k, i, j} - U_{j, i, k})
2. C(n, 2) pair terms (for each 0 <= i < j < n):
     S_{ij} * B_pair(i, j) * ((W_i - Z_{ij}) - (W_j - Z_{ji}))
   where B_pair(i, j) cancels the accumulated B triples on S_{ij} minus K_{ij}.
3. n row-sum terms (0 <= i < n):
     r_i(S) * r_i(K) -> Z_{i, pi(i)}
4. n(n - 2) reduced row-sum terms (0 <= i, j < n, j != i, pi(i)):
     (r_i(S) - S_{ij}) * K_{ij} -> Z_{ij} - Z_{i, pi(i)}
5. Zero-multiplication output post-shift (for every term):
     C_{i, pi(i)} += C_{ii}   (i.e. w[(i, pi(i))] += w[(i, i)]).

Total exact rank over Z (denominators = [1], valid over every commutative ring R):
  sk(n) <= 2*C(n, 3) + C(n, 2) + n(n - 1) = n(n - 1)(2n + 5) / 6.
    n=6:  85 (ties sk6_r85_z)
    n=7: 133 (beats 142 by -9)
    n=8: 196 (beats 215 Z[1/3] by -19)
    n=9: 276 (beats 335 Z_T by -59)
    n=10: 375 (beats 482 Z_T by -107)

For sw_n (S_n * W_n where W_n = K_n + diag(W_{ii})), appending the n^2 exact terms
  S_{ij} * W_{jj} -> C_{ij}   (0 <= i, j < n)
yields a pure-Z upper bound:
  sw(n) <= n(n - 1)(2n + 5) / 6 + n^2.
    n=10: 475 (beats 496 Z_T by -21).
"""

from __future__ import annotations

import argparse
import random
from collections import defaultdict
from pathlib import Path
from typing import Dict, List, Tuple

Term = Tuple[List[int], List[int], List[int]]


def _sym_coords(n: int) -> List[Tuple[int, int]]:
    return [(i, j) for i in range(n) for j in range(i, n)]


def _skew_coords(n: int) -> List[Tuple[int, int]]:
    return [(i, j) for i in range(n) for j in range(i + 1, n)]


def _build_sk_dict_terms(n: int) -> List[Tuple[Dict[Tuple[int, int], int], Dict[Tuple[int, int], int], Dict[Tuple[int, int], int]]]:
    terms = []
    pair_B: Dict[Tuple[int, int], Dict[Tuple[int, int], int]] = defaultdict(lambda: defaultdict(int))

    def add_w_row(w: Dict[Tuple[int, int], int], r: int, sgn: int) -> None:
        for col in range(n):
            w[(r, col)] = w.get((r, col), 0) + sgn

    def add_c(w: Dict[Tuple[int, int], int], r: int, col: int, sgn: int) -> None:
        w[(r, col)] = w.get((r, col), 0) + sgn

    for i in range(n):
        for j in range(i + 1, n):
            for k in range(j + 1, n):
                Bn = {(i, j): -1, (i, k): 1, (j, k): -1}

                w1: Dict[Tuple[int, int], int] = {}
                add_w_row(w1, i, 1)
                add_c(w1, i, j, -1)
                add_c(w1, i, k, -1)
                add_w_row(w1, k, -1)
                add_c(w1, k, i, 1)
                add_c(w1, k, j, 1)
                terms.append(({(i, j): 1, (i, k): -1}, dict(Bn), w1))

                w2: Dict[Tuple[int, int], int] = {}
                add_w_row(w2, k, 1)
                add_c(w2, k, i, -1)
                add_c(w2, k, j, -1)
                add_w_row(w2, j, -1)
                add_c(w2, j, i, 1)
                add_c(w2, j, k, 1)
                terms.append(({(i, j): 1, (j, k): -1}, dict(Bn), w2))

                for kp, kc in Bn.items():
                    pair_B[(i, j)][kp] -= kc
                    pair_B[(i, k)][kp] += kc
                    pair_B[(j, k)][kp] -= kc

    for i in range(n):
        for j in range(i + 1, n):
            pair_B[(i, j)][(i, j)] -= 1

    for (i, j), bdict in sorted(pair_B.items()):
        w: Dict[Tuple[int, int], int] = {}
        add_w_row(w, i, 1)
        add_c(w, i, j, -1)
        add_w_row(w, j, -1)
        add_c(w, j, i, 1)
        bclean = {k: v for k, v in bdict.items() if v != 0}
        if bclean:
            terms.append(({(i, j): 1}, bclean, w))

    pi = [(i + 1) % n for i in range(n)]
    for i in range(n):
        u = {(min(i, m), max(i, m)): 1 for m in range(n)}
        v = {(min(i, j), max(i, j)): (1 if i < j else -1) for j in range(n) if j != i}
        terms.append((u, v, {(i, pi[i]): 1}))
    for i in range(n):
        for j in range(n):
            if j == i or j == pi[i]:
                continue
            u = {(min(i, m), max(i, m)): 1 for m in range(n) if m != j}
            v = {(min(i, j), max(i, j)): (1 if i < j else -1)}
            terms.append((u, v, {(i, j): 1, (i, pi[i]): -1}))

    shifted = []
    for u, v, w in terms:
        nw = dict(w)
        for i in range(n):
            d = w.get((i, i), 0)
            if d:
                nw[(i, pi[i])] = nw.get((i, pi[i]), 0) + d
        nw = {k: val for k, val in nw.items() if val != 0}
        shifted.append((u, v, nw))
    return shifted


def _build_uk_dict_terms(n: int) -> List[Tuple[Dict[Tuple[int, int], int], Dict[Tuple[int, int], int], Dict[Tuple[int, int], int]]]:
    """Pure-Z row-sum decomposition for uk_n (U_n * K_n) of exact rank n(n-1)(2n+5)/6."""
    terms = []
    pair_B: Dict[Tuple[int, int], Dict[Tuple[int, int], int]] = defaultdict(lambda: defaultdict(int))

    def add_w_row(w: Dict[Tuple[int, int], int], r: int, sgn: int) -> None:
        for col in range(r, n):
            w[(r, col)] = w.get((r, col), 0) + sgn

    def add_c(w: Dict[Tuple[int, int], int], r: int, col: int, sgn: int) -> None:
        w[(r, col)] = w.get((r, col), 0) + sgn

    for i in range(n):
        for j in range(i + 1, n):
            for k in range(j + 1, n):
                Bn = {(i, j): -1, (i, k): 1, (j, k): -1}
                w: Dict[Tuple[int, int], int] = {}
                add_w_row(w, i, 1)
                add_c(w, i, j, -1)
                add_c(w, i, k, -1)
                terms.append(({(i, j): 1, (i, k): -1}, dict(Bn), w))
                for kp, kc in Bn.items():
                    pair_B[(i, j)][kp] -= kc
                    pair_B[(i, k)][kp] += kc

    for i in range(n):
        for j in range(i + 1, n):
            pair_B[(i, j)][(i, j)] -= 1

    for (i, j), bdict in sorted(pair_B.items()):
        w = {}
        add_w_row(w, i, 1)
        add_c(w, i, j, -1)
        bclean = {k: v for k, v in bdict.items() if v != 0}
        if bclean:
            terms.append(({(i, j): 1}, bclean, w))

    for i in range(n - 1):
        u = {(i, m): 1 for m in range(i, n)}
        v = {(i, j): 1 for j in range(i + 1, n)}
        terms.append((u, v, {(i, i + 1): 1}))
    for i in range(n):
        for j in range(i + 2, n):
            u = {(i, m): 1 for m in range(i, n) if m != j}
            v = {(i, j): 1}
            terms.append((u, v, {(i, j): 1, (i, i + 1): -1}))

    shifted = []
    for u, v, w in terms:
        nw = dict(w)
        for i in range(n - 1):
            d = w.get((i, i), 0)
            if d:
                nw[(i, i + 1)] = nw.get((i, i + 1), 0) + d
        nw = {k: val for k, val in nw.items() if val != 0}
        shifted.append((u, v, nw))

    for r in range(1, n):
        for c in range(r):
            for m in range(r, n):
                shifted.append(({(r, m): 1}, {(c, m): 1}, {(r, c): -1}))
    return shifted


def build_scheme(op: str, n: int) -> Tuple[int, int, int, List[Term]]:
    if op not in ("sk", "sw", "uk"):
        raise ValueError(f"unsupported op: {op}")
    if n < 3:
        raise ValueError(f"n must be >= 3, got {n}")

    sc = _sym_coords(n)
    sc_idx = {p: idx for idx, p in enumerate(sc)}
    kb_coords = _sym_coords(n) if op == "sw" else _skew_coords(n)
    kb_idx = {p: idx for idx, p in enumerate(kb_coords)}
    da, db, dc = len(sc), len(kb_coords), n * n

    if op == "uk":
        dterms = _build_uk_dict_terms(n)
    else:
        dterms = _build_sk_dict_terms(n)
        if op == "sw":
            for i in range(n):
                for j in range(n):
                    sp = (min(i, j), max(i, j))
                    dterms.append(({sp: 1}, {(j, j): 1}, {(i, j): 1}))

    terms: List[Term] = []
    for u, v, w in dterms:
        uv = [0] * da
        vv = [0] * db
        wv = [0] * dc
        for p, val in u.items():
            uv[sc_idx[p]] += val
        for p, val in v.items():
            vv[kb_idx[p]] += val
        for (r, c), val in w.items():
            wv[r * n + c] += val
        if any(uv) and any(vv) and any(wv):
            terms.append((uv, vv, wv))
    return da, db, dc, terms


def verify_exact_random(op: str, n: int, terms: List[Term], trials: int = 3, seed: int = 20261221) -> int:
    rng = random.Random(seed)
    sc = _sym_coords(n)
    kc = _sym_coords(n) if op == "sw" else _skew_coords(n)
    mism = 0
    for _ in range(trials):
        va = [rng.randint(-9, 9) for _ in range(len(sc))]
        vb = [rng.randint(-9, 9) for _ in range(len(kc))]
        A = [[0] * n for _ in range(n)]
        B = [[0] * n for _ in range(n)]
        for x, (i, j) in zip(va, sc):
            A[i][j] = x
            if op != "uk":
                A[j][i] = x
        for x, (i, j) in zip(vb, kc):
            B[i][j] = x
            if i != j:
                B[j][i] = -x
        Ct = [[sum(A[i][m] * B[m][j] for m in range(n)) for j in range(n)] for i in range(n)]
        Cg = [[0] * n for _ in range(n)]
        for u, v, w in terms:
            pr = sum(a * b for a, b in zip(u, va)) * sum(a * b for a, b in zip(v, vb))
            for r, val in enumerate(w):
                if val:
                    Cg[r // n][r % n] += pr * val
        mism += sum(1 for i in range(n) for j in range(n) if Ct[i][j] != Cg[i][j])
    return mism


def write_scheme(op: str, n: int, da: int, db: int, dc: int, terms: List[Term], out_path: Path) -> None:
    lines = [
        f"# name={op}{n}_rowsum_r{len(terms)}_z",
        "# field=Q",
        f"# format={op}{n}",
        f"shape={da}x{db}x{dc} rank={len(terms)}",
    ]
    fv = lambda vec: ",".join(str(x) for x in vec)
    for i, (u, v, w) in enumerate(terms):
        lines.append(f"{i}: {fv(u)}|{fv(v)}|{fv(w)}")
    out_path.parent.mkdir(parents=True, exist_ok=True)
    out_path.write_text("\n".join(lines) + "\n", encoding="utf-8")


def main() -> None:
    ap = argparse.ArgumentParser(description="Generate pure-Z row-sum decompositions for sk_n and sw_n.")
    ap.add_argument("--op", required=True, choices=["sk", "sw", "uk"])
    ap.add_argument("--n", required=True, type=int)
    ap.add_argument("--out", type=Path, required=True)
    args = ap.parse_args()

    da, db, dc, terms = build_scheme(args.op, args.n)
    mism = verify_exact_random(args.op, args.n, terms)
    if mism != 0:
        raise SystemExit(f"Verification failed: {mism} mismatches for {args.op}{args.n}")
    write_scheme(args.op, args.n, da, db, dc, terms, args.out)
    nnz = sum(sum(x != 0 for x in vec) for t in terms for vec in t)
    print(f"wrote {args.out}: op={args.op} n={args.n} rank={len(terms)} nnz={nnz} rand_mism={mism}")


if __name__ == "__main__":
    main()
