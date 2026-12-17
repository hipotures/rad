#!/usr/bin/env python3
"""Independent exact validation of the Wave 2 stabilizer transformation.

The engine verifier cannot confirm a transformed scheme that leaves the ternary
ring (it cannot even parse a coefficient of 2), so the transformation itself is
validated here with exact integer arithmetic and no engine involvement:

  1. Parse a verified scheme into integer coefficient vectors.
  2. Evaluate the scheme on random structured matrices (A, B) with exact integers:
         T(A, B) = sum_k a_k(A) b_k(B) W_k
     and compare against the structured product A B restricted to the output
     coordinate set. This proves the parser and the coordinate convention.
  3. Evaluate the transformed scheme T'(A, B) and require T'(A, B) = A B as well.
     Equality with the same product for random inputs proves the pullback
     a'(A) = a(A P), b'(B) = b(P^-1 B) is exact, i.e. the tensor is preserved
     over Z, independently of the coefficient ring used to write the scheme.

Random matrices respect each factor's structure (upper triangular where the mask
length is n(n+1)/2, full where it is n*n). Deterministic seed.
"""

from __future__ import annotations

import argparse
import random
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from wave2_seed_diversify import (  # noqa: E402
    FULL,
    TRI,
    apply_shear,
    coord_set,
    masks_to_vecs,
    parse_scheme,
    mask_layouts,
)


def random_matrix(n: int, layout: str, rng: random.Random, lo: int = -3, hi: int = 3):
    M = [[0] * n for _ in range(n)]
    for i in range(n):
        for j in range(n):
            if layout == TRI and j < i:
                continue
            M[i][j] = rng.randint(lo, hi)
    return M


def from_vec(vec, coords, n):
    M = [[0] * n for _ in range(n)]
    for (i, j), v in zip(coords, vec):
        M[i][j] = v
    return M


def dot(vec, M, coords):
    return sum(v * M[i][j] for v, (i, j) in zip(vec, coords) if v)


def eval_scheme(vecs, A, B, ca, cb, cc):
    """Exact integer evaluation of sum_k a_k(A) b_k(B) W_k into an n x n matrix."""
    n = len(A)
    out = [[0] * n for _ in range(n)]
    for a, b, c in vecs:
        va = dot(a, A, ca)
        if va == 0:
            continue
        vb = dot(b, B, cb)
        if vb == 0:
            continue
        coef = va * vb
        for v, (i, j) in zip(c, cc):
            if v:
                out[i][j] += coef * v
    return out


def mat_product(A, B):
    n = len(A)
    return [[sum(A[i][m] * B[m][j] for m in range(n)) for j in range(n)] for i in range(n)]


def compare_restricted(C1, C2, cc):
    return all(C1[i][j] == C2[i][j] for (i, j) in cc)


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--seed", action="append", required=True, help="op:n:path")
    ap.add_argument("--trials", type=int, default=40)
    args = ap.parse_args()

    rng = random.Random(20261217)
    failures = 0
    for spec in args.seed:
        op, n_s, path_s = spec.split(":", 2)
        n = int(n_s)
        _, terms = parse_scheme(Path(path_s), n)
        lay_a, lay_b, lay_c = mask_layouts(terms, n)
        ca, cb, cc = coord_set(n, lay_a), coord_set(n, lay_b), coord_set(n, lay_c)
        vecs = masks_to_vecs(terms, len(terms[0][0]), len(terms[0][1]), len(terms[0][2]))

        # Step 2: parser / convention check against the structured product.
        ok_orig = 0
        for _ in range(args.trials):
            A = random_matrix(n, lay_a, rng)
            B = random_matrix(n, lay_b, rng)
            got = eval_scheme(vecs, A, B, ca, cb, cc)
            if compare_restricted(got, mat_product(A, B), cc):
                ok_orig += 1
        print(f"{op}{n}: original scheme matches A*B on {ok_orig}/{args.trials} random exact inputs")
        if ok_orig != args.trials:
            failures += 1

        # Step 3: transformed scheme must compute the same product over Z.
        checked = 0
        passed = 0
        for p in range(n):
            for q in range(p + 1, n):
                for s in (1, -1):
                    tv, _ = apply_shear(vecs, n, p, q, s, lay_a, lay_b)
                    good = True
                    for _ in range(6):
                        A = random_matrix(n, lay_a, rng)
                        B = random_matrix(n, lay_b, rng)
                        got = eval_scheme(tv, A, B, ca, cb, cc)
                        if not compare_restricted(got, mat_product(A, B), cc):
                            good = False
                            break
                    checked += 1
                    passed += 1 if good else 0
                    if not good:
                        print(f"  FAIL {op}{n} P=I{s:+d}E_{p}{q}: transformed scheme != A*B")
        print(f"{op}{n}: transformed schemes match A*B on {passed}/{checked} shears")
        if passed != checked:
            failures += 1
    print("RESULT:", "ALL CHECKS PASSED" if failures == 0 else f"{failures} CHECK GROUP(S) FAILED")
    return 1 if failures else 0


if __name__ == "__main__":
    raise SystemExit(main())
