#!/usr/bin/env python3
"""Closed-form Z[1/2] alternating-tower decompositions for ss, ww, kk, wt, kt.

Theorem (Generalized Alternating Tower, denominators in {1, 2}):
For any n >= 3 and matrix classes (A, B) with A_{ji} = s_a A_{ij}, B_{ji} = s_b B_{ij}
where s_a = s_b in {+1, -1}:

1. Alternating 1D tower (exact middle-index telescoping):
   For each k in 0..n-1 and j in 0..n-1:
     u = A_{j,k} + 2 * sum_{t < j} A_{t,k}
     v = B_{k,j} + 2 * sum_{s > j} (-1)^{s-j} B_{k,s}
   emits to upper-triangle C_{t,k} (j < k), diagonal C_{k,k} (j = k), or C_{k,s} (j > k)
   with coefficients in {+-1/2, +-1}.
   For full products (ss, ww, kk), add the exact transpose lower tower (skipping j = k and
   dropping diagonal C_{k,k}). For symmetric-output squares (wt, kt), keep only the upper tower.

2. Triple collapse (2*C(n,3) for full products, C(n,3) for wt/kt):
   For each 0 <= i < j < k < n, let p = (-1)^{k-j-1}.
   - Symmetric (s_a = s_b = +1):
       (p A_{ij} + A_{ik})(-B_{ik} + B_{jk}) -> C_{ij} + p C_{ik} - p C_{jk}
     zero extra terms! Gives ss(n) <= 2n^2 - n + 2*C(n,3) = (n^3 + 3n^2 - n) / 3.
   - Skew / skew-off-diag (s_a = s_b = -1):
       (p A_{ij} - A_{ik})(B_{ik} + B_{jk}) -> C_{ij} + p C_{ik} - p C_{jk}
     leaves residual +2 A_{ik} B_{ik} on the same output vector (only for pairs (i,k) with
     k - i >= 2, i.e., C(n-1, 2) terms).
   Total exact upper bounds over Z[1/2]:
     ss(n) <= 2n^2 - n + 2*C(n,3)
     ww(n) <= 2n^2 - n + 2*C(n,3) + C(n-1,2)
     kk(n) <= 2n^2 - n - 4 + 2*C(n,3) + C(n-1,2)    (n >= 4: 2 vanished + 2 exact (v,w)/(u,w) corner merges)
     wt(n) <= n^2 + C(n,3) + C(n-1,2)
     kt(n) <= n^2 - 2 + C(n,3) + C(n-1,2)

Sign-parity note: for mixed-symmetry products (sw, sk) where s_a * s_b = -1, the triple sign
product flips to -1 so the same single-term rank-1 triple collapse does not directly apply.
"""

from __future__ import annotations

import argparse
import random
from fractions import Fraction
from pathlib import Path
from typing import Dict, List, Optional, Tuple

Vec = List[Fraction]
Term = Tuple[Vec, Vec, Vec]


def _dim(kind: str, n: int) -> int:
    return n * (n - 1) // 2 if kind == "k" else n * (n + 1) // 2


def _idx_packed(kind: str, n: int, i: int, j: int) -> Tuple[Optional[int], Fraction]:
    if kind == "s":
        if i > j:
            i, j = j, i
        return sum(n - r for r in range(i)) + (j - i), Fraction(1)
    if kind == "w":
        s = Fraction(1) if i <= j else Fraction(-1)
        if i > j:
            i, j = j, i
        return sum(n - r for r in range(i)) + (j - i), s
    if kind == "k":
        if i == j:
            return None, Fraction(0)
        s = Fraction(1) if i < j else Fraction(-1)
        if i > j:
            i, j = j, i
        return sum(n - 1 - r for r in range(i)) + (j - i - 1), s
    raise ValueError(f"unsupported kind: {kind}")


def _idx_sym(n: int, i: int, j: int) -> int:
    if i > j:
        i, j = j, i
    return sum(n - r for r in range(i)) + (j - i)


def _add_e(vec: Vec, kind: str, n: int, i: int, j: int, val: Fraction) -> None:
    p, s = _idx_packed(kind, n, i, j)
    if p is not None and val != 0:
        vec[p] += s * val


def build_tower_scheme(op: str, n: int) -> Tuple[int, int, int, List[Term]]:
    if op not in ("ss", "ww", "kk", "wt", "kt"):
        raise ValueError(f"unsupported op: {op} (expected one of ss, ww, kk, wt, kt)")
    if n < 3:
        raise ValueError(f"n must be >= 3, got {n}")

    sym_out = op in ("wt", "kt")
    ka = op[0]
    kb = op[0] if sym_out else op[1]
    da, db = _dim(ka, n), _dim(kb, n)
    dc = n * (n + 1) // 2 if sym_out else n * n

    terms: List[Term] = []

    def emit(u: Vec, v: Vec, w: Vec) -> None:
        if any(u) and any(v) and any(w):
            terms.append((u, v, w))

    pair_w: Dict[Tuple[int, int], Vec] = {}

    def add_pair(i: int, k: int, wd: Dict[int, Fraction]) -> None:
        d = pair_w.setdefault((i, k), [Fraction(0)] * dc)
        for r, val in wd.items():
            d[r] += val

    if not sym_out:
        sa = 1 if ka == "s" else -1
        for is_lower in (False, True):
            for k in range(n):
                for j in range(n):
                    if is_lower and j == k:
                        continue
                    u = [Fraction(0)] * da
                    v = [Fraction(0)] * db
                    w = [Fraction(0)] * dc
                    if not is_lower:
                        _add_e(u, ka, n, j, k, Fraction(1))
                        for t in range(j):
                            _add_e(u, ka, n, t, k, Fraction(2))
                        _add_e(v, kb, n, k, j, Fraction(1))
                        for s in range(j + 1, n):
                            sgn = Fraction(1) if (s - j) % 2 == 0 else Fraction(-1)
                            _add_e(v, kb, n, k, s, 2 * sgn)
                        if j < k:
                            for t in range(j, k + 1):
                                sgn = Fraction(1) if (k - t) % 2 == 0 else Fraction(-1)
                                coeff = Fraction(1, 2) if t == j else Fraction(1)
                                w[t * n + k] += coeff * sgn
                        elif j == k:
                            w[k * n + k] += Fraction(1)
                        else:
                            for s in range(k, j + 1):
                                coeff = Fraction(1, 2) if s == j else Fraction(1)
                                w[k * n + s] += coeff
                    else:
                        _add_e(v, kb, n, k, j, Fraction(1))
                        for t in range(j):
                            _add_e(v, kb, n, k, t, Fraction(2))
                        _add_e(u, ka, n, j, k, Fraction(1))
                        for s in range(j + 1, n):
                            sgn = Fraction(1) if (s - j) % 2 == 0 else Fraction(-1)
                            _add_e(u, ka, n, s, k, 2 * sgn)
                        if j < k:
                            for t in range(j, k):
                                sgn = Fraction(1) if (k - t) % 2 == 0 else Fraction(-1)
                                coeff = Fraction(1, 2) if t == j else Fraction(1)
                                w[k * n + t] += coeff * sgn
                        else:
                            for s in range(k + 1, j + 1):
                                coeff = Fraction(1, 2) if s == j else Fraction(1)
                                w[s * n + k] += coeff
                    emit(u, v, w)

        for i in range(n):
            for j in range(i + 1, n):
                for k in range(j + 1, n):
                    p = Fraction(1) if (k - j - 1) % 2 == 0 else Fraction(-1)
                    if sa == 1:
                        u1, v1, w1 = [Fraction(0)] * da, [Fraction(0)] * db, [Fraction(0)] * dc
                        _add_e(u1, ka, n, i, j, p)
                        _add_e(u1, ka, n, i, k, Fraction(1))
                        _add_e(v1, kb, n, i, k, Fraction(-1))
                        _add_e(v1, kb, n, j, k, Fraction(1))
                        w1[i * n + j], w1[i * n + k], w1[j * n + k] = Fraction(1), p, -p
                        emit(u1, v1, w1)

                        u2, v2, w2 = [Fraction(0)] * da, [Fraction(0)] * db, [Fraction(0)] * dc
                        _add_e(u2, ka, n, i, k, Fraction(-1))
                        _add_e(u2, ka, n, j, k, Fraction(1))
                        _add_e(v2, kb, n, i, j, p)
                        _add_e(v2, kb, n, i, k, Fraction(1))
                        w2[j * n + i], w2[k * n + i], w2[k * n + j] = Fraction(1), p, -p
                        emit(u2, v2, w2)
                    else:
                        u1, v1, w1 = [Fraction(0)] * da, [Fraction(0)] * db, [Fraction(0)] * dc
                        _add_e(u1, ka, n, i, j, p)
                        _add_e(u1, ka, n, i, k, Fraction(-1))
                        _add_e(v1, kb, n, i, k, Fraction(1))
                        _add_e(v1, kb, n, j, k, Fraction(1))
                        w1[i * n + j], w1[i * n + k], w1[j * n + k] = Fraction(1), p, -p
                        emit(u1, v1, w1)
                        add_pair(i, k, {i * n + j: Fraction(2), i * n + k: 2 * p, j * n + k: -2 * p})

                        u2, v2, w2 = [Fraction(0)] * da, [Fraction(0)] * db, [Fraction(0)] * dc
                        _add_e(u2, ka, n, i, k, Fraction(1))
                        _add_e(u2, ka, n, j, k, Fraction(1))
                        _add_e(v2, kb, n, i, j, p)
                        _add_e(v2, kb, n, i, k, Fraction(-1))
                        w2[j * n + i], w2[k * n + i], w2[k * n + j] = Fraction(1), p, -p
                        emit(u2, v2, w2)
                        add_pair(i, k, {j * n + i: Fraction(2), k * n + i: 2 * p, k * n + j: -2 * p})
    else:
        for k in range(n):
            for j in range(n):
                u, v, w = [Fraction(0)] * da, [Fraction(0)] * db, [Fraction(0)] * dc
                _add_e(u, ka, n, j, k, Fraction(1))
                for t in range(j):
                    _add_e(u, ka, n, t, k, Fraction(2))
                _add_e(v, kb, n, j, k, Fraction(1))
                for s in range(j + 1, n):
                    sgn = Fraction(1) if (s - j) % 2 == 0 else Fraction(-1)
                    _add_e(v, kb, n, s, k, 2 * sgn)
                if j < k:
                    for t in range(j, k + 1):
                        sgn = Fraction(1) if (k - t) % 2 == 0 else Fraction(-1)
                        coeff = Fraction(1, 2) if t == j else Fraction(1)
                        w[_idx_sym(n, t, k)] += coeff * sgn
                elif j == k:
                    w[_idx_sym(n, k, k)] += Fraction(1)
                else:
                    for s in range(k, j + 1):
                        coeff = Fraction(1, 2) if s == j else Fraction(1)
                        w[_idx_sym(n, k, s)] += coeff
                emit(u, v, w)

        for i in range(n):
            for j in range(i + 1, n):
                for k in range(j + 1, n):
                    p = Fraction(1) if (k - j - 1) % 2 == 0 else Fraction(-1)
                    u, v, w = [Fraction(0)] * da, [Fraction(0)] * db, [Fraction(0)] * dc
                    _add_e(u, ka, n, i, j, p)
                    _add_e(u, ka, n, i, k, Fraction(-1))
                    _add_e(v, kb, n, i, k, Fraction(-1))
                    _add_e(v, kb, n, j, k, Fraction(-1))
                    w[_idx_sym(n, i, j)] = Fraction(1)
                    w[_idx_sym(n, i, k)] = p
                    w[_idx_sym(n, j, k)] = -p
                    emit(u, v, w)
                    add_pair(
                        i,
                        k,
                        {
                            _idx_sym(n, i, j): Fraction(-2),
                            _idx_sym(n, i, k): -2 * p,
                            _idx_sym(n, j, k): 2 * p,
                        },
                    )

    for (i, k), w in sorted(pair_w.items()):
        u, v = [Fraction(0)] * da, [Fraction(0)] * db
        _add_e(u, ka, n, i, k, Fraction(1))
        _add_e(v, kb, n, i, k, Fraction(1))
        emit(u, v, w)

    if op == "kk":
        terms = reduce_proportional_pairs(terms)

    return da, db, dc, terms


def _prop_ratio(a: Vec, b: Vec) -> Optional[Fraction]:
    ratio: Optional[Fraction] = None
    for x, y in zip(a, b):
        if y == 0:
            if x != 0:
                return None
        else:
            r = x / y
            if r == 0:
                return None
            if ratio is None:
                ratio = r
            elif r != ratio:
                return None
    return ratio


def reduce_proportional_pairs(terms: List[Term]) -> List[Term]:
    """Merge any pair of terms that are proportional on two of the three modes (u, v, w)."""
    work = [(list(u), list(v), list(w)) for u, v, w in terms]
    changed = True
    while changed:
        changed = False
        for i in range(len(work)):
            ui, vi, wi = work[i]
            if not any(ui) or not any(vi) or not any(wi):
                continue
            for j in range(i + 1, len(work)):
                uj, vj, wj = work[j]
                if not any(uj) or not any(vj) or not any(wj):
                    continue
                cu = _prop_ratio(ui, uj)
                cv = _prop_ratio(vi, vj)
                cw = _prop_ratio(wi, wj)
                if cu is not None and cv is not None:
                    k = cu * cv
                    work[j][2][:] = [wj[t] + k * wi[t] for t in range(len(wi))]
                    work[i][0][:] = [Fraction(0)] * len(ui)
                    changed = True
                    break
                if cu is not None and cw is not None:
                    k = cu * cw
                    work[j][1][:] = [vj[t] + k * vi[t] for t in range(len(vi))]
                    work[i][0][:] = [Fraction(0)] * len(ui)
                    changed = True
                    break
                if cv is not None and cw is not None:
                    k = cv * cw
                    work[j][0][:] = [uj[t] + k * ui[t] for t in range(len(ui))]
                    work[i][0][:] = [Fraction(0)] * len(ui)
                    changed = True
                    break
            if changed:
                break
    return [t for t in work if any(t[0]) and any(t[1]) and any(t[2])]


def verify_exact_random(op: str, n: int, terms: List[Term], trials: int = 3, seed: int = 20261221) -> int:
    rng = random.Random(seed)
    sym_out = op in ("wt", "kt")
    ka = op[0]
    kb = op[0] if sym_out else op[1]
    da, db = _dim(ka, n), _dim(kb, n)
    mism = 0

    def unpack_rand(kind: str) -> Tuple[List[List[Fraction]], Vec]:
        d = _dim(kind, n)
        vec = [Fraction(rng.randint(-7, 7)) for _ in range(d)]
        M = [[Fraction(0)] * n for _ in range(n)]
        idx_ = 0
        if kind == "s":
            for i in range(n):
                for j in range(i, n):
                    M[i][j] = M[j][i] = vec[idx_]
                    idx_ += 1
        elif kind == "w":
            for i in range(n):
                for j in range(i, n):
                    M[i][j] = vec[idx_]
                    if i != j:
                        M[j][i] = -vec[idx_]
                    idx_ += 1
        elif kind == "k":
            for i in range(n):
                for j in range(i + 1, n):
                    M[i][j] = vec[idx_]
                    M[j][i] = -vec[idx_]
                    idx_ += 1
        return M, vec

    for _ in range(trials):
        A, va = unpack_rand(ka)
        if sym_out:
            B, vb = [[A[j][i] for j in range(n)] for i in range(n)], va
        else:
            B, vb = unpack_rand(kb)
        Ct = [[sum(A[i][m] * B[m][j] for m in range(n)) for j in range(n)] for i in range(n)]
        Cg = [[Fraction(0)] * n for _ in range(n)]
        for u, v, w in terms:
            pr = sum(u[p] * va[p] for p in range(da)) * sum(v[q] * vb[q] for q in range(db))
            if sym_out:
                for i in range(n):
                    for j in range(i, n):
                        val = w[_idx_sym(n, i, j)]
                        if val:
                            Cg[i][j] = Cg[j][i] = Cg[i][j] + pr * val
            else:
                for r, val in enumerate(w):
                    if val:
                        Cg[r // n][r % n] += pr * val
        if sym_out:
            mism += sum(1 for i in range(n) for j in range(i, n) if Ct[i][j] != Cg[i][j])
        else:
            mism += sum(1 for i in range(n) for j in range(n) if Ct[i][j] != Cg[i][j])
    return mism


def write_scheme(op: str, n: int, da: int, db: int, dc: int, terms: List[Term], out_path: Path) -> None:
    lines = [
        f"# name={op}{n}_tower_r{len(terms)}_q",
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
    ap = argparse.ArgumentParser(description="Generate closed-form Z[1/2] alternating-tower decompositions.")
    ap.add_argument("--op", required=True, choices=["ss", "ww", "kk", "wt", "kt"])
    ap.add_argument("--n", required=True, type=int)
    ap.add_argument("--out", type=Path, required=True)
    args = ap.parse_args()

    da, db, dc, terms = build_tower_scheme(args.op, args.n)
    mism = verify_exact_random(args.op, args.n, terms)
    if mism != 0:
        raise SystemExit(f"Verification failed: {mism} mismatches for {args.op}{args.n}")
    write_scheme(args.op, args.n, da, db, dc, terms, args.out)
    nnz = sum(sum(x != 0 for x in v) for t in terms for v in t)
    print(f"wrote {args.out}: op={args.op} n={args.n} rank={len(terms)} nnz={nnz} rand_mism={mism}")


if __name__ == "__main__":
    main()
