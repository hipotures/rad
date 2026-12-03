#!/usr/bin/env bash
# Agent 4090 Cycle 80 (v81): 15 x 120 s, cargo-v16, seeds 98101-98115.
# Stage 2 (frontier-seeded F2 directly on stuck_step_2 gen4 files from v80 lift-image stage 1):
# kk8 (record 227) from 225 gen4 (4) and 226 gen4 (3); uk8 (record 192) from 191 gen4 (5);
# plus fresh stage 1 from the kk8 227 / uk8 192 record images with other flags (3).
set -euo pipefail
ROOT="/home/user/DEV/rad/matrix-multiplication-flip-graph"; cd "$ROOT"
FMM="$ROOT/work/builds/cargo-v16/release/fmm"
J80="$ROOT/work/raw/rtx4090-screen-v80-30min-ul6-75-from-stuck-gen4-and-lift-image-sweep-11-formats/jobs"
RES="$ROOT/runs/20261129T1003Z-structured-formats-n6/results"
DIR="$ROOT/work/raw/rtx4090-screen-v81-30min-kk8-uk8-frontier-seeded-stage2"
source "$ROOT/code/gpu_cycle_lib.sh"
echo "[$(ts)] === CYCLE 80/v81 (15x120s): kk8 stage 2 at 225/226 (7) + uk8 stage 2 at 191 (5) + stage 1 kk8/uk8 (3) ==="
K="$J80/12_kk8_227_3183_s6/mod4"; U="$J80/13_uk8_192_3183_s6/mod4"
q_to_f2 "$RES/kk8_r227_zt.scheme.txt" "$DIR/starts/kk8_r227.f2.txt" kk8 kk8_r227
q_to_f2 "$RES/uk8_r192_zt.scheme.txt" "$DIR/starts/uk8_r192.f2.txt" uk8 uk8_r192
verify_starts
echo "[$(ts)] Verified all starts"

run_seeded_f2 01_kk8_225a_fr_s6 kk 8 kk8 "$K/kk8_r225_0791e2fca715d6cf.scheme.txt" 225 225 212 225 3183  2048 6 120 98101 12 226
run_seeded_f2 02_kk8_225a_fr_bb kk 8 kk8 "$K/kk8_r225_0791e2fca715d6cf.scheme.txt" 225 225 212 225 68719 2048 8 120 98102 12 226
run_seeded_f2 03_kk8_225b_fr_s6 kk 8 kk8 "$K/kk8_r225_3360692cf337bcb2.scheme.txt" 225 225 212 225 3183  2048 6 120 98103 12 226
run_seeded_f2 04_kk8_225b_fr_bb kk 8 kk8 "$K/kk8_r225_3360692cf337bcb2.scheme.txt" 225 225 212 225 68719 2048 8 120 98104 12 226
run_seeded_f2 05_kk8_226a_fr_s6 kk 8 kk8 "$K/kk8_r226_11e49ce473c8141c.scheme.txt" 226 226 212 226 3183  2048 6 120 98105 12 226
run_seeded_f2 06_kk8_226b_fr_s6 kk 8 kk8 "$K/kk8_r226_57d636e539dd7b98.scheme.txt" 226 226 212 226 3183  2048 6 120 98106 12 226
run_seeded_f2 07_kk8_226c_fr_bb kk 8 kk8 "$K/kk8_r226_b03bf6d0a54cbd5b.scheme.txt" 226 226 212 226 68719 2048 8 120 98107 12 226
run_seeded_f2 08_uk8_191a_fr_s6 uk 8 uk8 "$U/uk8_r191_11ac1439bf6e0730.scheme.txt" 191 191 177 191 3183  2048 6 120 98108 12 191
run_seeded_f2 09_uk8_191b_fr_s6 uk 8 uk8 "$U/uk8_r191_32fdbedd84796a28.scheme.txt" 191 191 177 191 3183  2048 6 120 98109 12 191
run_seeded_f2 10_uk8_191c_fr_s6 uk 8 uk8 "$U/uk8_r191_5629e55a511df58f.scheme.txt" 191 191 177 191 3183  2048 6 120 98110 12 191
run_seeded_f2 11_uk8_191d_fr_bb uk 8 uk8 "$U/uk8_r191_8f6b22fe3b346893.scheme.txt" 191 191 177 191 68719 2048 8 120 98111 12 191
run_seeded_f2 12_uk8_191e_fr_bb uk 8 uk8 "$U/uk8_r191_be1ba514813e1104.scheme.txt" 191 191 177 191 68719 2048 8 120 98112 12 191
run_seeded_f2 13_kk8_227_st1_bb kk 8 kk8 "$DIR/starts/kk8_r227.f2.txt" 227 226 212 226 68719 2048 8 120 98113 12 226
run_seeded_f2 14_kk8_227_st1_s4 kk 8 kk8 "$DIR/starts/kk8_r227.f2.txt" 227 226 212 226 3183  2048 4 120 98114 12 226
run_seeded_f2 15_uk8_192_st1_bb uk 8 uk8 "$DIR/starts/uk8_r192.f2.txt" 192 191 177 191 68719 2048 8 120 98115 12 191

echo "[$(ts)] === CYCLE 80/v81 COMPLETE ==="
