#!/usr/bin/env bash
# Many short seeds with F2 harvest + lift. One output dir per seed, one summary line per seed.
# Usage: seed_harvest.sh OUTDIR FORMAT SECONDS "P PD S" WALKS HARVEST_RANK seed1 seed2 ...
# Env: FMM_BIN (default work/builds/cargo-v9-lean/release/fmm), HARVEST_EVERY (default 5), LIFT_THREADS (default 12),
#      RING (default F2; F3 uses the 3-adic lifter), START (start file instead of the naive FORMAT; it carries its own field=).
set -u
out="$1"; fmt="$2"; secs="$3"; read -r P PD S <<<"$4"; walks="$5"; hr="$6"; shift 6
here="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
source "$here/code/env.sh"
B="${FMM_BIN:-$here/work/builds/cargo-v9-lean/release/fmm}"
mkdir -p "$out"
for sd in "$@"; do
  mkdir -p "$out/seed$sd"
  hensel=(); [[ "${RING:-F2}" == F2 ]] && hensel=(--hensel-rank "$hr")
  "$B" gpu --start "${START:-$fmt}" --ring "${RING:-F2}" --flags 9 --walks "$walks" --launch-steps 50000 --plateau "$P" --plus-denom "$PD" --slack "$S" \
    --pool-delta 2 --pool-every 5 --seconds "$secs" --seed "$sd" --harvest "$hr" --harvest-every "${HARVEST_EVERY:-5}" \
    --lift-threads "${LIFT_THREADS:-12}" "${hensel[@]}" --out "$out/seed$sd" 2>"$out/seed$sd.err" | tail -1 >>"$out/summary.jsonl"
done
echo done >"$out/DONE"
