#!/usr/bin/env bash
# Multi-orbit F3 + 3-adic Hensel lift attack on octonion multiplication rank <= 24.
# Uses a dedicated build dir (work/builds/cargo-v9-f3) so it never collides with cargo-v9-lean.
set -euo pipefail

TOPIC="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$TOPIC"
source "$TOPIC/code/env.sh"

export CARGO_TARGET_DIR="$TOPIC/work/builds/cargo-v9-f3"
export FMM_NVCC_DEFS="-DFMM_COMPACT -DFMM_ZT_FAST -DFMM_F2_EXACT -DFMM_LEAN_RNG"

SECONDS_PER_START="${SECONDS_PER_START:-120}"
LAUNCH_STEPS="${LAUNCH_STEPS:-100000}"
LIFT_THREADS="${LIFT_THREADS:-12}"
OUT_BASE="${OUT_BASE:-$TOPIC/work/raw/oct-r24-attack}"
SUMMARY="$OUT_BASE/summary.jsonl"

mkdir -p "$OUT_BASE"

# Build once if missing
BIN="$CARGO_TARGET_DIR/release/fmm"
if [[ ! -x "$BIN" ]]; then
  echo "Building fmm v9-f3 into $CARGO_TARGET_DIR ..."
  cargo build --manifest-path "$TOPIC/code/fmm/Cargo.toml" --features gpu --release
fi

STARTS=("$TOPIC"/runs/20261129T0915Z-octonion-r24-attack/starts/*.scheme.txt)
echo "Launching multi-orbit r24 attack: ${#STARTS[@]} starts x ${SECONDS_PER_START}s each"

idx=0
for st in "${STARTS[@]}"; do
  base="$(basename "$st" .scheme.txt)"
  dir="$OUT_BASE/$base"
  mkdir -p "$dir"
  seed=$((700 + idx))
  if (( idx % 2 == 0 )); then
    # T1: slots=1 (64 regs, 8 blk/SM -> 4096 walks = 1.000 wave on 128-SM RTX 4090)
    WALKS=4096; PLATEAU=100; PD=4; SLACK=6; TAG="T1"
  else
    # T2: slots=2 (72 regs, 7 blk/SM -> 3584 walks = 1.000 wave on 128-SM RTX 4090)
    WALKS=3584; PLATEAU=200; PD=2; SLACK=10; TAG="T2"
  fi
  echo "=== [$idx/${#STARTS[@]}] $base ($TAG: walks=$WALKS plateau=$PLATEAU pd=$PD slack=$SLACK, ${SECONDS_PER_START}s) ==="
  "$BIN" gpu \
    --start "$st" \
    --flags 9 \
    --walks "$WALKS" \
    --launch-steps "$LAUNCH_STEPS" \
    --probes 4 \
    --plateau "$PLATEAU" \
    --plus-denom "$PD" \
    --slack "$SLACK" \
    --harvest 24 \
    --harvest-every 2 \
    --lift-threads "$LIFT_THREADS" \
    --seconds "$SECONDS_PER_START" \
    --seed "$seed" \
    --out "$dir" \
    | tee -a "$SUMMARY"
  # Report immediately if any exact Q lift was found
  if ls "$dir"/lifted/*_q.txt >/dev/null 2>&1; then
    echo "!!! EXACT Q LIFT FOUND IN $dir/lifted !!!"
    ls -la "$dir"/lifted/*_q.txt
  fi
  idx=$((idx + 1))
done
echo "Done. Summary: $SUMMARY"
