#!/usr/bin/env python3
"""Standalone exact-rational verifier for bilinear octonion multiplication schemes.

Constructs the Cayley-Dickson octonion multiplication tensor T_O directly from
quaternion multiplication (a,b)(c,d) = (ac - conj(d)b, da + b*conj(c)) without
relying on any hardcoded sign table, and checks all 512 tensor entries over Q
(fractions.Fraction) plus exact norm multiplicativity N(xy) = N(x)N(y).
"""
import sys
from fractions import Fraction


def qmul(a, b):
    a0, a1, a2, a3 = a
    b0, b1, b2, b3 = b
    return [
        a0 * b0 - a1 * b1 - a2 * b2 - a3 * b3,
        a0 * b1 + a1 * b0 + a2 * b3 - a3 * b2,
        a0 * b2 - a1 * b3 + a2 * b0 + a3 * b1,
        a0 * b3 + a1 * b2 - a2 * b1 + a3 * b0,
    ]


def qconj(q):
    return [q[0], -q[1], -q[2], -q[3]]


def octmul_cd(x, y):
    a, b = x[:4], x[4:]
    c, d = y[:4], y[4:]
    ac = qmul(a, c)
    db = qmul(qconj(d), b)
    da = qmul(d, a)
    bc = qmul(b, qconj(c))
    return [ac[i] - db[i] for i in range(4)] + [da[i] + bc[i] for i in range(4)]


def build_cd_tensor():
    T = [[[Fraction(0)] * 8 for _ in range(8)] for _ in range(8)]
    for i in range(8):
        ei = [Fraction(1 if t == i else 0) for t in range(8)]
        for j in range(8):
            ej = [Fraction(1 if t == j else 0) for t in range(8)]
            prod = octmul_cd(ei, ej)
            for k in range(8):
                T[i][j][k] = prod[k]
    return T


def parse_q_scheme(path):
    terms = []
    for line in open(path):
        l = line.strip()
        if not l or l.startswith("#") or l.startswith("shape="):
            continue
        _, rest = l.split(":", 1)
        parts = [p.strip() for p in rest.split("|")]
        if len(parts) != 3:
            raise ValueError(f"expected 3 pipe-separated vectors: {line!r}")
        vecs = [[Fraction(x.strip()) for x in p.split(",")] for p in parts]
        if any(len(v) != 8 for v in vecs):
            raise ValueError(f"expected length-8 vectors: {line!r}")
        terms.append(vecs)
    return terms


def main():
    if len(sys.argv) < 2:
        print(f"usage: {sys.argv[0]} SCHEME_Q.txt ...", file=sys.stderr)
        sys.exit(2)
    T = build_cd_tensor()
    for path in sys.argv[1:]:
        terms = parse_q_scheme(path)
        for i in range(8):
            for j in range(8):
                for k in range(8):
                    s = sum(t[0][i] * t[1][j] * t[2][k] for t in terms)
                    if s != T[i][j][k]:
                        print(f"FAIL {path}: entry ({i},{j},{k}) got {s}, want {T[i][j][k]}", file=sys.stderr)
                        sys.exit(1)
        x0 = [Fraction(v) for v in [2, 3, 5, 7, -11, 13, -17, 19]]
        y0 = [Fraction(v) for v in [-23, 29, 31, -37, 41, -43, 47, 53]]
        z = [Fraction(0)] * 8
        for a, b, c in terms:
            prod = sum(a[i] * x0[i] for i in range(8)) * sum(b[j] * y0[j] for j in range(8))
            for k in range(8):
                z[k] += prod * c[k]
        assert z == octmul_cd(x0, y0)
        assert sum(v * v for v in z) == sum(v * v for v in x0) * sum(v * v for v in y0)
        dens = sorted({x.denominator for t in terms for v in t for x in v})
        vals = sorted({x for t in terms for v in t for x in v})
        nnz = sum(1 for t in terms for v in t for x in v if x != 0)
        print(
            f"OK   {path}: rank={len(terms)} exact over Q (512/512 Cayley-Dickson + norm), "
            f"nnz={nnz}, dens={dens}, vals={[str(x) for x in vals]}"
        )


if __name__ == "__main__":
    main()
