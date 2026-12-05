#!/usr/bin/env python3
"""Project a square triangular-times-general scheme ugN (U_{NxN} upper * G_{NxN}) onto ug{m}x{N}.

Pick an m-subset I of {0..N-1}. Keep U[i,j] for i, j in I, the rows j in I of G across all N columns, and
the output rows i in I. Then C[i,k] = sum_{j in I, j >= i} U[i,j] G[j,k] for i in I is exactly ug{m}x{N},
with I mapped to 0..m-1 in order. Every restricted term whose A-, B- or C-factor vanishes is dropped, so
the result is an exact Z_T scheme whose B/C columns are coupled across all N columns (unlike stacked
block copies of ug{m}).

Usage: python3 code/proj_ug_rect.py SCHEME m [--out DIR] [--keep K] [--fmm FMM]
Scans all C(N, m) subsets and writes the K lowest-rank projections that verify (mismatches=0).
"""
import argparse
import itertools
import re
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]


def ut_idx(n, i, j):
    return i * n - i * (i - 1) // 2 + (j - i)


def parse(path):
    shape, terms = None, []
    for line in Path(path).read_text().splitlines():
        s = line.strip()
        if s.startswith("shape="):
            shape = s.split("=", 1)[1]
            continue
        m = re.match(r"^\d+:\s*(\S+)\s+(\S+)\s+(\S+)$", s)
        if m:
            terms.append(m.groups())
    return shape, terms


def project(terms, n, idx):
    m = len(idx)
    pos = {v: k for k, v in enumerate(idx)}
    amap = {ut_idx(n, i, j): ut_idx(m, pos[i], pos[j]) for i in idx for j in idx if i <= j}
    rmap = {j * n + k: pos[j] * n + k for j in idx for k in range(n)}
    na, nb = m * (m + 1) // 2, m * n
    out = []
    for a, b, c in terms:
        fa, fb, fc = ["0"] * na, ["0"] * nb, ["0"] * nb
        for src, dst in amap.items():
            fa[dst] = a[src]
        for src, dst in rmap.items():
            fb[dst] = b[src]
            fc[dst] = c[src]
        if all(x == "0" for x in fa) or all(x == "0" for x in fb) or all(x == "0" for x in fc):
            continue
        out.append(("".join(fa), "".join(fb), "".join(fc)))
    return out


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("scheme")
    ap.add_argument("m", type=int)
    ap.add_argument("--out", default=str(ROOT / "work/raw/proj-ug-rect"))
    ap.add_argument("--keep", type=int, default=3)
    ap.add_argument("--fmm", default=str(ROOT / "work/builds/cargo-v19/release/fmm"))
    a = ap.parse_args()
    shape, terms = parse(a.scheme)
    mm = re.fullmatch(r"ug(\d+)", shape or "")
    if not mm:
        sys.exit(f"need a square ugN Z_T scheme, got shape={shape}")
    n = int(mm.group(1))
    if any(set(x) - set("+-0") for t in terms for x in t):
        sys.exit("only Z_T (+-0) schemes are supported")
    res = sorted((len(p), idx, p) for idx in itertools.combinations(range(n), a.m) for p in [project(terms, n, idx)])
    ranks = [r for r, _, _ in res]
    print(f"# {Path(a.scheme).name}: ug{n} rank {len(terms)} -> ug{a.m}x{n} over {len(res)} subsets: "
          f"min {min(ranks)}, median {sorted(ranks)[len(ranks) // 2]}, max {max(ranks)} "
          f"(naive {a.m * (a.m + 1) // 2 * n})")
    out = Path(a.out)
    out.mkdir(parents=True, exist_ok=True)
    seen = set()
    kept = 0
    for r, idx, p in res:
        key = tuple(sorted(p))
        if key in seen:
            continue
        seen.add(key)
        name = f"ug{a.m}x{n}_r{r}_proj_" + "".join(map(str, idx))
        f = out / f"{name}.zt.txt"
        lines = [f"# name={name}", f"# rank={r}", "# field=ZT",
                 f"# source=proj_ug_rect.py from {Path(a.scheme).name} rows/cols I={list(idx)}", f"shape=ug{a.m}x{n}"]
        lines += [f"{t}: {x} {y} {z}" for t, (x, y, z) in enumerate(p)]
        f.write_text("\n".join(lines) + "\n")
        v = subprocess.run([a.fmm, "verify", str(f)], capture_output=True, text=True)
        ok = v.returncode == 0 and "over" in v.stdout
        print(f"{r}\tI={list(idx)}\t{'ok' if ok else 'VERIFY-FAIL ' + (v.stdout + v.stderr).strip()[:120]}\t{f}")
        if not ok:
            f.unlink()
            continue
        kept += 1
        if kept >= a.keep:
            break


if __name__ == "__main__":
    main()
