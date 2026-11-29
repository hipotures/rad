#!/usr/bin/env bash
# Usage: struct_sweep.sh OUTROOT SECONDS "P PD S" fmt1 fmt2 ...   (F2 GPU descent per format, summary JSON lines)
# Runs sequentially on the local GPU; one summary line per format in OUTROOT/summary.jsonl.
set -u
root="$1"; secs="$2"; pol="$3"; shift 3
read -r P PD S <<<"$pol"
here="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
source "$here/code/env.sh"
B="${FMM_BIN:-$here/work/builds/cargo-v9-lean/release/fmm}"
mkdir -p "$root"
for f in "$@"; do
  ring="${RING:-F2}"
  "$B" gpu --start "$f" --ring "$ring" --flags 9 --walks 2880 --launch-steps 50000 --plateau "$P" --plus-denom "$PD" \
    --slack "$S" --pool-delta 2 --pool-every 5 --seconds "$secs" --out "$root/$f-$ring" 2>"$root/$f-$ring.err" \
    | tail -1 >>"$root/summary.jsonl"
done
