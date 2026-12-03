#!/usr/bin/env bash
# Agent 4090 Cycle 67 (v68): 15 x 120 s = 1800 s, cargo-v16, seeds 96801-96815.
# Frontier-seeded F2 directly from the v67 stuck_step_2 gen4 files (kt10 243, kt8 128, kt9 179) + kt9/kt8 lift images.
set -euo pipefail
ROOT="/home/user/DEV/rad/matrix-multiplication-flip-graph"; cd "$ROOT"
FMM="$ROOT/work/builds/cargo-v16/release/fmm"
RES="$ROOT/runs/20261129T1003Z-structured-formats-n6/results"
J67="$ROOT/work/raw/rtx4090-screen-v67-30min-kt9-179-kt8-128-kt10-243-chains/jobs"
L66="$ROOT/work/raw/rtx4090-screen-v66-30min-kt6-53-kt9-180-kt-borders-kt8-kt7-wt7/jobs/06_kt9_181b_f2_bb/lifted"
DIR="$ROOT/work/raw/rtx4090-screen-v68-30min-kt10-243-kt8-128-kt9-179-frontier-seeded"
source "$ROOT/code/gpu_cycle_lib.sh"
echo "[$(ts)] === CYCLE 67/v68 (15x120s): frontier-seeded F2 on kt10 243 (5) / kt8 128 (5) / kt9 179 (2) + kt9 180 lift images (3) ==="

cp "$J67/10_kt10_244_bb10/mod4/kt10_r243_00b62a4107c4e24f.scheme.txt" "$DIR/starts/kt10_r243_a.f2.txt"
cp "$J67/10_kt10_244_bb10/mod4/kt10_r243_6020598f90041735.scheme.txt" "$DIR/starts/kt10_r243_b.f2.txt"
cp "$J67/10_kt10_244_bb10/mod4/kt10_r243_af1521148d3c3e7e.scheme.txt" "$DIR/starts/kt10_r243_c.f2.txt"
cp "$J67/11_kt10_244_bb12/mod4/kt10_r243_3e5d3251cbb0a2d1.scheme.txt" "$DIR/starts/kt10_r243_d.f2.txt"
cp "$J67/06_kt8_129_bb/mod4/kt8_r128_00d3350513595239.scheme.txt"     "$DIR/starts/kt8_r128_a.f2.txt"
cp "$J67/06_kt8_129_bb/mod4/kt8_r128_7a7d0f1d4d3ead86.scheme.txt"     "$DIR/starts/kt8_r128_b.f2.txt"
cp "$J67/09_kt8_129_bb10/mod4/kt8_r128_00ee6068344d3784.scheme.txt"   "$DIR/starts/kt8_r128_c.f2.txt"
cp "$J67/05_kt9_180b_bb2/mod4/kt9_r179_8c5a22001d9f891e.scheme.txt"   "$DIR/starts/kt9_r179_a.f2.txt"
q_to_f2 "$L66/kt9_r180_6e6aca27758771e5_zt.scheme.txt" "$DIR/starts/kt9_r180_d.f2.txt" kt9 kt9_r180_d_f2
q_to_f2 "$L66/kt9_r180_aa038879b4739e25_zt.scheme.txt" "$DIR/starts/kt9_r180_e.f2.txt" kt9 kt9_r180_e_f2
q_to_f2 "$L66/kt9_r180_5824faf0f4f2e3c5_zt.scheme.txt" "$DIR/starts/kt9_r180_f.f2.txt" kt9 kt9_r180_f_f2
verify_starts
echo "[$(ts)] Verified all starts"

run_seeded_f2 01_kt10_243a_s6 kt 10 kt10 "$DIR/starts/kt10_r243_a.f2.txt" 243 243 225 243 3183  2048 6 120 96801 12 243
run_seeded_f2 02_kt10_243b_bb kt 10 kt10 "$DIR/starts/kt10_r243_b.f2.txt" 243 243 225 243 68719 2048 8 120 96802 12 243
run_seeded_f2 03_kt10_243c_s4 kt 10 kt10 "$DIR/starts/kt10_r243_c.f2.txt" 243 243 225 243 3183  2048 4 120 96803 12 243
run_seeded_f2 04_kt10_243d_s6 kt 10 kt10 "$DIR/starts/kt10_r243_d.f2.txt" 243 243 225 243 3183  2048 6 120 96804 12 243
run_seeded_f2 05_kt10_243a_bb kt 10 kt10 "$DIR/starts/kt10_r243_a.f2.txt" 243 243 225 243 68719 2048 8 120 96805 12 243

run_seeded_f2 06_kt8_128a_s6 kt 8 kt8 "$DIR/starts/kt8_r128_a.f2.txt" 128 128 110 128 3183  2048 6 120 96806 12 128
run_seeded_f2 07_kt8_128b_bb kt 8 kt8 "$DIR/starts/kt8_r128_b.f2.txt" 128 128 110 128 68719 2048 8 120 96807 12 128
run_seeded_f2 08_kt8_128c_s4 kt 8 kt8 "$DIR/starts/kt8_r128_c.f2.txt" 128 128 110 128 3183  2048 4 120 96808 12 128
run_seeded_f2 09_kt8_128c_bb kt 8 kt8 "$DIR/starts/kt8_r128_c.f2.txt" 128 128 110 128 68719 2048 8 120 96809 12 128
run_seeded_f2 10_kt8_128a_s8 kt 8 kt8 "$DIR/starts/kt8_r128_a.f2.txt" 128 128 110 128 3183  2048 8 120 96810 12 128

run_seeded_f2 11_kt9_179a_s6 kt 9 kt9 "$DIR/starts/kt9_r179_a.f2.txt" 179 179 160 179 3183  2048 6 120 96811 12 179
run_seeded_f2 12_kt9_179a_bb kt 9 kt9 "$DIR/starts/kt9_r179_a.f2.txt" 179 179 160 179 68719 2048 8 120 96812 12 179
run_seeded_f2 13_kt9_180d_bb kt 9 kt9 "$DIR/starts/kt9_r180_d.f2.txt" 180 179 160 179 68719 2048 8 120 96813 12 179
run_seeded_f2 14_kt9_180e_bb kt 9 kt9 "$DIR/starts/kt9_r180_e.f2.txt" 180 179 160 179 68719 2048 8 120 96814 12 179
run_seeded_f2 15_kt9_180f_bb kt 9 kt9 "$DIR/starts/kt9_r180_f.f2.txt" 180 179 160 179 68719 2048 8 120 96815 12 179

echo "[$(ts)] === CYCLE 67/v68 COMPLETE ==="
