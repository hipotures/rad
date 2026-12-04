#!/usr/bin/env bash
# Agent 4090 Cycle 91 (v92): 15 x 120 s, cargo-v16, seeds 99301-99315.
# Rerun of the v91 jobs 08-15 that never started (v91 hung for ~7 h in scan_winners on 750k kt6 54 lift files; scan is
# now capped by SCAN_MAX in gpu_cycle_lib.sh): "at R" on sg6 126, wg6 126, uk8 192, wt10 265, ww8 267, kk8 227, uu6 49,
# uw5 52 (8); "at R" with the other flag set (68719 slack 8) on records where 3183 s6 reached R-1 in search or gave many
# lifts: kt10 243, kt9 180, ww7 181, wt8 148, wt9 201, ug7 164, us7 135 (7).
set -euo pipefail
ROOT="/home/user/DEV/rad/matrix-multiplication-flip-graph"; cd "$ROOT"
FMM="$ROOT/work/builds/cargo-v16/release/fmm"
RES="$ROOT/runs/20261129T1003Z-structured-formats-n6/results"
DIR="$ROOT/work/raw/rtx4090-screen-v92-30min-at-r-sweep-8-plus-bb-7"
source "$ROOT/code/gpu_cycle_lib.sh"
echo "[$(ts)] === CYCLE 91/v92 (15x120s): at-R s6 on 8 Z_T records + at-R bb on 7 ==="
T="sg6:6:126:s6 wg6:6:126:s6 uk8:8:192:s6 wt10:10:265:s6 ww8:8:267:s6 kk8:8:227:s6 uu6:6:49:s6 uw5:5:52:s6 kt10:10:243:bb kt9:9:180:bb ww7:7:181:bb wt8:8:148:bb wt9:9:201:bb ug7:7:164:bb us7:7:135:bb"
for t in $T; do IFS=: read -r f n r v <<< "$t"; [[ -e "$DIR/starts/${f}_r$r.f2.txt" ]] || q_to_f2 "$RES/${f}_r${r}_zt.scheme.txt" "$DIR/starts/${f}_r$r.f2.txt" "$f" "${f}_r$r"; done
verify_starts
echo "[$(ts)] Verified all starts"
k=0
for t in $T; do
  IFS=: read -r f n r v <<< "$t"; k=$((k + 1)); op="${f%%[0-9]*}"
  if [[ $v == s6 ]]; then fl=3183; sl=6; else fl=68719; sl=8; fi
  run_seeded_f2 "$(printf %02d $k)_${f}_${r}_atR_$v" "$op" "$n" "$f" "$DIR/starts/${f}_r$r.f2.txt" "$r" "$r" $((r - 13)) "$r" $fl 2048 $sl 120 $((99300 + k)) 12 "$r"
done
echo "[$(ts)] === CYCLE 91/v92 COMPLETE ==="
