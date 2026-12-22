#!/usr/bin/env python3
"""Exact pure-Z hybrid builder for uw_n (U_n * W_n) and us_n (U_n * S_n).

Theorem (Pure-Z Upper-Triangle Pair Cancellation, valid over every commutative ring):
Let U be upper-triangular (U_{ij} = 0 for i > j) and let B satisfy B_{ji} = eps * B_{ij}
with diagonal B_{ii} completely free (eps = -1 for uw_n, eps = +1 for us_n).

1. Upper triangle (C_{r, c} for 0 <= r <= c < n) in exactly C(n + 2, 3) pure Z_T terms:
   - C(n + 1, 3) pair-cancellation terms (0 <= r <= i < j < n):
       (U_{r, i} - U_{r, j}) * B_{i, j}  ->  C_{r, j} - eps * C_{r, i}
     which emits the exact targets U_{r, i} B_{i, j} -> C_{r, j} and
     eps * U_{r, j} B_{i, j} = U_{r, j} B_{j, i} -> C_{r, i}, leaving only diagonal-product
     residuals -U_{r, j} B_{i, j} in C_{r, j} and -eps * U_{r, i} B_{i, j} in C_{r, i}.
   - C(n + 1, 2) absorbed terms (0 <= r <= k < n):
       U_{r, k} * (B_{k, k} + sum_{i=r}^{k-1} B_{i, k} + eps * sum_{j=k+1}^{n-1} B_{k, j}) -> C_{r, k}
     which simultaneously supplies U_{r, k} B_{k, k} and cancels all residuals from step 1.

2. Lower triangle (C_{r, c} for 0 <= c < r < n):
     C_{r, c} = sum_{m=r}^{n-1} U_{r, m} B_{m, c} = eps * sum_{m=r}^{n-1} U_{r, m} B_{c, m}
   which is identical (up to the global sign -eps) to the lower triangle of uk_n (U_n * K_n).
   Reusing the exact lower-triangle block cover from code/uk_rowsum_hybrid_build.py yields
   pure-Z (denominators=[1]) decompositions:
     uw8/us8: 120 + 76  = 196
     uw9/us9: 165 + 109 = 274 (beats 299 by -25 each)
     uw10/us10: 220 + 147 = 367 (beats 401 by -34 each)
"""

from __future__ import annotations

import argparse
import random
import sys
from pathlib import Path
from typing import Dict, List, Tuple

sys.path.insert(0, str(Path(__file__).resolve().parent))
import sk_rowsum_theorem as srt
import uk_rowsum_hybrid_build as ukh

Term = Tuple[List[int], List[int], List[int]]


def build_uw_us_hybrid(
    op: str,
    n: int,
    p: int,
    q: int,
    ug_path: Path,
) -> Tuple[int, int, int, List[Term], int, int]:
    if op not in ("uw", "us"):
        raise ValueError(f"unsupported op: {op}")
    eps = -1 if op == "uw" else 1

    sc = srt._sym_coords(n)
    sc_idx = {pair: i for i, pair in enumerate(sc)}
    da, db, dc = len(sc), len(sc), n * n

    terms: List[Term] = []

    def emit(u: Dict[Tuple[int, int], int], v: Dict[Tuple[int, int], int], w: Dict[Tuple[int, int], int]) -> None:
        uv, vv, wv = [0] * da, [0] * db, [0] * dc
        for pair, val in u.items():
            uv[sc_idx[pair]] += val
        for pair, val in v.items():
            vv[sc_idx[pair]] += val
        for (r, c), val in w.items():
            wv[r * n + c] += val
        if any(uv) and any(vv) and any(wv):
            terms.append((uv, vv, wv))

    # 1. Exact upper triangle in C(n + 2, 3) pure Z_T terms.
    for r in range(n):
        for i in range(r, n):
            for j in range(i + 1, n):
                emit({(r, i): 1, (r, j): -1}, {(i, j): 1}, {(r, j): 1, (r, i): -eps})
    for r in range(n):
        for k in range(r, n):
            v: Dict[Tuple[int, int], int] = {(k, k): 1}
            for i in range(r, k):
                v[(i, k)] = v.get((i, k), 0) + 1
            for j in range(k + 1, n):
                v[(k, j)] = v.get((k, j), 0) + eps
            emit({(r, k): 1}, v, {(r, k): 1})
    n_upper = len(terms)

    # 2. Reuse the exact lower-triangle block cover from uk_rowsum_hybrid_build.py.
    _, _, _, uk_terms, uk_n_upper = ukh.build_uk_hybrid(n, p, q, ug_path)
    kc = srt._skew_coords(n)
    k_to_s = [sc_idx[pair] for pair in kc]
    for uk_u, uk_v, uk_w in uk_terms[uk_n_upper:]:
        vv = [0] * db
        for ki, val in enumerate(uk_v):
            if val:
                vv[k_to_s[ki]] += val
        # uk_w has sign -1 for C_{r,c} -= U_{r,m} K_{c,m}; here C_{r,c} += eps * U_{r,m} B_{c,m}.
        wv = [-eps * val for val in uk_w]
        terms.append((list(uk_u), vv, wv))
    n_lower = len(terms) - n_upper
    return da, db, dc, terms, n_upper, n_lower


def verify_exact_random(op: str, n: int, terms: List[Term], trials: int = 3, seed: int = 20261222) -> int:
    eps = -1 if op == "uw" else 1
    rng = random.Random(seed)
    sc = srt._sym_coords(n)
    mism = 0
    for _ in range(trials):
        va = [rng.randint(-9, 9) for _ in range(len(sc))]
        vb = [rng.randint(-9, 9) for _ in range(len(sc))]
        A = [[0] * n for _ in range(n)]
        B = [[0] * n for _ in range(n)]
        for x, (i, j) in zip(va, sc):
            A[i][j] = x
        for x, (i, j) in zip(vb, sc):
            B[i][j] = x
            if i != j:
                B[j][i] = eps * x
        Ct = [[sum(A[i][m] * B[m][j] for m in range(n)) for j in range(n)] for i in range(n)]
        Cg = [[0] * n for _ in range(n)]
        for u, v, w in terms:
            pr = sum(a * b for a, b in zip(u, va)) * sum(a * b for a, b in zip(v, vb))
            if pr:
                for idx, val in enumerate(w):
                    if val:
                        Cg[idx // n][idx % n] += pr * val
        mism += sum(1 for i in range(n) for j in range(n) if Ct[i][j] != Cg[i][j])
    return mism


def write_scheme(op: str, n: int, da: int, db: int, dc: int, terms: List[Term], out_path: Path) -> None:
    lines = [
        f"# name={op}{n}_hybrid_r{len(terms)}_z",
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
    ap = argparse.ArgumentParser(description="Build exact pure-Z hybrid schemes for uw_n and us_n.")
    ap.add_argument("--op", required=True, choices=["uw", "us"])
    ap.add_argument("--n", required=True, type=int, choices=[8, 9, 10])
    ap.add_argument("--out", required=True, type=Path)
    args = ap.parse_args()

    cfg = {
        8: (4, 4, Path("runs/20261129T1003Z-structured-formats-n6/results/ug4_r34_rec12_zt.scheme.txt")),
        9: (5, 4, Path("runs/20261129T1003Z-structured-formats-n6/results/ug4_r34_rec12_zt.scheme.txt")),
        10: (5, 5, Path("runs/20261129T1003Z-structured-formats-n6/results/ug5_r63_zt.scheme.txt")),
    }
    p, q, ug_path = cfg[args.n]
    da, db, dc, terms, nu, nl = build_uw_us_hybrid(args.op, args.n, p, q, ug_path)
    mism = verify_exact_random(args.op, args.n, terms)
    if mism != 0:
        raise SystemExit(f"Verification failed: {mism} mismatches for {args.op}{args.n}")
    write_scheme(args.op, args.n, da, db, dc, terms, args.out)
    nnz = sum(sum(x != 0 for x in vec) for t in terms for vec in t)
    print(f"wrote {args.out}: {args.op}{args.n} rank={len(terms)} (upper={nu}, lower={nl}) nnz={nnz} rand_mism={mism}")


if __name__ == "__main__":
    main()
