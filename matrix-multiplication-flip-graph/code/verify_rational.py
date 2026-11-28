#!/usr/bin/env python3
"""Exact verification of rational schemes written by `fmm lift --hensel` (*_q.txt).

  code/verify_rational.py FILE...

Format: `shape=MxNxP`, then one line per term `t: a,a,... | b,b,... | c,c,...` with entries p or
p/q, A row-major m x n (index i*n+j), B n x p (j*p+k), C m x p (i*p+k). The scheme is valid iff
sum_t A_t[i][j] B_t[j'][k] C_t[i'][k'] = [i=i'][j=j'][k=k'] over Q. Independent of the Rust code.
"""
import sys
from fractions import Fraction


def load(path):
    shape, terms = None, []
    for line in open(path):
        line = line.strip()
        if line.startswith("shape="):
            shape = tuple(int(x) for x in line[6:].split("x"))
        elif line and not line.startswith("#"):
            body = line.split(":", 1)[1]
            terms.append([[Fraction(x) for x in part.split(",")] for part in body.split("|")])
    return shape, terms


def check(shape, terms):
    m, n, p = shape
    for i in range(m):
        for j in range(n):
            for j2 in range(n):
                for k in range(p):
                    for i2 in range(m):
                        for k2 in range(p):
                            s = sum(a[i * n + j] * b[j2 * p + k] * c[i2 * p + k2] for a, b, c in terms)
                            if s != (i == i2 and j == j2 and k == k2):
                                return False
    return True


bad = 0
for path in sys.argv[1:]:
    shape, terms = load(path)
    ok = check(shape, terms)
    dens = {x.denominator for t in terms for f in t for x in f}
    height = max(abs(x.numerator) for t in terms for f in t for x in f)
    print(f"{'OK  ' if ok else 'FAIL'} {path}: {shape} rank {len(terms)} max|num| {height} denominators {sorted(dens)[:6]}")
    bad += not ok
sys.exit(1 if bad else 0)
