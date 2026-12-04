#!/usr/bin/env python3
"""Practical cost audit of bilinear schemes (Track 2: rank, additions after CSE, numerical stability).

usage: python3 code/cse_audit.py [--table md|tsv] [--fmm PATH] [--tiebreaks K] SCHEME [SCHEME ...]

A scheme of rank R is a list of terms (u_r, v_r, w_r). The algorithm computes m_r = (u_r . A)(v_r . B)
and C_k = sum_r W[k][r] m_r, with U = R x d_A (rows u_r), V = R x d_B and the decode matrix
W^T = d_C x R (row k holds the coefficients of output k). Both fmm text formats are read: Z_T text
(`i: +0-... +-0... 0+...`, one character per coordinate) and rational text
(`i: a,b,... | ... | ...`, entries p or p/q), including the octonion files (shape=oct).

Per scheme:
- ring: Z_T, Z, Z[1/2] (d<=maxden), Z[1/p*q...] or Q, from the coefficient denominators; maxden, lcmden.
- scalar multiplications: coefficients whose |value| is not a power of two (powers of two are exponent
  shifts in IEEE 754 and are counted separately as `shifts`).
- adds_raw: sum over the rows of U, V and W^T of (nnz(row) - 1).
- adds_cse: greedy pair common-subexpression elimination on each linear map: repeatedly take the pair
  pattern x_i + q x_j (q a rational ratio, so x_i - x_j is the q = -1 case) shared by the most rows (>= 2),
  introduce t = x_i + q x_j (1 addition) and rewrite every row containing it, until no pair repeats.
  The result is the number of temporaries plus sum (nnz(row) - 1) of the rewritten rows. Several
  deterministic tie-break orders are tried; the best is reported. Every CSE program is checked on random
  integer vectors against the original matrix.
- stability (componentwise Bini/Higham indicators): ||U||_inf, ||V||_inf, ||W^T||_inf (max row L1 norm),
  G = max_k sum_r |W[k][r]| * ||u_r||_1 * ||v_r||_1, the naive value G0 = max_k sum_{a,b} |T[a][b][k]| of
  the tensor, and G / G0.
- block-BLAS indicators: R / naive (asymptotic multiplication ratio), adds_cse / (naive - R) (additions per
  saved multiplication) and (adds_cse - adds_naive) / (naive - R), with adds_naive = sum_k (nnz_k(T) - 1).
- verify: rank, naive and mismatches from `fmm verify-struct` when the binary is available.
"""
from __future__ import annotations

import argparse
import math
import random
import re
import subprocess
import sys
from collections import defaultdict
from fractions import Fraction
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
DEFAULT_FMM = ROOT / "work/builds/cargo-v18.1/release/fmm"


# ---------------------------------------------------------------- parsing
def parse_scheme(path: Path):
    shape = None
    terms = []
    for line in path.read_text(encoding="utf-8").splitlines():
        s = line.strip()
        if s.startswith("shape="):
            shape = s.split("=", 1)[1].strip()
            continue
        m = re.match(r"^\d+:\s*(.*)$", s)
        if not m:
            continue
        body = m.group(1)
        if "|" in body:
            facs = [[Fraction(x.strip()) if x.strip() else Fraction(0) for x in f.split(",")] for f in body.split("|")]
        else:
            parts = body.split()
            facs = [[Fraction({"+": 1, "-": -1, "0": 0}[c]) for c in p] for p in parts]
        if len(facs) != 3:
            raise ValueError(f"{path}: bad term line {s[:60]}")
        terms.append(facs)
    if not terms:
        raise ValueError(f"{path}: no terms")
    return shape, terms


def op_n(shape: str | None, path: Path):
    if shape == "oct":
        return "oct", 8
    m = re.match(r"^([a-z]+)(\d+)$", shape or "")
    if m:
        return m.group(1), int(m.group(2))
    m = re.match(r"^([a-z]+)(\d+)_r", path.name)
    return (m.group(1), int(m.group(2))) if m else (None, None)


# ---------------------------------------------------------------- ring and scalars
def is_pow2(x: Fraction) -> bool:
    a = abs(x)
    if a == 0:
        return False
    p, q = a.numerator, a.denominator
    return (p & (p - 1)) == 0 and (q & (q - 1)) == 0


def ring_of(values) -> tuple[str, int, int]:
    dens = {v.denominator for v in values}
    lcm = 1
    for d in dens:
        lcm = lcm * d // math.gcd(lcm, d)
    maxden = max(dens)
    if lcm == 1:
        ring = "Z_T" if all(abs(v) <= 1 for v in values) else "Z"
        return ring, maxden, lcm
    primes, x, p = [], lcm, 2
    while p * p <= x:
        if x % p == 0:
            primes.append(p)
            while x % p == 0:
                x //= p
        p += 1
    if x > 1:
        primes.append(x)
    if primes == [2]:
        return f"Z[1/2] (d<={maxden})", maxden, lcm
    if len(primes) <= 3:
        return "Z[1/" + "*".join(map(str, primes)) + f"] (d<={maxden})", maxden, lcm
    return f"Q (d<={maxden})", maxden, lcm


# ---------------------------------------------------------------- CSE
def rows_of(mat):
    """List of {col: coef} for the nonzero entries of each row."""
    return [{j: c for j, c in enumerate(row) if c != 0} for row in mat]


def raw_adds(rows) -> int:
    return sum(max(0, len(r) - 1) for r in rows)


def greedy_cse(rows, ncols: int, order: int):
    """Greedy pair CSE. Returns (adds, temps, rewritten rows), temps = [(i, j, q)] meaning t = x_i + q x_j.
    order selects the tie-break among equally frequent patterns (0: smallest key, 1: largest key,
    >= 2: seeded random)."""
    rows = [dict(r) for r in rows]
    temps = []
    nxt = ncols
    rng = random.Random(order)
    while True:
        cnt = defaultdict(int)
        for r in rows:
            ks = sorted(r)
            for a in range(len(ks)):
                ci = r[ks[a]]
                for b in range(a + 1, len(ks)):
                    cnt[(ks[a], ks[b], r[ks[b]] / ci)] += 1
        best = max(cnt.values(), default=0)
        if best < 2:
            break
        cands = [k for k, v in cnt.items() if v == best]
        if order == 0:
            key = min(cands)
        elif order == 1:
            key = max(cands)
        else:
            key = rng.choice(sorted(cands))
        i, j, q = key
        t = nxt
        nxt += 1
        temps.append((i, j, q))
        for r in rows:
            if i in r and j in r and r[j] / r[i] == q:
                c = r.pop(i)
                del r[j]
                r[t] = c
    return len(temps) + raw_adds(rows), temps, rows


def check_cse(orig_rows, ncols: int, temps, new_rows, trials: int = 3) -> bool:
    rng = random.Random(12345)
    for _ in range(trials):
        x = [Fraction(rng.randint(-50, 50)) for _ in range(ncols)]
        vals = list(x)
        for i, j, q in temps:
            vals.append(vals[i] + q * vals[j])
        for r0, r1 in zip(orig_rows, new_rows):
            if sum(c * x[k] for k, c in r0.items()) != sum(c * vals[k] for k, c in r1.items()):
                return False
    return True


def best_cse(mat, ncols: int, tiebreaks: int):
    orig = rows_of(mat)
    best = None
    for order in range(max(1, tiebreaks)):
        adds, temps, new = greedy_cse(orig, ncols, order)
        if not check_cse(orig, ncols, temps, new):
            raise RuntimeError("CSE program does not reproduce the matrix")
        if best is None or adds < best[0]:
            best = (adds, len(temps))
    return best


# ---------------------------------------------------------------- audit
def l1(v) -> Fraction:
    return sum((abs(x) for x in v), Fraction(0))


def audit(path: Path, fmm: Path, tiebreaks: int) -> dict:
    shape, terms = parse_scheme(path)
    op, n = op_n(shape, path)
    R = len(terms)
    U = [t[0] for t in terms]
    V = [t[1] for t in terms]
    dA, dB, dC = len(U[0]), len(V[0]), len(terms[0][2])
    WT = [[terms[r][2][k] for r in range(R)] for k in range(dC)]
    allv = [x for t in terms for f in t for x in f if x != 0]
    ring, maxden, lcm = ring_of(allv)
    scal = sum(1 for x in allv if not is_pow2(x))
    shifts = sum(1 for x in allv if is_pow2(x) and abs(x) != 1)

    # tensor (exact) for G0, naive additions and a naive fallback
    T = defaultdict(Fraction)
    for u, v, w in terms:
        nzu = [(a, x) for a, x in enumerate(u) if x]
        nzv = [(b, y) for b, y in enumerate(v) if y]
        nzw = [(k, z) for k, z in enumerate(w) if z]
        for a, x in nzu:
            for b, y in nzv:
                xy = x * y
                for k, z in nzw:
                    T[(a, b, k)] += xy * z
    per_k = defaultdict(list)
    pairs = set()
    for (a, b, k), val in T.items():
        if val:
            per_k[k].append(abs(val))
            pairs.add((a, b))
    G0 = max(sum(v) for v in per_k.values())
    adds_naive = sum(len(v) - 1 for v in per_k.values())

    nu = [l1(u) for u in U]
    nv = [l1(v) for v in V]
    G = max(sum((abs(WT[k][r]) * nu[r] * nv[r] for r in range(R)), Fraction(0)) for k in range(dC))

    aU, aV, aW = raw_adds(rows_of(U)), raw_adds(rows_of(V)), raw_adds(rows_of(WT))
    cU, tU = best_cse(U, dA, tiebreaks)
    cV, tV = best_cse(V, dB, tiebreaks)
    cW, tW = best_cse(WT, R, tiebreaks)

    naive, mism = None, None
    if fmm.exists() and op:
        try:
            out = subprocess.run([str(fmm), "verify-struct", op, str(n), str(path)], capture_output=True,
                                 text=True, timeout=600).stdout
            m1, m2 = re.search(r"naive=(\d+)", out), re.search(r"mismatches=(\d+)", out)
            naive = int(m1.group(1)) if m1 else None
            mism = int(m2.group(1)) if m2 else None
        except (OSError, subprocess.TimeoutExpired):
            pass
    if naive is None:
        naive = len(pairs)
    saved = naive - R
    adds_cse = cU + cV + cW
    return {
        "file": path.name, "fmt": f"{op}{n}" if op != "oct" else "oct", "rank": R, "naive": naive,
        "mismatches": mism, "ring": ring, "maxden": maxden, "lcmden": lcm,
        "nnz": len(allv), "scalar_mults": scal, "shifts": shifts,
        "adds_raw": aU + aV + aW, "adds_raw_UVW": f"{aU}/{aV}/{aW}",
        "adds_cse": adds_cse, "adds_cse_UVW": f"{cU}/{cV}/{cW}", "temps_UVW": f"{tU}/{tV}/{tW}",
        "adds_naive": adds_naive,
        "normU": float(max(nu)), "normV": float(max(nv)), "normWT": float(max(l1(r) for r in WT)),
        "G": float(G), "G0": float(G0), "G_ratio": float(G / G0),
        "R_over_naive": R / naive,
        "cse_per_saved": (adds_cse / saved) if saved > 0 else float("nan"),
        "extra_per_saved": ((adds_cse - adds_naive) / saved) if saved > 0 else float("nan"),
    }


COLS = ["fmt", "file", "rank", "naive", "mismatches", "ring", "maxden", "nnz", "scalar_mults", "shifts",
        "adds_raw", "adds_cse", "adds_cse_UVW", "adds_naive", "normU", "normV", "normWT", "G", "G0", "G_ratio",
        "R_over_naive", "cse_per_saved", "extra_per_saved"]


def fmt_val(v) -> str:
    if isinstance(v, float):
        return "nan" if math.isnan(v) else (f"{v:.3f}" if abs(v) < 100 else f"{v:.1f}")
    return str(v)


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("schemes", nargs="+")
    ap.add_argument("--table", choices=["md", "tsv"], default="md")
    ap.add_argument("--fmm", default=str(DEFAULT_FMM))
    ap.add_argument("--tiebreaks", type=int, default=4, help="CSE tie-break orders to try (default 4)")
    args = ap.parse_args()
    rows = []
    for s in args.schemes:
        try:
            rows.append(audit(Path(s), Path(args.fmm), args.tiebreaks))
        except Exception as e:  # noqa: BLE001
            print(f"ERROR {s}: {e}", file=sys.stderr)
    if args.table == "tsv":
        print("\t".join(COLS))
        for r in rows:
            print("\t".join(fmt_val(r[c]) for c in COLS))
    else:
        print("| " + " | ".join(COLS) + " |")
        print("|" + "---|" * len(COLS))
        for r in rows:
            print("| " + " | ".join(fmt_val(r[c]) for c in COLS) + " |")
    return 0 if len(rows) == len(args.schemes) else 1


if __name__ == "__main__":
    sys.exit(main())
