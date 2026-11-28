#!/usr/bin/env bash
# Walk-policy sweep for the fmm GPU kernel: time to a target rank, one line of JSON per config.
#   code/sweep_policy.sh START TARGET SECONDS SEEDS OUT.jsonl
# Configs: name | extra fmm gpu options
set -euo pipefail
TOPIC="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
source "$TOPIC/code/env.sh"
B="${FMM_BIN:-$CARGO_TARGET_DIR/release/fmm}"
START=$1 TARGET=$2 SECONDS_=$3 SEEDS=$4 OUT=$5
# Override with FMM_CONFIGS (newline-separated "name|options" lines).
CONFIGS=(
  "alenex-like|--probes 4 --plus-denom 4 --plateau 0 --slack 40"
  "denom4-slack4|--probes 4 --plus-denom 4 --plateau 0 --slack 4"
  "plateau1k-s2|--probes 16 --plateau 1000 --slack 2"
  "plateau10k-s2|--probes 16 --plateau 10000 --slack 2"
  "plateau1k-s4|--probes 16 --plateau 1000 --slack 4"
  "plateau300-s3|--probes 16 --plateau 300 --slack 3"
)
if [[ -n "${FMM_CONFIGS:-}" ]]; then mapfile -t CONFIGS <<< "$FMM_CONFIGS"; fi
for seed in $SEEDS; do
  for c in "${CONFIGS[@]}"; do
    name=${c%%|*} opts=${c#*|}
    line=$($B gpu --start "$START" --target "$TARGET" --walks 4096 --seconds "$SECONDS_" --seed "$seed" $opts 2>/dev/null)
    echo "{\"config\":\"$name\",\"options\":\"$opts\",${line#\{}" >> "$OUT"
  done
done
