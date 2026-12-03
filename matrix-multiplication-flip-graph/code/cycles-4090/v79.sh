#!/usr/bin/env bash
# Agent 4090 Cycle 78 (v79): 15 x 120 s, cargo-v16, seeds 97901-97915.
# ul6 two-stage below the new 76 record: stage 1 (harvest only 75) from 6 lift images of 6 different v78 jobs (8), auto stage 2 (3);
# lift-image F2 (harvest only R-1): ul7 117 from the new 118 Z record (2), ul8 169 from 170 Z_T (1), kt6 53 from 54 Z_T (1).
set -euo pipefail
ROOT="/home/user/DEV/rad/matrix-multiplication-flip-graph"; cd "$ROOT"
FMM="$ROOT/work/builds/cargo-v16/release/fmm"
J78="$ROOT/work/raw/rtx4090-screen-v78-30min-ul6-76-two-stage-and-ul7-118-ring/jobs"
RES="$ROOT/runs/20261129T1003Z-structured-formats-n6/results"
DIR="$ROOT/work/raw/rtx4090-screen-v79-30min-ul6-75-two-stage-ul7-117-ul8-kt6"
source "$ROOT/code/gpu_cycle_lib.sh"
echo "[$(ts)] === CYCLE 78/v79 (15x120s): ul6 75 stage 1 (8) + stage 2 (3) + ul7 117 (2) + ul8 169 (1) + kt6 53 (1) ==="

i=0
for x in 01_ul6_77_1_st1_3183_s6:02179ca53ab13ded 02_ul6_77_2_st1_3183_s6:04c530d803ffe661 03_ul6_77_3_st1_3183_s6:002bcb1eec5681a9 \
         04_ul6_77_4_st1_3183_s6:0062d09a0291ac5d 05_ul6_77_5_st1_3183_s6:0032e5ed848e322d 06_ul6_77_6_st1_3183_s6:00469dd99de8041f; do
  i=$((i + 1)); IFS=: read -r j h <<< "$x"
  q_to_f2 "$J78/$j/lifted/ul6_r76_${h}_zt.scheme.txt" "$DIR/starts/ul6_r76_$i.f2.txt" ul6 ul6_r76_$i
done
q_to_f2 "$RES/ul7_r118_z.scheme.txt" "$DIR/starts/ul7_r118.f2.txt" ul7 ul7_r118
q_to_f2 "$RES/ul8_r170_zt.scheme.txt" "$DIR/starts/ul8_r170.f2.txt" ul8 ul8_r170
q_to_f2 "$RES/kt6_r54_zt.scheme.txt" "$DIR/starts/kt6_r54.f2.txt" kt6 kt6_r54
verify_starts
echo "[$(ts)] Verified all starts"

BM_F=""; BM_R=999999
pick_m4() { if [[ -n "$LAST_MOD4_FILE" && "$LAST_MOD4_RANK" -lt "$BM_R" ]]; then BM_F="$LAST_MOD4_FILE"; BM_R="$LAST_MOD4_RANK"; fi; }
n=0
for x in 1:3183:6 2:3183:6 3:3183:6 4:3183:6 5:3183:6 6:3183:6 1:68719:8 3:68719:8; do
  IFS=: read -r s fl sl <<< "$x"; n=$((n + 1))
  run_seeded_f2 0${n}_ul6_76_${s}_st1_${fl}_s$sl ul 6 ul6 "$DIR/starts/ul6_r76_$s.f2.txt" 76 75 65 75 "$fl" 2048 "$sl" 120 $((97900 + n)) 12 75; pick_m4
done
if [[ -n "$BM_F" && "$BM_R" -le 75 ]]; then
  run_seeded_f2 09_ul6_st2_s6 ul 6 ul6 "$BM_F" "$BM_R" "$BM_R" 65 "$BM_R" 3183  2048 6 120 97909 12 75
  run_seeded_f2 10_ul6_st2_bb ul 6 ul6 "$BM_F" "$BM_R" "$BM_R" 65 "$BM_R" 68719 2048 8 120 97910 12 75
  run_seeded_f2 11_ul6_st2_s4 ul 6 ul6 "$BM_F" "$BM_R" "$BM_R" 65 "$BM_R" 3183  2048 4 120 97911 12 75
else
  run_seeded_f2 09_ul6_76_4_st1_bb ul 6 ul6 "$DIR/starts/ul6_r76_4.f2.txt" 76 75 65 75 68719 2048 8 120 97909 12 75
  run_seeded_f2 10_ul6_76_5_st1_s4 ul 6 ul6 "$DIR/starts/ul6_r76_5.f2.txt" 76 75 65 75 3183  2048 4 120 97910 12 75
  run_seeded_f2 11_ul6_76_6_st1_s8 ul 6 ul6 "$DIR/starts/ul6_r76_6.f2.txt" 76 75 65 75 3183  2048 8 120 97911 12 75
fi
run_seeded_f2 12_ul7_118_3183_s6  ul 7 ul7 "$DIR/starts/ul7_r118.f2.txt" 118 117 104 117 3183  2048 6 120 97912 12 117
run_seeded_f2 13_ul7_118_68719_s8 ul 7 ul7 "$DIR/starts/ul7_r118.f2.txt" 118 117 104 117 68719 2048 8 120 97913 12 117
run_seeded_f2 14_ul8_170_3183_s6  ul 8 ul8 "$DIR/starts/ul8_r170.f2.txt" 170 169 155 169 3183  2048 6 120 97914 12 169
run_seeded_f2 15_kt6_54_3183_s6   kt 6 kt6 "$DIR/starts/kt6_r54.f2.txt"  54  53  44  53  3183  2048 6 120 97915 12 53

echo "[$(ts)] === CYCLE 78/v79 COMPLETE ==="
