#!/usr/bin/env bash
# Hit-rate of a policy across seeds (F2, no harvest). Usage: seed_sweep.sh OUTDIR FORMAT SECONDS "P PD S" WALKS seed1 seed2 ...
set -u
out="$1"; fmt="$2"; secs="$3"; read -r P PD S <<<"$4"; walks="$5"; shift 5
here="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
source "$here/code/env.sh"
B="${FMM_BIN:-$here/work/builds/cargo-v9-lean/release/fmm}"
mkdir -p "$out"
for sd in "$@"; do
  "$B" gpu --start "$fmt" --ring F2 --flags 9 --walks "$walks" --launch-steps 50000 --plateau "$P" --plus-denom "$PD" --slack "$S" \
    --pool-delta 2 --pool-every 5 --seconds "$secs" --seed "$sd" 2>/dev/null | tail -1 >>"$out/summary.jsonl"
done
