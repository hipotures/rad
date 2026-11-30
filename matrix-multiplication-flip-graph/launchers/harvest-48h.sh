#!/usr/bin/env bash
# Inspect live progress and harvest verified winners from campaign-48h-4090.
#
# Usage:
#   bash launchers/harvest-48h.sh                    # show live status + winners table
#   bash launchers/harvest-48h.sh --copy-to-results  # also copy verified winners into results/

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ROOT="$(cd "$SCRIPT_DIR/.." && pwd)"
cd "$ROOT"

OUT="${CAMPAIGN_OUT:-$ROOT/work/raw/campaign-48h-4090}"
RES="$ROOT/runs/20261129T1003Z-structured-formats-n6/results"
FMM="${FMM_BIN:-$ROOT/work/builds/cargo-v12/release/fmm}"
[ -x "$FMM" ] || FMM="$ROOT/work/builds/cargo-v11/release/fmm"
COPY=0
[ "${1:-}" = "--copy-to-results" ] && COPY=1

echo "=== Campaign 48h RTX 4090 Status ($OUT) ==="
if [ ! -d "$OUT" ]; then
  echo "Not started yet ($OUT does not exist)."
  exit 0
fi

DONE_CNT=$(find "$OUT/done" -maxdepth 1 -name '*.done' 2>/dev/null | wc -l || true)
TOTAL=246
echo "Completed jobs: $DONE_CNT / $TOTAL"
if flock -n "$OUT/campaign.lock" true 2>/dev/null; then
  echo "Runner state:   IDLE / STOPPED (safe to resume with: bash launchers/campaign-48h-4090.sh)"
else
  echo "Runner state:   RUNNING"
fi
if command -v nvidia-smi >/dev/null 2>&1; then
  echo -n "GPU:            "
  nvidia-smi --query-gpu=name,utilization.gpu,memory.used,temperature.gpu --format=csv,noheader
fi
echo ""
echo "=== Recent master.log ==="
tail -n 8 "$OUT/master.log" 2>/dev/null || true
echo ""
echo "=== Verified Winners (WINNERS.tsv) ==="
if [ -f "$OUT/WINNERS.tsv" ]; then
  column -t -s $'\t' "$OUT/WINNERS.tsv" 2>/dev/null || cat "$OUT/WINNERS.tsv"
else
  echo "(none yet)"
fi

if [ "$COPY" -eq 1 ] && [ -f "$OUT/WINNERS.tsv" ]; then
  echo ""
  echo "=== Copying and re-verifying all new winners into $RES ==="
  tail -n +2 "$OUT/WINNERS.tsv" | awk -F'\t' '{ best[$3] = $5 } END { for (k in best) print k "\t" best[k] }' | sort | \
  while IFS=$'\t' read -r fmt rank; do
    src="$OUT/best/${fmt}.scheme.txt"
    [ -f "$src" ] || continue
    op="${fmt%%[0-9]*}"
    n="${fmt#$op}"
    if [ "$fmt" = "oct" ] || [ "$fmt" = "oct_zt" ]; then
      op="oct"; n="8"
    fi
    if grep -q '^# field=ZT$' "$src" 2>/dev/null; then
      dst="$RES/${fmt}_r${rank}_zt.scheme.txt"
    else
      dst="$RES/${fmt}_r${rank}_q.scheme.txt"
    fi
    cp "$src" "$dst"
    "$FMM" verify-struct "$op" "$n" "$dst"
  done
fi
