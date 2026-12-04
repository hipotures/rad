#!/usr/bin/env bash
# Agent 4090 Cycle 94 (v95): 15 x 120 s, cargo-v16, seeds 99601-99615, SCAN_MAX 400, find_lowest_mod4 via ls|sort.
# v94 stalled after job 09 in the old bash-loop find_lowest_mod4 (kt6 54: 118k mod4 files) and died when that step was
# killed; its jobs 10-15 rerun here: "at R" 68719 s8 on sg6 126, wg6 126, ul8 170 and 68719 s4 on kt10 243, kt9 180,
# ww7 181 (6). New: "at R" 68719 s8 on us6 86 (new seed; v94 bb8 gave 1001), wt5 41, kt7 88, wt8 148, wt9 201,
# uk8 192, ww8 267, us8 197, ul6 76 (9).
set -euo pipefail
ROOT="/home/user/DEV/rad/matrix-multiplication-flip-graph"; cd "$ROOT"
FMM="$ROOT/work/builds/cargo-v16/release/fmm"
RES="$ROOT/runs/20261129T1003Z-structured-formats-n6/results"
DIR="$ROOT/work/raw/rtx4090-screen-v95-30min-at-r-bb-rerun-6-plus-9"
source "$ROOT/code/gpu_cycle_lib.sh"
echo "[$(ts)] === CYCLE 94/v95 (15x120s): at-R 68719 on 15 Z_T records ==="
T="sg6:6:126:8 wg6:6:126:8 ul8:8:170:8 kt10:10:243:4 kt9:9:180:4 ww7:7:181:4 us6:6:86:8 wt5:5:41:8 kt7:7:88:8 wt8:8:148:8 wt9:9:201:8 uk8:8:192:8 ww8:8:267:8 us8:8:197:8 ul6:6:76:8"
for t in $T; do IFS=: read -r f n r s <<< "$t"; q_to_f2 "$RES/${f}_r${r}_zt.scheme.txt" "$DIR/starts/${f}_r$r.f2.txt" "$f" "${f}_r$r"; done
verify_starts
echo "[$(ts)] Verified all starts"
k=0
for t in $T; do
  IFS=: read -r f n r s <<< "$t"; k=$((k + 1)); op="${f%%[0-9]*}"
  run_seeded_f2 "$(printf %02d $k)_${f}_${r}_atR_bb$s" "$op" "$n" "$f" "$DIR/starts/${f}_r$r.f2.txt" "$r" "$r" $((r - 13)) "$r" 68719 2048 "$s" 120 $((99600 + k)) 12 "$r"
done
echo "[$(ts)] === CYCLE 94/v95 COMPLETE ==="
