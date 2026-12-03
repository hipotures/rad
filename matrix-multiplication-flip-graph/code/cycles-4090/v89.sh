#!/usr/bin/env bash
# Agent 4090 Cycle 88 (v89): 15 x 120 s, cargo-v16, seeds 98901-98915.
# "At R" sweep on Z_T records: F2 from the record's mod-2 image, harvesting up to the record rank R (not only R-1).
# In v86 this variant on sk8 218 kept the walk moving (3.8k tested) and dropped gen4 to 216/217, which stage 2 turned
# into sk8 215; the "harvest only R-1" variant from the same image had moved only 2 hops in v80.
# Targets (lift-image R-1 gave 0 or almost 0 hops on all of them): uw7 133, us7 135, us8 197, ul8 170, ug8 222, sg7 196,
# wg7 196, kg7 189, ww7 181, kt9 180, uw6 86, uk6 81, us6 86, kg6 120, uu7 74.
set -euo pipefail
ROOT="/home/user/DEV/rad/matrix-multiplication-flip-graph"; cd "$ROOT"
FMM="$ROOT/work/builds/cargo-v16/release/fmm"
RES="$ROOT/runs/20261129T1003Z-structured-formats-n6/results"
DIR="$ROOT/work/raw/rtx4090-screen-v89-30min-at-record-rank-sweep-15-zt-records"
source "$ROOT/code/gpu_cycle_lib.sh"
echo "[$(ts)] === CYCLE 88/v89 (15x120s): at-R sweep on 15 Z_T records ==="
T="uw7:7:133 us7:7:135 us8:8:197 ul8:8:170 ug8:8:222 sg7:7:196 wg7:7:196 kg7:7:189 ww7:7:181 kt9:9:180 uw6:6:86 uk6:6:81 us6:6:86 kg6:6:120 uu7:7:74"
for t in $T; do IFS=: read -r f n r <<< "$t"; q_to_f2 "$RES/${f}_r${r}_zt.scheme.txt" "$DIR/starts/${f}_r$r.f2.txt" "$f" "${f}_r$r"; done
verify_starts
echo "[$(ts)] Verified all starts"
k=0
for t in $T; do
  IFS=: read -r f n r <<< "$t"; k=$((k + 1)); op="${f%%[0-9]*}"
  run_seeded_f2 "$(printf %02d $k)_${f}_${r}_atR_s6" "$op" "$n" "$f" "$DIR/starts/${f}_r$r.f2.txt" "$r" "$r" $((r - 13)) "$r" 3183 2048 6 120 $((98900 + k)) 12 $((r - 1))
done
echo "[$(ts)] === CYCLE 88/v89 COMPLETE ==="
