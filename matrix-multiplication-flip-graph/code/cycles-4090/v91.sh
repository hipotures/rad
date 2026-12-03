#!/usr/bin/env bash
# Agent 4090 Cycle 90 (v91): 15 x 120 s, cargo-v16, seeds 99201-99215.
# Stage 2 one rank lower on the two v90 leads: ug8 from 3 of the 10 rank-220 gen4 files (v90 job 05; the 221 frontier
# gave ~7k gen4 incl. Colab, 0 lifts, mostly stuck_step_2) (3); kt8 from the single rank-127 gen4 file of the v90
# "at R" run on the kt8 128 image (2);
# "at R" sweep (record image, harvest up to R) on 10 further Z_T records: kt10 243, kt6 54, sg6 126, wg6 126,
# uk8 192, wt10 265, ww8 267, kk8 227, uu6 49, uw5 52 (10).
set -euo pipefail
ROOT="/home/user/DEV/rad/matrix-multiplication-flip-graph"; cd "$ROOT"
FMM="$ROOT/work/builds/cargo-v16/release/fmm"
RES="$ROOT/runs/20261129T1003Z-structured-formats-n6/results"
J90="$ROOT/work/raw/rtx4090-screen-v90-30min-ug8-221-stage2-at-r-sweep-9-zt-records/jobs"
DIR="$ROOT/work/raw/rtx4090-screen-v91-30min-ug8-220-kt8-127-stage2-at-r-sweep-10"
source "$ROOT/code/gpu_cycle_lib.sh"
echo "[$(ts)] === CYCLE 90/v91 (15x120s): ug8 220 stage 2 (3) + kt8 127 stage 2 (2) + at-R sweep on 10 Z_T records ==="
T="kt10:10:243 kt6:6:54 sg6:6:126 wg6:6:126 uk8:8:192 wt10:10:265 ww8:8:267 kk8:8:227 uu6:6:49 uw5:5:52"
for t in $T; do IFS=: read -r f n r <<< "$t"; q_to_f2 "$RES/${f}_r${r}_zt.scheme.txt" "$DIR/starts/${f}_r$r.f2.txt" "$f" "${f}_r$r"; done
verify_starts
echo "[$(ts)] Verified all starts"
M="$J90/05_ug8_221_fr_s6/mod4"; K="$J90/08_kt8_128_atR_s6/mod4/kt8_r127_b719b756d3c1a459.scheme.txt"
run_seeded_f2 01_ug8_220_fr_s6 ug 8 ug8 "$M/ug8_r220_1e505f0302b1cd65.scheme.txt" 220 220 207 220 3183  2048 6 120 99201 12 220
run_seeded_f2 02_ug8_220_fr_bb ug 8 ug8 "$M/ug8_r220_788893ac5d5a73b9.scheme.txt" 220 220 207 220 68719 2048 8 120 99202 12 220
run_seeded_f2 03_ug8_220_fr_s6 ug 8 ug8 "$M/ug8_r220_e014bcb4e7349a63.scheme.txt" 220 220 207 220 3183  2048 6 120 99203 12 220
run_seeded_f2 04_kt8_127_fr_s6 kt 8 kt8 "$K" 127 127 114 127 3183  2048 6 120 99204 12 127
run_seeded_f2 05_kt8_127_fr_bb kt 8 kt8 "$K" 127 127 114 127 68719 2048 8 120 99205 12 127
k=5
for t in $T; do
  IFS=: read -r f n r <<< "$t"; k=$((k + 1)); op="${f%%[0-9]*}"
  run_seeded_f2 "$(printf %02d $k)_${f}_${r}_atR_s6" "$op" "$n" "$f" "$DIR/starts/${f}_r$r.f2.txt" "$r" "$r" $((r - 13)) "$r" 3183 2048 6 120 $((99200 + k)) 12 "$r"
done
echo "[$(ts)] === CYCLE 90/v91 COMPLETE ==="
