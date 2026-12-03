#!/usr/bin/env bash
# Agent 4090 Cycle 75 (v76): 15 x 120 s, cargo-v16, seeds 97601-97615.
# Exploration sweep of the lift-image F2 recipe (harvest only R-1) on 11 formats never pushed with it in
# Cycles 55-74: 3183 s6 on all, 68719 s8 on the four largest. The recipe found new frontiers in v70 (ug7) and v73 (uw8).
set -euo pipefail
ROOT="/home/user/DEV/rad/matrix-multiplication-flip-graph"; cd "$ROOT"
FMM="$ROOT/work/builds/cargo-v16/release/fmm"
RES="$ROOT/runs/20261129T1003Z-structured-formats-n6/results"
DIR="$ROOT/work/raw/rtx4090-screen-v76-30min-lift-image-f2-sweep-12-formats"
source "$ROOT/code/gpu_cycle_lib.sh"
echo "[$(ts)] === CYCLE 75/v76 (15x120s): lift-image F2 sweep sw6 kk6 uk7 ul7 sg6 wg6 kg6 kg7 us6 sk6 uw5 ==="

for x in sw6_r110_zt kk6_r82_zt uk7_r127_q ul7_r118_q sg6_r126_zt wg6_r126_zt kg6_r120_zt kg7_r189_zt us6_r86_zt sk6_r89_q uw5_r53_zt; do
  q_to_f2 "$RES/$x.scheme.txt" "$DIR/starts/${x%_*}.f2.txt" "${x%%_*}" "${x%_*}_f2"
done
verify_starts
echo "[$(ts)] Verified all starts"

n=0
# op n start_rank flags slack
for x in "sw 6 110 3183 6" "kk 6 82 3183 6" "uk 7 127 3183 6" "ul 7 118 3183 6" "sg 6 126 3183 6" "wg 6 126 3183 6" \
         "kg 6 120 3183 6" "kg 7 189 3183 6" "us 6 86 3183 6" "sk 6 89 3183 6" "uw 5 53 3183 6" \
         "kg 7 189 68719 8" "uk 7 127 68719 8" "sw 6 110 68719 8" "sg 6 126 68719 8"; do
  set -- $x; n=$((n + 1)); r=$3; h=$((r - 1))
  run_seeded_f2 $(printf %02d $n)_$1$2_${r}_$4_s$5 "$1" "$2" "$1$2" "$DIR/starts/$1$2_r$r.f2.txt" "$r" "$h" $((r - 16)) "$h" "$4" 2048 "$5" 120 $((97600 + n)) 12 "$h"
done

echo "[$(ts)] === CYCLE 75/v76 COMPLETE ==="
