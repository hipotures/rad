#!/usr/bin/env python3
"""Restrict a scheme of a product format XY (X, Y in g, u, l, s, w, k; C = X*Y is a general n x n
matrix) or Xt (C = X*X^T: A and B both packed as X, C symmetric) to size N-1 by deleting index M,
like code/restrict_index.sh does for st/wt/ut/uu.

usage: code/restrict_index_xy.py OP N M SCHEME > OUT.scheme.txt
       fmm verify-struct OP $((N-1)) OUT.scheme.txt

The coordinates of X, Y and C that involve row or column M are dropped and the remaining ones are
re-indexed for size N-1 with the packing of structcheck.rs `pol()`:
- g: r*n + c;
- u, l, s, w: the symmetric index of (lo, hi);
- k: lo*(2n-lo-1)/2 + hi-lo-1.

Terms with a zero factor are removed. Setting those inputs to zero and dropping those outputs maps the
XY(N) tensor onto the XY(N-1) tensor, so the result is a valid XY(N-1) scheme. Its rank is the number
of surviving terms. Accepts fmm ZT text (+,-,0 strings) and fmm rational text ("," and "|").
"""
import re
import sys


def coords(kind: str, n: int):
    """List of (row, col) per packed position, in packed order."""
    if kind == "g":
        return [(r, c) for r in range(n) for c in range(n)]
    if kind == "k":
        return [(lo, hi) for lo in range(n) for hi in range(lo + 1, n)]
    # u, l, s, w: symmetric packing of lo <= hi (sym_idx)
    return [(lo, hi) for lo in range(n) for hi in range(lo, n)]


def remap(kind: str, n: int, m: int):
    old = coords(kind, n)
    new_index = {rc: i for i, rc in enumerate(coords(kind, n - 1))}
    out = []
    for r, c in old:
        if r == m or c == m:
            out.append(-1)
        else:
            out.append(new_index[(r - (r > m), c - (c > m))])
    return out, len(new_index)


def main() -> int:
    if len(sys.argv) != 5:
        print(__doc__, file=sys.stderr)
        return 2
    op, n, m, path = sys.argv[1], int(sys.argv[2]), int(sys.argv[3]), sys.argv[4]
    if len(op) != 2 or op[0] not in "gulswk" or op[1] not in "gulswkt" or op == "uu":
        print("OP must be XY or Xt with X, Y in g, u, l, s, w, k (use restrict_index.sh for uu)", file=sys.stderr)
        return 2
    if not (n >= 2 and 0 <= m < n):
        print("need N >= 2 and 0 <= M < N", file=sys.stderr)
        return 2
    if op[1] == "t":  # structcheck.rs: A = pol(X, i, j), B = pol(X, k, j), C = sym(i, k)
        maps = [remap(op[0], n, m), remap(op[0], n, m), remap("s", n, m)]
    else:
        maps = [remap(op[0], n, m), remap(op[1], n, m), remap("g", n, m)]
    src = path.rsplit("/", 1)[-1]
    out_terms = []
    header = []
    for line in open(path, encoding="utf-8").read().splitlines():
        if re.match(r"^# (name|rank|source)=", line):
            continue
        if line.startswith("shape="):
            header.append(f"# source=restriction of {src} (index {m} of {n} deleted, code/restrict_index_xy.py)")
            header.append(f"shape={op}{n - 1}")
            continue
        mt = re.match(r"^\d+:\s*(.*)$", line)
        if not mt:
            if not out_terms:
                header.append(line)
            continue
        body = mt.group(1)
        rational = "|" in body
        facs = body.split("|") if rational else body.split()
        if len(facs) != 3:
            print(f"bad term line: {line}", file=sys.stderr)
            return 1
        res = []
        ok = True
        for d in range(3):
            cells = [c.strip() for c in facs[d].split(",")] if rational else list(facs[d])
            mp, size = maps[d]
            if len(cells) != len(mp):
                print(f"factor {d} has {len(cells)} entries, expected {len(mp)} for {op}{n}", file=sys.stderr)
                return 1
            v = ["0"] * size
            for p, c in enumerate(cells):
                if mp[p] >= 0:
                    v[mp[p]] = c
            if all(x in ("0", "0/1", "") for x in v):
                ok = False
            res.append(",".join(v) if rational else "".join(v))
        if ok:
            out_terms.append((" | " if rational else " ").join(res))
    print("\n".join(header))
    for i, t in enumerate(out_terms):
        print(f"{i}: {t}")
    print(f"restricted {op}{n} -> {op}{n - 1} (index {m}): rank {len(out_terms)}", file=sys.stderr)
    return 0


if __name__ == "__main__":
    sys.exit(main())
