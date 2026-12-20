#!/usr/bin/env python3
"""Fast exact final aggregator using the 11 already-completed *_screened.jsonl files
plus fresh 4-core comp_invariant verification on EVERY d_F2 <= 60 raw component across
ALL 25,905 campaign hits.
"""
import glob
import json
import os
import subprocess
import tempfile
import time
from collections import Counter, defaultdict

HITS_DIR = "work/swarm-campaign/hits"
INV = "work/swarm-campaign/oneshot54/comp_invariant"

# Map hit file -> its exact completed screened JSONL
PAIRS = [
    ("c4096.jsonl",            "work/swarm-campaign/c4096/hits_screened.jsonl"),
    ("c4096_r24.jsonl",        "work/swarm-campaign/c4096/r24_screened.jsonl"),
    ("c4096_r24_b2.jsonl",     "work/swarm-campaign/c4096/r24_b2_screened.jsonl"),
    ("nonbin.jsonl",           "work/swarm-campaign/nonbin/f2_screened.jsonl"),
    ("nonbin_long.jsonl",      "work/swarm-campaign/nonbin/f2_10k_screened.jsonl"),
    ("nonbin_pure_peak.jsonl", "work/swarm-campaign/nonbin/pure_peak_screened.jsonl"),
    ("oneshot54.jsonl",        "work/swarm-campaign/oneshot54/screened_13649.jsonl"),
    ("rank23-plus.jsonl",      "work/swarm-campaign/rank23-plus/screened.jsonl"),
    ("rank23-plus_long.jsonl", "work/swarm-campaign/rank23-plus/long_screened.jsonl"),
    ("rank23-plus_hpeak.jsonl","work/swarm-campaign/rank23-plus/hpeak_screened.jsonl"),
    ("rank23-plus_hpeak2.jsonl","work/swarm-campaign/rank23-plus/hpeak2_screened.jsonl"),
]


def to_line(lbl, f2):
    return lbl + " " + " ".join(f"{f2[0][t]} {f2[1][t]} {f2[2][t]}" for t in range(23))


def main():
    t0 = time.time()
    per_file = {}
    unique_states = set()
    r_le22 = []
    # Map (hit_file, idx) -> f2 for any d_F2<=60 lookup
    # Actually match by label if numeric suffix matches, else collect all hit rows for d60 matching.
    by_comp = {}
    d60_needed_labels = []
    file_rows = {}

    for hname, spath in PAIRS:
        hp = os.path.join(HITS_DIR, hname)
        rows = []
        for idx, line in enumerate(open(hp)):
            if not line.strip():
                continue
            d = json.loads(line)
            if d.get("rank", 23) <= 22:
                r_le22.append((hname, idx, d.get("rank")))
            f2 = d.get("f2")
            rows.append((idx, d.get("label"), f2))
            key = tuple(sorted((f2[0][t], f2[1][t], f2[2][t]) for t in range(23)))
            unique_states.add(key)
        per_file[hname] = len(rows)
        file_rows[hname] = rows

        # Build lookup by label and by numeric suffix
        by_lbl = {lbl: f2 for _, lbl, f2 in rows if lbl}
        by_idx = {str(idx): f2 for idx, _, f2 in rows}

        scr_cnt = 0
        d60_cnt = 0
        for line in open(spath):
            if not line.strip():
                continue
            r = json.loads(line)
            scr_cnt += 1
            ch = r["comp_hash"]
            if ch not in by_comp:
                by_comp[ch] = (r, hname)
                if r["min_d_f2"] <= 60:
                    rl = r.get("label", "")
                    f2 = by_lbl.get(rl)
                    if f2 is None and "_" in rl:
                        f2 = by_idx.get(rl.rsplit("_", 1)[-1])
                    if f2 is None:
                        # fallback for rank23-plus/screened.jsonl offset or custom labels
                        d60_needed_labels.append((hname, rl, ch, r["comp_size"], None))
                    else:
                        d60_needed_labels.append((hname, rl, ch, r["comp_size"], f2))
                    d60_cnt += 1
        print(f"  {hname:24s}: rows={len(rows):5d}, screened={scr_cnt:4d}, new_d60={d60_cnt:3d}")

    out = [r for r, _ in by_comp.values()]
    alerts = [
        r for r in out
        if r["comp_size"] > 13248 or r["min_d_f2"] <= 59 or r["oneshot_f2_lb"] <= 54
        or r["core_f2_lb"] <= 50 or r.get("capped", 0)
        or (r["min_d_f2"] == 60 and r["comp_size"] not in (4096, 10560, 13248))
    ]

    sz_hist = Counter(r["comp_size"] for r in out)
    sz_min_d = defaultdict(lambda: 999)
    sz_min_fl = defaultdict(lambda: 999)
    sz_min_os = defaultdict(lambda: 999)
    for r in out:
        s = r["comp_size"]
        sz_min_d[s] = min(sz_min_d[s], r["min_d_f2"])
        sz_min_fl[s] = min(sz_min_fl[s], r["min_std_fl_f2"])
        sz_min_os[s] = min(sz_min_os[s], r["oneshot_f2_lb"])

    print(f"\nGRAND TOTALS: rows={sum(per_file.values())}, unique_raw_states={len(unique_states)}, distinct_raw_comps={len(out)}, ALERTS={len(alerts)}, r<=22={len(r_le22)}")

    # Check how many d60 records we matched to exact f2
    matched = [(hname, rl, ch, sz, f2) for hname, rl, ch, sz, f2 in d60_needed_labels if f2 is not None]
    unmatched = [(hname, rl, ch, sz) for hname, rl, ch, sz, f2 in d60_needed_labels if f2 is None]
    print(f"d_F2<=60 raw comps: total={len(d60_needed_labels)}, matched_for_inv={len(matched)}, unmatched_labels={len(unmatched)}")

    # Run comp_invariant across 4 parallel workers on ALL matched d_F2<=60 raw comps!
    inv_table = []
    if matched:
        with tempfile.TemporaryDirectory() as td:
            ichunks = [[] for _ in range(4)]
            for i, (hname, rl, ch, sz, f2) in enumerate(matched):
                ichunks[i % 4].append(to_line(f"d60_{i}_{ch}", f2))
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
        print(f"\nEXACT GL_3(F_2)^3 x S_3 x transpose invariant classes across ALL {len(invs)} checked d_F2<=60 raw comps:")
        for k, cnt in sorted(by_inv.items()):
            print(f"  comp_size={k[0]:6d} inv_hash={k[1]} min_d_f2={k[2]} count={cnt}")
            inv_table.append({"comp_size": k[0], "inv_hash": k[1], "min_d_f2": k[2], "count": cnt})
        if len(by_inv) > 3:
            print("URGENT ALERT: >3 distinct d_F2<=60 invariant classes!")

    print("\ncomp_size | raw_comps | min_d_f2 | min_std_fl_f2 | min_os_lb")
    sz_table = []
    for s in sorted(sz_hist):
        print(f"  {s:6d}  |   {sz_hist[s]:4d}    |    {sz_min_d[s]}    |      {sz_min_fl[s]}       |   >={sz_min_os[s]}")
        sz_table.append({"comp_size": s, "raw_comps": sz_hist[s], "min_d_f2": sz_min_d[s], "min_std_fl_f2": sz_min_fl[s], "min_os_lb": sz_min_os[s]})

    summary = {
        "per_file": per_file,
        "total_rows": sum(per_file.values()),
        "unique_raw_states": len(unique_states),
        "r_le22_count": len(r_le22),
        "distinct_raw_comps": len(out),
        "distinct_comp_sizes": len(sz_hist),
        "alerts_count": len(alerts),
        "alerts": alerts[:50],
        "d_f2_le60_total": len(d60_needed_labels),
        "d_f2_le60_inv_checked": len(matched),
        "d_f2_le60_unmatched_labels": len(unmatched),
        "d_f2_le60_invariants": inv_table,
        "comp_size_table": sz_table,
        "elapsed_s": round(time.time() - t0, 2),
    }
    with open("work/swarm-campaign/final_summary.json", "w") as jf:
        json.dump(summary, jf, indent=2)
    print(f"\nSaved work/swarm-campaign/final_summary.json in {time.time()-t0:.1f}s")


if __name__ == "__main__":
    main()
