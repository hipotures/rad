#!/usr/bin/env python3
"""Aggregate rank-23 hits from work/swarm-campaign/hits/*.jsonl, deduplicate via screen_f2,
and flag any component outside the 188 seen in the baseline census.
"""
import glob
import json
import os
import subprocess
import sys

BASELINE = "runs/20261220T2156Z-swarm-census/results/oneshot54/screen_all_results.jsonl"
SCREEN = "work/swarm-oneshot54/screen_f2"
HITS_GLOB = "work/swarm-campaign/hits/*.jsonl"


def load_known_hashes():
    known = set()
    if os.path.exists(BASELINE):
        for line in open(BASELINE):
            if line.strip():
                d = json.loads(line)
                known.add(d["comp_hash"])
    return known


def main():
    paths = sorted(glob.glob(HITS_GLOB))
    if not paths:
        print("No hit files found matching", HITS_GLOB)
        return
    seeds = []
    per_file = {}
    urgent = []
    for p in paths:
        cnt = 0
        for idx, line in enumerate(open(p)):
            line = line.strip()
            if not line:
                continue
            d = json.loads(line)
            if d.get("rank", 23) <= 22:
                urgent.append((p, idx, d.get("rank")))
            f2 = d.get("f2")
            if not f2 or len(f2) != 3 or len(f2[0]) != 23:
                continue
            label = f"{os.path.basename(p).replace('.jsonl','')}_{idx}"
            seeds.append(label + " " + " ".join(f"{f2[0][t]} {f2[1][t]} {f2[2][t]}" for t in range(23)))
            cnt += 1
        per_file[p] = cnt

    print("Input hit counts:", per_file, f"(total={len(seeds)})")
    if urgent:
        print("URGENT r<=22 HITS:", urgent)
    if not seeds:
        return

    proc = subprocess.run([SCREEN], input="\n".join(seeds) + "\n", text=True, capture_output=True, check=True)
    known = load_known_hashes()
    out = [json.loads(l) for l in proc.stdout.splitlines() if l.strip()]
    novel = [r for r in out if r["comp_hash"] not in known]
    alerts = [
        r for r in out
        if r["comp_size"] > 13248
        or r["min_d_f2"] <= 59
        or r["oneshot_f2_lb"] <= 54
        or r["core_f2_lb"] <= 50
        or (r["min_d_f2"] == 60 and r["comp_size"] not in (4096, 10560, 13248))
    ]
    print(f"Distinct raw comps={len(out)}, novel_vs_188_census={len(novel)}, ALERTS={len(alerts)}")
    from collections import Counter
    print("comp_size hist:", sorted(Counter(r["comp_size"] for r in out).items()))
    if novel:
        print("Novel comps:")
        for r in novel[:30]:
            print(" ", r)
    if alerts:
        print("ALERTS:")
        for r in alerts:
            print(" ", r)


if __name__ == "__main__":
    main()
