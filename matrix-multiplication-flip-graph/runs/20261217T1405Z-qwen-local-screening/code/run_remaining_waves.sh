#!/usr/bin/env bash
# Detached supervisor for the remaining GPU work of the 2026-12-17 screening campaign.
# Runs Wave 1 again (the first run's per-trial file lost 6 of its 12 records after the
# aggregation had already read 12; see summary.md "Execution anomalies"), then picks the
# best policy deterministically from the new data and immediately runs Wave 2b.
#
# Every results file is copied to work/qwen-local-screening/backup/ right after it is
# written, because an external process truncated one tracked results file during this
# campaign.
set -uo pipefail
cd "$(git rev-parse --show-toplevel)/matrix-multiplication-flip-graph" || exit 1

R=runs/20261217T1405Z-qwen-local-screening
W=work/qwen-local-screening
FMM=${FMM:-work/builds/cargo-v25/release/fmm}
S=runs/20261129T1003Z-structured-formats-n6/results
BACKUP=$W/backup
mkdir -p "$BACKUP"

ts() { date -u +"%Y-%m-%dT%H:%M:%SZ"; }
bak() { cp -f "$1" "$BACKUP/$(basename "$1").$(date -u +%H%M%S)" 2>/dev/null || true; }

echo "[$(ts)] supervisor start FMM=$FMM ($($FMM --help 2>&1 | head -1 | cut -c1-40))"

echo "[$(ts)] Wave 1 rerun (12 x 30 s)"
python3 "$R/code/wave1_policy_compare.py" --fmm "$FMM" --work "$W/v25rerun" \
  --results "$R/results/wave1_trials_rerun.jsonl" --seedscheme "$S" --trial-seconds 30
bak "$R/results/wave1_trials_rerun.jsonl"
bak "$R/results/wave1_stats_rerun.json" 2>/dev/null || true

POLICY=$(python3 - "$R/results/wave1_trials_rerun.jsonl" <<'PY'
import json, sys, statistics
rows = [json.loads(l) for l in open(sys.argv[1]) if l.strip()]
rows = [r for r in rows if r.get("phase") == "wave1" and r.get("engine_summary")]
if len(rows) < 12:
    print("", end="")
    sys.stderr.write(f"only {len(rows)} usable wave1 trials; refusing to choose a policy\n")
    sys.exit(1)
per = {}
for fmt in sorted({r["fmt"] for r in rows}):
    for pol in sorted({r["policy"] for r in rows}):
        rs = [r for r in rows if r["fmt"] == fmt and r["policy"] == pol]
        if rs:
            per[(fmt, pol)] = statistics.fmean(r["reductions_per_1e9_flips"] or 0.0 for r in rs)
pols = sorted({p for _, p in per})
# Deterministic rule: highest mean reductions per 1e9 flips averaged over formats.
score = {p: statistics.fmean(per[(f, p)] for f in {f for f, _ in per} if (f, p) in per) for p in pols}
print(max(sorted(pols), key=lambda p: score[p]))
PY
)
if [[ -z "${POLICY:-}" ]]; then
  echo "[$(ts)] ABORT: no policy chosen (Wave 1 data incomplete)"
  exit 1
fi
echo "[$(ts)] Wave 1 done; chosen policy for Wave 2b = $POLICY"
echo "{\"chosen_policy\": \"$POLICY\", \"rule\": \"max mean reductions_per_1e9_flips averaged over formats\", \"source\": \"results/wave1_trials_rerun.jsonl\"}" > "$R/results/policy_choice.json"
bak "$R/results/policy_choice.json"

echo "[$(ts)] Wave 2b (8 x 45 s)"
python3 "$R/code/wave2_seed_compare.py" --fmm "$FMM" --work "$W/v25" \
  --results "$R/results/wave2b_trials.jsonl" --records "$S" \
  --transformed "$W/wave2" --policy "$POLICY" --seconds 45
bak "$R/results/wave2b_trials.jsonl"

echo "[$(ts)] supervisor DONE"
