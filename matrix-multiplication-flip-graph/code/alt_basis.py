#!/usr/bin/env python3
"""Track 2 step 2A: alternative-basis (Karstadt-Schwartz style) addition reduction of a bilinear scheme.

usage: python3 code/alt_basis.py [--restarts K] [--seed S] [--allow-z] [--weight W] SCHEME [SCHEME ...]

A scheme computes m_r = (u_r . a)(v_r . b) and c = W^T m. With invertible basis changes phi, psi, ups:
    a' = phi a,  b' = psi b,  U' = U phi^-1,  V' = V psi^-1,  W'^T = ups W^T,  c = ups^-1 (W'^T m)
the inner core (U', V', W'^T) is again a scheme of the same rank, for the transformed tensor. In a recursive
block algorithm the basis changes are applied once at the top level (O(n^2 log n) work) and only the core is
recursed. So the leading coefficient is set by the core additions, and the basis cost matters only once.

The search composes elementary unimodular operations (det = +/-1, exact over Z, no denominators):
- on U and V: column j += s * column i (s = +/-1), i.e. phi^-1 <- phi^-1 E;
- on W^T: row j += s * row i (a column op on W), i.e. ups <- E^T ups.
A move is accepted when it lowers the nnz of that map. Unless --allow-z is given, every entry must also
stay in {-1, 0, +1}, so the core keeps the Z_T ring. Each basis change costs at most one addition per
elementary operation (reported as adds_basis). The search is greedy steepest descent with K randomized
restarts (random tie-breaks and a random start order), keeping the core with the fewest additions after CSE
(code/cse_audit.py greedy pair CSE).

--weight W (D003 step 2B) prices the basis change: each elementary operation costs W additions (W = 1
for a one-level algorithm, W -> 0 when the basis change is amortized over recursion levels or fused into
BLAS packing). A move is accepted only if it lowers the map nnz by more than W, and the restarts are
ranked by core CSE + W * (number of operations). W = 0 is the original search.

Every result is verified exactly on random integer inputs: the transformed algorithm
(a' = phi a, b' = psi b, core, then ups^-1) must reproduce the original scheme's output.
"""
from __future__ import annotations

import argparse
import random
import sys
from fractions import Fraction
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import cse_audit  # noqa: E402


def to_int(mat):
    out = []
    for row in mat:
        r = []
        for x in row:
            if x.denominator != 1:
                raise ValueError("alt_basis needs an integer scheme (Z or Z_T)")
            r.append(int(x.numerator))
        out.append(r)
    return out


def col_nnz(M, j):
    return sum(1 for row in M if row[j])


def greedy_cols(M, rng, zt_only, randomize, weight=0.0):
    """Column ops on M (rows x d): col_j += s col_i while nnz drops by more than weight. Returns (M', ops)."""
    M = [list(r) for r in M]
    d = len(M[0])
    ops = []
    while True:
        best = None
        cand = []
        for i in range(d):
            ci = [row[i] for row in M]
            if not any(ci):
                continue
            for j in range(d):
                if i == j:
                    continue
                for s in (1, -1):
                    delta = 0
                    ok = True
                    for row, x in zip(M, ci):
                        if not x:
                            continue
                        y = row[j]
                        z = y + s * x
                        if zt_only and abs(z) > 1:
                            ok = False
                            break
                        delta += (1 if z else 0) - (1 if y else 0)
                    if ok and delta < -weight:
                        cand.append((delta, i, j, s))
        if not cand:
            break
        m = min(c[0] for c in cand)
        top = [c for c in cand if c[0] == m]
        best = rng.choice(top) if randomize else top[0]
        _, i, j, s = best
        for row in M:
            row[j] += s * row[i]
        ops.append((i, j, s))
    return M, ops


def transpose(M):
    return [list(c) for c in zip(*M)]


def cse_adds(M, ncols, tiebreaks=3):
    rows = [[Fraction(x) for x in r] for r in M]
    return cse_audit.best_cse(rows, ncols, tiebreaks)[0]


def verify(U, V, WT, U2, V2, WT2, opsA, opsB, opsC, trials=4):
    """Exact check of the transformed algorithm against the original scheme on random integer inputs."""
    rng = random.Random(777)
    R = len(U)
    dA, dB = len(U[0]), len(V[0])
    for _ in range(trials):
        a = [rng.randint(-9, 9) for _ in range(dA)]
        b = [rng.randint(-9, 9) for _ in range(dB)]
        m = [sum(x * y for x, y in zip(U[r], a)) * sum(x * y for x, y in zip(V[r], b)) for r in range(R)]
        c = [sum(x * y for x, y in zip(row, m)) for row in WT]
        # a' = phi a with phi = (E_1 ... E_k)^-1: apply E_1^-1 first; E = I + s e_i e_j^T, E^-1 a: a_i -= s a_j
        a2 = list(a)
        for i, j, s in opsA:
            a2[i] -= s * a2[j]
        b2 = list(b)
        for i, j, s in opsB:
            b2[i] -= s * b2[j]
        m2 = [sum(x * y for x, y in zip(U2[r], a2)) * sum(x * y for x, y in zip(V2[r], b2)) for r in range(R)]
        c2 = [sum(x * y for x, y in zip(row, m2)) for row in WT2]
        # opsC are column ops on W (W' = W Q, Q = E_1 ... E_k), so W'^T = Q^T W^T and ups = Q^T.
        # c = Q^-T c' = (E_1^T)^-1 ... (E_k^T)^-1 c': apply (E_k^T)^-1 first, i.e. c_j -= s c_i.
        for i, j, s in reversed(opsC):
            c2[j] -= s * c2[i]
        if c2 != c:
            return False
    return True


def run(path: Path, restarts: int, seed: int, zt_only: bool, weight: float = 0.0):
    shape, terms = cse_audit.parse_scheme(path)
    U = to_int([t[0] for t in terms])
    V = to_int([t[1] for t in terms])
    R = len(terms)
    WT = to_int([[terms[r][2][k] for r in range(R)] for k in range(len(terms[0][2]))])
    base = (cse_adds(U, len(U[0])), cse_adds(V, len(V[0])), cse_adds(WT, R))
    nnz0 = sum(1 for M in (U, V, WT) for row in M for x in row if x)
    best = None
    rng = random.Random(seed)
    for k in range(max(1, restarts)):
        randomize = k > 0
        U2, opsA = greedy_cols(U, rng, zt_only, randomize, weight)
        V2, opsB = greedy_cols(V, rng, zt_only, randomize, weight)
        WT2c, opsC = greedy_cols(transpose(WT), rng, zt_only, randomize, weight)  # row ops on W^T = col ops on W
        WT2 = transpose(WT2c)
        core = (cse_adds(U2, len(U2[0])), cse_adds(V2, len(V2[0])), cse_adds(WT2, R))
        nops = len(opsA) + len(opsB) + len(opsC)
        key = (sum(core) + weight * nops, nops)
        if best is None or key < best[0]:
            best = (key, core, U2, V2, WT2, opsA, opsB, opsC)
    _, core, U2, V2, WT2, opsA, opsB, opsC = best
    ok = verify(U, V, WT, U2, V2, WT2, opsA, opsB, opsC)
    nnz1 = sum(1 for M in (U2, V2, WT2) for row in M for x in row if x)
    maxabs = max(abs(x) for M in (U2, V2, WT2) for row in M for x in row)
    return {
        "file": path.name, "rank": R, "nnz": f"{nnz0}->{nnz1}",
        "cse_UVW": f"{base[0]}/{base[1]}/{base[2]}->{core[0]}/{core[1]}/{core[2]}",
        "cse_core": f"{sum(base)}->{sum(core)}",
        "gain": sum(base) - sum(core),
        "total_w": f"{sum(core) + weight * (len(opsA) + len(opsB) + len(opsC)):g}",
        "adds_basis": f"{len(opsA)}/{len(opsB)}/{len(opsC)}",
        "ring": "Z_T" if maxabs <= 1 else "Z",
        "verified": ok,
    }


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("schemes", nargs="+")
    ap.add_argument("--restarts", type=int, default=8)
    ap.add_argument("--seed", type=int, default=1)
    ap.add_argument("--allow-z", action="store_true", help="allow core entries outside {-1,0,1}")
    ap.add_argument("--weight", type=float, default=0.0, help="additions charged per basis operation (default 0)")
    args = ap.parse_args()
    cols = ["file", "rank", "ring", "nnz", "cse_UVW", "cse_core", "gain", "adds_basis", "total_w", "verified"]
    print("| " + " | ".join(cols) + " |")
    print("|" + "---|" * len(cols))
    bad = 0
    for s in args.schemes:
        r = run(Path(s), args.restarts, args.seed, not args.allow_z, args.weight)
        bad += 0 if r["verified"] else 1
        print("| " + " | ".join(str(r[c]) for c in cols) + " |", flush=True)
    return 1 if bad else 0


if __name__ == "__main__":
    sys.exit(main())
