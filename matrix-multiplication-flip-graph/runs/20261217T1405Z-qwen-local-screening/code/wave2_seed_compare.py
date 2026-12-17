#!/usr/bin/env python3
"""Wave 2b - do exact tensor-preserving transformed seeds search differently?

For each format the campaign record and two transformed seeds of the SAME tensor
and SAME rank (one elementary shear, one diagonal sign transform) are walked with
identical parameters and paired random seeds under the best Wave 1 policy.

Trial layout (4 per format, 8 x 45 s):
  1. record          seed 1
  2. shear1 seed     seed 1     <- same-seed pair with trial 1: isolates the
  3. diag  seed      seed 1        effect of the exact symmetry transform
  4. record          seed 2     <- measures the pure seed-to-seed spread

If trial 1 and trial 3 produce identical engine counters, the walk dynamics are
equivariant under that exact tensor symmetry and a sign-only transform is not a
useful diversification; if they differ, the diversification is real.
"""

from __future__ import annotations

import argparse
import json
import sys
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from fmm_trial import log, run_trial  # noqa: E402
from wave2_seed_diversify import canonical_key, parse_scheme  # noqa: E402

FORMATS = {
    "uu6": ("uu", 6, 49),
    "ug7": ("ug", 7, 159),
}
POLICIES = {"A": 9, "B": 1597, "C": 132669}


def scheme_key(path: Path, n: int) -> str:
    _, terms = parse_scheme(path, n)
    return canonical_key(terms)


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--fmm", required=True)
    ap.add_argument("--work", required=True)
    ap.add_argument("--results", required=True)
    ap.add_argument("--records", required=True, help="dir with tracked record schemes")
    ap.add_argument("--transformed", required=True, help="dir with accepted transformed seeds")
    ap.add_argument("--policy", default="A", choices=sorted(POLICIES))
    ap.add_argument("--seconds", type=int, default=45)
    ap.add_argument("--walks", type=int, default=1024)
    ap.add_argument("--slack", type=int, default=6)
    ap.add_argument("--plateau", type=int, default=20000)
    ap.add_argument("--seed-base", type=int, default=93001)
    ap.add_argument("--budget-seconds", type=int, default=780)
    args = ap.parse_args()

    seeds = [args.seed_base, args.seed_base + 1]
    # Chosen from results/wave2_transforms_accepted.jsonl: for each format the
    # shear1 candidate with the lowest coefficient sparsity, and the sign-only
    # control candidate (nnz identical to the record).
    chosen = {
        "uu6": {
            "record": f"{args.records}/uu6_r49_zt.scheme.txt",
            "shear1": f"{args.transformed}/uu6/valid/uu6_s1_p3_q4_s+1.scheme.txt",
            "diag": f"{args.transformed}/uu6/valid/uu6_diag_100000.scheme.txt",
        },
        "ug7": {
            "record": f"{args.records}/ug7_r159_zt.scheme.txt",
            "shear1": f"{args.transformed}/ug7/valid/ug7_s1_p1_q5_s+1.scheme.txt",
            "diag": f"{args.transformed}/ug7/valid/ug7_diag_1000000.scheme.txt",
        },
    }

    plan: list[tuple[str, str, int]] = []
    for fmt in ("uu6", "ug7"):
        op, n, rank = FORMATS[fmt]
        plan += [
            (fmt, "record", seeds[0]),
            (fmt, "shear1", seeds[0]),
            (fmt, "diag", seeds[0]),
            (fmt, "record", seeds[1]),
        ]

    out_jsonl = Path(args.results)
    out_jsonl.parent.mkdir(parents=True, exist_ok=True)
    flags = POLICIES[args.policy]
    start_wall = time.time()
    with out_jsonl.open("a", encoding="utf-8") as sink:
        for idx, (fmt, kind, seed) in enumerate(plan):
            if time.time() - start_wall > args.budget_seconds:
                log(f"BUDGET EXCEEDED after {idx} trials")
                break
            op, n, rank = FORMATS[fmt]
            path = Path(chosen[fmt][kind])
            if not path.exists():
                log(f"SKIP {fmt} {kind}: missing {path}")
                continue
            out_dir = Path(args.work) / "wave2b" / f"{idx:02d}_{fmt}_{kind}_s{seed}"
            log(f"TRIAL {idx + 1}/{len(plan)} {fmt} start={kind} flags={flags} seed={seed} {args.seconds}s")
            rec = run_trial(
                fmm=args.fmm,
                op=op,
                n=n,
                fmt=fmt,
                start_scheme=path,
                start_rank=rank,
                flags=flags,
                seed=seed,
                seconds=args.seconds,
                walks=args.walks,
                slack=args.slack,
                plateau=args.plateau,
                out_dir=out_dir,
                label=f"wave2b-{idx:02d}-{fmt}-{kind}-s{seed}",
            )
            rec["phase"] = "wave2b"
            rec["policy"] = args.policy
            rec["start_kind"] = kind
            try:
                rec["start_canonical_key"] = scheme_key(path, n)
            except Exception as exc:  # pragma: no cover - diagnostics only
                rec["start_canonical_key_error"] = str(exc)
            sink.write(json.dumps(rec) + "\n")
            sink.flush()
            eng = rec.get("engine_summary") or {}
            log(
                f"  -> {rec['status']} start={rec['start_rank']} final={rec.get('final_rank')} "
                f"flips={eng.get('flips')} red/1e9={rec.get('reductions_per_1e9_flips')} "
                f"key={rec.get('start_canonical_key')}"
            )
    log("wave2b finished")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
