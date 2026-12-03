#!/usr/bin/env bash
# Agent 4090 Cycle 69 (v70): 15 x 120 s, cargo-v16, seeds 97001-97015.
# Lift-image F2 (68719 s8 / 3183 s6) on double-prize families (ug<->gt, uu<->ut) + more kt10/kt8 stage-1 seeds.
set -euo pipefail
ROOT="/home/user/DEV/rad/matrix-multiplication-flip-graph"; cd "$ROOT"
FMM="$ROOT/work/builds/cargo-v16/release/fmm"
RES="$ROOT/runs/20261129T1003Z-structured-formats-n6/results"
J68="$ROOT/work/raw/rtx4090-screen-v68-30min-kt10-243-kt8-128-kt9-179-frontier-seeded/jobs"
DIR="$ROOT/work/raw/rtx4090-screen-v70-30min-ug7-ug8-uu8-uu9-uu10-double-prize-f2-and-kt10-kt8-stage1"
source "$ROOT/code/gpu_cycle_lib.sh"
echo "[$(ts)] === CYCLE 69/v70 (15x120s): ug7 (3) + ug8 (2) + uu8 (2) + uu7 + uu9 + uu10 F2 from record images + kt10/kt8 stage-1 (5) ==="

for x in ug7_r165_zt:ug7 ug8_r222_zt:ug8 uu8_r103_q:uu8 uu7_r74_zt:uu7 uu9_r143_q:uu9 uu10_r189_q:uu10; do
  q_to_f2 "$RES/${x%%:*}.scheme.txt" "$DIR/starts/${x%%:*}.f2.txt" "${x##*:}" "${x%%:*}_f2"
done
q_to_f2 "$J68/02_kt10_243b_bb/lifted/kt10_r243_10a5dff9197fd953_zt.scheme.txt" "$DIR/starts/kt10_r243_d.f2.txt" kt10 kt10_r243_d
q_to_f2 "$J68/02_kt10_243b_bb/lifted/kt10_r243_3b7eaded50255cf7_zt.scheme.txt" "$DIR/starts/kt10_r243_e.f2.txt" kt10 kt10_r243_e
q_to_f2 "$J68/04_kt10_243d_s6/lifted/kt10_r243_92e9e7b0f5ec70f7_zt.scheme.txt" "$DIR/starts/kt10_r243_f.f2.txt" kt10 kt10_r243_f
q_to_f2 "$J68/07_kt8_128b_bb/lifted/kt8_r128_15e0629a30e7f9fc_zt.scheme.txt" "$DIR/starts/kt8_r128_d.f2.txt" kt8 kt8_r128_d
q_to_f2 "$J68/07_kt8_128b_bb/lifted/kt8_r128_b3f5d066cb8b0ebe_zt.scheme.txt" "$DIR/starts/kt8_r128_e.f2.txt" kt8 kt8_r128_e
verify_starts
echo "[$(ts)] Verified all starts"

run_seeded_f2 01_ug7_165_bb   ug 7 ug7 "$DIR/starts/ug7_r165_zt.f2.txt" 165 164 148 164 68719 2048 8  120 97001 12 164
run_seeded_f2 02_ug7_165_s6   ug 7 ug7 "$DIR/starts/ug7_r165_zt.f2.txt" 165 164 148 164 3183  2048 6  120 97002 12 164
run_seeded_f2 03_ug7_165_bb10 ug 7 ug7 "$DIR/starts/ug7_r165_zt.f2.txt" 165 164 148 164 68719 2048 10 120 97003 12 164
run_seeded_f2 04_ug8_222_bb   ug 8 ug8 "$DIR/starts/ug8_r222_zt.f2.txt" 222 221 200 221 68719 2048 8  120 97004 12 221
run_seeded_f2 05_ug8_222_s6   ug 8 ug8 "$DIR/starts/ug8_r222_zt.f2.txt" 222 221 200 221 3183  2048 6  120 97005 12 221
run_seeded_f2 06_uu8_103_bb   uu 8 uu8 "$DIR/starts/uu8_r103_q.f2.txt"  103 103 92 103 68719 2048 8  120 97006 12 103
run_seeded_f2 07_uu8_103_s6   uu 8 uu8 "$DIR/starts/uu8_r103_q.f2.txt"  103 103 92 103 3183  2048 6  120 97007 12 103
run_seeded_f2 08_uu7_74_bb    uu 7 uu7 "$DIR/starts/uu7_r74_zt.f2.txt"   74 73 65 73 68719 2048 8  120 97008 12 73
run_seeded_f2 09_uu9_143_bb   uu 9 uu9 "$DIR/starts/uu9_r143_q.f2.txt"  143 143 128 143 68719 2048 8 120 97009 12 143
run_seeded_f2 10_uu10_189_bb  uu 10 uu10 "$DIR/starts/uu10_r189_q.f2.txt" 189 189 170 189 68719 2048 8 120 97010 12 189
run_seeded_f2 11_kt10_243d_st1 kt 10 kt10 "$DIR/starts/kt10_r243_d.f2.txt" 243 242 242 242 68719 2048 10 120 97011 12 242
run_seeded_f2 12_kt10_243e_st1 kt 10 kt10 "$DIR/starts/kt10_r243_e.f2.txt" 243 242 242 242 68719 2048 10 120 97012 12 242
run_seeded_f2 13_kt10_243f_st1 kt 10 kt10 "$DIR/starts/kt10_r243_f.f2.txt" 243 242 242 242 3183  2048 10 120 97013 12 242
run_seeded_f2 14_kt8_128d_st1  kt 8 kt8 "$DIR/starts/kt8_r128_d.f2.txt" 128 127 127 127 68719 2048 10 120 97014 12 127
run_seeded_f2 15_kt8_128e_st1  kt 8 kt8 "$DIR/starts/kt8_r128_e.f2.txt" 128 127 127 127 3183  2048 10 120 97015 12 127

echo "[$(ts)] === CYCLE 69/v70 COMPLETE ==="
