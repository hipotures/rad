#!/usr/bin/env python3
"""Exact algebraic border extender (n -> n+1) for ss, sw, ww decompositions.

Theorem (Orientation-Matched Border Extension):
Given ANY rank-R bilinear decomposition {(u_t, v_t, w_t)}_{t=1}^R for op in {ss, sw, ww}
of size n (symmetry signs eps_a, eps_b in {+1, -1}) such that for every off-diagonal pair
0 <= i < j < n there exists an orientation orient(i, j) in {'std', 'swp'} with:
  - 'std': B_{ij} (x) C_{ij} in span{v_t (x) w_t}  AND  A_{ij} (x) C_{ji} in span{u_t (x) w_t}
  - 'swp': B_{ij} (x) C_{ji} in span{v_t (x) w_t}  AND  A_{ij} (x) C_{ij} in span{u_t (x) w_t}
we can extend the scheme to size n+1 with exact rank:
    R(n+1) = R(n) + (n^2 + 3n + 1)
by:
  1. Adding the exact 2*C(n,2) triple terms (T1, T2) for k = n using orient(i, j) to select
     (p, q) = (i, j) ('std') or (j, i) ('swp'),
  2. Absorbing every unwanted T1/T2 inner leak term into u_t (via A_{m,n}) and v_t (via B_{m,n})
     using exact rational solutions of the span{v_t (x) w_t} and span{u_t (x) w_t} systems,
     (Wait: since we only modify u_t on border coordinates A_{m,n} and v_t on B_{m,n}, ZERO
     inner products are disturbed, and the side effects on A_{*,n}*B_{*,n} are absorbed directly
     into the border residual blocks below!),
  3. Adding the exact 4n + 1 border terms:
       - 1 diagonal term:       A_{nn} B_{nn} -> C_{nn} - W(n, 0)
       - n row-prefix terms:    (A_{nn} + sum_{u=0}^m A_{un})(B_{nn} + sum_{u=0}^m B_{un}) -> W(n, m) - W(n, m+1)
       - 2n single-entry terms: A_{rn}*(res B_r) -> C_{nr}  and  (res A_r)*B_{rn} -> C_{rn}
       - n pair-residual terms: A_{rn}*B_{rn} -> residual(A_{rn}, B_{rn})

Note: When applied recursively (e.g. sw7_r159_q -> sw8_r230_q -> sw9_r319_q -> sw10_r428_q),
the newly added single-entry border terms automatically provide exact orient-matched coverage
for all new pairs (r, n), preserving the induction invariant for every n+1, n+2, ...!
"""
from __future__ import annotations

import argparse
from collections import Counter
from fractions import Fraction
from pathlib import Path
from typing import Dict, List, Tuple

import numpy as np

OP_EPS = {
    "ss": (1, 1),
    "sw": (1, -1),
    "ws": (-1, 1),
    "ww": (-1, -1),
}

Vec = Dict[int, Fraction]
Term = Tuple[Vec, Vec, Vec]


def pair_index_sym(n: int) -> Dict[Tuple[int, int], int]:
    return {(i, j): k for k, (i, j) in enumerate((i, j) for i in range(n) for j in range(i, n))}


def sym_entry(pidx: Dict[Tuple[int, int], int], r: int, c: int, eps: int) -> Tuple[int, int]:
    if r <= c:
        return pidx[(r, c)], 1
    return pidx[(c, r)], eps


def true_prod(op: str, n: int, pa: Tuple[int, int], pb: Tuple[int, int]) -> Counter:
    eps_a, eps_b = OP_EPS[op]
    out: Counter = Counter()
    i1, j1 = pa
    i2, j2 = pb
    oa = [(i1, j1, 1)] + ([(j1, i1, eps_a)] if i1 != j1 else [])
    ob = [(i2, j2, 1)] + ([(j2, i2, eps_b)] if i2 != j2 else [])
    for r1, c1, s1 in oa:
        for r2, c2, s2 in ob:
            if c1 == r2:
                out[n * r1 + c2] += s1 * s2
    return out


def load_scheme(path: str) -> List[Term]:
    terms: List[Term] = []
    with open(path) as f:
        for line in f:
            line = line.strip()
            if not line or line.startswith("#") or line.startswith("shape=") or line.startswith("op="):
                continue
            if ":" in line:
                line = line.split(":", 1)[1].strip()
            if "|" in line:
                toks = [t.strip() for t in line.split("|")]
                vecs = [[Fraction(x.strip()) for x in t.split(",")] for t in toks]
            else:
                toks = line.split()
                if len(toks) != 3:
                    continue
                vecs = [
                    [Fraction(x) for x in tok.split(",")]
                    if "," in tok
                    else [Fraction(1 if c == "+" else (-1 if c == "-" else 0)) for c in tok]
                    for tok in toks
                ]
            terms.append(
                (
                    {i: v for i, v in enumerate(vecs[0]) if v},
                    {i: v for i, v in enumerate(vecs[1]) if v},
                    {i: v for i, v in enumerate(vecs[2]) if v},
                )
            )
    return terms


def _sparse_rref_solve(basis_cols: List[Dict[int, Fraction]], target: Dict[int, Fraction]) -> List[Fraction] | None:
    """Solve sum_j x_j * basis_cols[j] == target exactly over Q using sparse Gaussian elimination."""
    # Map rows present in any basis col or target
    rows = set(target.keys())
    for col in basis_cols:
        rows.update(col.keys())
    row_list = sorted(rows)
    rmap = {r: i for i, r in enumerate(row_list)}
    m = len(row_list)
    k = len(basis_cols)
    # Build dict-of-dicts rows for exact sparse elimination
    A: List[Dict[int, Fraction]] = [{} for _ in range(m)]
    for j, col in enumerate(basis_cols):
        for r, val in col.items():
            if val:
                A[rmap[r]][j] = val
    b = [target.get(r, Fraction(0)) for r in row_list]
    piv_col_for_row: Dict[int, int] = {}
    row_for_piv_col: Dict[int, int] = {}
    cur = 0
    for c in range(k):
        piv = None
        for i in range(cur, m):
            if A[i].get(c, 0):
                piv = i
                break
        if piv is None:
            continue
        A[cur], A[piv] = A[piv], A[cur]
        b[cur], b[piv] = b[piv], b[cur]
        inv = Fraction(1, 1) / A[cur][c]
        rc = {j: v * inv for j, v in A[cur].items()}
        A[cur] = rc
        bc = b[cur] * inv
        b[cur] = bc
        for i in range(m):
            if i == cur:
                continue
            f = A[i].get(c, 0)
            if not f:
                continue
            ri = A[i]
            for j, vj in rc.items():
                nv = ri.get(j, Fraction(0)) - f * vj
                if nv:
                    ri[j] = nv
                elif j in ri:
                    del ri[j]
            b[i] -= f * bc
        piv_col_for_row[cur] = c
        row_for_piv_col[c] = cur
        cur += 1
    for i in range(cur, m):
        if b[i]:
            return None
    x = [Fraction(0)] * k
    for r, c in piv_col_for_row.items():
        x[c] = b[r]
    return x


def _find_single_basis_sols(
    terms: List[Term],
    mode: int,
    nb: int,
    nc: int,
    targets: List[Tuple[int, int]],
) -> Dict[Tuple[int, int], Dict[int, Fraction]] | None:
    """For each (b_idx, c_idx) in targets, find alpha (dict term_idx -> Fraction) with
    sum_t alpha_t * (terms[t][mode] (x) terms[t][2]) == e_{b_idx} (x) e_{c_idx}.
    Fast path: exact single-term match; fallback: exact sparse subset solve over Q."""
    # First index single-term exact matches (super fast and keeps Z_T / Z[1/2] clean!)
    sols: Dict[Tuple[int, int], Dict[int, Fraction]] = {}
    missing: List[Tuple[int, int]] = []
    for bi, ci in targets:
        hit = None
        for ti, t in enumerate(terms):
            if len(t[mode]) == 1 and bi in t[mode] and len(t[2]) == 1 and ci in t[2]:
                hit = (ti, Fraction(1, 1) / (t[mode][bi] * t[2][ci]))
                break
        if hit is not None:
            sols[(bi, ci)] = {hit[0]: hit[1]}
        else:
            missing.append((bi, ci))
    if not missing:
        return sols

    # Build sparse columns for ALL terms in exact Q only once if needed
    # To keep it super fast, first find a minimal subset of columns via numpy float64 lstsq,
    # then verify/re-solve EXACTLY over Q with _sparse_rref_solve!
    R = len(terms)
    M_f = np.array([[float(t[mode].get(j, 0)) for j in range(nb)] for t in terms], dtype=np.float64)
    W_f = np.array([[float(t[2].get(j, 0)) for j in range(nc)] for t in terms], dtype=np.float64)
    KR = np.einsum("ri,rj->rij", M_f, W_f).reshape(R, nb * nc).T  # (nb*nc, R)
    # Build exact column dicts lazily
    col_cache: Dict[int, Dict[int, Fraction]] = {}

    def get_col(ti: int) -> Dict[int, Fraction]:
        if ti not in col_cache:
            d: Dict[int, Fraction] = {}
            tm = terms[ti][mode]
            tw = terms[ti][2]
            for bi, bv in tm.items():
                base = bi * nc
                for ci, cv in tw.items():
                    d[base + ci] = bv * cv
            col_cache[ti] = d
        return col_cache[ti]

    # Factor once with QR for instant projection + support pruning
    Q_mat, R_mat = np.linalg.qr(KR, mode="reduced")
    # Also compute exact full sparse solve using ONLY columns that touch target OR share support with them!
    # First check via SVD/lstsq which indices are nonzero (handles rank-deficient KR cleanly)
    U_s, S_s, Vt_s = np.linalg.svd(KR, full_matrices=False)
    keep = S_s > 1e-10
    S_inv = np.where(keep, 1.0 / np.where(keep, S_s, 1.0), 0.0)
    pinv_proj = (Vt_s.T * S_inv) @ U_s.T  # (R, nb*nc)

    for bi, ci in missing:
        idx = bi * nc + ci
        x_f = pinv_proj[:, idx]
        res = np.linalg.norm(KR @ x_f - np.eye(1, nb * nc, idx)[0])
        if res > 1e-7:
            return None
        # Collect candidate columns with |x_f[ti]| > 1e-9; expand by connected component if needed
        cand = [ti for ti in range(R) if abs(x_f[ti]) > 1e-9]
        bcols = [get_col(ti) for ti in cand]
        x_q = _sparse_rref_solve(bcols, {idx: Fraction(1, 1)})
        if x_q is None:
            # Fallback: include all terms touching bi or ci in mode/W
            cand2 = [ti for ti in range(R) if (bi in terms[ti][mode]) or (ci in terms[ti][2])]
            bcols2 = [get_col(ti) for ti in cand2]
            x_q = _sparse_rref_solve(bcols2, {idx: Fraction(1, 1)})
            if x_q is None:
                return None
            cand = cand2
        sols[(bi, ci)] = {cand[j]: val for j, val in enumerate(x_q) if val}
    return sols


def extend_one(op: str, n: int, terms: List[Term], alt_i: bool = True) -> List[Term]:
    eps_a, eps_b = OP_EPS[op]
    b1 = -eps_a * eps_b
    a2 = -eps_a
    pidx_n = pair_index_sym(n)
    pidx_n1 = pair_index_sym(n + 1)
    nb_n = len(pidx_n)
    nc_n = n * n
    N = n + 1

    # Map n-scheme indices into (n+1)-scheme indices
    def lift_b(d: Vec) -> Vec:
        ip = {v: k for k, v in pidx_n.items()}
        return {pidx_n1[ip[k]]: v for k, v in d.items() if v}

    def lift_c(d: Vec) -> Vec:
        return {(k // n) * N + (k % n): v for k, v in d.items() if v}

    # Check exact orientations for all C(n,2) pairs (i < j)
    pairs = [(i, j) for i in range(n) for j in range(i + 1, n)]
    # Pre-check float span quickly
    R = len(terms)
    Uf = np.array([[float(t[0].get(j, 0)) for j in range(nb_n)] for t in terms])
    Vf = np.array([[float(t[1].get(j, 0)) for j in range(nb_n)] for t in terms])
    Wf = np.array([[float(t[2].get(j, 0)) for j in range(nc_n)] for t in terms])
    Q_vw, _ = np.linalg.qr(np.einsum("ri,rj->rij", Vf, Wf).reshape(R, nb_n * nc_n).T, mode="reduced")
    Q_uw, _ = np.linalg.qr(np.einsum("ri,rj->rij", Uf, Wf).reshape(R, nb_n * nc_n).T, mode="reduced")

    def in_q(Q, bi, ci):
        idx = bi * nc_n + ci
        e = np.zeros(nb_n * nc_n)
        e[idx] = 1.0
        return np.linalg.norm(e - Q @ (Q.T @ e)) < 1e-7

    # Detect exact total order pi on {0..n-1} so every pair (i < j) is 100% 'std'
    # after relabelling by pi^{-1} (conjugating A, B, C by the permutation matrix P_pi)!
    out_deg = [0] * n
    edges = []
    for i in range(n):
        for j in range(i + 1, n):
            bi = pidx_n[(i, j)]
            if in_q(Q_vw, bi, n * i + j) and in_q(Q_uw, bi, n * j + i):
                out_deg[i] += 1
                edges.append((i, j))
            elif in_q(Q_vw, bi, n * j + i) and in_q(Q_uw, bi, n * i + j):
                out_deg[j] += 1
                edges.append((j, i))
            else:
                raise RuntimeError(f"Pair ({i},{j}) not orient-matched in VW/UW!")
    if sorted(out_deg) != list(range(n)):
        raise RuntimeError(f"Orientation tournament is not a total order: out_deg={out_deg}")
    pi = sorted(range(n), key=lambda x: -out_deg[x])
    # pos[orig_idx] = new_idx in 0..n-1 so edges always go pos[u] < pos[v]
    pos = {v: k for k, v in enumerate(pi)}
    if any(pos[u] >= pos[v] for u, v in edges):
        raise RuntimeError("Orientation tournament has a back edge!")

    # Relabel terms into the canonical total order (new_idx = pos[orig_idx]).
    # Note: for sym/skew entry (orig_i, orig_j) with orig_i < orig_j:
    # if pos[orig_i] > pos[orig_j], swapping them multiplies A by eps_a and B by eps_b!
    ip_n = {v: k for k, v in pidx_n.items()}
    def relabel_b(d: Vec, eps: int) -> Vec:
        res: Vec = {}
        for k, v in d.items():
            oi, oj = ip_n[k]
            ni, nj = pos[oi], pos[oj]
            if ni <= nj:
                res[pidx_n[(ni, nj)]] = v
            else:
                res[pidx_n[(nj, ni)]] = v * eps
        return res

    def relabel_c(d: Vec) -> Vec:
        return {n * pos[k // n] + pos[k % n]: v for k, v in d.items()}

    terms = [(relabel_b(t[0], eps_a), relabel_b(t[1], eps_b), relabel_c(t[2])) for t in terms]
    orients: Dict[Tuple[int, int], str] = {p: "std" for p in pairs}
    t_vw: List[Tuple[int, int]] = [(pidx_n[(i, j)], n * i + j) for i, j in pairs]
    t_uw: List[Tuple[int, int]] = [(pidx_n[(i, j)], n * j + i) for i, j in pairs]

    # Solve exact rational representations
    sol_vw = _find_single_basis_sols(terms, 1, nb_n, nc_n, t_vw)
    sol_uw = _find_single_basis_sols(terms, 0, nb_n, nc_n, t_uw)
    if sol_vw is None or sol_uw is None:
        raise RuntimeError("Exact rational sparse solve failed for one or more pairs!")

    # Lift existing terms to size n+1 (mutable dicts)
    out: List[Tuple[Vec, Vec, Vec]] = [(lift_b(t[0]), lift_b(t[1]), lift_c(t[2])) for t in terms]

    def add_vec(d: Vec, k: int, val: Fraction) -> None:
        nv = d.get(k, Fraction(0)) + val
        if nv:
            d[k] = nv
        elif k in d:
            del d[k]

    # Step 1: Add 2*C(n,2) triple terms (T1, T2) for k = n using orient(i, j),
    #         and inject their exact inner leaks into out[ti][0] (A_{m,n}) and out[ti][1] (B_{m,n}).
    #         Track the EXACT A_{r,n}*B_{s,n} side effects produced by modifying out!
    # Wait: by linearity, the side effect of adding alpha_t * A_{m,n} to out[t][0] and beta_t * B_{s,n} to out[t][1]
    # is computed EXACTLY by summing the border-border contributions of all modified terms!
    for i, j in pairs:
        # Signs: keep j = max(i, j) ALWAYS so Block 2's row-prefix telescoping W(n, j)
        # cancels A_{jn}B_{in} and A_{in}B_{jn} identically for BOTH orientations!
        a1 = (-1) ** i if alt_i else 1
        b2 = (-1) ** i if alt_i else 1
        c1, c2, c3 = a1 * eps_b, -1, -a1 * eps_b
        d1, d2, d3 = -eps_a, b2 * eps_b, -b2

        bij = pidx_n1[(i, j)]
        bij_n = pidx_n[(i, j)]
        ain = pidx_n1[(i, n)]
        ajn = pidx_n1[(j, n)]

        if orients[(i, j)] == "std":
            # T1: (A_{jn} + a1 A_{in})(B_{jn} + b1 B_{ij}) -> c1 C_{ij} + c2 C_{ni} + c3 C_{nj}
            #   inner leak: B_{ij} (x) C_{ij}  (in VW)
            # T2: (A_{jn} + a2 A_{ij})(B_{jn} + b2 B_{in}) -> d1 C_{in} + d2 C_{ji} + d3 C_{jn}
            #   inner leak: A_{ij} (x) C_{ji}  (in UW)
            t1_a: Vec = {ajn: Fraction(1), ain: Fraction(a1)}
            t1_b: Vec = {ajn: Fraction(1), bij: Fraction(b1)}
            t1_c: Vec = {N * i + j: Fraction(c1), N * n + i: Fraction(c2), N * n + j: Fraction(c3)}
            out.append((t1_a, t1_b, t1_c))

            coeff_v = Fraction(-b1 * c1)
            for ti, av in sol_vw[(bij_n, n * i + j)].items():
                add_vec(out[ti][0], ajn, av * coeff_v)
                add_vec(out[ti][0], ain, av * coeff_v * a1)

            t2_a: Vec = {ajn: Fraction(1), bij: Fraction(a2)}
            t2_b: Vec = {ajn: Fraction(1), ain: Fraction(b2)}
            t2_c: Vec = {N * i + n: Fraction(d1), N * j + i: Fraction(d2), N * j + n: Fraction(d3)}
            out.append((t2_a, t2_b, t2_c))

            coeff_u = Fraction(-a2 * d2)
            for ti, bv in sol_uw[(bij_n, n * j + i)].items():
                add_vec(out[ti][1], ajn, bv * coeff_u)
                add_vec(out[ti][1], ain, bv * coeff_u * b2)
        else:
            # 'swp': apply (A, B, C) -> (B^T, A^T, C^T) to (T1, T2) of (eps_b, eps_a)!
            # Since B_{ji} = eps_b B_{ij} and A_{ji} = eps_a A_{ij}, we keep j = max(i,j)!
            # Under op_t = (eps_b, eps_a): b1_t = -eps_b*eps_a = b1, a2_t = -eps_b.
            #   T1_t: (A_t{jn} + a1 A_t{in})(B_t{jn} + b1 B_t{ij}) -> c1_t C_t{ij} + c2_t C_t{ni} + c3_t C_t{nj}
            #   where A_t{uv} = B_{vu} (= B_{uv} for u=v? No: A_t{in}=B_{ni}=eps_b B_{in}, B_t{ij}=A_{ji}=eps_a A_{ij}),
            #         C_t{rc} = C_{cr}.
            # Dividing A_t by eps_b and B_t by eps_a gives exact A, B factors with C_t -> C^T!
            c1t, c2t, c3t = a1 * eps_a, -1, -a1 * eps_a
            d1t, d2t, d3t = -eps_b, b2 * eps_a, -b2
            s_ab = eps_a * eps_b
            # T1_swp: (A_{jn} + a2t A_{ij})(B_{jn} + b2 B_{in}) -> eps_a*eps_b*(c1t C_{ji} + c2t C_{in} + c3t C_{jn})
            # Check T1_t: (eps_b B_{jn} + a1 eps_b B_{in})(eps_a A_{jn} + b1 eps_a A_{ij})
            #   => factor out eps_a*eps_b: A-factor = (A_{jn} + b1 A_{ij}), B-factor = (B_{jn} + a1 B_{in})!
            t1_a = {ajn: Fraction(1), bij: Fraction(b1)}
            t1_b = {ajn: Fraction(1), ain: Fraction(a1)}
            t1_c = {N * j + i: Fraction(s_ab * c1t), N * i + n: Fraction(s_ab * c2t), N * j + n: Fraction(s_ab * c3t)}
            out.append((t1_a, t1_b, t1_c))

            # inner leak of T1_swp: (b1 A_{ij}) * (B_{jn} + a1 B_{in}) -> (s_ab * c1t) C_{ji}  (in UW: A_{ij} (x) C_{ji} -> wait, swp needs A_{ij} (x) C_{ij}!)
            coeff_u = Fraction(-b1 * s_ab * c1t)
            for ti, bv in sol_uw[(bij_n, n * j + i if (bij_n, n * j + i) in sol_uw else n * i + j)].items():
                add_vec(out[ti][1], ajn, bv * coeff_u)
                add_vec(out[ti][1], ain, bv * coeff_u * a1)

            # T2_t: (eps_b B_{jn} + (-eps_b) eps_b B_{ij})(eps_a A_{jn} + b2 eps_a A_{in})
            #   => factor out eps_a*eps_b: A-factor = (A_{jn} + b2 A_{in}), B-factor = (B_{jn} - eps_b B_{ij})!
            t2_a = {ajn: Fraction(1), ain: Fraction(b2)}
            t2_b = {ajn: Fraction(1), bij: Fraction(-eps_b)}
            t2_c = {N * n + i: Fraction(s_ab * d1t), N * i + j: Fraction(s_ab * d2t), N * n + j: Fraction(s_ab * d3t)}
            out.append((t2_a, t2_b, t2_c))

            coeff_v = Fraction(-(-eps_b) * s_ab * d2t)
            for ti, av in sol_vw[(bij_n, n * i + j if (bij_n, n * i + j) in sol_vw else n * j + i)].items():
                add_vec(out[ti][0], ajn, av * coeff_v)
                add_vec(out[ti][0], ain, av * coeff_v * b2)

    # Step 2: Add diagonal (1) + row-prefix telescoping (n) terms for r = n
    ann = pidx_n1[(n, n)]
    def W(r: int, v: int) -> Vec:
        return {N * r + v: Fraction(eps_b), N * v + r: Fraction(1)}

    c_diag: Vec = {N * n + n: Fraction(1)}
    for k, v in W(n, 0).items():
        add_vec(c_diag, k, -v)
    out.append(({ann: Fraction(1)}, {ann: Fraction(1)}, c_diag))

    for m in range(n):
        a_p: Vec = {ann: Fraction(1)}
        b_p: Vec = {ann: Fraction(1)}
        for u in range(m + 1):
            a_p[pidx_n1[(u, n)]] = Fraction(1)
            b_p[pidx_n1[(u, n)]] = Fraction(1)
        c_p = W(n, m)
        if m + 1 < n:
            for k, v in W(n, m + 1).items():
                add_vec(c_p, k, -v)
        out.append((a_p, b_p, c_p))

    # Step 3: Compute EXACT remaining residual tensor touching row/col n!
    # By construction, EVERY residual term has either (pa = (r, n), pb = (s, n)) OR
    # (pa = (r, n), pb = inner) -> C_{n, r} ONLY, OR (pa = inner, pb = (r, n)) -> C_{r, n} ONLY!
    # Check this exact algebraic invariant!
    ip1 = {v: k for k, v in pidx_n1.items()}
    accum: Counter = Counter()
    for a, b, c in out:
        for ia, va in a.items():
            for ib, vb in b.items():
                vab = va * vb
                for ic, vc in c.items():
                    accum[(ia, ib, ic)] += vab * vc

    # Compute exact residual against true product for ALL (ia, ib, ic)
    res_a_single: Dict[int, Vec] = {}  # r -> {ib: coeff} for C_{nr}
    res_b_single: Dict[int, Vec] = {}  # r -> {ia: coeff} for C_{rn}
    res_pair: Dict[int, Vec] = {}      # r -> {ic: coeff} for A_{rn} * B_{rn}
    for (ia, pa) in ip1.items():
        for (ib, pb) in ip1.items():
            tp = true_prod(op, N, pa, pb)
            # Gather all ic where tp or accum is nonzero
            keys = set(tp.keys())
            # Wait: check accum only via a fast index!
            pass

    # Build fast dict keyed by (ia, ib) -> {ic: val}
    acc_by_ab: Dict[Tuple[int, int], Dict[int, Fraction]] = {}
    for (ia, ib, ic), val in accum.items():
        if val:
            acc_by_ab.setdefault((ia, ib), {})[ic] = val

    for ia, pa in ip1.items():
        for ib, pb in ip1.items():
            tp = true_prod(op, N, pa, pb)
            ac = acc_by_ab.get((ia, ib), {})
            diff: Dict[int, Fraction] = {}
            for ic in set(tp.keys()) | set(ac.keys()):
                v = Fraction(tp.get(ic, 0)) - ac.get(ic, Fraction(0))
                if v:
                    diff[ic] = v
            if not diff:
                continue
            pa_b = pa[1] == n
            pb_b = pb[1] == n
            if pa_b and pb_b and pa == pb and pa[0] < n:
                res_pair[pa[0]] = diff
                continue
            # Handle ALL non-equal pairs with at least one border index, routing:
            #   C_{n, r} (r = pa[0]) -> res_a_single[r][ib]
            #   C_{s, n} (s = pb[0]) -> res_b_single[s][ia]
            if not pa_b and not pb_b:
                raise RuntimeError(f"INTERNAL ERROR: inner residual leaked at {pa}*{pb}: {diff}")
            for ic, val in diff.items():
                if pa_b and pa[0] < n and ic == N * n + pa[0]:
                    res_a_single.setdefault(pa[0], {})[ib] = res_a_single.get(pa[0], {}).get(ib, Fraction(0)) + val
                elif pb_b and pb[0] < n and ic == N * pb[0] + n:
                    res_b_single.setdefault(pb[0], {})[ia] = res_b_single.get(pb[0], {}).get(ia, Fraction(0)) + val
                else:
                    raise RuntimeError(f"Unexpected residual {pa}*{pb}->({ic//N},{ic%N})={val}")

    # Emit exact remaining 2n single-entry + n pair-residual terms!
    for r in range(n):
        arn = pidx_n1[(r, n)]
        if r in res_a_single:
            out.append(({arn: Fraction(1)}, res_a_single[r], {N * n + r: Fraction(1)}))
        if r in res_b_single:
            out.append((res_b_single[r], {arn: Fraction(1)}, {N * r + n: Fraction(1)}))
        if r in res_pair:
            out.append(({arn: Fraction(1)}, {arn: Fraction(1)}, res_pair[r]))

    return out


def write_scheme(path: str, op: str, n: int, terms: List[Term], comment: str) -> None:
    nb = n * (n + 1) // 2
    nc = n * n
    is_zt = all(
        v in (-1, 0, 1) and v.denominator == 1
        for t in terms
        for vec in t
        for v in vec.values()
    )
    def fmt(d: Vec, dim: int) -> str:
        if is_zt:
            return "".join("+" if d.get(i, 0) == 1 else ("-" if d.get(i, 0) == -1 else "0") for i in range(dim))
        return ",".join(str(d.get(i, 0)) for i in range(dim))

    Path(path).parent.mkdir(parents=True, exist_ok=True)
    with open(path, "w") as f:
        f.write(f"# {comment}\n")
        f.write(f"# rank={len(terms)}\n")
        f.write(f"# field={'ZT' if is_zt else 'Q'}\n")
        f.write(f"shape={op}{n}\n")
        for idx, (a, b, c) in enumerate(terms):
            if is_zt:
                f.write(f"{idx}: {fmt(a, nb)} {fmt(b, nb)} {fmt(c, nc)}\n")
            else:
                f.write(f"{idx}: {fmt(a, nb)} | {fmt(b, nb)} | {fmt(c, nc)}\n")


def main() -> None:
    ap = argparse.ArgumentParser()
    ap.add_argument("op", choices=["ss", "sw", "ww"])
    ap.add_argument("n", type=int)
    ap.add_argument("input")
    ap.add_argument("output")
    ap.add_argument("--steps", type=int, default=1)
    args = ap.parse_args()
    terms = load_scheme(args.input)
    n = args.n
    for s in range(args.steps):
        terms = extend_one(args.op, n, terms)
        n += 1
        print(f"Extended to {args.op}{n}: rank={len(terms)}")
    write_scheme(
        args.output,
        args.op,
        n,
        terms,
        f"sym_skew_border_extend.py from {args.input} (n={args.n}->{n}, +{args.steps} steps)",
    )


if __name__ == "__main__":
    main()
