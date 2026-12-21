#!/usr/bin/env python3
"""Exact pure-Z_T ({-1, 0, +1}) constructive decompositions using:

1. Symmetric / Skew matrix-vector identity in n(n+1)/2 pure-Z_T multiplications:
   For A in {S_n, W_n, K_n} (A_{ji} = s A_{ij}, s in {+1, -1}; K_{ii} = 0) and v in R^n:
     - D_i  = (A_{ii} - sum_{j>i} A_{ij} - s sum_{j<i} A_{ji}) * v_i     (n terms, coeff in {-1,0,+1})
     - P_ij = A_{ij} * (v_i + v_j)   for 0 <= i < j < n                  (C(n,2) terms)
     - (A v)_i = D_i + sum_{j>i} P_{ij} + s * sum_{j<i} P_{ji}
   Total: n(n+1)/2 mults per column in pure Z_T!
   Wait: for K_n (K_{ii} = 0), P_{ij} has coeff +1 in C_i and -1 in C_j; D_i has coeff +1 in C_i:
     D_i = (-sum_{j>i} K_{ij} + sum_{j<i} K_{ji}) * v_i
     Check: D_i + sum_{j>i} K_{ij}(v_i+v_j) - sum_{j<i} K_{ji}(v_i+v_j)
            = sum_{j>i} K_{ij} v_j - sum_{j<i} K_{ji} v_j = (K v)_i!
   For W_n, K_n, S_n: ALL coefficients are strictly in {-1, 0, +1}!

   This immediately gives:
     kg(n) <= n * n(n+1)/2  in pure Z_T:
       kg9  <= 405 (beats 473 by -68!)
       kg10 <= 550 (beats 722 by -172!)

2. Exact 2-way (a + b = n) pure-Z_T block decompositions for:
   - ux(n) in {us, uw, uk}:
       U_11 X_11 + U_22 X_22 + G_12 (s_x H_12^T) + U_11 H_12 + G_12 X_22 + U_22 (s_x H_12^T)
   - kk(n):
       K_11 L_11 + K_22 L_22 - G H^T - G^T H + K_11 H + G L_22 - G^T L_11 - K_22 H^T
   using verified pure-Z_T subblocks from rank-catalog.json and the exact n(n+1)/2
   matrix-vector identity above for every rectangular X * G block!
"""

from __future__ import annotations

import json
import re
from pathlib import Path
from typing import List, Optional, Tuple

TOPIC_ROOT = Path(__file__).resolve().parent.parent
IntVec = List[int]
IntTerm = Tuple[IntVec, IntVec, IntVec]


def dim_of(kind: str, n: int) -> int:
    if kind == "g":
        return n * n
    if kind == "k":
        return n * (n - 1) // 2
    return n * (n + 1) // 2


def idx_packed(kind: str, n: int, i: int, j: int) -> Tuple[Optional[int], int]:
    if kind == "g":
        return i * n + j, 1
    if kind == "u":
        if i > j:
            return None, 0
        return sum(n - r for r in range(i)) + (j - i), 1
    if kind == "s":
        if i > j:
            i, j = j, i
        return sum(n - r for r in range(i)) + (j - i), 1
    if kind == "w":
        s = 1 if i <= j else -1
        if i > j:
            i, j = j, i
        return sum(n - r for r in range(i)) + (j - i), s
    if kind == "k":
        if i == j:
            return None, 0
        s = 1 if i < j else -1
        if i > j:
            i, j = j, i
        return sum(n - 1 - r for r in range(i)) + (j - i - 1), s
    raise ValueError(kind)


def add_zt(vec: IntVec, kind: str, n: int, i: int, j: int, val: int) -> None:
    if val == 0:
        return
    p, s = idx_packed(kind, n, i, j)
    if p is not None:
        vec[p] += s * val


def emit_zt(terms: List[IntTerm], u: IntVec, v: IntVec, w: IntVec) -> None:
    if any(u) and any(v) and any(w):
        terms.append((u, v, w))


def emit_x_times_vec(
    terms: List[IntTerm],
    ka_big: str, kb_big: str, kc_big: str, N: int,
    x_kind: str, idx_x,  # list of global row/col indices of X (length m)
    vec_coord,           # callable k -> (I, J, sign) in B
    out_coord,           # callable i -> (I, J, sign) in C
    transpose_x: bool = False,  # if True, computes (v^T * X)^T = (X^T * v)
    sign_total: int = 1,
) -> None:
    """Emit m(m+1)/2 pure-Z_T terms computing C_out = sign_total * X * v (or X^T * v).

    Uses X_{ji} = s_x X_{ij}:
      For each i in 0..m-1:
        D_i = (X_{ii} - sum_{j>i} X_{ij} - sum_{j<i} X_{ji}) * v_i   -> out[i] += D_i
      Wait: verify carefully with exact signs!
        (X v)_i = X_{ii} v_i + sum_{j>i} X_{ij} v_j + sum_{j<i} X_{ij} v_j
        For P_{ij} = X_{ij} (v_i + v_j)  (0 <= i < j < m):
          add +1 * P_{ij} to out[i]  -> gives +X_{ij} v_j + X_{ij} v_i
          add s_x * P_{ij} to out[j] -> gives +s_x X_{ij} v_i + s_x X_{ij} v_j = +X_{ji} v_i + X_{ji} v_j
        So D_i must cancel:
          - sum_{j>i} X_{ij} v_i  (coeff -1 on X_{ij})
          - sum_{j<i} X_{ji} v_i  (coeff -1 on X_{ji})
        In terms of packed upper coordinate p = (min, max) of X:
          for j > i: add -1 * X[i, j]
          for j < i: add -1 * X[i, j]  (since add_zt already multiplies by s_x, giving -s_x X[j, i]!)
        Wait: double-check for K (s_x = -1)!
          P_{ij} = K_{ij}(v_i + v_j)
          out[i] += +P_{ij} = +K_{ij} v_i + K_{ij} v_j
          out[j] += -P_{ij} = -K_{ij} v_i - K_{ij} v_j
          We need out[i] -= K_{ij} v_i  (so coeff of K_{ij} in D_i is -1)
          We need out[j] += K_{ij} v_i  (so coeff of K_{ij} in D_j is +1)
          Since K_{j, i} = -K_{i, j}, -K_{j, i} = +K_{i, j}!
        EXACTLY:
          D_i = sum_{j=0}^{m-1} (1 if j==i else -1) * X_{i, j} * v_i -> out[i]!
        And for transpose_x (X^T = s_x X): just multiply sign_total by s_x!
    """
    m = len(idx_x)
    s_x = 1 if x_kind == "s" else -1
    eff_sign = sign_total * (s_x if transpose_x else 1)
    da, db, dc = dim_of(ka_big, N), dim_of(kb_big, N), dim_of(kc_big, N)

    def x_entry(u: IntVec, a_i: int, a_j: int, val: int) -> None:
        if x_kind == "k" and a_i == a_j:
            return
        add_zt(u, ka_big, N, idx_x[a_i], idx_x[a_j], val)

    # For skew K (zero diagonal), use the exact n(n+1)/2 - 1 pure-Z_T identity
    # (saves 1 mult per vector via sum-of-rows elimination of D_{m-1}):
    #   P_{ij} = K_{ij} * (v_j - v_i)  for 0 <= i < j < m:
    #     if j < m-1: out[i] += P, out[j] += P, out[m-1] -= P
    #     else:       out[i] += P
    #   D_i = (sum_{j>i} K_{ij} - sum_{j<i} K_{ji}) * v_i  for 0 <= i < m-1:
    #     out[i] += D, out[m-1] -= D
    if x_kind == "k" and m >= 2:
        for i in range(m):
            for j in range(i + 1, m):
                u, v, w = [0] * da, [0] * db, [0] * dc
                add_zt(u, ka_big, N, idx_x[i], idx_x[j], 1)
                vj_i, vj_j, vj_s = vec_coord(j)
                vi_i, vi_j, vi_s = vec_coord(i)
                add_zt(v, kb_big, N, vj_i, vj_j, vj_s)
                add_zt(v, kb_big, N, vi_i, vi_j, -vi_s)
                oi, oj, os = out_coord(i)
                add_zt(w, kc_big, N, oi, oj, os * eff_sign)
                if j < m - 1:
                    pi, pj, ps = out_coord(j)
                    add_zt(w, kc_big, N, pi, pj, ps * eff_sign)
                    qi, qj, qs = out_coord(m - 1)
                    add_zt(w, kc_big, N, qi, qj, -qs * eff_sign)
                emit_zt(terms, u, v, w)
        for i in range(m - 1):
            u, v, w = [0] * da, [0] * db, [0] * dc
            for j in range(i + 1, m):
                lo, hi = idx_x[i], idx_x[j]
                if lo > hi:
                    lo, hi = hi, lo
                    add_zt(u, ka_big, N, lo, hi, -1)
                else:
                    add_zt(u, ka_big, N, lo, hi, 1)
            for j in range(0, i):
                lo, hi = idx_x[j], idx_x[i]
                if lo > hi:
                    lo, hi = hi, lo
                    add_zt(u, ka_big, N, lo, hi, 1)
                else:
                    add_zt(u, ka_big, N, lo, hi, -1)
            vi_i, vi_j, vi_s = vec_coord(i)
            add_zt(v, kb_big, N, vi_i, vi_j, vi_s)
            oi, oj, os = out_coord(i)
            add_zt(w, kc_big, N, oi, oj, os * eff_sign)
            qi, qj, qs = out_coord(m - 1)
            add_zt(w, kc_big, N, qi, qj, -qs * eff_sign)
            emit_zt(terms, u, v, w)
        return

    # Diagonal-correction terms D_i (m terms)
    for i in range(m):
        u, v, w = [0] * da, [0] * db, [0] * dc
        for j in range(m):
            if j == i:
                x_entry(u, i, i, 1)
            else:
                x_entry(u, i, j, -1)
        vi, vj, vs = vec_coord(i)
        add_zt(v, kb_big, N, vi, vj, vs)
        oi, oj, os = out_coord(i)
        add_zt(w, kc_big, N, oi, oj, os * eff_sign)
        emit_zt(terms, u, v, w)

    # Pair terms P_{ij} (C(m,2) terms)
    for i in range(m):
        for j in range(i + 1, m):
            u, v, w = [0] * da, [0] * db, [0] * dc
            x_entry(u, i, j, 1)
            vi, vj, vs = vec_coord(i)
            add_zt(v, kb_big, N, vi, vj, vs)
            wi, wj, ws = vec_coord(j)
            add_zt(v, kb_big, N, wi, wj, ws)
            oi, oj, os = out_coord(i)
            add_zt(w, kc_big, N, oi, oj, os * eff_sign)
            pi, pj, ps = out_coord(j)
            add_zt(w, kc_big, N, pi, pj, ps * eff_sign * s_x)
            emit_zt(terms, u, v, w)


def emit_g_times_x_row(
    terms: List[IntTerm],
    ka_big: str, kb_big: str, kc_big: str, N: int,
    x_kind: str, idx_x,
    g_coord,   # callable k -> (I, J, sign) in A (the row of G)
    out_coord, # callable j -> (I, J, sign) in C (the row of G*X)
    sign_total: int = 1,
) -> None:
    """Emit m(m+1)/2 pure-Z_T terms computing (g^T * X) = (X^T * g)^T, where g in A, X in B.

    For j = 0..m-1:
      (g^T X)_j = g_j X_{jj} + sum_{i != j} g_i X_{ij}
    Define P_{ij} = X_{ij} (g_i + g_j) for 0 <= i < j < m, with X_{ji} = s_x X_{ij}:
      out[j] += P_{ij}        -> +X_{ij} g_i + X_{ij} g_j
      out[i] += s_x * P_{ij}  -> +X_{ji} g_j + X_{ji} g_i
    Wait: since X_{jj} is NOT multiplied by s_x for `w`, simply cancel the diagonal leak directly!
      For each i in 0..m-1:
        D_i = (X_{ii} - sum_{j>i} s_x X_{ij} - sum_{j<i} X_{ji}) * g_i  -> out[i] += D_i
      In terms of packed coords via add_zt(v, kb_big, N, idx_x[i], idx_x[j], val):
        - j == i: val = +1  (gives +X_{ii})
        - j > i:  val = -s_x (gives -s_x X_{ij})
        - j < i:  val = -1   (since add_zt flips X_{ij} -> s_x X_{ji}, gives -s_x X_{ji}? Wait: idx_packed returns s=s_x for i>j,
                               so add_zt(v, ..., idx_x[i], idx_x[j], val) adds val * s_x to packed(j, i) = val * X_{ji} -> val = -1 gives -X_{ji}!)
        Wait: check exact for `w` (s_x = -1), m = 2:
          g^T W = [g0 x - g1 y,  g0 y + g1 z]  where W = [[x, y], [-y, z]]
          P_{01} = y * (g0 + g1):
            out[0] += -P_{01} = -g0 y - g1 y   (coeff s_x = -1)
            out[1] += +P_{01} = +g0 y + g1 y   (coeff +1)
          So D_0 needs g0*(x + y)  -> x (+1), y (+1 = -s_x)!
             D_1 needs g1*(z - y)  -> z (+1), y (-1)!
          Check add_zt(v, "w", N, idx_x[1], idx_x[0], -1): s = -1, so packed(0,1) gets (-1)*(-1) = +1?!
          No! For i=1, j=0, we want coeff -1 on packed(0,1) = y, so val * (-1) = -1 => val = +1 (which is -s_x)!
      In short: ALWAYS use `val = +1` for j == i and `val = -s_x` for ALL j != i?
      Let's double check with `s` (s_x = +1) and `w` (s_x = -1) and `k` (s_x = -1, diag = 0):
        - `s`: D_0 = x - y, D_1 = z - y -> out[0] = g0(x-y)+y(g0+g1) = g0x+g1y; out[1] = g1(z-y)+y(g0+g1) = g0y+g1z! EXACT!
        - `w`: D_0 = x + y, D_1 = z - y -> out[0] = g0(x+y)-y(g0+g1) = g0x-g1y; out[1] = g1(z-y)+y(g0+g1) = g0y+g1z! EXACT!
        - `k`: D_0 = +y,    D_1 = -y    -> out[0] = g0y-y(g0+g1) = -g1y;       out[1] = -g1y+y(g0+g1) = +g0y! EXACT!
      So in ALL three cases, for `D_i`:
        - j == i: coeff +1 on X_{ii}
        - j > i:  coeff -s_x on X_{i,j} (i.e. packed(i, j))
        - j < i:  coeff -1   on X_{j,i} (i.e. packed(j, i))  => pass val = -1 to add_zt at (min, max) = (j, i)!
    """
    m = len(idx_x)
    s_x = 1 if x_kind == "s" else -1
    da, db, dc = dim_of(ka_big, N), dim_of(kb_big, N), dim_of(kc_big, N)

    def x_packed(v: IntVec, a_i: int, a_j: int, val: int) -> None:
        if x_kind == "k" and a_i == a_j:
            return
        # Always pass (min, max) so idx_packed returns s = +1 (exact coeff on packed upper var)
        lo, hi = (a_i, a_j) if a_i <= a_j else (a_j, a_i)
        add_zt(v, kb_big, N, idx_x[lo], idx_x[hi], val)

    # For skew K (zero diagonal), apply the exact m(m+1)/2 - 1 pure-Z_T identity on (K^T * g) = -K * g!
    if x_kind == "k" and m >= 2:
        eff = -sign_total
        for i in range(m):
            for j in range(i + 1, m):
                u, v, w = [0] * da, [0] * db, [0] * dc
                x_packed(v, i, j, 1)
                gj_i, gj_j, gj_s = g_coord(j)
                gi_i, gi_j, gi_s = g_coord(i)
                add_zt(u, ka_big, N, gj_i, gj_j, gj_s)
                add_zt(u, ka_big, N, gi_i, gi_j, -gi_s)
                oi, oj, os = out_coord(i)
                add_zt(w, kc_big, N, oi, oj, os * eff)
                if j < m - 1:
                    pi, pj, ps = out_coord(j)
                    add_zt(w, kc_big, N, pi, pj, ps * eff)
                    qi, qj, qs = out_coord(m - 1)
                    add_zt(w, kc_big, N, qi, qj, -qs * eff)
                emit_zt(terms, u, v, w)
        for i in range(m - 1):
            u, v, w = [0] * da, [0] * db, [0] * dc
            for j in range(i + 1, m):
                x_packed(v, i, j, 1)
            for j in range(0, i):
                x_packed(v, j, i, -1)
            gi_i, gi_j, gi_s = g_coord(i)
            add_zt(u, ka_big, N, gi_i, gi_j, gi_s)
            oi, oj, os = out_coord(i)
            add_zt(w, kc_big, N, oi, oj, os * eff)
            qi, qj, qs = out_coord(m - 1)
            add_zt(w, kc_big, N, qi, qj, -qs * eff)
            emit_zt(terms, u, v, w)
        return

    for i in range(m):
        u, v, w = [0] * da, [0] * db, [0] * dc
        x_packed(v, i, i, 1)
        for j in range(i + 1, m):
            x_packed(v, i, j, -s_x)
        for j in range(0, i):
            x_packed(v, j, i, -1)
        gi, gj, gs = g_coord(i)
        add_zt(u, ka_big, N, gi, gj, gs)
        oi, oj, os = out_coord(i)
        add_zt(w, kc_big, N, oi, oj, os * sign_total)
        emit_zt(terms, u, v, w)

    for i in range(m):
        for j in range(i + 1, m):
            u, v, w = [0] * da, [0] * db, [0] * dc
            x_packed(v, i, j, 1)
            gi, gj, gs = g_coord(i)
            add_zt(u, ka_big, N, gi, gj, gs)
            hi, hj, hs = g_coord(j)
            add_zt(u, ka_big, N, hi, hj, hs)
            oi, oj, os = out_coord(i)
            add_zt(w, kc_big, N, oi, oj, os * sign_total * s_x)
            pi, pj, ps = out_coord(j)
            add_zt(w, kc_big, N, pi, pj, ps * sign_total)
            emit_zt(terms, u, v, w)


def emit_u_times_vec(
    terms: List[IntTerm],
    ka_big: str, kb_big: str, kc_big: str, N: int,
    idx_u, vec_coord, out_coord, sign_total: int = 1,
) -> None:
    m = len(idx_u)
    da, db, dc = dim_of(ka_big, N), dim_of(kb_big, N), dim_of(kc_big, N)
    for i in range(m):
        for k in range(i, m):
            u, v, w = [0] * da, [0] * db, [0] * dc
            add_zt(u, ka_big, N, idx_u[i], idx_u[k], 1)
            vi, vj, vs = vec_coord(k)
            add_zt(v, kb_big, N, vi, vj, vs)
            oi, oj, os = out_coord(i)
            add_zt(w, kc_big, N, oi, oj, os * sign_total)
            emit_zt(terms, u, v, w)


def parse_zt_or_q_as_zt(path: Path) -> List[IntTerm]:
    terms: List[IntTerm] = []
    for line in path.read_text(encoding="utf-8").splitlines():
        s = line.strip()
        if not s or s.startswith("#") or s.startswith("shape="):
            continue
        if ":" in s:
            s = s.split(":", 1)[1].strip()
        if "|" in s:
            vecs = []
            for seg in s.split("|"):
                vals = [int(x.strip()) for x in seg.split(",") if x.strip() != ""]
                assert all(v in (-1, 0, 1) for v in vals), f"non-ZT in {path}"
                vecs.append(vals)
            terms.append((vecs[0], vecs[1], vecs[2]))
        else:
            m = re.match(r"^([0+-]+)\s+([0+-]+)\s+([0+-]+)$", s)
            assert m, f"bad line in {path}: {line}"
            mp = {"0": 0, "+": 1, "-": -1}
            terms.append(tuple([mp[ch] for ch in g] for g in m.groups()))  # type: ignore[arg-type]
    return terms


def load_catalog_zt_path(op: str, n: int) -> Path:
    rc = json.loads((TOPIC_ROOT / "rank-catalog.json").read_text(encoding="utf-8"))
    return TOPIC_ROOT / rc["formats"][op][str(n)]["best_zt"]["path"]


def embed_square_zt(
    terms_sub: List[IntTerm],
    ka_s: str, kb_s: str, kc_s: str, m: int,
    ka_b: str, kb_b: str, kc_b: str, N: int,
    off: int,
) -> List[IntTerm]:
    def coords(k: str) -> List[Tuple[int, int]]:
        res = []
        if k == "g":
            for i in range(m):
                for j in range(m):
                    res.append((i, j))
        elif k in ("u", "s", "w"):
            for i in range(m):
                for j in range(i, m):
                    res.append((i, j))
        elif k == "k":
            for i in range(m):
                for j in range(i + 1, m):
                    res.append((i, j))
        return res

    ca, cb, cc = coords(ka_s), coords(kb_s), coords(kc_s)
    da, db, dc = dim_of(ka_b, N), dim_of(kb_b, N), dim_of(kc_b, N)
    out: List[IntTerm] = []
    for u, v, w in terms_sub:
        U, V, W = [0] * da, [0] * db, [0] * dc
        for p, val in enumerate(u):
            if val:
                i, j = ca[p]
                add_zt(U, ka_b, N, off + i, off + j, val)
        for q, val in enumerate(v):
            if val:
                i, j = cb[q]
                add_zt(V, kb_b, N, off + i, off + j, val)
        for r, val in enumerate(w):
            if val:
                i, j = cc[r]
                add_zt(W, kc_b, N, off + i, off + j, val)
        emit_zt(out, U, V, W)
    return out


def naive_small_zt(ka: str, kb: str, m: int) -> List[IntTerm]:
    da, db, dc = dim_of(ka, m), dim_of(kb, m), m * m
    out: List[IntTerm] = []
    for i in range(m):
        for k in range(m):
            for j in range(m):
                pa, sa = idx_packed(ka, m, i, k)
                pb, sb = idx_packed(kb, m, k, j)
                if pa is None or pb is None:
                    continue
                u, v, w = [0] * da, [0] * db, [0] * dc
                u[pa] = sa
                v[pb] = sb
                w[i * m + j] = 1
                emit_zt(out, u, v, w)
    return out


def make_us2_zt() -> List[IntTerm]:
    # Exact 5-term pure-Z_T for U_2 * S_2:
    # [[a, b], [0, c]] * [[x, y], [y, z]] = [[ax+by, ay+bz], [cy, cz]]
    # (5 mults: c*y, c*z, b*y, a*(x+y) - ..., Wait: check exact 5!)
    # Naive = 2+2+2 = 6; U_2 * S_2 rank 5:
    #   m1 = c * y           -> C10
    #   m2 = c * z           -> C11
    #   m3 = (a - b) * y     -> wait: C00 = ax + by, C01 = ay + bz
    #   Try: m1=cy, m2=cz, m3=a*(x+y)?? No:
    #   m3 = a * x, m4 = b * z, m5 = (a + b) * y  -> C00 = m3 + m5 - ay (no!)
    #   Standard rank-5:
    #   m1 = c * y, m2 = c * z, m3 = a * (x + y), m4 = (a + b) * y, m5 = b * (z - y) -> no, C00 needs by!
    #   Use (x - z)? Check:
    #   C00 = a x + b y
    #   C01 = a y + b z
    #   Notice [x y; y z] has det! Use 2x2 Hankel:
    #   m3 = (a + b) * y, m4 = a * (x - y), m5 = b * (z - y) ->
    #     C00 = m3 + m4 = ax + by  YES!
    #     C01 = m3 + m5 = ay + bz  YES!
    terms: List[IntTerm] = []
    # U coords (0:(0,0)=a, 1:(0,1)=b, 2:(1,1)=c); S coords (0:(0,0)=x, 1:(0,1)=y, 2:(1,1)=z)
    # C coords (0:(0,0), 1:(0,1), 2:(1,0), 3:(1,1))
    terms.append(([0, 0, 1], [0, 1, 0], [0, 0, 1, 0]))  # c * y -> C10
    terms.append(([0, 0, 1], [0, 0, 1], [0, 0, 0, 1]))  # c * z -> C11
    terms.append(([1, 1, 0], [0, 1, 0], [1, 1, 0, 0]))  # (a+b)*y -> C00, C01
    terms.append(([1, 0, 0], [1, -1, 0], [1, 0, 0, 0])) # a*(x-y) -> C00
    terms.append(([0, 1, 0], [0, -1, 1], [0, 1, 0, 0])) # b*(z-y) -> C01
    return terms


def make_uw2_zt() -> List[IntTerm]:
    # [[a, b], [0, c]] * [[x, y], [-y, z]] = [[ax-by, ay+bz], [-cy, cz]]
    # m3 = (a - b) * y, m4 = a * (x - y), m5 = b * (z + y):
    #   C00 = m3 + m4 = ax - by  YES!
    #   C01 = -m3 + m5 = ay + bz YES! (check: -(a-b)y + bz + by = -ay + 2by + bz NO!)
    # Flip sign of b: m3 = (a + b) * y, m4 = a * (x - y), m5 = b * (z - y) -> C00=ax+by, need ax-by!
    # Use: m3 = (a - b) * y, m4 = a * (x + y)? Wait: m3 = (-a + b)*y -> C00 = m4 - m3 = ax - by, C01 = m5 - m3 = bz + ay!
    #   Check:
    #     m3 = (a - b) * y  = ay - by
    #     m4 = a * (x - y)  = ax - ay  -> m4 + m3 = ax - by  YES!
    #     m5 = b * (z + y)  = bz + by  -> m5 + m3 = bz + ay  YES!
    terms: List[IntTerm] = []
    terms.append(([0, 0, 1], [0, 1, 0], [0, 0, -1, 0]))  # c * y -> -C10
    terms.append(([0, 0, 1], [0, 0, 1], [0, 0, 0, 1]))   # c * z -> C11
    terms.append(([1, -1, 0], [0, 1, 0], [1, 1, 0, 0]))  # (a-b)*y -> C00, C01
    terms.append(([1, 0, 0], [1, -1, 0], [1, 0, 0, 0]))  # a*(x-y) -> C00
    terms.append(([0, 1, 0], [0, 1, 1], [0, 1, 0, 0]))   # b*(y+z) -> C01
    return terms


def make_uk2_zt() -> List[IntTerm]:
    # [[a, b], [0, c]] * [[0, y], [-y, 0]] = [[-by, ay], [-cy, 0]] -> 3 mults (or 2? rank of A*y is 3: a,b,c independent!)
    return [
        ([1, 0, 0], [1], [0, 1, 0, 0]),
        ([0, 1, 0], [1], [-1, 0, 0, 0]),
        ([0, 0, 1], [1], [0, 0, -1, 0]),
    ]


def write_zt(op: str, n: int, name: str, terms: List[IntTerm], out_path: Path) -> None:
    ka = op[0]
    kb = op[1]
    da, db, dc = dim_of(ka, n), dim_of(kb, n), n * n
    for u, v, w in terms:
        assert all(x in (-1, 0, 1) for x in u)
        assert all(x in (-1, 0, 1) for x in v)
        assert all(x in (-1, 0, 1) for x in w)
    mp = {-1: "-", 0: "0", 1: "+"}
    lines = [
        f"# name={name}",
        "# field=ZT",
        f"# format={op}{n}",
        f"shape={da}x{db}x{dc} rank={len(terms)}",
    ]
    for i, (u, v, w) in enumerate(terms):
        lines.append(
            f"{i}: {''.join(mp[x] for x in u)} {''.join(mp[x] for x in v)} {''.join(mp[x] for x in w)}"
        )
    out_path.parent.mkdir(parents=True, exist_ok=True)
    out_path.write_text("\n".join(lines) + "\n", encoding="utf-8")
    nnz = sum(sum(x != 0 for x in vec) for t in terms for vec in t)
    print(f"wrote {out_path}: op={op} n={n} rank={len(terms)} nnz={nnz}")


def build_kg(n: int, out_path: Path) -> None:
    terms: List[IntTerm] = []
    idx_all = list(range(n))
    for col in range(n):
        emit_x_times_vec(
            terms, "k", "g", "g", n, "k", idx_all,
            lambda k, col=col: (k, col, 1),
            lambda i, col=col: (i, col, 1),
        )
    write_zt("kg", n, f"kg{n}_symmv_r{len(terms)}_zt", terms, out_path)


def build_ux_2_b(op: str, N: int, out_path: Path) -> None:
    a, b = 2, N - 2
    xb = op[1]
    sx = 1 if xb == "s" else -1
    terms: List[IntTerm] = []
    # 1. U11 * X11 (a=2)
    t_a = {"us": make_us2_zt, "uw": make_uw2_zt, "uk": make_uk2_zt}[op]()
    terms += embed_square_zt(t_a, "u", xb, "g", 2, "u", xb, "g", N, off=0)
    # 2. U22 * X22 (b=N-2)
    t_b = parse_zt_or_q_as_zt(load_catalog_zt_path(op, b))
    terms += embed_square_zt(t_b, "u", xb, "g", b, "u", xb, "g", N, off=2)
    # 3. G12 * (s_x * H12^T) -> C11 (naive <2, b, 2>)
    da, db, dc = dim_of("u", N), dim_of(xb, N), N * N
    for i in range(a):
        for k in range(a, N):
            for j in range(a):
                u, v, w = [0] * da, [0] * db, [0] * dc
                add_zt(u, "u", N, i, k, 1)
                add_zt(v, xb, N, k, j, 1)  # exact matrix entry X[k, j] = s_x * H12[j, k]
                add_zt(w, "g", N, i, j, 1)
                emit_zt(terms, u, v, w)
    # 4. U11 * H12 -> C12 (b columns of U_2 * v)
    idx_1 = list(range(0, a))
    for col in range(a, N):
        emit_u_times_vec(
            terms, "u", xb, "g", N, idx_1,
            lambda k, col=col: (k, col, 1),
            lambda i, col=col: (i, col, 1),
        )
    # 5. G12 * X22 -> C12 (a rows of g^T * X_b using b(b+1)/2 pure Z_T!)
    idx_2 = list(range(a, N))
    for row in range(a):
        emit_g_times_x_row(
            terms, "u", xb, "g", N, xb, idx_2,
            lambda k, row=row: (row, a + k, 1),
            lambda j, row=row: (row, a + j, 1),
        )
    # 6. U22 * (s_x * H12^T) -> C21 (a columns of U_b * v)
    for col in range(a):
        emit_u_times_vec(
            terms, "u", xb, "g", N, idx_2,
            lambda k, col=col: (a + k, col, 1),
            lambda i, col=col: (a + i, col, 1),
        )
    write_zt(op, N, f"{op}{N}_b2_{b}_r{len(terms)}_zt", terms, out_path)


def build_kk_2_b(N: int, out_path: Path) -> None:
    a, b = 2, N - 2
    terms: List[IntTerm] = []
    da, db, dc = dim_of("k", N), dim_of("k", N), N * N
    # 1. K11 * L11 (a=2, rank 1!)
    u, v, w = [0] * da, [0] * db, [0] * dc
    add_zt(u, "k", N, 0, 1, 1)
    add_zt(v, "k", N, 0, 1, 1)
    add_zt(w, "g", N, 0, 0, -1)
    add_zt(w, "g", N, 1, 1, -1)
    emit_zt(terms, u, v, w)
    # 2. K22 * L22 (b=N-2)
    t_b = parse_zt_or_q_as_zt(load_catalog_zt_path("kk", b))
    terms += embed_square_zt(t_b, "k", "k", "g", b, "k", "k", "g", N, off=2)
    # 3. (-G * H^T) -> C11 (2*b*2) and (-G^T * H) -> C22 (b*2*b)
    for i in range(a):
        for k in range(a, N):
            for j in range(a):
                u, v, w = [0] * da, [0] * db, [0] * dc
                add_zt(u, "k", N, i, k, 1)
                add_zt(v, "k", N, k, j, 1)
                add_zt(w, "g", N, i, j, 1)
                emit_zt(terms, u, v, w)
    for i in range(a, N):
        for k in range(a):
            for j in range(a, N):
                u, v, w = [0] * da, [0] * db, [0] * dc
                add_zt(u, "k", N, i, k, 1)
                add_zt(v, "k", N, k, j, 1)
                add_zt(w, "g", N, i, j, 1)
                emit_zt(terms, u, v, w)
    # 4. K11 * H -> C12 (b cols of K_2 * v = 2*b)
    idx_1, idx_2 = [0, 1], list(range(a, N))
    for col in range(a, N):
        emit_x_times_vec(
            terms, "k", "k", "g", N, "k", idx_1,
            lambda k, col=col: (k, col, 1),
            lambda i, col=col: (i, col, 1),
        )
    # 5. G * L22 -> C12 (2 rows of g^T * L_b = 2 * b(b+1)/2)
    for row in range(a):
        emit_g_times_x_row(
            terms, "k", "k", "g", N, "k", idx_2,
            lambda k, row=row: (row, a + k, 1),
            lambda j, row=row: (row, a + j, 1),
        )
    # 6. (-G^T) * L11 -> C21 (b rows of g^T * L_2 = 2*b)
    for row in range(a, N):
        emit_g_times_x_row(
            terms, "k", "k", "g", N, "k", idx_1,
            lambda k, row=row: (row, k, 1),
            lambda j, row=row: (row, j, 1),
        )
    # 7. K22 * (-H^T) -> C21 (2 cols of K_b * v = 2 * b(b+1)/2)
    for col in range(a):
        emit_x_times_vec(
            terms, "k", "k", "g", N, "k", idx_2,
            lambda k, col=col: (a + k, col, 1),
            lambda i, col=col: (a + i, col, 1),
        )
    write_zt("kk", N, f"kk{N}_b2_{b}_r{len(terms)}_zt", terms, out_path)


def main() -> None:
    run_dir = TOPIC_ROOT / "runs/20261221-zt-symmv-and-2xb-blocks/results"
    run_dir.mkdir(parents=True, exist_ok=True)
    build_kg(9, run_dir / "kg9_r396_zt.scheme.txt")
    build_kg(10, run_dir / "kg10_r540_zt.scheme.txt")
    for op in ("us", "uw", "uk"):
        build_ux_2_b(op, 9, run_dir / f"{op}9_b2_7_zt.scheme.txt")
        build_ux_2_b(op, 10, run_dir / f"{op}10_b2_8_zt.scheme.txt")
    build_kk_2_b(9, run_dir / "kk9_b2_7_zt.scheme.txt")
    build_kk_2_b(10, run_dir / "kk10_b2_8_zt.scheme.txt")


if __name__ == "__main__":
    main()
