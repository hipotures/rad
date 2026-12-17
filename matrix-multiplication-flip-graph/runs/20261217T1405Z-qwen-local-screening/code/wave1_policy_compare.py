#!/usr/bin/env python3
"""Wave 1 - controlled search policy comparison (RTX 4070 Ti, ring Z_T).

Question: does the advanced ternary search policy (B = 1597: shuffle + burst +
sparse + overlap) or that policy plus Anchor Drift (C = 132669 = 1597 | 131072)
improve exploration and rank reduction compared with the basic policy A = 9 that
the ISSAC N=9/N=10 campaign used (protocol.json: zt_flags 9)?

Design (2 formats x 3 policies x 2 fixed seeds = 12 sequential trials):
  position p in 0..11
    policy = [A, B, C][p mod 3]          -> each policy occupies a balanced third
                                           of the time line (thermal/order control)
    format = kk5 if p even else ul6       -> formats balanced across policies
    seed   = 91001 + (nth occurrence of this format/policy cell)

Every non-schedule parameter (start scheme, walks, slack, plateau, pool-delta,
pool-every, target, trial length) is identical for all 12 trials.

Usage:
  python3 wave1_policy_compare.py --fmm <binary> --work <dir> --results <jsonl> \
      --seedscheme <dir> [--trial-seconds 30] [--walks 1024]
"""

from __future__ import annotations

import argparse
import json
import os
import statistics
import sys
from collections import defaultdict
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from fmm_trial import log, run_trial, utcnow  # noqa: E402

FORMATS = {
    "kk5": ("kk", 5, 45),
    "ul6": ("ul", 6, 76),
}
POLICIES = {"A": 9, "B": 1597, "C": 132669}
POLICY_ORDER = ["A", "B", "C"]


def schedule() -> list[tuple[str, str, int]]:
    """Balanced, time-spread trial schedule (deterministic, see module docstring)."""
    seen: dict[tuple[str, str], int] = defaultdict(int)
    plan: list[tuple[str, str, int]] = []
    for p in range(12):
        pol = POLICY_ORDER[p % 3]
        fmt = "kk5" if p % 2 == 0 else "ul6"
        idx = seen[(fmt, pol)]
        seen[(fmt, pol)] += 1
        plan.append((fmt, pol, 91001 + idx))
    return plan


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--fmm", required=True)
    ap.add_argument("--work", required=True)
    ap.add_argument("--results", required=True, help="per-trial jsonl (tracked)")
    ap.add_argument("--stats", default=None, help="aggregated stats json (default: derived from --results)")
    ap.add_argument("--seedscheme", required=True)
    ap.add_argument("--trial-seconds", type=int, default=30)
    ap.add_argument("--walks", type=int, default=1024)
    ap.add_argument("--slack", type=int, default=6)
    ap.add_argument("--plateau", type=int, default=20000)
    ap.add_argument(
        "--budget-seconds",
        type=int,
        default=900,
        help="hard wall-clock budget for the whole wave (search + verification)",
    )
    args = ap.parse_args()

    seeds = {
        "kk5": Path(args.seedscheme) / "kk5_r45_zt.scheme.txt",
        "ul6": Path(args.seedscheme) / "ul6_r76_zt.scheme.txt",
    }
    out_jsonl = Path(args.results)
    out_jsonl.parent.mkdir(parents=True, exist_ok=True)
    plan = schedule()

    import time

    start_wall = time.time()
    done = 0
    with out_jsonl.open("a", encoding="utf-8") as sink:
        for p, (fmt, pol, seed) in enumerate(plan):
            if time.time() - start_wall > args.budget_seconds:
                log(f"BUDGET EXCEEDED after {done} trials; positions {p}..11 not executed")
                break
            op, n, rank = FORMATS[fmt]
            out_dir = Path(args.work) / "wave1" / f"{p:02d}_{fmt}_{pol}_s{seed}"
            flags = POLICIES[pol]
            log(f"TRIAL {p + 1}/12 pos={p} {fmt} policy={pol} flags={flags} seed={seed}")
            rec = run_trial(
                fmm=args.fmm,
                op=op,
                n=n,
                fmt=fmt,
                start_scheme=seeds[fmt],
                start_rank=rank,
                flags=flags,
                seed=seed,
                seconds=args.trial_seconds,
                walks=args.walks,
                slack=args.slack,
                plateau=args.plateau,
                out_dir=out_dir,
                label=f"wave1-{p:02d}-{fmt}-{pol}-s{seed}",
            )
            rec["phase"] = "wave1"
            rec["position"] = p
            rec["policy"] = pol
            sink.write(json.dumps(rec) + "\n")
            sink.flush()
            os.fsync(sink.fileno())
            done += 1
            eng = rec.get("engine_summary") or {}
            log(
                f"  -> {rec['status']} start={rec['start_rank']} final={rec.get('final_rank')} "
                f"flips={eng.get('flips')} fps={eng.get('flips_per_s')} "
                f"red/1e9={rec.get('reductions_per_1e9_flips')} "
                f"mismatches={(rec.get('verification') or {}).get('mismatches')}"
            )

    # Aggregate per (format, policy) over the executed trials.
    rows = [json.loads(l) for l in out_jsonl.read_text(encoding="utf-8").splitlines() if l.strip()]
    rows = [r for r in rows if r.get("phase") == "wave1" and r.get("engine_summary")]
    cells: dict[tuple[str, str], list[dict]] = defaultdict(list)
    for r in rows:
        cells[(r["fmt"], r["policy"])].append(r)

    stats = {}
    for (fmt, pol), rs in sorted(cells.items()):
        eng0 = [r["engine_summary"] for r in rs]
        stats[f"{fmt}/{pol}"] = {
            "trials": len(rs),
            "policy_flags": POLICIES[pol],
            "seeds": [r["seed"] for r in rs],
            "start_rank": rs[0]["start_rank"],
            "best_final_rank": min(r["final_rank"] for r in rs),
            "any_rank_improvement": any(r["rank_delta"] > 0 for r in rs),
            "mean_reductions_per_1e9_flips": round(
                statistics.fmean(r["reductions_per_1e9_flips"] or 0.0 for r in rs), 3
            ),
            "mean_plus_per_1e9_flips": round(
                statistics.fmean(r["plus_per_1e9_flips"] or 0.0 for r in rs), 3
            ),
            "mean_misses_per_1e6_flips": round(
                statistics.fmean(r["misses_per_1e6_flips"] or 0.0 for r in rs), 3
            ),
            "total_flips": sum(e.get("flips") or 0 for e in eng0),
            "mean_flips_per_s": round(statistics.fmean(e.get("flips_per_s") or 0 for e in eng0)),
            "total_reductions": sum(e.get("reductions") or 0 for e in eng0),
            "total_plus": sum(e.get("plus") or 0 for e in eng0),
            "total_misses": sum(e.get("misses") or 0 for e in eng0),
            "total_resets": sum(e.get("resets") or 0 for e in eng0),
            "kernel_seconds": round(sum(e.get("kernel_seconds") or 0 for e in eng0), 2),
            "all_verified_mismatches_0": all(
                (r.get("verification") or {}).get("mismatches") == 0 for r in rs
            ),
        }

    total_gpu = round(
        sum((r["engine_summary"] or {}).get("kernel_seconds") or 0 for r in rows), 2
    )
    summary = {
        "phase": "wave1",
        "utc": utcnow(),
        "executed_trials": done,
        "planned_trials": 12,
        "trial_seconds": args.trial_seconds,
        "walks": args.walks,
        "slack": args.slack,
        "plateau": args.plateau,
        "gpu_kernel_seconds_total": total_gpu,
        "wall_seconds": round(time.time() - start_wall, 2),
        "cells": stats,
    }
    stats_path = Path(args.stats) if args.stats else out_jsonl.with_name(
        out_jsonl.stem.replace("_trials", "") + "_stats.json"
    )
    if stats_path.resolve() == out_jsonl.resolve():
        raise SystemExit("refusing to write stats over the per-trial results file")
    stats_path.write_text(json.dumps(summary, indent=2) + "\n", encoding="utf-8")
    log(f"wave1 done: {done}/12 trials, gpu kernel {total_gpu}s, stats -> {stats_path}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
