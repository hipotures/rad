#!/usr/bin/env python3
"""Flips-to-target statistics of quality runs (bench_variants.sh JSON lines).

  code/quality_stats.py BASE_VARIANT FILE.jsonl [...]

Per variant: seeds, median/mean flips to target (1e9), median time, and a two-sided permutation
test (20,000 shuffles) of flips to target against BASE_VARIANT. Runs without target count as missing.
"""
import collections
import json
import random
import statistics as st
import sys

base, files = sys.argv[1], sys.argv[2:]
fl, tt = collections.defaultdict(dict), collections.defaultdict(dict)
for f in files:
    for line in open(f):
        d = json.loads(line)
        v = d["variant"].replace("v5-smem", "smem").replace("v6-smem", "smem")
        if d["time_to_target_s"]:
            fl[v][d["seed"]] = d["flips"] / 1e9
            tt[v][d["seed"]] = d["time_to_target_s"]


def perm(a, b, n=20000):
    obs = abs(st.mean(a) - st.mean(b))
    pool, k, hits = a + b, len(a), 0
    rnd = random.Random(1)
    for _ in range(n):
        rnd.shuffle(pool)
        hits += abs(st.mean(pool[:k]) - st.mean(pool[k:])) >= obs
    return hits / n


print(f"| variant | seeds | median flips to target | mean | median time | p vs {base} |")
print("|---|---|---|---|---|---|")
for v in fl:
    a = list(fl[v].values())
    p = "-" if v == base else "%.3f" % perm(a, list(fl[base].values()))
    print(f"| {v} | {len(a)} | {st.median(a):.1f}e9 | {st.mean(a):.1f}e9 | {st.median(tt[v].values()):.1f} s | {p} |")
