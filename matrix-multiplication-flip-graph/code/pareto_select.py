#!/usr/bin/env python3
"""Track 2 selection: pick the practical Pareto front (adds after CSE, error growth G, maxden) from a pool of
lifted schemes of one format and rank.

usage: python3 code/pareto_select.py FMT RANK DIR [DIR ...] [--maxden 4] [--top 200] [--workers 8]
                                     [--copy-to pareto/schemes/FMT] [--tiebreaks 4]

1. Scan every DIR for files named FMT_rRANK_* (fmm lift output in Z_T or rational text) without full parsing:
   nnz and maxden come from the term lines. Keep files with maxden <= --maxden whose maxden is a power of 2
   (exact in IEEE 754).
2. Deduplicate identical term sets, sort by (nnz, maxden) and audit the --top lowest with code/cse_audit.py
   (CSE additions, G, fmm verify-struct).
3. Print the Pareto front over (adds_cse, G, maxden) among schemes with mismatches=0. With --copy-to, copy
   the front files there as FMT_rRANK_a<adds>_g<G>_d<maxden>.scheme.txt.

Track 2 output never goes to results/ (see collab/DIRECTIVE.md Dual-Track Isolation).
"""
from __future__ import annotations

import argparse
import hashlib
import os
import re
import shutil
import sys
from concurrent.futures import ProcessPoolExecutor
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import cse_audit  # noqa: E402

TERM = re.compile(r"^\d+:\s*(.*)$")


def quick_scan(path: str):
    """(nnz, maxden, digest) of a scheme file, or None if unreadable."""
    nnz, maxden = 0, 1
    terms = []
    try:
        with open(path, encoding="utf-8") as fh:
            for line in fh:
                m = TERM.match(line)
                if not m:
                    continue
                body = m.group(1).strip()
                terms.append(body)
                if "|" in body:
                    for tok in re.split(r"[|,]", body):
                        tok = tok.strip()
                        if not tok or tok == "0" or tok.startswith("0/"):
                            continue
                        nnz += 1
                        if "/" in tok:
                            d = int(tok.split("/", 1)[1])
                            if d > maxden:
                                maxden = d
                else:
                    nnz += sum(1 for c in body if c in "+-")
    except (OSError, ValueError):
        return None
    if not terms:
        return None
    digest = hashlib.sha1("\n".join(sorted(terms)).encode()).hexdigest()
    return nnz, maxden, digest


def audit_one(args):
    path, fmm, tiebreaks = args
    try:
        return cse_audit.audit(Path(path), Path(fmm), tiebreaks)
    except Exception as e:  # noqa: BLE001
        return {"file": Path(path).name, "error": str(e)}


def pareto(rows):
    keys = [(r["adds_cse"], r["G"], r["maxden"]) for r in rows]
    front = []
    for i, k in enumerate(keys):
        dominated = any(all(o[j] <= k[j] for j in range(3)) and o != k for o in keys)
        if not dominated and k not in [keys[f] for f in front]:
            front.append(i)
    return sorted(front, key=lambda i: keys[i])


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("fmt")
    ap.add_argument("rank", type=int)
    ap.add_argument("dirs", nargs="+")
    ap.add_argument("--maxden", type=int, default=4)
    ap.add_argument("--top", type=int, default=200)
    ap.add_argument("--workers", type=int, default=8)
    ap.add_argument("--tiebreaks", type=int, default=4)
    ap.add_argument("--fmm", default=str(cse_audit.DEFAULT_FMM))
    ap.add_argument("--copy-to", default="")
    args = ap.parse_args()

    prefix = f"{args.fmt}_r{args.rank}_"
    files = []
    for d in args.dirs:
        for name in os.listdir(d):
            if name.startswith(prefix) and name.endswith(".txt"):
                files.append(os.path.join(d, name))
    with ProcessPoolExecutor(args.workers) as ex:
        scans = list(ex.map(quick_scan, files, chunksize=256))
    seen, pool = set(), []
    for path, s in zip(files, scans):
        if s is None:
            continue
        nnz, md, dg = s
        if md > args.maxden or (md & (md - 1)) or dg in seen:
            continue
        seen.add(dg)
        pool.append((nnz, md, path))
    pool.sort()
    print(f"# {args.fmt} r{args.rank}: {len(files)} files, {len(pool)} unique with dyadic maxden<={args.maxden}; "
          f"nnz range {pool[0][0] if pool else '-'}..{pool[-1][0] if pool else '-'}; auditing top {min(args.top, len(pool))}",
          file=sys.stderr)
    top = pool[: args.top]
    with ProcessPoolExecutor(args.workers) as ex:
        rows = list(ex.map(audit_one, [(p, args.fmm, args.tiebreaks) for _, _, p in top]))
    for r, (_, _, p) in zip(rows, top):
        r["path"] = p
    bad = [r for r in rows if "error" in r or r.get("mismatches") not in (0, None)]
    ok = [r for r in rows if r not in bad and r.get("mismatches") == 0]
    if bad:
        print(f"# {len(bad)} audited files failed or have mismatches (skipped)", file=sys.stderr)
    if not ok:
        print("# no verified schemes", file=sys.stderr)
        return 1
    best_nnz = min(ok, key=lambda r: (r["nnz"], r["adds_cse"]))
    front = [ok[i] for i in pareto(ok)]
    cols = ["fmt", "rank", "ring", "maxden", "nnz", "shifts", "adds_raw", "adds_cse", "adds_cse_UVW", "G", "G_ratio",
            "extra_per_saved", "file"]
    print("\t".join(["role"] + cols))
    print("\t".join(["min_nnz"] + [cse_audit.fmt_val(best_nnz[c]) for c in cols]))
    for r in front:
        print("\t".join(["front"] + [cse_audit.fmt_val(r[c]) for c in cols]))
    adds = sorted(r["adds_cse"] for r in ok)
    print(f"# adds_cse over the {len(ok)} audited: min {adds[0]}, median {adds[len(adds) // 2]}, max {adds[-1]}; "
          f"min-nnz scheme has adds_cse {best_nnz['adds_cse']}", file=sys.stderr)
    if args.copy_to:
        out = Path(args.copy_to)
        out.mkdir(parents=True, exist_ok=True)
        for r in front:
            dst = out / f"{args.fmt}_r{args.rank}_a{r['adds_cse']}_g{int(round(r['G']))}_d{r['maxden']}.scheme.txt"
            shutil.copyfile(r["path"], dst)
            print(f"# copied {dst}", file=sys.stderr)
    return 0


if __name__ == "__main__":
    sys.exit(main())
