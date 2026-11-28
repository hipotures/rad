#!/usr/bin/env python3
"""Convert a scheme JSON from dronperminov/FastMatrixMultiplication into the fmm text format.

  code/import_perminov.py [--f2] IN.json OUT.scheme.txt

With --f2 the F2 image (support of every factor, hex masks) is written instead; schemes valid only
modulo 2 (same JSON layout, e.g. solven-eu/matmulcatalog *_mod2 files) are accepted in this mode.

The JSON holds u (A coefficients, row-major n1 x n2), v (B, n2 x n3) and w for every product.
Its w layout is detected by checking the Brent equations exactly over Z for both candidate
layouts: w indexed as C[i][k] (row-major n1 x n3) or as its transpose (n3 x n1).
Only schemes with coefficients in {-1,0,1} and at most 32 entries per matrix can be written.
"""
import itertools
import json
import sys


def brent_ok(n1, n2, n3, u, v, w, transposed, mod=None):
    def wc(t, i, k):
        return w[t][k * n1 + i] if transposed else w[t][i * n3 + k]

    for i, j, j2, k, k2, i2 in itertools.product(range(n1), range(n2), range(n2), range(n3), range(n3), range(n1)):
        s = sum(u[t][i * n2 + j] * v[t][j2 * n3 + k] * wc(t, i2, k2) for t in range(len(u)))
        want = 1 if (j == j2 and k == k2 and i == i2) else 0
        if (s % mod if mod else s) != want:
            return False
    return True


def main():
    args = sys.argv[1:]
    f2 = "--f2" in args
    src, dst = [a for a in args if a != "--f2"]
    d = json.load(open(src))
    n1, n2, n3 = d["n"]
    u, v, w = d["u"], d["v"], d["w"]
    layout = next((t for t in (False, True) if brent_ok(n1, n2, n3, u, v, w, t)), None)
    if layout is None and f2:
        # F2-only schemes (e.g. matmulcatalog *_mod2 files): detect the layout modulo 2.
        layout = next((t for t in (False, True) if brent_ok(n1, n2, n3, u, v, w, t, 2)), None)
        u, v, w = ([[c % 2 for c in row] for row in x] for x in (u, v, w))
    if layout is None:
        sys.exit(f"{src}: Brent equations fail for both w layouts")
    if transposed := layout:
        w = [[row[k * n1 + i] for i in range(n1) for k in range(n3)] for row in w]
    for row in u + v + w:
        if any(c not in (-1, 0, 1) for c in row):
            sys.exit(f"{src}: coefficient outside {{-1,0,1}}")
    if max(n1 * n2, n2 * n3, n1 * n3) > 32:
        sys.exit(f"{src}: more than 32 entries per matrix")
    sym = {1: "+", -1: "-", 0: "0"}
    out = [f"# name={src.rsplit('/', 1)[-1]}", f"# rank={len(u)}", f"# field={'F2' if f2 else 'ZT'}",
           f"# source=dronperminov/FastMatrixMultiplication {src} (w layout {'C^T' if transposed else 'C'})",
           f"shape={n1}x{n2}x{n3}"]
    for t in range(len(u)):
        rows = (u[t], v[t], w[t])
        if f2:
            out.append(f"{t}: " + " ".join(format(sum(1 << e for e, c in enumerate(row) if c), "x") for row in rows))
        else:
            out.append(f"{t}: " + " ".join("".join(sym[c] for c in row) for row in rows))
    open(dst, "w").write("\n".join(out) + "\n")
    print(f"{dst}: {n1}x{n2}x{n3} rank {len(u)} w-layout {'transposed' if transposed else 'direct'}")


if __name__ == "__main__":
    main()
