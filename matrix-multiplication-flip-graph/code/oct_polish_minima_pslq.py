#!/usr/bin/env python3
"""High-precision (200-digit) mpmath Newton polishing and PSLQ analysis over Q,
Q(sqrt(3)), Q(sqrt(2)), Q(sqrt(5)), and general algebraic degree <= 12 for:
  1. Exact canonical E_tot stationary points on M_{S3} (Lagrange-multiplier system)
  2. Ultra-symmetric rational-signature points near the low-energy basins:
       - (2, 2, 4 | 2, 2, 4)
       - (8/3, 8/3, 8/3 | 8/3, 8/3, 8/3)
       - (3, 3, 2 | 2, 2, 4)
       - (3, 3, 2 | 2, 3, 3)
       - (0, 2, 6 | 2, 2, 4)
       - (0, 3, 5 | 2, 2, 4)
"""

from __future__ import annotations

import concurrent.futures
import json
import sys
import time
from collections import defaultdict
from fractions import Fraction
from pathlib import Path

import mpmath as mp

sys.path.insert(0, str(Path(__file__).resolve().parent))
import verify_octonion_bounds as vob

ORBITS = [
    [0, 1],
    [2, 3],
    [4, 5],
    [6, 7, 8, 9, 10, 11],
    [12, 13, 14, 15, 16, 17],
    [18, 19, 20, 21, 22, 23],
]


def build_symbolic_system(cert_path: Path):
    T, idx_tab, sgn_tab = vob.build_and_verify_octonions()
    cert = vob.parse_cert(cert_path)
    elems = vob.verify_s3_automorphisms(
        cert["pi3"], cert["s3"], cert["pi2"], cert["s2"], idx_tab, sgn_tab
    )
    terms = vob.build_s3_ansatz_maps(elems, cert["pi2"], cert["s2"])
    reps = vob.verify_512_to_88_symbolic_reduction(terms, elems, T)

    eq_brent = []
    for a, b, c, tv in reps:
        poly = defaultdict(int)
        for var, sgn in terms:
            mon = tuple(sorted((var[0][a], var[1][b], var[2][c])))
            poly[mon] += sgn[0][a] * sgn[1][b] * sgn[2][c]
        eq_brent.append((tv, [(m[0], m[1], m[2], coef) for m, coef in poly.items() if coef != 0]))

    eq_sig = []
    for r in [0, 2, 4, 6, 12]:
        var, sgn = terms[r]
        poly = defaultdict(int)
        for a in range(8):
            i0, s0 = var[0][a], sgn[0][a]
            for b in range(8):
                c = idx_tab[a][b]
                ts = sgn_tab[a][b]
                i1, s1 = var[1][b], sgn[1][b]
                i2, s2 = var[2][c], sgn[2][c]
                mon = tuple(sorted((i0, i1, i2)))
                poly[mon] += ts * s0 * s1 * s2
        eq_sig.append([(m[0], m[1], m[2], coef) for m, coef in poly.items() if coef != 0])

    return idx_tab, sgn_tab, terms, eq_brent, eq_sig


_G = {}


def _init_worker(cert_path_str: str):
    idx_tab, sgn_tab, terms, eq_brent, eq_sig = build_symbolic_system(Path(cert_path_str))
    _G["idx_tab"] = idx_tab
    _G["sgn_tab"] = sgn_tab
    _G["terms"] = terms
    _G["eq_brent"] = eq_brent
    _G["eq_sig"] = eq_sig


def pick_well_conditioned_gauge(z_float: list[float]) -> tuple[list[int], list[int]]:
    """Pick 15 gauge-fixing indices (12 largest per u/v block + 3 T^3-transverse)
    that maximize conditioning of the 93x93 Jacobian at z_float."""
    # First pick the largest-magnitude coordinate in each of the 12 u/v generator blocks:
    # Fix2: [0..4], [4..8], [12..16], [16..20], [24..28], [28..32]
    # Orb6: [36..44], [44..52], [60..68], [68..76], [84..92], [92..100]
    blocks = [
        range(0, 4), range(4, 8),
        range(12, 16), range(16, 20),
        range(24, 28), range(28, 32),
        range(36, 44), range(44, 52),
        range(60, 68), range(68, 76),
        range(84, 92), range(92, 100),
    ]
    fixed = []
    for blk in blocks:
        best = max(blk, key=lambda i: abs(z_float[i]))
        fixed.append(best)

    # Now pick 3 more indices via greedy column-pivoting on the 93x96 Jacobian at float precision
    import numpy as np

    eq_brent = _G["eq_brent"]
    eq_sig = _G["eq_sig"]
    J = np.zeros((93, 108), dtype=np.float64)
    for row, (_rhs, cts) in enumerate(eq_brent):
        for i0, i1, i2, coef in cts:
            J[row, i0] += coef * z_float[i1] * z_float[i2]
            J[row, i1] += coef * z_float[i0] * z_float[i2]
            J[row, i2] += coef * z_float[i0] * z_float[i1]
    for k, cts in enumerate(eq_sig):
        row = 88 + k
        for i0, i1, i2, coef in cts:
            J[row, i0] += coef * z_float[i1] * z_float[i2]
            J[row, i1] += coef * z_float[i0] * z_float[i2]
            J[row, i2] += coef * z_float[i0] * z_float[i1]

    # Pick 3 extra indices among remaining so the 93x93 submatrix has best min singular value
    rem = [i for i in range(108) if i not in fixed]
    J_rem = J[:, rem]  # 93 x 96
    # Nullspace of J_rem is 3D; pick 3 coordinates with largest leverage in nullspace!
    _, s, vt = np.linalg.svd(J_rem, full_matrices=True)
    null3 = vt[-3:, :]  # 3 x 96
    # Greedy selection of 3 columns of null3 with largest determinant
    chosen_local = []
    for _ in range(3):
        best_j = None
        best_score = -1.0
        for j in range(len(rem)):
            if j in chosen_local:
                continue
            cols = chosen_local + [j]
            sub = null3[:, cols]
            score = float(np.linalg.svd(sub, compute_uv=False)[-1])
            if score > best_score:
                best_score = score
                best_j = j
        chosen_local.append(best_j)
    for j in chosen_local:
        fixed.append(rem[j])
    fixed_set = set(fixed)
    free = [i for i in range(108) if i not in fixed_set]
    return sorted(fixed), free


def eval_brent_and_jac_mp(x: list[mp.mpf], free_vars: list[int]):
    eq_brent = _G["eq_brent"]
    var_to_col = {v: c for c, v in enumerate(free_vars)}
    nf = len(free_vars)
    F = [mp.mpf(0)] * 88
    J = mp.matrix(88, nf)
    for row, (rhs, cts) in enumerate(eq_brent):
        val = mp.mpf(-rhs)
        for i0, i1, i2, coef in cts:
            x0, x1, x2 = x[i0], x[i1], x[i2]
            val += coef * x0 * x1 * x2
            c0 = var_to_col.get(i0)
            if c0 is not None:
                J[row, c0] += coef * x1 * x2
            c1 = var_to_col.get(i1)
            if c1 is not None:
                J[row, c1] += coef * x0 * x2
            c2 = var_to_col.get(i2)
            if c2 is not None:
                J[row, c2] += coef * x0 * x1
        F[row] = val
    return F, J


def eval_etot_grad_hess_mp(x: list[mp.mpf]):
    """Exact value, gradient (108), and Hessian (108x108) of
    E_tot(x) = sum_{k=0..2} 2*Nu*Nv*Nw + sum_{k=0..2} 6*Nu*Nv*Nw."""
    g = [mp.mpf(0)] * 108
    H = defaultdict(lambda: mp.mpf(0))
    total = mp.mpf(0)

    def add_orbit(mult: int, idx_groups: list[list[tuple[int, int]]]):
        nonlocal total
        # idx_groups has 3 lists of (var_idx, weight) for u, v, w
        ns = []
        for grp in idx_groups:
            s = mp.mpf(0)
            for vi, w in grp:
                s += w * x[vi] * x[vi]
            ns.append(s)
        total += mult * ns[0] * ns[1] * ns[2]
        # Gradient
        for m in range(3):
            prod_other = mult * ns[(m + 1) % 3] * ns[(m + 2) % 3]
            for vi, w in idx_groups[m]:
                g[vi] += prod_other * (2 * w * x[vi])
        # Hessian: diagonal within same mode & cross between different modes
        for m in range(3):
            prod_other = mult * ns[(m + 1) % 3] * ns[(m + 2) % 3]
            for vi, w in idx_groups[m]:
                H[(vi, vi)] += prod_other * (2 * w)
        for m1 in range(3):
            for m2 in range(m1 + 1, 3):
                m3 = 3 - m1 - m2
                fac = mult * ns[m3]
                for vi, w1 in idx_groups[m1]:
                    d1 = 2 * w1 * x[vi]
                    for vj, w2 in idx_groups[m2]:
                        val = fac * d1 * (2 * w2 * x[vj])
                        H[(vi, vj)] += val
                        H[(vj, vi)] += val

    for k in range(3):
        b = 12 * k
        grps = [
            [(b, 1), (b + 1, 1), (b + 2, 3), (b + 3, 3)],
            [(b + 4, 1), (b + 5, 1), (b + 6, 3), (b + 7, 3)],
            [(b + 8, 1), (b + 9, 1), (b + 10, 3), (b + 11, 3)],
        ]
        add_orbit(2, grps)
    for k in range(3):
        b = 36 + 24 * k
        grps = [
            [(b + i, 1) for i in range(8)],
            [(b + 8 + i, 1) for i in range(8)],
            [(b + 16 + i, 1) for i in range(8)],
        ]
        add_orbit(6, grps)
    return total, g, H


def polish_etot_stationary(z_init: list[float], dps: int = 200):
    """Exact Newton solver on the 181x181 KKT system:
       F_0..87(z) = 0
       (grad E_tot(z) + J_F(z)^T lambda)_free = 0
    with 15 gauge-fixing coordinates pinned to exact rationals near z_init."""
    fixed_vars, free_vars = pick_well_conditioned_gauge(z_init)
    var_to_col = {v: c for c, v in enumerate(free_vars)}
    eq_brent = _G["eq_brent"]
    nf = len(free_vars)  # 93
    assert nf == 93

    mp.mp.dps = dps
    x = [mp.mpf(v) for v in z_init]
    for vi in fixed_vars:
        # Pin gauge coordinate to a nearby exact dyadic fraction (does not change E_tot or invariants!)
        fr = Fraction(z_init[vi]).limit_denominator(1024)
        x[vi] = mp.mpf(fr.numerator) / mp.mpf(fr.denominator)

    # First retract x onto F=0 at working precision using 4 steps of min-norm Newton
    for _ in range(5):
        F, J = eval_brent_and_jac_mp(x, free_vars)
        if max(abs(v) for v in F) < mp.mpf("1e-18"):
            break
        JJT = J * J.T
        y = mp.lu_solve(JJT, mp.matrix(F))
        dx = J.T * y
        for c, vi in enumerate(free_vars):
            x[vi] -= dx[c, 0]

    # Initial Lagrange multipliers lambda = -(J J^T)^{-1} J g_free
    _, g, _ = eval_etot_grad_hess_mp(x)
    _, J = eval_brent_and_jac_mp(x, free_vars)
    g_free = mp.matrix([g[vi] for vi in free_vars])
    lam_mat = mp.lu_solve(J * J.T, -(J * g_free))
    lam = [lam_mat[r, 0] for r in range(88)]

    last_res = mp.mpf("1")
    N = nf + 88  # 181
    for it in range(18):
        etot, g, H_etot = eval_etot_grad_hess_mp(x)
        F, J = eval_brent_and_jac_mp(x, free_vars)

        # Residual R = [g_free + J^T lam (93); F (88)]
        R = mp.matrix(N, 1)
        for c, vi in enumerate(free_vars):
            s = g[vi]
            for r in range(88):
                if J[r, c] != 0:
                    s += J[r, c] * lam[r]
            R[c, 0] = s
        for r in range(88):
            R[nf + r, 0] = F[r]

        res = max(abs(R[i, 0]) for i in range(N))
        last_res = res
        if res < mp.mpf("1e-185"):
            break

        # Build exact KKT Jacobian M (181 x 181):
        #   [ H_L     J^T ]
        #   [ J       0   ]
        # where H_L = H_etot_free + sum_r lam[r] * Hess(F_r)_free
        M = mp.matrix(N, N)
        for (vi, vj), val in H_etot.items():
            c1 = var_to_col.get(vi)
            c2 = var_to_col.get(vj)
            if c1 is not None and c2 is not None:
                M[c1, c2] += val

        for r, (_rhs, cts) in enumerate(eq_brent):
            lr = lam[r]
            if lr == 0:
                continue
            for i0, i1, i2, coef in cts:
                lc = lr * coef
                c0 = var_to_col.get(i0)
                c1 = var_to_col.get(i1)
                c2 = var_to_col.get(i2)
                if c0 is not None and c1 is not None:
                    v = lc * x[i2]
                    M[c0, c1] += v
                    M[c1, c0] += v
                if c0 is not None and c2 is not None:
                    v = lc * x[i1]
                    M[c0, c2] += v
                    M[c2, c0] += v
                if c1 is not None and c2 is not None:
                    v = lc * x[i0]
                    M[c1, c2] += v
                    M[c2, c1] += v

        for r in range(88):
            for c in range(nf):
                jrc = J[r, c]
                if jrc != 0:
                    M[c, nf + r] = jrc
                    M[nf + r, c] = jrc

        delta = mp.lu_solve(M, R)
        # Damping if initial step is large
        step_max = max(abs(delta[i, 0]) for i in range(nf))
        damp = mp.mpf(1)
        if step_max > mp.mpf("0.5"):
            damp = mp.mpf("0.5") / step_max
        for c, vi in enumerate(free_vars):
            x[vi] -= damp * delta[c, 0]
        for r in range(88):
            lam[r] -= damp * delta[nf + r, 0]

    etot_final, _, _ = eval_etot_grad_hess_mp(x)
    return x, etot_final, last_res


def track_and_polish_signature(z_init: list[float], target_s5: list[Fraction], dps: int = 200):
    """Straight-line real homotopy in 12 steps (float/low-prec) then 200-digit Newton polish
    for the 93x93 system F(z)=0, S_0..4(z)=target_s5."""
    fixed_vars, free_vars = pick_well_conditioned_gauge(z_init)
    var_to_col = {v: c for c, v in enumerate(free_vars)}
    eq_brent = _G["eq_brent"]
    eq_sig = _G["eq_sig"]

    mp.mp.dps = 50
    x = [mp.mpf(v) for v in z_init]
    for vi in fixed_vars:
        fr = Fraction(z_init[vi]).limit_denominator(1024)
        x[vi] = mp.mpf(fr.numerator) / mp.mpf(fr.denominator)

    def eval_s5(xv):
        out = []
        for cts in eq_sig:
            val = mp.mpf(0)
            for i0, i1, i2, coef in cts:
                val += coef * xv[i0] * xv[i1] * xv[i2]
            out.append(val)
        return out

    s_start = eval_s5(x)
    s_end = [mp.mpf(fr.numerator) / mp.mpf(fr.denominator) for fr in target_s5]

    def newton_93(xv, s_tgt, max_it, tol):
        last_r = mp.mpf("1")
        for _ in range(max_it):
            F = mp.matrix(93, 1)
            J = mp.matrix(93, 93)
            for row, (rhs, cts) in enumerate(eq_brent):
                val = mp.mpf(-rhs)
                for i0, i1, i2, coef in cts:
                    x0, x1, x2 = xv[i0], xv[i1], xv[i2]
                    val += coef * x0 * x1 * x2
                    c0 = var_to_col.get(i0)
                    if c0 is not None:
                        J[row, c0] += coef * x1 * x2
                    c1 = var_to_col.get(i1)
                    if c1 is not None:
                        J[row, c1] += coef * x0 * x2
                    c2 = var_to_col.get(i2)
                    if c2 is not None:
                        J[row, c2] += coef * x0 * x1
                F[row, 0] = val
            for k, cts in enumerate(eq_sig):
                row = 88 + k
                val = -s_tgt[k]
                for i0, i1, i2, coef in cts:
                    x0, x1, x2 = xv[i0], xv[i1], xv[i2]
                    val += coef * x0 * x1 * x2
                    c0 = var_to_col.get(i0)
                    if c0 is not None:
                        J[row, c0] += coef * x1 * x2
                    c1 = var_to_col.get(i1)
                    if c1 is not None:
                        J[row, c1] += coef * x0 * x2
                    c2 = var_to_col.get(i2)
                    if c2 is not None:
                        J[row, c2] += coef * x0 * x1
                F[row, 0] = val
            r = max(abs(F[i, 0]) for i in range(93))
            last_r = r
            if r < tol:
                break
            try:
                dx = mp.lu_solve(J, F)
            except Exception:
                return xv, mp.mpf("1e9")
            sm = max(abs(dx[i, 0]) for i in range(93))
            if sm > mp.mpf("10"):
                return xv, mp.mpf("1e9")
            damp = mp.mpf(1) if sm <= mp.mpf("0.5") else mp.mpf("0.5") / sm
            for c, vi in enumerate(free_vars):
                xv[vi] -= damp * dx[c, 0]
        return xv, last_r

    # Homotopy with adaptive bisection
    t = mp.mpf(0)
    dt = mp.mpf("0.125")
    while t < mp.mpf(1):
        t_next = min(mp.mpf(1), t + dt)
        s_cur = [(1 - t_next) * a + t_next * b for a, b in zip(s_start, s_end)]
        x_try = list(x)
        x_try, r = newton_93(x_try, s_cur, 10, mp.mpf("1e-25"))
        if r < mp.mpf("1e-20"):
            x = x_try
            t = t_next
            dt = min(mp.mpf("0.25"), dt * mp.mpf("1.5"))
        else:
            dt *= mp.mpf("0.5")
            if dt < mp.mpf("1e-5"):
                return x, mp.mpf("1e9")

    # Polish to 200 digits!
    mp.mp.dps = dps
    x = [mp.mpf(v) for v in x]
    for vi in fixed_vars:
        fr = Fraction(z_init[vi]).limit_denominator(1024)
        x[vi] = mp.mpf(fr.numerator) / mp.mpf(fr.denominator)
    s_end_hi = [mp.mpf(fr.numerator) / mp.mpf(fr.denominator) for fr in target_s5]
    x, last_res = newton_93(x, s_end_hi, 16, mp.mpf("1e-185"))
    return x, last_res


def compute_invariants_and_etot(x: list[mp.mpf]) -> list[tuple[str, mp.mpf]]:
    terms = _G["terms"]
    idx_tab = _G["idx_tab"]
    sgn_tab = _G["sgn_tab"]

    U = [[mp.mpf(0)] * 8 for _ in range(24)]
    V = [[mp.mpf(0)] * 8 for _ in range(24)]
    W = [[mp.mpf(0)] * 8 for _ in range(24)]
    for r, (var, sgn) in enumerate(terms):
        for a in range(8):
            U[r][a] = sgn[0][a] * x[var[0][a]]
            V[r][a] = sgn[1][a] * x[var[1][a]]
            W[r][a] = sgn[2][a] * x[var[2][a]]

    def dot(a, b):
        return sum(a[i] * b[i] for i in range(8))

    un = [dot(U[r], U[r]) for r in range(24)]
    vn = [dot(V[r], V[r]) for r in range(24)]
    wn = [dot(W[r], W[r]) for r in range(24)]

    invs: list[tuple[str, mp.mpf]] = []
    etot = sum(un[r] * vn[r] * wn[r] for r in range(24))
    invs.append(("E_tot", etot))

    # 6 orbit signatures + normalized self-signatures squared
    for o_idx, r in enumerate([0, 2, 4, 6, 12, 18]):
        s_val = mp.mpf(0)
        for a in range(8):
            ua = U[r][a]
            for b in range(8):
                c = idx_tab[a][b]
                s_val += sgn_tab[a][b] * ua * V[r][b] * W[r][c]
        invs.append((f"sig_orb{o_idx}", s_val))
        invs.append((f"norm_sig2_orb{o_idx}", (s_val * s_val) / (un[r] * vn[r] * wn[r])))

    # 9 Fix self-pair squared cosines
    for m_name, M, ns in [("U", U, un), ("V", V, vn), ("W", W, wn)]:
        for j in range(3):
            r0, r1 = 2 * j, 2 * j + 1
            d = dot(M[r0], M[r1])
            invs.append((f"cos2_{m_name}_Fix{j}", (d * d) / (ns[r0] * ns[r1])))

    return invs


def run_pslq_suite(invs: list[tuple[str, mp.mpf]], dps: int = 200) -> list[dict]:
    mp.mp.dps = dps
    hits = []
    sqrt3 = mp.sqrt(3)
    sqrt2 = mp.sqrt(2)
    sqrt5 = mp.sqrt(5)

    for name, z in invs:
        # 1. Exact check over Q, Q(sqrt(3)), Q(sqrt(2)), Q(sqrt(5)) (degree 1 over quadratic field)
        for fname, basis in [
            ("Q", [mp.mpf(1), z]),
            ("Q(sqrt3)", [mp.mpf(1), sqrt3, z, z * sqrt3]),
            ("Q(sqrt2)", [mp.mpf(1), sqrt2, z, z * sqrt2]),
            ("Q(sqrt5)", [mp.mpf(1), sqrt5, z, z * sqrt5]),
        ]:
            rel = mp.pslq(basis, tol=mp.mpf("1e-120"), maxcoeff=10**10, maxsteps=5000)
            if rel is not None and any(c != 0 for c in rel[len(basis)//2:]):
                err = abs(sum(c * b for c, b in zip(rel, basis)))
                if err < mp.mpf("1e-110"):
                    hits.append({
                        "invariant": name,
                        "value_30": mp.nstr(z, 30),
                        "test": fname,
                        "relation": list(rel),
                        "err": float(err),
                    })
                    break
        else:
            # 2. General integer minimal polynomial up to degree 12
            for deg in (2, 3, 4, 6, 8, 10, 12):
                pows = [z ** k for k in range(deg + 1)]
                rel = mp.pslq(pows, tol=mp.mpf("1e-110"), maxcoeff=10**8, maxsteps=8000)
                if rel is not None and rel[-1] != 0:
                    err = abs(sum(c * p for c, p in zip(rel, pows)))
                    if err < mp.mpf("1e-100"):
                        hits.append({
                            "invariant": name,
                            "value_30": mp.nstr(z, 30),
                            "test": f"alg_deg_{deg}",
                            "relation": list(rel),
                            "err": float(err),
                        })
                        break
    return hits


def run_job(job: dict) -> dict:
    t0 = time.perf_counter()
    kind = job["kind"]
    name = job["name"]
    z0 = job["z108"]

    if kind == "etot_kkt":
        x, etot, res = polish_etot_stationary(z0, dps=200)
    elif kind == "sig_target":
        s5 = [Fraction(num, den) for num, den in job["s5"]]
        x, res = track_and_polish_signature(z0, s5, dps=200)
        etot = None
    else:
        raise ValueError(kind)

    if res > mp.mpf("1e-100"):
        return {
            "name": name,
            "kind": kind,
            "ok": False,
            "res": float(res) if res < mp.mpf("1e300") else 1e300,
            "elapsed_s": round(time.perf_counter() - t0, 2),
        }

    invs = compute_invariants_and_etot(x)
    hits = run_pslq_suite(invs, dps=200)
    return {
        "name": name,
        "kind": kind,
        "ok": True,
        "res": float(res),
        "e_tot_40": mp.nstr(invs[0][1], 40),
        "sigs_20": [mp.nstr(v, 20) for k, v in invs if k.startswith("sig_orb")],
        "n_invs_tested": len(invs),
        "pslq_hits": hits,
        "elapsed_s": round(time.perf_counter() - t0, 2),
    }


def main():
    cert_path = Path("runs/20261202T0830Z-octonion-r24-real-cert/results/oct_r24_s3_krawczyk.cert.txt")
    cand_path = Path("runs/20261202T2214Z-octonion-r24-tau-and-norm/results/norm_min_candidates.json")
    out_path = Path("runs/20261202T2214Z-octonion-r24-tau-and-norm/results/pslq_minima_report.json")

    cands = json.loads(cand_path.read_text())

    def find_cand(obj: str, start: str):
        for c in cands:
            if c["objective"] == obj and c["start"] == start:
                return c["z108"]
        raise KeyError((obj, start))

    z_min1 = find_cand("etot", "rand_81")     # E_tot = 432.34814
    z_min2 = find_cand("etot", "rand_1")      # E_tot = 730.94546
    z_min3 = find_cand("etot", "rand_120")    # E_tot = 1726.63520
    z_eq1 = find_cand("eqsig", "rand_1")      # [1.97, 1.97, 4.02 | 1.95, 1.95, 4.11]
    z_eq133 = find_cand("eqsig", "rand_133")  # [3.00, 3.00, 2.13 | 2.22, 2.22, 3.52]
    z_zero81 = find_cand("zerosig0", "rand_81")  # [0.00, 1.66, 6.30 | 2.03, 2.36, 3.62]

    jobs = [
        {"name": "kkt_etot_min_432", "kind": "etot_kkt", "z108": z_min1},
        {"name": "kkt_etot_min_731", "kind": "etot_kkt", "z108": z_min2},
        {"name": "kkt_etot_min_1727", "kind": "etot_kkt", "z108": z_min3},
        # Ultra-symmetric rational signatures right next to our low-energy basins!
        {"name": "sig_2_2_4__2_2_4", "kind": "sig_target", "z108": z_eq1, "s5": [(2,1),(2,1),(4,1),(2,1),(2,1)]},
        {"name": "sig_unif_8_3", "kind": "sig_target", "z108": z_min1, "s5": [(8,3),(8,3),(8,3),(8,3),(8,3)]},
        {"name": "sig_3_3_2__2_2_4", "kind": "sig_target", "z108": z_eq133, "s5": [(3,1),(3,1),(2,1),(2,1),(2,1)]},
        {"name": "sig_3_3_2__2_3_3", "kind": "sig_target", "z108": z_eq133, "s5": [(3,1),(3,1),(2,1),(2,1),(3,1)]},
        {"name": "sig_0_2_6__2_2_4", "kind": "sig_target", "z108": z_zero81, "s5": [(0,1),(2,1),(6,1),(2,1),(2,1)]},
        {"name": "sig_0_3_5__2_2_4", "kind": "sig_target", "z108": z_zero81, "s5": [(0,1),(3,1),(5,1),(2,1),(2,1)]},
        {"name": "sig_2_3_3__2_2_4", "kind": "sig_target", "z108": z_min1, "s5": [(2,1),(3,1),(3,1),(2,1),(2,1)]},
    ]

    t0 = time.perf_counter()
    results = []
    with concurrent.futures.ProcessPoolExecutor(
        max_workers=10, initializer=_init_worker, initargs=(str(cert_path),)
    ) as ex:
        futs = [ex.submit(run_job, j) for j in jobs]
        for f in concurrent.futures.as_completed(futs):
            r = f.result()
            results.append(r)
            if r["ok"]:
                nontriv = [h for h in r["pslq_hits"] if not h["invariant"].startswith("sig_orb")]
                print(
                    f"[OK  {r['elapsed_s']:6.1f}s] {r['name']:24s} res={r['res']:.2e} "
                    f"E_tot={r['e_tot_40'][:18]} | hits(all/nontriv)={len(r['pslq_hits'])}/{len(nontriv)}",
                    flush=True,
                )
                for h in nontriv:
                    print(f"    >>> PSLQ HIT: {h}", flush=True)
            else:
                print(
                    f"[FAIL {r['elapsed_s']:5.1f}s] {r['name']:24s} res={r['res']:.2e}",
                    flush=True,
                )

    results.sort(key=lambda r: r["name"])
    out_path.write_text(json.dumps(results, indent=2) + "\n")
    print(f"\nDone in {time.perf_counter() - t0:.1f}s. Saved {out_path}")


if __name__ == "__main__":
    main()
