#!/usr/bin/env bash
# Agent 4090 Cycle 73 (v74): 15 x 120 s, cargo-v16, seeds 97401-97415.
# uw8 196 (record 197 Z_T): frontier-seeded F2 from four v73 stuck_step_2 gen4 files (8) + more stage 1 (3);
# 3183 s6 counterpart of the v73 sweep on uw7 / sk7 / ss7 / kk7 (4).
set -euo pipefail
ROOT="/home/user/DEV/rad/matrix-multiplication-flip-graph"; cd "$ROOT"
FMM="$ROOT/work/builds/cargo-v16/release/fmm"
J73="$ROOT/work/raw/rtx4090-screen-v73-30min-uu10-187-stage1-and-lift-image-f2-sweep-9-formats/jobs"
RES="$ROOT/runs/20261129T1003Z-structured-formats-n6/results"
DIR="$ROOT/work/raw/rtx4090-screen-v74-30min-uw8-196-frontier-seeded-and-3183-sweep"
source "$ROOT/code/gpu_cycle_lib.sh"
echo "[$(ts)] === CYCLE 73/v74 (15x120s): uw8 196 frontier (8) + uw8 197 stage 1 (3) + 3183 s6 on uw7 sk7 ss7 kk7 (4) ==="

i=0
for f in $(ls "$J73/15_uw8_197_3183_s6/mod4" | sed -n '1p;10p;20p;30p'); do
  i=$((i + 1)); cp "$J73/15_uw8_197_3183_s6/mod4/$f" "$DIR/starts/uw8_r196_$i.f2.txt"
done
for x in uw8_r197_zt uw7_r133_zt sk7_r142_q ss7_r152_q kk7_r135_z; do
  q_to_f2 "$RES/$x.scheme.txt" "$DIR/starts/${x%_*}.f2.txt" "${x%%_*}" "${x%_*}_f2"
done
verify_starts
echo "[$(ts)] Verified all starts"

n=0
for x in 1:3183:6 1:68719:8 2:3183:6 2:68719:8 3:3183:6 3:68719:8 4:3183:6 4:3183:4; do
  IFS=: read -r s fl sl <<< "$x"; n=$((n + 1))
  run_seeded_f2 0${n}_uw8_196_${s}_${fl}_s$sl uw 8 uw8 "$DIR/starts/uw8_r196_$s.f2.txt" 196 196 180 196 "$fl" 2048 "$sl" 120 $((97400 + n)) 12 196
done
run_seeded_f2 09_uw8_197_st1_s6  uw 8 uw8 "$DIR/starts/uw8_r197.f2.txt" 197 196 180 196 3183 2048 6 120 97409 12 196
run_seeded_f2 10_uw8_197_st1_s4  uw 8 uw8 "$DIR/starts/uw8_r197.f2.txt" 197 196 180 196 3183 2048 4 120 97410 12 196
run_seeded_f2 11_uw8_197_st1_s6b uw 8 uw8 "$DIR/starts/uw8_r197.f2.txt" 197 196 180 196 3183 2048 6 120 97411 12 196
n=11
for x in "uw 7 133" "sk 7 142" "ss 7 152" "kk 7 135"; do
  set -- $x; n=$((n + 1)); r=$3; h=$((r - 1))
  run_seeded_f2 ${n}_$1$2_${r}_3183_s6 "$1" "$2" "$1$2" "$DIR/starts/$1$2_r$r.f2.txt" "$r" "$h" $((r - 16)) "$h" 3183 2048 6 120 $((97400 + n)) 12 "$h"
done

echo "[$(ts)] === CYCLE 73/v74 COMPLETE ==="
