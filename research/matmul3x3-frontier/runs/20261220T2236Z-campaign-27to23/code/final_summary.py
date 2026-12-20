#!/usr/bin/env python3
"""One-shot final aggregator for all work/swarm-campaign/hits/*.jsonl files.

Produces:
- Total hits & distinct raw comp_hash count across all hit files
- Full comp_size spectrum and exact comp_size -> min_d_f2 scaling table
- ALERTS count (r<=22, comp_size>13248, min_d_f2<=59, d60 outside {4096,10560,13248},
  oneshot_f2_lb<=54, core_f2_lb<=50, capped)
- Exact GL_3(F_2)^3 x S_3 x transpose invariant check of EVERY d_F2<=60 raw component
  against the 3 reference classes (Class 0: 10560, Class 1: 13248, c4096: 4096)!
"""
import glob
import json
import os
import subprocess
import tempfile
from collections import Counter, defaultdict

SCREEN = "work/swarm-oneshot54/screen_f2"
INV = "work/swarm-campaign/oneshot54/comp_invariant"
HITS_GLOB = "work/swarm-campaign/hits/*.jsonl"


def to_term_major_line(label, f2):
    return label + " " + " ".join(f"{f2[0][t]} {f2[1][t]} {f2[2][t]}" for t in range(23))


def main():
    paths = sorted(glob.glob(HITS_GLOB))
    per_file = {}
    records = []
    r_le22 = []
    for p in paths:
        cnt = 0
        for idx, line in enumerate(open(p)):
            if not line.strip():
                continue
            d = json.loads(line)
            if d.get("rank", 23) <= 22:
                r_le22.append((p, idx, d.get("rank")))
            f2 = d.get("f2")
            if not f2 or len(f2) != 3 or len(f2[0]) != 23:
                continue
            lbl = f"{os.path.basename(p).replace('.jsonl', '')}_{idx}"
            records.append((lbl, f2))
            cnt += 1
        per_file[os.path.basename(p)] = cnt

    print("Hit files:", per_file, f"(total={len(records)}, r<=22={len(r_le22)})")
    if r_le22:
        print("URGENT r<=22:", r_le22)

    # Deduplicate raw state hashes first to avoid redundant BFS work
    by_state = {}
    for lbl, f2 in records:
        key = tuple(sorted((f2[0][t], f2[1][t], f2[2][t]) for t in range(23)))
        if key not in by_state:
            by_state[key] = (lbl, f2)
    print(f"Unique raw rank-23 states: {len(by_state)}")

    # Run screen_f2 across 4 parallel chunks (strictly <= 4 cores)
    items = list(by_state.values())
    with tempfile.TemporaryDirectory() as td:
        chunks = [[] for _ in range(4)]
        for i, (lbl, f2) in enumerate(items):
            chunks[i % 4].append(to_term_major_line(lbl, f2))
        procs = []
        for ci, lines in enumerate(chunks):
            if not lines:
                continue
            p_in = os.path.join(td, f"in_{ci}.txt")
            p_out = os.path.join(td, f"out_{ci}.jsonl")
            open(p_in, "w").write("\n".join(lines) + "\n")
            procs.append((subprocess.Popen([SCREEN], stdin=open(p_in), stdout=open(p_out, "w")), p_out))
        screened = {}
        for proc, p_out in procs:
            proc.wait()
            for line in open(p_out):
                if line.strip():
                    r = json.loads(line)
                    screened[r["comp_hash"]] = r

    out = list(screened.values())
    alerts = [
        r for r in out
        if r["comp_size"] > 13248 or r["min_d_f2"] <= 59 or r["oneshot_f2_lb"] <= 54
        or r["core_f2_lb"] <= 50 or r["capped"]
        or (r["min_d_f2"] == 60 and r["comp_size"] not in (4096, 10560, 13248))
    ]
    print(f"Distinct raw comps={len(out)}, ALERTS={len(alerts)}")
    sz_hist = Counter(r["comp_size"] for r in out)
    sz_min_d = defaultdict(lambda: 999)
    sz_min_fl = defaultdict(lambda: 999)
    sz_min_os = defaultdict(lambda: 999)
    for r in out:
        s = r["comp_size"]
        sz_min_d[s] = min(sz_min_d[s], r["min_d_f2"])
        sz_min_fl[s] = min(sz_min_fl[s], r["min_std_fl_f2"])
        sz_min_os[s] = min(sz_min_os[s], r["oneshot_f2_lb"])
    print("\ncomp_size -> count | min_d_f2 | min_std_fl_f2 | min_os_lb:")
    for s in sorted(sz_hist):
        print(f"  {s:6d} : {sz_hist[s]:4d} | d={sz_min_d[s]} | fl={sz_min_fl[s]} | os>={sz_min_os[s]}")

    # Exact GL_3(F_2)^3 x S_3 x transpose invariant check on EVERY d_F2<=60 raw comp (4 parallel workers)
    lbl_to_f2 = {lbl: f2 for lbl, f2 in items}
    d60_lines = [to_term_major_line(r["label"], lbl_to_f2[r["label"]]) for r in out if r["min_d_f2"] <= 60]
    inv_table = []
    if d60_lines and os.path.exists(INV):
        with tempfile.TemporaryDirectory() as td:
            ichunks = [[] for _ in range(4)]
            for i, line in enumerate(d60_lines):
                ichunks[i % 4].append(line)
            iprocs = []
            for ci, lines in enumerate(ichunks):
                if not lines:
                    continue
                p_in = os.path.join(td, f"i_in_{ci}.txt")
                p_out = os.path.join(td, f"i_out_{ci}.jsonl")
                open(p_in, "w").write("\n".join(lines) + "\n")
                iprocs.append((subprocess.Popen([INV], stdin=open(p_in), stdout=open(p_out, "w"), stderr=subprocess.DEVNULL), p_out))
            invs = []
            for proc, p_out in iprocs:
                proc.wait()
                for line in open(p_out):
                    if line.strip():
                        invs.append(json.loads(line))
        by_inv = Counter((r["comp_size"], r["inv_hash"], r["min_d_f2"]) for r in invs)
        print(f"\nExact invariant classes across ALL {len(invs)} d_F2<=60 raw comps:")
        for k, cnt in sorted(by_inv.items()):
            print(f"  comp_size={k[0]:6d} inv_hash={k[1]} min_d_f2={k[2]} count={cnt}")
            inv_table.append({"comp_size": k[0], "inv_hash": k[1], "min_d_f2": k[2], "count": cnt})
        if len(by_inv) > 3:
            print("ALERT: >3 distinct d_F2<=60 invariant classes detected!")

    summary_json = {
        "per_file": per_file,
        "total_rows": len(records),
        "r_le22_count": len(r_le22),
        "unique_raw_states": len(by_state),
        "distinct_raw_comps": len(out),
        "alerts_count": len(alerts),
        "alerts": alerts[:50],
        "comp_size_table": [
            {"comp_size": s, "raw_comps": sz_hist[s], "min_d_f2": sz_min_d[s], "min_std_fl_f2": sz_min_fl[s], "min_os_lb": sz_min_os[s]}
            for s in sorted(sz_hist)
        ],
        "d_f2_le60_invariants": inv_table,
    }
    with open("work/swarm-campaign/final_summary.json", "w") as jf:
        json.dump(summary_json, jf, indent=2)
    print("\nSaved work/swarm-campaign/final_summary.json")

    if alerts:
        print("\nALERTS:")
        for r in alerts[:20]:
            print(" ", r)


if __name__ == "__main__":
    main()
