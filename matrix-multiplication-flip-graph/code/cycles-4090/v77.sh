#!/usr/bin/env bash
# Agent 4090 Cycle 76 (v77): 15 x 120 s, cargo-v16, seeds 97701-97715.
# uw5 below the new 52 record (stage 1 x2 + frontier x1) and the lift-image F2 sweep (harvest only R-1) on the
# remaining small formats kk5, wt5, uu6, ug4, sw4, ul6.
set -euo pipefail
ROOT="/home/user/DEV/rad/matrix-multiplication-flip-graph"; cd "$ROOT"
FMM="$ROOT/work/builds/cargo-v16/release/fmm"
J76="$ROOT/work/raw/rtx4090-screen-v76-30min-lift-image-f2-sweep-12-formats/jobs"
RES="$ROOT/runs/20261129T1003Z-structured-formats-n6/results"
DIR="$ROOT/work/raw/rtx4090-screen-v77-30min-uw5-51-two-stage-and-small-format-lift-image-sweep"
source "$ROOT/code/gpu_cycle_lib.sh"
echo "[$(ts)] === CYCLE 76/v77 (15x120s): uw5 51 (3) + kk5 wt5 uu6 ug4 sw4 ul6 sweep (12) ==="

q_to_f2 "$RES/uw5_r52_zt.scheme.txt" "$DIR/starts/uw5_r52.f2.txt" uw5 uw5_r52
cp "$(ls "$J76/11_uw5_53_3183_s6/mod4"/*.scheme.txt | head -1)" "$DIR/starts/uw5_r52_fr.f2.txt"
for x in kk5_r45_z wt5_r41_zt uu6_r49_zt ug4_r34_rec12_zt sw4_r33_zt ul6_r78_zt; do
  b=${x%_rec12_zt}; b=${b%_*}; q_to_f2 "$RES/$x.scheme.txt" "$DIR/starts/$b.f2.txt" "${x%%_*}" "${b}_f2"
done
verify_starts
echo "[$(ts)] Verified all starts"

run_seeded_f2 01_uw5_52_st1_s6 uw 5 uw5 "$DIR/starts/uw5_r52.f2.txt" 52 51 44 51 3183  2048 6 120 97701 12 51
run_seeded_f2 02_uw5_52_st1_bb uw 5 uw5 "$DIR/starts/uw5_r52.f2.txt" 52 51 44 51 68719 2048 8 120 97702 12 51
run_seeded_f2 03_uw5_52fr_s6   uw 5 uw5 "$DIR/starts/uw5_r52_fr.f2.txt" 52 52 44 52 3183 2048 6 120 97703 12 51
n=3
# op n start_rank harvest flags slack
for x in "kk 5 45 44 3183 6" "kk 5 45 44 68719 8" "wt 5 41 40 3183 6" "wt 5 41 40 68719 8" "uu 6 49 48 3183 6" "uu 6 49 48 68719 8" \
         "ug 4 34 33 3183 6" "sw 4 33 32 3183 6" "ul 6 78 77 3183 6" "ul 6 78 77 68719 8" "kk 5 45 44 3183 4" "uu 6 49 48 3183 4"; do
  set -- $x; n=$((n + 1)); r=$3; h=$4
  run_seeded_f2 $(printf %02d $n)_$1$2_${r}_$5_s$6 "$1" "$2" "$1$2" "$DIR/starts/$1$2_r$r.f2.txt" "$r" "$h" $((h - 10)) "$h" "$5" 2048 "$6" 120 $((97700 + n)) 12 "$h"
done

echo "[$(ts)] === CYCLE 76/v77 COMPLETE ==="
