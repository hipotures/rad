#!/usr/bin/env bash
# Agent 4090 Cycle 93 (v94): 15 x 120 s, cargo-v16, seeds 99501-99515, SCAN_MAX 400.
# "At R" with 68719 slack 8 on 12 Z_T records so far only run with 3183 s6 (v93 bb gave sparser kt10 / kt9 / ww7):
# uw6 86, uk6 81, us6 86, uu7 74, uw7 133, wt7 105, kk6 82, uw5 52, kt6 54, sg6 126, wg6 126, ul8 170 (12);
# "at R" with 68719 slack 4 on kt10 243, kt9 180, ww7 181, where the F2 walk reaches 1-10 below R but every gen4 stays
# at R (3).
set -euo pipefail
ROOT="/home/user/DEV/rad/matrix-multiplication-flip-graph"; cd "$ROOT"
FMM="$ROOT/work/builds/cargo-v16/release/fmm"
RES="$ROOT/runs/20261129T1003Z-structured-formats-n6/results"
DIR="$ROOT/work/raw/rtx4090-screen-v94-30min-at-r-bb-12-s4-3"
source "$ROOT/code/gpu_cycle_lib.sh"
echo "[$(ts)] === CYCLE 93/v94 (15x120s): at-R bb x12 + at-R 68719 s4 x3 ==="
T="uw6:6:86:8 uk6:6:81:8 us6:6:86:8 uu7:7:74:8 uw7:7:133:8 wt7:7:105:8 kk6:6:82:8 uw5:5:52:8 kt6:6:54:8 sg6:6:126:8 wg6:6:126:8 ul8:8:170:8 kt10:10:243:4 kt9:9:180:4 ww7:7:181:4"
for t in $T; do IFS=: read -r f n r s <<< "$t"; [[ -e "$DIR/starts/${f}_r$r.f2.txt" ]] || q_to_f2 "$RES/${f}_r${r}_zt.scheme.txt" "$DIR/starts/${f}_r$r.f2.txt" "$f" "${f}_r$r"; done
verify_starts
echo "[$(ts)] Verified all starts"
k=0
for t in $T; do
  IFS=: read -r f n r s <<< "$t"; k=$((k + 1)); op="${f%%[0-9]*}"
  run_seeded_f2 "$(printf %02d $k)_${f}_${r}_atR_bb$s" "$op" "$n" "$f" "$DIR/starts/${f}_r$r.f2.txt" "$r" "$r" $((r - 13)) "$r" 68719 2048 "$s" 120 $((99500 + k)) 12 "$r"
done
echo "[$(ts)] === CYCLE 93/v94 COMPLETE ==="
