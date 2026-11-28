#!/usr/bin/env python3
"""Direct sum of two ZT schemes along one dimension (a start point for flip-graph descents).

  code/compose.py AXIS FIRST SECOND OUT      FIRST/SECOND: scheme file or "naive:MxNxP"

AXIS m: <m1,n,p> + <m2,n,p> = <m1+m2,n,p> (rows of A and C split)
AXIS n: <m,n1,p> + <m,n2,p> = <m,n1+n2,p> (columns of A, rows of B split)
AXIS p: <m,n,p1> + <m,n,p2> = <m,n,p1+p2> (columns of B and C split)
Index layout of the fmm text format: A[i*n+j], B[j*p+k], C[i*p+k]; one character per entry
('+', '-', '0'). The result is checked exactly over Z before it is written.
"""
import itertools
import sys


def load(spec):
    if spec.startswith("naive:"):
        m, n, p = (int(x) for x in spec[6:].split("x"))
        terms = []
        for i, j, k in itertools.product(range(m), range(n), range(p)):
            terms.append(({i * n + j: 1}, {j * p + k: 1}, {i * p + k: 1}))
        return (m, n, p), terms
    shape, terms = None, []
    for line in open(spec):
        line = line.strip()
        if line.startswith("shape="):
            shape = tuple(int(x) for x in line[6:].split("x"))
        elif line and not line.startswith("#") and ":" in line:
            facs = line.split(":", 1)[1].split()
            terms.append(tuple({i: (1 if ch == "+" else -1) for i, ch in enumerate(f) if ch != "0"} for f in facs))
    return shape, terms


def embed(shape, terms, off, new):
    (m, n, p), (M, N, P) = shape, new
    oi, oj, ok = off
    out = []
    for a, b, c in terms:
        a2 = {(x // n + oi) * N + (x % n + oj): v for x, v in a.items()}
        b2 = {(x // p + oj) * P + (x % p + ok): v for x, v in b.items()}
        c2 = {(x // p + oi) * P + (x % p + ok): v for x, v in c.items()}
        out.append((a2, b2, c2))
    return out


def check(shape, terms):
    m, n, p = shape
    t = {}
    for a, b, c in terms:
        for (ia, va), (ib, vb), (ic, vc) in itertools.product(a.items(), b.items(), c.items()):
            t[(ia, ib, ic)] = t.get((ia, ib, ic), 0) + va * vb * vc
    want = {((i * n + j), (j * p + k), (i * p + k)) for i, j, k in itertools.product(range(m), range(n), range(p))}
    return all((v == 1) == (key in want) and v in (0, 1) for key, v in t.items()) and all(t.get(w) == 1 for w in want)


def main():
    axis, f1, f2, out = sys.argv[1:5]
    (s1, t1), (s2, t2) = load(f1), load(f2)
    ax = "mnp".index(axis)
    for d in range(3):
        if d != ax and s1[d] != s2[d]:
            sys.exit(f"shapes {s1} and {s2} differ outside axis {axis}")
    new = tuple(s1[d] + s2[d] if d == ax else s1[d] for d in range(3))
    off = tuple(s1[d] if d == ax else 0 for d in range(3))
    terms = embed(s1, t1, (0, 0, 0), new) + embed(s2, t2, off, new)
    if not check(new, terms):
        sys.exit("composed scheme fails the Brent equations over Z")
    M, N, P = new
    dims = (M * N, N * P, M * P)
    with open(out, "w") as f:
        f.write(f"# name={out.rsplit('/', 1)[-1]}\n# rank={len(terms)}\n# field=ZT\n")
        f.write(f"# source=code/compose.py {axis} {f1} {f2}\nshape={M}x{N}x{P}\n")
        for i, term in enumerate(terms):
            facs = ["".join("+" if fac.get(x) == 1 else "-" if fac.get(x) == -1 else "0" for x in range(dims[d]))
                    for d, fac in enumerate(term)]
            f.write(f"{i}: {' '.join(facs)}\n")
    print(f"{out}: <{M},{N},{P}> rank {len(terms)} (verified over Z)")


if __name__ == "__main__":
    main()
