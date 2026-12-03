#!/usr/bin/env bash
# Agent 4090 Cycle 63 (v64): 15 x 120 s = 1800 s, cargo-v16, seeds 96401-96415.
# Least-searched large formats: kt10/wt10 (12-min records), kt9/wt9; st8/st9 closed-form Z[1/2] in F3.
set -euo pipefail
ROOT="/home/user/DEV/rad/matrix-multiplication-flip-graph"; cd "$ROOT"
FMM="$ROOT/work/builds/cargo-v16/release/fmm"
RES="$ROOT/runs/20261129T1003Z-structured-formats-n6/results"
DIR="$ROOT/work/raw/rtx4090-screen-v64-30min-n9-n10-kt-wt-f2-relay-and-st8-st9-f3"
source "$ROOT/code/gpu_cycle_lib.sh"
echo "[$(ts)] === CYCLE 63/v64 (15x120s): kt10/wt10 (F2 s6/bb/s10 + relay) + kt9/wt9 (F2 + relay) + st8/st9 F3 ==="

for x in kt10_r245 wt10_r265 kt9_r182 wt9_r201; do
  cp "$RES/${x}_zt.scheme.txt" "$DIR/starts/$x.zt.txt"
  q_to_f2 "$RES/${x}_zt.scheme.txt" "$DIR/starts/$x.f2.txt" "${x%%_*}" "${x}_f2"
done
q_to_f3 "$RES/st8_r120_q.scheme.txt" "$DIR/starts/st8_r120.f3.txt" st8 st8_r120_f3
q_to_f3 "$RES/st9_r165_q.scheme.txt" "$DIR/starts/st9_r165.f3.txt" st9 st9_r165_f3
verify_starts
echo "[$(ts)] Verified all starts"

run_seeded_f2 01_kt10_245_f2_s6  kt 10 kt10 "$DIR/starts/kt10_r245.f2.txt" 245 244 225 244 3183  2048 6  120 96401 12 244
run_seeded_f2 02_kt10_245_f2_bb  kt 10 kt10 "$DIR/starts/kt10_r245.f2.txt" 245 244 225 244 68719 2048 8  120 96402 12 244
run_zt_relay  03_kt10_245_relay  kt 10 kt10 "$DIR/starts/kt10_r245.zt.txt" 245 1597 2048 6 50000 120 96403 244
run_seeded_f2 04_wt10_265_f2_s6  wt 10 wt10 "$DIR/starts/wt10_r265.f2.txt" 265 264 245 264 3183  2048 6  120 96404 12 264
run_seeded_f2 05_wt10_265_f2_bb  wt 10 wt10 "$DIR/starts/wt10_r265.f2.txt" 265 264 245 264 68719 2048 8  120 96405 12 264
run_zt_relay  06_wt10_265_relay  wt 10 wt10 "$DIR/starts/wt10_r265.zt.txt" 265 1597 2048 6 50000 120 96406 264
run_seeded_f2 07_kt9_182_f2_s6   kt 9 kt9 "$DIR/starts/kt9_r182.f2.txt" 182 181 165 181 3183 2048 6 120 96407 12 181
run_zt_relay  08_kt9_182_relay   kt 9 kt9 "$DIR/starts/kt9_r182.zt.txt" 182 1597 2048 6 50000 120 96408 181
run_seeded_f2 09_wt9_201_f2_s6   wt 9 wt9 "$DIR/starts/wt9_r201.f2.txt" 201 200 182 200 3183 2048 6 120 96409 12 200
run_zt_relay  10_wt9_201_relay   wt 9 wt9 "$DIR/starts/wt9_r201.zt.txt" 201 1597 2048 6 50000 120 96410 200
run_seeded_f3 11_st8_120_f3_s6   st 8 st8 "$DIR/starts/st8_r120.f3.txt" 120 119 105 2027 2048 6 120 96411 12 119
run_seeded_f3 12_st9_165_f3_s6   st 9 st9 "$DIR/starts/st9_r165.f3.txt" 165 164 145 2027 2048 6 120 96412 12 164
run_seeded_f2 13_kt10_245_f2_s10 kt 10 kt10 "$DIR/starts/kt10_r245.f2.txt" 245 244 225 244 3183 2048 10 120 96413 12 244
run_seeded_f2 14_wt10_265_f2_s10 wt 10 wt10 "$DIR/starts/wt10_r265.f2.txt" 265 264 245 264 3183 2048 10 120 96414 12 264
run_seeded_f2 15_wt9_201_f2_bb   wt 9 wt9 "$DIR/starts/wt9_r201.f2.txt" 201 200 182 200 68719 2048 8 120 96415 12 200

echo "[$(ts)] === CYCLE 63/v64 COMPLETE ==="
