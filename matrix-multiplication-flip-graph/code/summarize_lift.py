#!/usr/bin/env python3
"""Summarize lift.jsonl files written by `fmm gpu --harvest` (one JSON line per tested F2 scheme).

  code/summarize_lift.py LIFT.jsonl [...]      # Markdown table by rank, plus near misses

Columns: tested schemes, general mod-4 pass, ternary mod-4 pass, exact ternary lift, and among
ternary mod-4 passes without a lift the smallest number of violated exact conditions seen.
"""
import collections
import json
import sys

rows = collections.defaultdict(lambda: [0, 0, 0, 0, []])
for path in sys.argv[1:]:
    for line in open(path):
        d = json.loads(line)
        r = rows[d["rank"]]
        r[0] += 1
        r[1] += d["general_mod4"]
        r[2] += d["ternary_mod4"]
        r[3] += d["lifted"]
        if d["ternary_mod4"] and not d["lifted"]:
            r[4].append(d["best_violations"])

print("| rank | tested | general mod 4 | ternary mod 4 | ternary lift | lift rate | near misses (min violations) |")
print("|---|---|---|---|---|---|---|")
for rank in sorted(rows):
    t, g, m, l, miss = rows[rank]
    near = f"{len(miss)} (min {min(miss)})" if miss else "0"
    print(f"| {rank} | {t} | {g} ({100 * g / t:.1f}%) | {m} ({100 * m / t:.2f}%) | {l} | {100 * l / t:.2f}% | {near} |")
