#!/usr/bin/env python3
"""Aggregate the campaign's tracked results into one compact metrics file.

Writes results/final_metrics.json with:
  * Wave 1 per (format, policy) means and the run-to-run reproducibility of
    reductions per 1e9 flips (first run vs rerun);
  * Wave 2b paired comparisons per (policy, format): original record versus an
    elementary-shear seed and a sign-only (diag) seed at identical search
    parameters and identical seeds, plus the equivariance test and the
    record-to-record seed spread;
  * verification status and GPU kernel time per wave.
"""

from __future__ import annotations

import argparse
import json
import statistics
from collections import defaultdict
from pathlib import Path


def load(path: Path) -> list[dict]:
    if not path.exists():
        return []
    rows = [json.loads(l) for l in path.read_text(encoding="utf-8").splitlines() if l.strip()]
    # A label is only unique within one policy (the same trial id was reused when a
    # second supervisor ran the same wave with a different policy), so the dedup key
    # includes the policy and the flag word.
    dedup: dict[str, dict] = {}
    for r in rows:
        key = "|".join(
            [
                str(r.get("label", json.dumps(r, sort_keys=True))),
                str(r.get("policy")),
                str(r.get("flags")),
                str(r.get("utc")),
            ]
        )
        dedup[key] = r
    return list(dedup.values())


def cell_metrics(rows: list[dict], key: str) -> dict:
    out: dict[str, dict] = {}
    groups = defaultdict(list)
    for r in rows:
        if not r.get("engine_summary"):
            continue
        groups[(r["fmt"], r[key])].append(r)
    for (fmt, pol), rs in sorted(groups.items()):
        eng = [r["engine_summary"] for r in rs]
        flips = sum(e.get("flips") or 0 for e in eng)
        out[f"{fmt}/{pol}"] = {
            "trials": len(rs),
            "reductions_per_1e9_flips": round(1e9 * sum(e.get("reductions") or 0 for e in eng) / flips, 2) if flips else None,
            "plus_per_1e9_flips": round(1e9 * sum(e.get("plus") or 0 for e in eng) / flips, 2) if flips else None,
            "misses_per_1e6_flips": round(1e6 * sum(e.get("misses") or 0 for e in eng) / flips, 3) if flips else None,
            "resets": sum(e.get("resets") or 0 for e in eng),
            "total_flips": flips,
            "mean_flips_per_s": round(statistics.fmean(e.get("flips_per_s") or 0 for e in eng)),
            "kernel_seconds": round(sum(e.get("kernel_seconds") or 0 for e in eng), 2),
            "best_final_rank": min(r["final_rank"] for r in rs),
            "any_rank_improvement": any(r.get("rank_delta", 0) > 0 for r in rs),
            "all_mismatches_0": all((r.get("verification") or {}).get("mismatches") == 0 for r in rs),
        }
    return out


def start_view(r: dict) -> dict:
    return {
        "status": r["status"],
        "start_rank": r["start_rank"],
        "final_rank": r.get("final_rank"),
        "reductions_per_1e9_flips": r.get("reductions_per_1e9_flips"),
        "flips": (r.get("engine_summary") or {}).get("flips"),
        "kernel_seconds": (r.get("engine_summary") or {}).get("kernel_seconds"),
        "start_canonical_key": r.get("start_canonical_key"),
        "mismatches": (r.get("verification") or {}).get("mismatches"),
    }


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--run", required=True, help="campaign run directory")
    args = ap.parse_args()
    R = Path(args.run)

    rerun = [r for r in load(R / "results/wave1_trials_rerun.jsonl") if r.get("phase") == "wave1"]
    first = [r for r in load(R / "results/wave1_trials_first_run.jsonl") if r.get("phase") == "wave1"]
    wave2b = [r for r in load(R / "results/wave2b_trials.jsonl") if r.get("phase") == "wave2b"]

    out: dict = {
        "wave1_rerun_cells": cell_metrics(rerun, "policy"),
        "wave1_first_run_cells": cell_metrics(first, "policy"),
    }

    rep = {}
    by_key = {(r["fmt"], r["policy"], r["seed"]): r for r in first}
    for r in rerun:
        ref = by_key.get((r["fmt"], r["policy"], r["seed"]))
        a, b = r.get("reductions_per_1e9_flips"), ref and ref.get("reductions_per_1e9_flips")
        if not ref or a is None or not b:
            continue
        rep[f"{r['fmt']}/{r['policy']}/s{r['seed']}"] = {
            "rerun": a,
            "first_run": b,
            "relative_difference_percent": round(100.0 * (a - b) / b, 2),
            "same_final_rank": r["final_rank"] == ref["final_rank"],
        }
    out["wave1_reproducibility"] = rep
    if rep:
        diffs = [abs(v["relative_difference_percent"]) for v in rep.values()]
        out["wave1_reproducibility_summary"] = {
            "pairs": len(rep),
            "median_abs_relative_difference_percent": round(statistics.median(diffs), 3),
            "max_abs_relative_difference_percent": round(max(diffs), 3),
        }

    pairs: dict[str, dict] = {}
    for pol in sorted({str(r.get("policy")) for r in wave2b}):
        pol_rows_all = [r for r in wave2b if str(r.get("policy")) == pol]
        for fmt in sorted({r["fmt"] for r in pol_rows_all}):
            rows = [r for r in pol_rows_all if r["fmt"] == fmt]
            by = {(r["start_kind"], r["seed"]): r for r in rows}
            seeds = sorted({r["seed"] for r in rows})
            s0 = seeds[0]
            rec = by.get(("record", s0))
            entry: dict = {"policy": pol, "seed": s0, "starts": {}}
            for kind in ("record", "shear1", "diag"):
                r = by.get((kind, s0))
                if r:
                    entry["starts"][kind] = start_view(r)
            if rec:
                for kind in ("shear1", "diag"):
                    r = by.get((kind, s0))
                    base = rec.get("reductions_per_1e9_flips")
                    if not r or not base:
                        continue
                    entry[f"{kind}_vs_record_percent"] = round(
                        100.0 * ((r.get("reductions_per_1e9_flips") or 0) - base) / base, 2
                    )
            dg = by.get(("diag", s0))
            if rec and dg:
                e1 = rec.get("engine_summary") or {}
                e2 = dg.get("engine_summary") or {}
                differing = sorted(k for k in (set(e1) & set(e2)) if e1[k] != e2[k])
                entry["equivariance_diag_vs_record"] = {
                    "n_differing_counters": len(differing),
                    "differing_counters": differing,
                }
            r2 = by.get(("record", seeds[-1])) if len(seeds) > 1 else None
            base = rec.get("reductions_per_1e9_flips") if rec else None
            if r2 and base:
                entry["seed_spread_percent"] = round(
                    100.0 * abs((r2.get("reductions_per_1e9_flips") or 0) - base) / base, 2
                )
            pairs[f"{fmt}/{pol}"] = entry
    out["wave2b_paired"] = pairs

    out["gpu_kernel_seconds"] = {
        "wave1_rerun": round(sum((r["engine_summary"] or {}).get("kernel_seconds") or 0 for r in rerun), 2),
        "wave1_first_run": round(sum((r["engine_summary"] or {}).get("kernel_seconds") or 0 for r in first), 2),
        "wave2b": round(sum((r["engine_summary"] or {}).get("kernel_seconds") or 0 for r in wave2b), 2),
    }
    out["trials_total"] = len(rerun) + len(first) + len(wave2b)
    out["trials_verified_mismatches_0"] = sum(
        1 for r in rerun + first + wave2b if (r.get("verification") or {}).get("mismatches") == 0
    )

    (R / "results/final_metrics.json").write_text(json.dumps(out, indent=2) + "\n", encoding="utf-8")
    print(json.dumps(out, indent=2))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
