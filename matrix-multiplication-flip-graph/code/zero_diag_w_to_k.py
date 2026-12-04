#!/usr/bin/env python3
"""Project a scheme of a format with a w (symmetric-with-signs) input mode onto the matching k format by
setting the n diagonal entries of every w input to zero (D = 0).

usage: code/zero_diag_w_to_k.py OP N SCHEME > OUT.scheme.txt
       fmm verify-struct OP' N OUT.scheme.txt     (OP' = OP with every w replaced by k)

Pairs: wt -> kt, uw -> uk, sw -> sk, ww -> kk, wg -> kg (w only occurs as an input mode A or B; C is s or g).
In structcheck.rs `pol()` w and k have the same off-diagonal coordinate order and signs (+1 for r < c,
-1 for r > c); w adds the n diagonal coordinates. Setting those inputs to zero maps the w tensor onto the
k tensor, so dropping the diagonal coordinates (keeping the rest in order) and every term whose factor
becomes zero gives a valid scheme of the k format over the same ring. Its rank is the number of
surviving terms. Accepts fmm ZT text (+,-,0 strings) and fmm rational text ("," and "|").
"""
import re
import sys


def w_keep(n: int) -> list[bool]:
    """Per packed w position (lo <= hi, sym_idx order): True if off-diagonal."""
    return [lo != hi for lo in range(n) for hi in range(lo, n)]


def main() -> int:
    if len(sys.argv) != 4:
        print(__doc__, file=sys.stderr)
        return 2
    op, n, path = sys.argv[1], int(sys.argv[2]), sys.argv[3]
    if len(op) != 2 or "w" not in op:
        print("OP must contain w (wt, uw, sw, ww, wg)", file=sys.stderr)
        return 2
    # Kinds of the A and B modes: Xt packs A and B as X; XY packs A as X and B as Y. C is never w.
    ka, kb = (op[0], op[0]) if op[1] == "t" else (op[0], op[1])
    newop = op.replace("w", "k")
    keep = w_keep(n)
    src = path.rsplit("/", 1)[-1]
    header, out_terms = [], []
    for line in open(path, encoding="utf-8").read().splitlines():
        if re.match(r"^# (name|rank|source)=", line):
            continue
        if line.startswith("shape="):
            header.append(f"# source=diagonal-zeroing projection of {src} (D = 0, code/zero_diag_w_to_k.py)")
            header.append(f"shape={newop}{n}")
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
        res, ok = [], True
        for d, kind in enumerate((ka, kb, None)):
            cells = [c.strip() for c in facs[d].split(",")] if rational else list(facs[d])
            if kind == "w":
                if len(cells) != len(keep):
                    print(f"factor {d} has {len(cells)} entries, expected {len(keep)} for w{n}", file=sys.stderr)
                    return 1
                cells = [c for c, k in zip(cells, keep) if k]
            if all(x in ("0", "0/1", "") for x in cells):
                ok = False
            res.append(",".join(cells) if rational else "".join(cells))
        if ok:
            out_terms.append((" | " if rational else " ").join(res))
    print("\n".join(header))
    for i, t in enumerate(out_terms):
        print(f"{i}: {t}")
    print(f"projected {op}{n} -> {newop}{n} (D = 0): rank {len(out_terms)}", file=sys.stderr)
    return 0


if __name__ == "__main__":
    sys.exit(main())
