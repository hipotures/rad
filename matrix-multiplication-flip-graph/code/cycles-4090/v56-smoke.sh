#!/usr/bin/env bash
# Agent 4090 v56-smoke: 5-minute sleep/wake test (3 x 100 s) on hot v55 frontiers.
set -euo pipefail
ROOT="/home/user/DEV/rad/matrix-multiplication-flip-graph"; cd "$ROOT"
FMM="$ROOT/work/builds/cargo-v16/release/fmm"
RES="$ROOT/runs/20261129T1003Z-structured-formats-n6/results"
V55="$ROOT/work/raw/rtx4090-screen-v55-30min-sk8-222-uw8-197-kk8-228-ul8-blockrev174-and-sw6-110"
DIR="$ROOT/work/raw/rtx4090-screen-v56-smoke-5min-ul8-171-sk8-221zt-uw8-196"
source "$ROOT/code/gpu_cycle_lib.sh"
echo "[$(ts)] === v56-smoke (3x100s, cargo-v16): ul8=171 block-rev Z_T relay2 + sk8=221 Z -> F2 ternary-only + uw8=196 gen4 F2 ==="

cp "$V55/jobs/12_ul8_rev175_zt_relay/ul8_r171_8c2dd99bdfb3244c.scheme.txt" "$DIR/starts/ul8_r171_rev.zt.txt"
q_to_f2 "$RES/sk8_r221_z.scheme.txt" "$DIR/starts/sk8_r221_z.f2.txt" sk8 sk8_r221_z_f2
UW8_M4=$(ls "$V55/jobs/05_uw8_cur_f2_s6/mod4/"uw8_r196_*.scheme.txt | head -n 1)
cp "$UW8_M4" "$DIR/starts/uw8_r196_gen4.f2.txt"
verify_starts
echo "[$(ts)] Verified all starts"

run_zt_relay  01_ul8_171_zt_relay2 ul 8 ul8 "$DIR/starts/ul8_r171_rev.zt.txt" 171 1597 2048 6 50000 100 95651 170
run_seeded_f2 02_sk8_221_f2_zt     sk 8 sk8 "$DIR/starts/sk8_r221_z.f2.txt" 221 222 210 0 3183 2048 6 100 95652 12 221 "--ternary-only"
run_seeded_f2 03_uw8_196_f2_s6     uw 8 uw8 "$DIR/starts/uw8_r196_gen4.f2.txt" 196 196 178 196 3183 2048 6 100 95653 12 196

echo "[$(ts)] === v56-smoke COMPLETE ==="
