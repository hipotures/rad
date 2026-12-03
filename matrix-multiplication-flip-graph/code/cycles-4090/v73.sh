#!/usr/bin/env bash
# Agent 4090 Cycle 72 (v73): 15 x 120 s, cargo-v16, seeds 97301-97315.
# uu10 stage 1 below the new 188 record (3) + exploration sweep: F2 68719/3183 from the mod-2 image of the
# record (harvest only R-1) on 9 formats never pushed with this recipe in Cycles 55-71 (12).
set -euo pipefail
ROOT="/home/user/DEV/rad/matrix-multiplication-flip-graph"; cd "$ROOT"
FMM="$ROOT/work/builds/cargo-v16/release/fmm"
J72="$ROOT/work/raw/rtx4090-screen-v72-30min-ug7-163-two-stage-and-uu10-188-frontier/jobs"
RES="$ROOT/runs/20261129T1003Z-structured-formats-n6/results"
DIR="$ROOT/work/raw/rtx4090-screen-v73-30min-uu10-187-stage1-and-lift-image-f2-sweep-9-formats"
source "$ROOT/code/gpu_cycle_lib.sh"
echo "[$(ts)] === CYCLE 72/v73 (15x120s): uu10 187 stage 1 (3) + lift-image F2 sweep ss8 ss7 us8 uw8 sw7 kk7 sk7 ww8 uw7 (12) ==="

q_to_f2 "$J72/13_uu10_188b_bb/lifted/uu10_r188_9c9491d0b7dec580_q.txt" "$DIR/starts/uu10_r188_a.f2.txt" uu10 uu10_r188_a
q_to_f2 "$J72/13_uu10_188b_bb/lifted/uu10_r188_4d8542579f678c6d_q.txt" "$DIR/starts/uu10_r188_b.f2.txt" uu10 uu10_r188_b
q_to_f2 "$J72/14_uu10_188c_s6/lifted/uu10_r188_beb0cab05c218819_q.txt" "$DIR/starts/uu10_r188_c.f2.txt" uu10 uu10_r188_c
for x in ss8_r229_q ss7_r152_q us8_r197_zt uw8_r197_zt sw7_r172_zt kk7_r135_z sk7_r142_q ww8_r267_zt uw7_r133_zt; do
  q_to_f2 "$RES/$x.scheme.txt" "$DIR/starts/${x%_*}.f2.txt" "${x%%_*}" "${x%_*}_f2"
done
verify_starts
echo "[$(ts)] Verified all starts"

run_seeded_f2 01_uu10_188a_st1_bb uu 10 uu10 "$DIR/starts/uu10_r188_a.f2.txt" 188 187 170 187 68719 2048 8 120 97301 12 187
run_seeded_f2 02_uu10_188b_st1_s6 uu 10 uu10 "$DIR/starts/uu10_r188_b.f2.txt" 188 187 170 187 3183  2048 6 120 97302 12 187
run_seeded_f2 03_uu10_188c_st1_bb uu 10 uu10 "$DIR/starts/uu10_r188_c.f2.txt" 188 187 170 187 68719 2048 8 120 97303 12 187
n=3
# op n start_rank flags slack
for x in "ss 8 229 68719 8" "ss 7 152 68719 8" "us 8 197 68719 8" "uw 8 197 68719 8" "sw 7 172 68719 8" "kk 7 135 68719 8" \
         "sk 7 142 68719 8" "ww 8 267 68719 8" "uw 7 133 68719 8" "ss 8 229 3183 6" "us 8 197 3183 6" "uw 8 197 3183 6"; do
  set -- $x; n=$((n + 1)); r=$3; h=$((r - 1))
  run_seeded_f2 $(printf %02d $n)_$1$2_${r}_$4_s$5 "$1" "$2" "$1$2" "$DIR/starts/$1$2_r$r.f2.txt" "$r" "$h" $((r - 16)) "$h" "$4" 2048 "$5" 120 $((97300 + n)) 12 "$h"
done

echo "[$(ts)] === CYCLE 72/v73 COMPLETE ==="
