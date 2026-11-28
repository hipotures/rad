#!/usr/bin/env python3
"""Top source lines of an `ncu --page source --csv --print-source cuda,sass` export.

  code/ncu_lines.py SOURCE.csv STEPS [TOP]     STEPS = walks * launch steps (warp steps)

Aggregates the per-line rows (Address "-") over all files, prints stall samples (share of all),
warp instructions per step and the source text.
"""
import csv
import sys

path, steps = sys.argv[1], int(sys.argv[2])
top = int(sys.argv[3]) if len(sys.argv) > 3 else 25
rows, fname = [], None
for r in csv.reader(open(path)):
    if r and r[0] == "File Path":
        fname = r[1].rsplit("/", 1)[-1]
    elif len(r) > 7 and r[0].isdigit() and r[2] == "-":
        rows.append((int(r[4] or 0), int(r[7] or 0), fname, int(r[0]), r[1].strip()))
tot_s = sum(x[0] for x in rows)
tot_i = sum(x[1] for x in rows)
print(f"total: {tot_i / steps:.0f} warp instructions per step, {tot_s} stall samples")
print("| samples % | inst/step | line | source |\n|---|---|---|---|")
for s, i, f, ln, src in sorted(rows, reverse=True)[:top]:
    print(f"| {100 * s / tot_s:.1f} | {i / steps:.1f} | {f}:{ln} | `{src[:70]}` |")
