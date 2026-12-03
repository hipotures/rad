#!/usr/bin/env bash
# Agent 4090 Cycle 81 (v82): 15 x 120 s, cargo-v16, seeds 98201-98215.
# kk8 (record 227): frontier-seeded F2 from the v81 gen4 files that got furthest in Hensel lifting
# (no_reconstruction / stuck_step_10; `fmm lift --attempts 64` still fails on them): 224 (8), 225 (3);
# uk8 (record 192): frontier at 190 (2) and from stuck_step_5 191 files (2).
set -euo pipefail
ROOT="/home/user/DEV/rad/matrix-multiplication-flip-graph"; cd "$ROOT"
FMM="$ROOT/work/builds/cargo-v16/release/fmm"
J81="$ROOT/work/raw/rtx4090-screen-v81-30min-kk8-uk8-frontier-seeded-stage2/jobs"
DIR="$ROOT/work/raw/rtx4090-screen-v82-30min-kk8-near-lift-frontier-and-uk8-190"
source "$ROOT/code/gpu_cycle_lib.sh"
echo "[$(ts)] === CYCLE 81/v82 (15x120s): kk8 near-lift frontier 224 (8) / 225 (3) + uk8 frontier 190 (2) / 191 (2) ==="
k() { echo "$J81/$1/mod4/kk8_r$2_$3.scheme.txt"; }
u() { echo "$J81/$1/mod4/uk8_r$2_$3.scheme.txt"; }

run_seeded_f2 01_kk8_224a_s6 kk 8 kk8 "$(k 01_kk8_225a_fr_s6 224 2c09335350544d24)" 224 224 212 224 3183  2048 6 120 98201 12 226
run_seeded_f2 02_kk8_224b_s6 kk 8 kk8 "$(k 03_kk8_225b_fr_s6 224 03c8d0cf8f953e05)" 224 224 212 224 3183  2048 6 120 98202 12 226
run_seeded_f2 03_kk8_224c_s6 kk 8 kk8 "$(k 02_kk8_225a_fr_bb 224 6d0317300a6bd1cb)" 224 224 212 224 3183  2048 6 120 98203 12 226
run_seeded_f2 04_kk8_224d_s6 kk 8 kk8 "$(k 04_kk8_225b_fr_bb 224 cef1d946d6da9218)" 224 224 212 224 3183  2048 6 120 98204 12 226
run_seeded_f2 05_kk8_224e_s6 kk 8 kk8 "$(k 04_kk8_225b_fr_bb 224 dc0deed2e0b6f007)" 224 224 212 224 3183  2048 6 120 98205 12 226
run_seeded_f2 06_kk8_224f_s6 kk 8 kk8 "$(k 03_kk8_225b_fr_s6 224 fb6077fe8202762e)" 224 224 212 224 3183  2048 6 120 98206 12 226
run_seeded_f2 07_kk8_224a_bb kk 8 kk8 "$(k 01_kk8_225a_fr_s6 224 2c09335350544d24)" 224 224 212 224 68719 2048 8 120 98207 12 226
run_seeded_f2 08_kk8_224b_bb kk 8 kk8 "$(k 03_kk8_225b_fr_s6 224 03c8d0cf8f953e05)" 224 224 212 224 68719 2048 8 120 98208 12 226
run_seeded_f2 09_kk8_225a_s6 kk 8 kk8 "$(k 01_kk8_225a_fr_s6 225 c7e8ca6d06b77d5a)" 225 225 212 225 3183  2048 6 120 98209 12 226
run_seeded_f2 10_kk8_225b_bb kk 8 kk8 "$(k 01_kk8_225a_fr_s6 225 53896da64ca20ef5)" 225 225 212 225 68719 2048 8 120 98210 12 226
run_seeded_f2 11_kk8_225c_s6 kk 8 kk8 "$(k 02_kk8_225a_fr_bb 225 36817d714690e98b)" 225 225 212 225 3183  2048 6 120 98211 12 226
run_seeded_f2 12_uk8_190a_s6 uk 8 uk8 "$(u 08_uk8_191a_fr_s6 190 2046ba774bb46550)" 190 190 177 190 3183  2048 6 120 98212 12 191
run_seeded_f2 13_uk8_190b_bb uk 8 uk8 "$(u 08_uk8_191a_fr_s6 190 9de8cda210687e2a)" 190 190 177 190 68719 2048 8 120 98213 12 191
run_seeded_f2 14_uk8_191f_s6 uk 8 uk8 "$(u 12_uk8_191e_fr_bb 191 4d4526924de014aa)" 191 191 177 191 3183  2048 6 120 98214 12 191
run_seeded_f2 15_uk8_191g_s6 uk 8 uk8 "$(u 11_uk8_191d_fr_bb 191 f1e85c782fb12f51)" 191 191 177 191 3183  2048 6 120 98215 12 191

echo "[$(ts)] === CYCLE 81/v82 COMPLETE ==="
