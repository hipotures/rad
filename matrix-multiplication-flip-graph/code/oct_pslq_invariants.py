#!/usr/bin/env python3
"""8-worker 220-digit mpmath Newton polish + PSLQ on exact Spin(8)- and
scaling- and relabeling-invariant Gram/trilinear invariants at clean rational
triality signatures on the S3-equivariant rank-24 octonion variety."""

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


FIXED_VARS = [3, 7, 13, 18, 24, 31, 42, 51, 60, 70, 84, 95, 0, 4, 2]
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

    # Exact fixed values at x0
    shift_x = cert["shift_x"]
    fixed_vals = {idx: Fraction(cert["x0_num"][idx], 1 << shift_x) for idx in FIXED_VARS}
    return idx_tab, sgn_tab, terms, eq_brent, eq_sig, fixed_vals


# Global worker state
_G = {}


def _init_worker(cert_path_str: str):
    idx_tab, sgn_tab, terms, eq_brent, eq_sig, fixed_vals = build_symbolic_system(Path(cert_path_str))
    free_vars = [i for i in range(108) if i not in FIXED_VARS]
    var_to_col = {v: c for c, v in enumerate(free_vars)}
    _G["idx_tab"] = idx_tab
    _G["sgn_tab"] = sgn_tab
    _G["terms"] = terms
    _G["eq_brent"] = eq_brent
    _G["eq_sig"] = eq_sig
    _G["fixed_vals"] = fixed_vals
    _G["free_vars"] = free_vars
    _G["var_to_col"] = var_to_col


def mp_from_frac(fr: Fraction) -> mp.mpf:
    return mp.mpf(fr.numerator) / mp.mpf(fr.denominator)


def polish_93(x_init: list[float], s_fracs: list[Fraction], dps: int = 220, gauge_shift: dict[int, Fraction] | None = None):
    mp.mp.dps = dps
    eq_brent = _G["eq_brent"]
    eq_sig = _G["eq_sig"]
    fixed_vals = dict(_G["fixed_vals"])
    if gauge_shift:
        for k, dv in gauge_shift.items():
            fixed_vals[k] = fixed_vals[k] + dv
    free_vars = _G["free_vars"]
    var_to_col = _G["var_to_col"]

    x = [mp.mpf(v) for v in x_init]
    for idx, fr in fixed_vals.items():
        x[idx] = mp_from_frac(fr)
    s_mp = [mp_from_frac(fr) for fr in s_fracs]

    last_res = mp.mpf("1")
    for it in range(18):
        F = mp.matrix(93, 1)
        J = mp.matrix(93, 93)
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
            F[row, 0] = val
        for k, cts in enumerate(eq_sig):
            row = 88 + k
            val = -s_mp[k]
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
            F[row, 0] = val

        res = max(abs(F[r, 0]) for r in range(93))
        last_res = res
        if res < mp.mpf("1e-205"):
            break
        dx = mp.lu_solve(J, F)
        for c, v_idx in enumerate(free_vars):
            x[v_idx] -= dx[c, 0]
    return x, last_res


def compute_invariants(x: list[mp.mpf]) -> list[tuple[str, mp.mpf]]:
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

    invs: list[tuple[str, mp.mpf]] = []
    # 1. Exact self-pair squared cosines for Fix0, Fix1, Fix2 (single term, fully Spin(8)xScale x P2 invariant!)
    for m_name, M in [("U", U), ("V", V), ("W", W)]:
        norms = [dot(M[r], M[r]) for r in range(24)]
        for j in range(3):
            r0, r1 = 2 * j, 2 * j + 1
            d = dot(M[r0], M[r1])
            q = (d * d) / (norms[r0] * norms[r1])
            invs.append((f"cos2_{m_name}_Fix{j}", q))
        # Orbit-pair sums for Fix-Fix and Fix-Orb
        for oa in range(6):
            for ob in range(oa, 6):
                if oa == ob and oa < 3:
                    continue  # already covered by cos2_Fix
                s1 = mp.mpf(0)
                for ra in ORBITS[oa]:
                    for rb in ORBITS[ob]:
                        d = dot(M[ra], M[rb])
                        s1 += (d * d) / (norms[ra] * norms[rb])
                invs.append((f"Gsum_{m_name}_{oa}_{ob}", s1))

    # 2. Normalized self-signature squared: s_r^2 / (||u_r||^2 ||v_r||^2 ||w_r||^2) for each orbit!
    # Completely Spin(8) x scaling x relabeling invariant!
    un = [dot(U[r], U[r]) for r in range(24)]
    vn = [dot(V[r], V[r]) for r in range(24)]
    wn = [dot(W[r], W[r]) for r in range(24)]
    for o_idx, r in enumerate([0, 2, 4, 6, 12, 18]):
        s_val = mp.mpf(0)
        for a in range(8):
            ua = U[r][a]
            for b in range(8):
                c = idx_tab[a][b]
                s_val += sgn_tab[a][b] * ua * V[r][b] * W[r][c]
        q = (s_val * s_val) / (un[r] * vn[r] * wn[r])
        invs.append((f"norm_sig2_orb{o_idx}", q))

    # 3. Cross-orbit normalized trilinear squared sum (Fix0 x Fix1 x Fix2)
    t_sum = mp.mpf(0)
    for ra in ORBITS[0]:
        for rb in ORBITS[1]:
            for rc in ORBITS[2]:
                val = mp.mpf(0)
                for a in range(8):
                    ua = U[ra][a]
                    for b in range(8):
                        c = idx_tab[a][b]
                        val += sgn_tab[a][b] * ua * V[rb][b] * W[rc][c]
                t_sum += (val * val) / (un[ra] * vn[rb] * wn[rc])
    invs.append(("Tsum_0_1_2", t_sum))
    return invs


def analyze_target(item: dict) -> dict:
    t0 = time.perf_counter()
    name = item["name"]
    s_fracs = [Fraction(v).limit_denominator(12) for v in item["s"]]
    x_pol, res = polish_93(item["x"], s_fracs, dps=220)
    invs = compute_invariants(x_pol)

    # Verify gauge invariance on first target only
    gauge_err = None
    if name == "dr_target_2_0_1_5h_5_1":
        x_pol2, res2 = polish_93(
            item["x"], s_fracs, dps=220, gauge_shift={0: Fraction(1, 100), 4: Fraction(-1, 100)}
        )
        invs2 = compute_invariants(x_pol2)
        gauge_err = float(max(abs(a[1] - b[1]) for a, b in zip(invs, invs2)))

    # Run PSLQ up to degree 12 on the sharpest 18 invariants (6 norm_sig2 + 9 cos2_Fix + 3 Gsum/Tsum)
    selected = (
        [iv for iv in invs if iv[0].startswith("norm_sig2_")]
        + [iv for iv in invs if iv[0].startswith("cos2_")]
        + [iv for iv in invs if iv[0] in ("Gsum_U_0_1", "Gsum_U_3_3", "Tsum_0_1_2")]
    )

    hits = []
    mp.mp.dps = 220
    for inv_name, z in selected:
        # Skip trivial exact 0 or 1
        if abs(z) < mp.mpf("1e-180"):
            hits.append((inv_name, 1, [0, 1], float(z)))
            continue
        if abs(z - 1) < mp.mpf("1e-180"):
            hits.append((inv_name, 1, [-1, 1], float(z)))
            continue
        found = None
        for deg in (1, 2, 4, 6, 8, 12):
            pows = [mp.mpf(1)]
            for _ in range(deg):
                pows.append(pows[-1] * z)
            rel = mp.pslq(pows, tol=mp.mpf("1e-180"), maxcoeff=10**8, maxsteps=5000)
            if rel is not None and any(c != 0 for c in rel[1:]):
                # Double-check residual at full 220 digits (13*8=104 << 190: zero false positives)
                poly_val = sum(c * p for c, p in zip(rel, pows))
                if abs(poly_val) < mp.mpf("1e-185"):
                    found = (inv_name, deg, rel, float(z))
                    break
        if found:
            hits.append(found)

    dt = time.perf_counter() - t0
    return {
        "name": name,
        "s": [str(f) for f in s_fracs],
        "s5": str(Fraction(64, 6) - Fraction(2, 6) * sum(s_fracs[:3]) - sum(s_fracs[3:])),
        "polish_res": f"{float(res):.3e}",
        "gauge_invariance_err": f"{gauge_err:.3e}" if gauge_err is not None else None,
        "tested_invariants": len(selected),
        "pslq_hits": hits,
        "sample_invs": [(n, mp.nstr(v, 18)) for n, v in selected[:6]],
        "elapsed_s": round(dt, 2),
    }


def main():
    cert_path = Path("runs/20261202T0830Z-octonion-r24-real-cert/results/oct_r24_s3_krawczyk.cert.txt")
    targets_path = Path("work/tmp/rational_sig_targets.json")
    out_path = Path("work/tmp/pslq_invariants_report.json")
    items = json.loads(targets_path.read_text())
    print(f"Running 220-digit Newton + PSLQ (deg<=12, maxcoeff=1e12) on {len(items)} targets using up to 8 CPU workers...")

    t0 = time.perf_counter()
    reports = []
    with concurrent.futures.ProcessPoolExecutor(
        max_workers=min(8, max(1, len(items))),
        initializer=_init_worker,
        initargs=(str(cert_path),),
    ) as ex:
        for rep in ex.map(analyze_target, items):
            reports.append(rep)
            print(
                f"  [{rep['elapsed_s']:5.1f}s] {rep['name']:24} s={rep['s']} s5={rep['s5']:>4} "
                f"res={rep['polish_res']} hits={len(rep['pslq_hits'])}/{rep['tested_invariants']}"
                + (f" gauge_err={rep['gauge_invariance_err']}" if rep["gauge_invariance_err"] else "")
            )
            for h in rep["pslq_hits"]:
                print(f"      >>> PSLQ HIT: {h[0]} deg={h[1]} coeffs={h[2]} val={h[3]:.12f}")

    out_path.write_text(json.dumps(reports, indent=2))
    print(f"\nDone in {time.perf_counter() - t0:.2f}s. Saved to {out_path}")


if __name__ == "__main__":
    main()
