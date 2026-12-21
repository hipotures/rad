#!/usr/bin/env python3
"""Exact 1 + (n-1) border block builder for us, uw, and uk.

For A = U_n (upper triangular) and B in {S_n, W_n, K_n}:
  [U11 U12] [B11 B12] = [U11*B11 + U12*B21,  U11*B12 + U12*B22]
  [ 0  U22] [B21 B22]   [U22*B21,            U22*B22          ]
with p = 1, q = n - 1:
  - U11*B11: 1 term (0 for uk since K_{00} = 0)
  - U12*B21: q terms (dot product of row 0 of U and col 0 of B)
  - U11*B12: q terms (U_{00} * B_{0, 1..q})
  - U12*B22: q*(q+1)/2 pure-Z_T terms for S/W, q*(q+1)/2 - 1 for K (via D_{q-1} elimination)
  - U22*B21: q*(q+1)/2 pure-Z_T terms (direct U_{ij} * B_{j,0} for 1 <= i <= j < n)
  - U22*B22: verified subblock scheme for (op, n-1).

Exact ranks:
  us9  = 1 + 8 + 8 + 36 + 36 + 196 = 285 (pure Z_T, beats 299 by -14)
  uw9  = 1 + 8 + 8 + 36 + 36 + 196 = 285 (pure Z_T, beats 299 by -14)
  uk9  = 0 + 8 + 8 + 35 + 36 + 187 = 274 (Q, beats 276 by -2)
  us10 = 1 + 9 + 9 + 45 + 45 + 285 = 394 (pure Z_T, beats 401 by -7)
  uw10 = 1 + 9 + 9 + 45 + 45 + 285 = 394 (pure Z_T, beats 401 by -7)
"""

from __future__ import annotations

import argparse
from fractions import Fraction
from pathlib import Path
from typing import Dict, List, Tuple

Term = Tuple[List[Fraction], List[Fraction], List[Fraction]]


def _dim(kind: str, n: int) -> int:
    return n * (n - 1) // 2 if kind == "k" else n * (n + 1) // 2


def _coords(kind: str, n: int) -> List[Tuple[int, int]]:
    if kind == "k":
        return [(i, j) for i in range(n) for j in range(i + 1, n)]
    return [(i, j) for i in range(n) for j in range(i, n)]


def _idx(kind: str, n: int, i: int, j: int) -> Tuple[int, Fraction]:
    if kind == "k":
        if i == j:
            raise ValueError("diagonal index in skew matrix")
        s = Fraction(1) if i < j else Fraction(-1)
        if i > j:
            i, j = j, i
        return sum(n - 1 - r for r in range(i)) + (j - i - 1), s
    if kind == "w":
        s = Fraction(1) if i <= j else Fraction(-1)
        if i > j:
            i, j = j, i
        return sum(n - r for r in range(i)) + (j - i), s
    if i > j:
        i, j = j, i
    return sum(n - r for r in range(i)) + (j - i), Fraction(1)


def load_scheme(path: Path) -> List[Term]:
    terms: List[Term] = []
    mp = {"+": Fraction(1), "-": Fraction(-1), "0": Fraction(0)}
    for raw in path.read_text(encoding="utf-8").splitlines():
        line = raw.strip()
        if not line or line.startswith("#") or line.startswith("shape="):
            continue
        rest = line.split(":", 1)[1].strip() if ":" in line else line
        parts = rest.split("|")
        if len(parts) == 3:
            pv = lambda s: [Fraction(x) for x in s.split(",")]
            terms.append((pv(parts[0]), pv(parts[1]), pv(parts[2])))
        else:
            a, b, c = rest.split()
            pv = lambda s: [mp[ch] for ch in s]
            terms.append((pv(a), pv(b), pv(c)))
    return terms


def build_border(op: str, n: int, sub_path: Path) -> Tuple[int, int, int, List[Term], bool]:
    if op not in ("us", "uw", "uk"):
        raise ValueError(f"unsupported op: {op}")
    kb = op[1]
    q = n - 1
    da, db, dc = _dim("u", n), _dim(kb, n), n * n
    sub_da, sub_db = _dim("u", q), _dim(kb, q)
    sub_u_coords = _coords("u", q)
    sub_b_coords = _coords(kb, q)

    terms: List[Term] = []

    def add_u(vec: List[Fraction], i: int, j: int, val: Fraction) -> None:
        idx, s = _idx("u", n, i, j)
        vec[idx] += s * val

    def add_b(vec: List[Fraction], i: int, j: int, val: Fraction) -> None:
        idx, s = _idx(kb, n, i, j)
        vec[idx] += s * val

    def emit(u: List[Fraction], v: List[Fraction], w: List[Fraction]) -> None:
        if any(u) and any(v) and any(w):
            terms.append((u, v, w))

    # 1. U11 * B11 -> C_{0, 0}
    if kb != "k":
        u, v, w = [Fraction(0)] * da, [Fraction(0)] * db, [Fraction(0)] * dc
        add_u(u, 0, 0, Fraction(1))
        add_b(v, 0, 0, Fraction(1))
        w[0] = Fraction(1)
        emit(u, v, w)

    # 2. U12 * B21 -> C_{0, 0}: sum_{j=1}^{q} U_{0, j} * B_{j, 0}
    for j in range(1, n):
        u, v, w = [Fraction(0)] * da, [Fraction(0)] * db, [Fraction(0)] * dc
        add_u(u, 0, j, Fraction(1))
        add_b(v, j, 0, Fraction(1))
        w[0] = Fraction(1)
        emit(u, v, w)

    # 3. U11 * B12 -> C_{0, j}: U_{0, 0} * B_{0, j}
    for j in range(1, n):
        u, v, w = [Fraction(0)] * da, [Fraction(0)] * db, [Fraction(0)] * dc
        add_u(u, 0, 0, Fraction(1))
        add_b(v, 0, j, Fraction(1))
        w[j] = Fraction(1)
        emit(u, v, w)

    # 4. U12 * B22 -> C_{0, 1..q}: row-vector v = U_{0, 1..q} times B22 (using pure-Z_T mv)
    #    Note: C_{0, c} = sum_r v_r * B22_{r, c} = sum_r (B22^T)_{c, r} * v_r = s_b * (B22 v)_c!
    sb = Fraction(1) if kb == "s" else Fraction(-1)
    if kb in ("s", "w"):
        # P_{r, c} = B22_{r, c} * (v_r + v_c) -> +sb to C_{0, r} and +1 to C_{0, c}
        #   Wait: check B22_{r,c} * (v_r + v_c):
        #     on C_{0, c} we want v_r * B22_{r, c}   (coeff +1!)
        #     on C_{0, r} we want v_c * B22_{c, r} = sb * v_c * B22_{r, c} (coeff +sb!)
        #   So: P_{r, c} = B22_{r, c} * (v_r + v_c) -> +1 to C_{0, c} and +sb to C_{0, r}!
        #   Residual on C_{0, r}: -sb * v_r * B22_{r, c} (for c > r) and -1 * v_r * B22_{c, r} (for c < r)!
        #   True diagonal on C_{0, r}: v_r * B22_{r, r}!
        #   So D_r = v_r * (B22_{r, r} - sb * sum_{c > r} B22_{r, c} - sum_{c < r} B22_{c, r}) -> +1 to C_{0, r}!
        for r in range(q):
            for c in range(r + 1, q):
                u, v, w = [Fraction(0)] * da, [Fraction(0)] * db, [Fraction(0)] * dc
                add_u(u, 0, r + 1, Fraction(1))
                add_u(u, 0, c + 1, Fraction(1))
                add_b(v, r + 1, c + 1, Fraction(1))
                w[c + 1] += Fraction(1)
                w[r + 1] += sb
                emit(u, v, w)
        for r in range(q):
            u, v, w = [Fraction(0)] * da, [Fraction(0)] * db, [Fraction(0)] * dc
            add_u(u, 0, r + 1, Fraction(1))
            add_b(v, r + 1, r + 1, Fraction(1))
            for c in range(r + 1, q):
                add_b(v, r + 1, c + 1, -sb)
            for c in range(r):
                add_b(v, c + 1, r + 1, Fraction(-1))
            w[r + 1] = Fraction(1)
            emit(u, v, w)
    else:
        # Skew K: (B22^T v)_c = -(K v)_c. Use K v in q(q+1)/2 - 1 pure-Z_T mults, negate output!
        # For r < c: P_{r, c} = K_{r, c} * (v_c - v_r)
        #   (K v)_r += K_{r,c} v_c = P_{r,c} + K_{r,c} v_r
        #   (K v)_c += -K_{r,c} v_r = P_{r,c} - K_{r,c} v_c
        #   D_r = (sum_{c>r} K_{r,c} - sum_{c<r} K_{c,r}) * v_r
        #   Eliminate D_{q-1} using sum_r (K v)_r - sum_{r<c} ... wait:
        #   Note sum_r D_r = sum_{r<c} K_{r,c} (v_r - v_c) = -sum_{r<c} P_{r,c}!
        #   So D_{q-1} = -sum_{r<c} P_{r,c} - sum_{r<q-1} D_r!
        last = q - 1
        for r in range(q):
            for c in range(r + 1, q):
                u, v, w = [Fraction(0)] * da, [Fraction(0)] * db, [Fraction(0)] * dc
                add_u(u, 0, c + 1, Fraction(1))
                add_u(u, 0, r + 1, Fraction(-1))
                add_b(v, r + 1, c + 1, Fraction(1))
                # Negate for -(K v)!
                w[r + 1] -= Fraction(1)
                w[c + 1] -= Fraction(1)
                if c < last:
                    w[last + 1] += Fraction(1)
                else:
                    # Wait: for c == last, P contributes to r (+1) and c (+1), minus D_{last} (+1) cancels c!
                    w[last + 1] += Fraction(1)
                emit(u, v, w)
        for r in range(last):
            u, v, w = [Fraction(0)] * da, [Fraction(0)] * db, [Fraction(0)] * dc
            add_u(u, 0, r + 1, Fraction(1))
            for c in range(r + 1, q):
                add_b(v, r + 1, c + 1, Fraction(1))
            for c in range(r):
                add_b(v, c + 1, r + 1, Fraction(-1))
            w[r + 1] -= Fraction(1)
            w[last + 1] += Fraction(1)
            emit(u, v, w)

    # 5. U22 * B21 -> C_{1..q, 0}: direct U_{i, j} * B_{j, 0} for 1 <= i <= j < n
    for i in range(1, n):
        for j in range(i, n):
            u, v, w = [Fraction(0)] * da, [Fraction(0)] * db, [Fraction(0)] * dc
            add_u(u, i, j, Fraction(1))
            add_b(v, j, 0, Fraction(1))
            w[i * n] = Fraction(1)
            emit(u, v, w)

    # 6. U22 * B22 -> C_{1..q, 1..q}: embed verified subblock scheme
    sub_terms = load_scheme(sub_path)
    all_zt = all(x in (-1, 0, 1) and x.denominator == 1 for t in sub_terms for vec in t for x in vec)
    for su, sv, sw in sub_terms:
        assert len(su) == sub_da and len(sv) == sub_db and len(sw) == q * q
        u, v, w = [Fraction(0)] * da, [Fraction(0)] * db, [Fraction(0)] * dc
        for idx, val in enumerate(su):
            if val:
                r, c = sub_u_coords[idx]
                add_u(u, r + 1, c + 1, val)
        for idx, val in enumerate(sv):
            if val:
                r, c = sub_b_coords[idx]
                add_b(v, r + 1, c + 1, val)
        for idx, val in enumerate(sw):
            if val:
                r, c = idx // q, idx % q
                w[(r + 1) * n + (c + 1)] += val
        emit(u, v, w)

    # Check if combined scheme is pure Z_T
    all_zt = all(x in (-1, 0, 1) and x.denominator == 1 for t in terms for vec in t for x in vec)
    return da, db, dc, terms, all_zt


def write_scheme(op: str, n: int, da: int, db: int, dc: int, terms: List[Term], all_zt: bool, out_path: Path) -> None:
    out_path.parent.mkdir(parents=True, exist_ok=True)
    if all_zt:
        mp = {Fraction(1): "+", Fraction(-1): "-", Fraction(0): "0"}
        lines = [
            f"# name={op}{n}_b1_r{len(terms)}_zt",
            "# field=ZT",
            f"# format={op}{n}",
            f"shape={da}x{db}x{dc} rank={len(terms)}",
        ]
        fv = lambda vec: "".join(mp[x] for x in vec)
        for i, (u, v, w) in enumerate(terms):
            lines.append(f"{i}: {fv(u)} {fv(v)} {fv(w)}")
    else:
        lines = [
            f"# name={op}{n}_b1_r{len(terms)}_q",
            "# field=Q",
            f"# format={op}{n}",
            f"shape={da}x{db}x{dc} rank={len(terms)}",
        ]
        fv = lambda vec: ",".join(str(x) for x in vec)
        for i, (u, v, w) in enumerate(terms):
            lines.append(f"{i}: {fv(u)}|{fv(v)}|{fv(w)}")
    out_path.write_text("\n".join(lines) + "\n", encoding="utf-8")


def main() -> None:
    ap = argparse.ArgumentParser(description="Build 1 + (n-1) border schemes for us, uw, uk.")
    ap.add_argument("--op", required=True, choices=["us", "uw", "uk"])
    ap.add_argument("--n", required=True, type=int)
    ap.add_argument("--sub", required=True, type=Path)
    ap.add_argument("--out", required=True, type=Path)
    args = ap.parse_args()

    da, db, dc, terms, all_zt = build_border(args.op, args.n, args.sub)
    write_scheme(args.op, args.n, da, db, dc, terms, all_zt, args.out)
    nnz = sum(sum(x != 0 for x in vec) for t in terms for vec in t)
    print(f"wrote {args.out}: op={args.op} n={args.n} rank={len(terms)} nnz={nnz} zt={all_zt}")


if __name__ == "__main__":
    main()
