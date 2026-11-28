#!/usr/bin/env python3
"""Compact table from `ncu --import X.ncu-repz --csv --page raw` files written by code/profile_ncu.sh.

  code/ncu_summary.py WALKS:STEPS FILE.csv [...]      (WALKS may be given per file as FILE.csv@WALKS)

Per profile: kernel time, warp instructions per walk step (steps = walks * launch steps, exact),
registers, waves, theoretical/achieved occupancy, issue activity and the stall reasons in cycles
per issued instruction.
"""
import csv
import sys

STALLS = ["wait", "short_scoreboard", "not_selected", "math_pipe_throttle", "no_instruction",
          "branch_resolving", "dispatch_stall", "long_scoreboard", "mio_throttle"]


def load(path):
    r = list(csv.reader(open(path)))
    return dict(zip(r[0], r[2]))


walks0, steps = (int(x) for x in sys.argv[1].split(":"))
cols = ["profile", "ms", "inst/step", "regs", "waves", "occ th/ach %", "issue %"] + STALLS
print("| " + " | ".join(cols) + " |")
print("|" + "---|" * len(cols))
for arg in sys.argv[2:]:
    path, _, w = arg.partition("@")
    walks = int(w) if w else walks0
    m = load(path)
    f = lambda k: float(m[k])
    row = [path.rsplit("/", 1)[-1][:-4], "%.1f" % f("gpu__time_duration.sum"),
           "%.0f" % (f("smsp__inst_executed.sum") / (walks * steps)),
           m["launch__registers_per_thread"], m["launch__waves_per_multiprocessor"],
           "%.0f / %.0f" % (f("sm__maximum_warps_per_active_cycle_pct"), f("sm__warps_active.avg.pct_of_peak_sustained_active")),
           "%.0f" % f("smsp__issue_active.avg.pct_of_peak_sustained_active")]
    row += ["%.2f" % f(f"smsp__average_warps_issue_stalled_{s}_per_issue_active.ratio") for s in STALLS]
    print("| " + " | ".join(row) + " |")
