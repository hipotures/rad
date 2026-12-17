#!/usr/bin/env python3
"""Binary-to-source equivalence control for the campaign.

Re-runs a small set of Wave 1 trials with the same formats, seeds, flag words and
parameters on a second FMM binary and compares the engine counters with the
already recorded Wave 1 results. This is what justifies reporting Wave 1 numbers
measured on the reused cargo-v25 binary while the repository engine source has
advanced by one commit (128-coordinate support, which cannot change the kernel
instantiation used by formats with at most 64 coordinates per factor).

Usage:
  python3 binary_equivalence.py --fmm <other binary> --work <dir> \
      --seedscheme <dir> --reference <wave1_trials.jsonl> --results <jsonl>
"""

from __future__ import annotations

import argparse
import json
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from fmm_trial import log, run_trial  # noqa: E402

FORMATS = {"kk5": ("kk", 5, 45), "ul6": ("ul", 6, 76)}
POLICIES = {"A": 9, "B": 1597, "C": 132669}
# (format, policy, seed) triples that exist in wave1_trials.jsonl with seed 91001.
CONTROLS = [("kk5", "A", 91001), ("ul6", "B", 91001), ("kk5", "C", 91001), ("ul6", "A", 91001)]


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--fmm", required=True)
    ap.add_argument("--work", required=True)
    ap.add_argument("--seedscheme", required=True)
    ap.add_argument("--reference", required=True, help="wave1_trials.jsonl from the campaign binary")
    ap.add_argument("--results", required=True)
    ap.add_argument("--seconds", type=int, default=30)
    ap.add_argument("--walks", type=int, default=1024)
    ap.add_argument("--slack", type=int, default=6)
    ap.add_argument("--plateau", type=int, default=20000)
    args = ap.parse_args()

    ref = {}
    for line in Path(args.reference).read_text(encoding="utf-8").splitlines():
        if not line.strip():
            continue
        r = json.loads(line)
        if r.get("phase") == "wave1":
            ref[(r["fmt"], r["flags"], r["seed"])] = r

    out = Path(args.results)
    out.parent.mkdir(parents=True, exist_ok=True)
    rows = []
    with out.open("w", encoding="utf-8") as sink:
        for i, (fmt, pol, seed) in enumerate(CONTROLS):
            op, n, rank = FORMATS[fmt]
            out_dir = Path(args.work) / "equiv" / f"{i:02d}_{fmt}_{pol}"
            log(f"EQUIV {fmt} policy={pol} seed={seed} {args.seconds}s")
            rec = run_trial(
                fmm=args.fmm,
                op=op,
                n=n,
                fmt=fmt,
                start_scheme=Path(args.seedscheme) / f"{fmt}_r{rank}_zt.scheme.txt",
                start_rank=rank,
                flags=POLICIES[pol],
                seed=seed,
                seconds=args.seconds,
                walks=args.walks,
                slack=args.slack,
                plateau=args.plateau,
                out_dir=out_dir,
                label=f"equiv-{fmt}-{pol}-s{seed}",
            )
            rec["phase"] = "binary-equivalence"
            r = ref.get((fmt, POLICIES[pol], seed))
            if r:
                eng_new, eng_ref = rec["engine_summary"] or {}, r["engine_summary"] or {}
                rec["reference"] = {
                    "flips": eng_ref.get("flips"),
                    "reductions": eng_ref.get("reductions"),
                    "plus": eng_ref.get("plus"),
                    "misses": eng_ref.get("misses"),
                    "resets": eng_ref.get("resets"),
                    "best_rank": eng_ref.get("best_rank"),
                    "launches": eng_ref.get("launches"),
                }
                rec["exact_match"] = all(
                    eng_new.get(k) == eng_ref.get(k) for k in ("reductions", "plus", "misses", "resets")
                )
                rec["flips_match"] = eng_new.get("flips") == eng_ref.get("flips")
                log(
                    f"  -> flips_new={eng_new.get('flips')} flips_ref={eng_ref.get('flips')} "
                    f"counters_match={rec['exact_match']}"
                )
            rows.append(rec)
            sink.write(json.dumps(rec) + "\n")
    log(f"equivalence records -> {out}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
