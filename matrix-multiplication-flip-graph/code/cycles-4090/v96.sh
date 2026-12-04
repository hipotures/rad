#!/usr/bin/env bash
# Agent 4090 Cycle 95 (v96): 15 x 120 s, cargo-v16, seeds 99701-99715, SCAN_MAX 400.
# "At R" with 68719 slack 4 (v95: kt10 243 bb4 gave nnz 2414 after 2451 with bb8) on Z_T records with many lifts at R:
# kt10 243 (x2, new 2414 image), ul8 170 (new 1749 image), kt9 180, wt7 105, wt8 148, wt9 201, kt7 88, kk6 82, uu6 49,
# kt6 54, ul6 76, uw6 86, uk6 81, sg6 126.
set -euo pipefail
ROOT="/home/user/DEV/rad/matrix-multiplication-flip-graph"; cd "$ROOT"
FMM="$ROOT/work/builds/cargo-v16/release/fmm"
RES="$ROOT/runs/20261129T1003Z-structured-formats-n6/results"
DIR="$ROOT/work/raw/rtx4090-screen-v96-30min-at-r-bb4-sparsity-15"
source "$ROOT/code/gpu_cycle_lib.sh"
echo "[$(ts)] === CYCLE 95/v96 (15x120s): at-R 68719 s4 on 14 Z_T records ==="
T="kt10:10:243 kt10:10:243 ul8:8:170 kt9:9:180 wt7:7:105 wt8:8:148 wt9:9:201 kt7:7:88 kk6:6:82 uu6:6:49 kt6:6:54 ul6:6:76 uw6:6:86 uk6:6:81 sg6:6:126"
for t in $T; do IFS=: read -r f n r <<< "$t"; [[ -e "$DIR/starts/${f}_r$r.f2.txt" ]] || q_to_f2 "$RES/${f}_r${r}_zt.scheme.txt" "$DIR/starts/${f}_r$r.f2.txt" "$f" "${f}_r$r"; done
verify_starts
echo "[$(ts)] Verified all starts"
k=0
for t in $T; do
  IFS=: read -r f n r <<< "$t"; k=$((k + 1)); op="${f%%[0-9]*}"
  run_seeded_f2 "$(printf %02d $k)_${f}_${r}_atR_bb4" "$op" "$n" "$f" "$DIR/starts/${f}_r$r.f2.txt" "$r" "$r" $((r - 13)) "$r" 68719 2048 4 120 $((99700 + k)) 12 "$r"
done
echo "[$(ts)] === CYCLE 95/v96 COMPLETE ==="
