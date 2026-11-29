#!/usr/bin/env python3
"""Independent exact check of a scheme for the packed X X^T tensor (op 'ut'/'gt'/'st') or U*V (op 'uu').

Also accepts the published flip-cpd format (`m1 = (a1 - a2)(b3)` ... `c1 = m1 + 2m3`, 1-based indices).
Accepts ZT text (strings over +,-,0) and exact rational `_q` text (comma-separated fractions, factors split by `|`).

Usage: verify_struct_zt.py OP N SCHEME.txt     (OP in ut, gt, st, kt, wt, uu)
Tensor (flip-cpd generator.py convention): T[alpha, beta, gamma] = sum over j of
  sign(alpha-entry (i,j)) * sign(beta-entry (k,j)) for i <= k, gamma = packed upper index of (i,k).
Built here from the matrix definition only (no fmm code)."""
import re, sys, itertools
from fractions import Fraction

def build(op, n):
    def sym(i, j):  # packed upper index
        lo, hi = min(i, j), max(i, j)
        return lo * (2 * n - lo - 1) // 2 + hi
    T = {}
    def add(a, b, c, v):
        T[(a, b, c)] = T.get((a, b, c), 0) + v
    if op in ("ut", "gt", "st", "kt", "wt"):
        kind = op[0]
        def pol(r, c):
            """(parameter index, sign) of entry (r, c) of X, or None when structurally zero."""
            lo, hi = min(r, c), max(r, c)
            if kind == "g":
                return r * n + c, 1
            if kind == "u":
                return (sym(r, c), 1) if c >= r else None
            if kind == "s":
                return sym(lo, hi), 1
            if kind == "w":
                return sym(lo, hi), (1 if r <= c else -1)
            if kind == "k":
                if r == c:
                    return None
                return lo * (2 * n - lo - 1) // 2 + (hi - lo - 1), (1 if r < c else -1)
        for i in range(n):
            for k in range(i, n):
                for j in range(n):
                    pa, pb = pol(i, j), pol(k, j)
                    if pa is None or pb is None:
                        continue
                    add(pa[0], pb[0], sym(i, k), pa[1] * pb[1])
    elif op == "uu":
        for i in range(n):
            for j in range(i, n):
                for k in range(j, n):
                    add(sym(i, j), sym(j, k), sym(i, k), 1)
    else:
        raise SystemExit("unsupported op")
    return {k: v for k, v in T.items() if v}

def parse_pub(text, dims):
    """flip-cpd text format -> list of [a_vec, b_vec, c_vec] (Fractions), 0-based."""
    da, db, dc = dims
    def lin(expr, var, d):
        v = [Fraction(0)] * d
        for sg, co, idx in re.findall(r"([+-]?)\s*(\d+(?:/\d+)?)?" + var + r"(\d+)", expr):
            c = Fraction(co) if co else Fraction(1)
            v[int(idx) - 1] += -c if sg == "-" else c
        return v
    ms, cs = {}, {}
    for line in text.splitlines():
        l = line.strip()
        m = re.match(r"m(\d+)\s*=\s*\((.*?)\)\s*\((.*)\)\s*$", l)
        if m:
            ms[int(m.group(1))] = (lin(m.group(2), "a", da), lin(m.group(3), "b", db))
            continue
        m = re.match(r"c(\d+)\s*=\s*(.*)$", l)
        if m:
            cs[int(m.group(1))] = {int(k): (-(Fraction(c) if c else Fraction(1)) if sg == "-" else (Fraction(c) if c else Fraction(1)))
                                  for sg, c, k in re.findall(r"([+-]?)\s*(\d+(?:/\d+)?)?m(\d+)", m.group(2))}
    terms = []
    for r, (a, b) in sorted(ms.items()):
        w = [cs.get(g + 1, {}).get(r, Fraction(0)) for g in range(dc)]
        terms.append([a, b, w])
    return terms

def main():
    op, n, path = sys.argv[1], int(sys.argv[2]), sys.argv[3]
    terms = []
    text0 = open(path).read()
    if re.search(r"^m1\s*=", text0, re.M):
        dims = {"ut": [n*(n+1)//2]*2 + [n*(n+1)//2], "st": [n*(n+1)//2]*3, "wt": [n*(n+1)//2]*3,
                "kt": [n*(n-1)//2]*2 + [n*(n+1)//2], "gt": [n*n]*2 + [n*(n+1)//2], "uu": [n*(n+1)//2]*3}[op]
        terms = parse_pub(text0, dims)
        src = "published"
    else:
        src = "fmm"
    for line in ([] if terms else open(path)):
        l = line.strip()
        if not l or l.startswith("#") or l.startswith("shape=") or ":" not in l:
            continue
        rest = l.split(":", 1)[1]
        if "|" in rest:
            f = [x.strip() for x in rest.split("|")]
            terms.append([[Fraction(ch) for ch in s.split(",")] for s in f])
        else:
            f = rest.split()
            terms.append([[{"+": 1, "-": -1, "0": 0}[ch] for ch in s] for s in f])
    got = {}
    for a, b, c in terms:
        ia = [(i, v) for i, v in enumerate(a) if v]
        ib = [(i, v) for i, v in enumerate(b) if v]
        ic = [(i, v) for i, v in enumerate(c) if v]
        for (x, vx), (y, vy), (z, vz) in itertools.product(ia, ib, ic):
            got[(x, y, z)] = got.get((x, y, z), 0) + vx * vy * vz
    got = {k: v for k, v in got.items() if v}
    want = build(op, n)
    bad = sum(1 for k in set(got) | set(want) if got.get(k, 0) != want.get(k, 0))
    nnz = sum(sum(1 for v in f if v) for t in terms for f in t)
    dens = sorted({Fraction(v).denominator for t in terms for f in t for v in f})
    print(f"{path}: op={op} n={n} rank={len(terms)} nnz={nnz} denominators={dens[:8]}{'...' if len(dens) > 8 else ''} mismatches={bad}")
    sys.exit(1 if bad else 0)

if __name__ == "__main__":
    main()
