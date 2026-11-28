#!/usr/bin/env python3
"""Convert external F2 schemes into the fmm text format (hex masks, field=F2).

  code/import_f2.py kauers N M P IN.exp OUT.scheme.txt   # mkauers/matrix-multiplication .exp / .mod2.exp
  code/import_f2.py triples IN.m OUT.scheme.txt          # Mathematica {{A,B,C},...}, C is p x n (Arai adap)

Both sources use the transposed output convention (c_ki); fmm uses C[i][k] at bit i*p+k,
A[i][j] at bit i*m+j and B[j][k] at bit j*p+k. The result is checked by `fmm verify` afterwards.
"""
import ast
import re
import sys


def write(dst, n, m, p, terms, src):
    lines = [f"# name={src.rsplit('/', 1)[-1]}", f"# rank={len(terms)}", "# field=F2",
             f"# source={src}", f"shape={n}x{m}x{p}"]
    for t, (a, b, c) in enumerate(terms):
        lines.append(f"{t}: {a:x} {b:x} {c:x}")
    open(dst, "w").write("\n".join(lines) + "\n")
    print(f"{dst}: {n}x{m}x{p} rank {len(terms)}")


def kauers(n, m, p, src, dst):
    terms = []
    for line in open(src):
        line = line.strip()
        if not line:
            continue
        fs = re.findall(r"\(([^)]*)\)", line)
        assert len(fs) == 3, line
        idx = [[tuple(int(ch) - 1 for ch in v.strip()[1:]) for v in f.split("+")] for f in fs]
        a = sum(1 << (i * m + j) for i, j in idx[0])
        b = sum(1 << (j * p + k) for j, k in idx[1])
        c = sum(1 << (i * p + k) for k, i in idx[2])  # c_ki
        terms.append((a, b, c))
    write(dst, n, m, p, terms, src)


def triples(src, dst):
    ts = ast.literal_eval(open(src).read().replace("{", "[").replace("}", "]"))
    A0, B0, C0 = ts[0]
    n, m, p = len(A0), len(B0), len(C0)
    terms = []
    for A, B, C in ts:
        a = sum(1 << (i * m + j) for i in range(n) for j in range(m) if A[i][j] & 1)
        b = sum(1 << (j * p + k) for j in range(m) for k in range(p) if B[j][k] & 1)
        c = sum(1 << (i * p + k) for k in range(p) for i in range(n) if C[k][i] & 1)
        terms.append((a, b, c))
    write(dst, n, m, p, terms, src)


if __name__ == "__main__":
    if sys.argv[1] == "kauers":
        kauers(*map(int, sys.argv[2:5]), sys.argv[5], sys.argv[6])
    elif sys.argv[1] == "triples":
        triples(sys.argv[2], sys.argv[3])
    else:
        sys.exit(__doc__)
