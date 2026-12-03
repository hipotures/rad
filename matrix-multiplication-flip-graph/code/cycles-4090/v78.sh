#!/usr/bin/env bash
# Agent 4090 Cycle 77 (v78): 15 x 120 s, cargo-v16, seeds 97801-97815.
# ul6 two-stage below the new 77 record: stage 1 (harvest only 76) from 6 lift images (8), auto stage 2 (3);
# ul7 from the 119 Z image with harvest only 118 (record 118 is Q -> a Z/Z_T 118 is a ring improvement) (4).
set -euo pipefail
ROOT="/home/user/DEV/rad/matrix-multiplication-flip-graph"; cd "$ROOT"
FMM="$ROOT/work/builds/cargo-v16/release/fmm"
J77="$ROOT/work/raw/rtx4090-screen-v77-30min-uw5-51-two-stage-and-small-format-lift-image-sweep/jobs"
RES="$ROOT/runs/20261129T1003Z-structured-formats-n6/results"
DIR="$ROOT/work/raw/rtx4090-screen-v78-30min-ul6-76-two-stage-and-ul7-118-ring"
source "$ROOT/code/gpu_cycle_lib.sh"
echo "[$(ts)] === CYCLE 77/v78 (15x120s): ul6 76 stage 1 (8) + stage 2 (3) + ul7 118 ring from 119 Z (4) ==="

i=0
for f in 182698d5cd5b4fd3 461103d7a2e830cc 70550388b660e5dc a462d6651b2e0b97 c294f7565270151f ec32a1cf3981fc95; do
  i=$((i + 1)); q_to_f2 "$J77/12_ul6_78_3183_s6/lifted/ul6_r77_${f}_zt.scheme.txt" "$DIR/starts/ul6_r77_$i.f2.txt" ul6 ul6_r77_$i
done
q_to_f2 "$RES/ul7_r119_z.scheme.txt" "$DIR/starts/ul7_r119.f2.txt" ul7 ul7_r119
verify_starts
echo "[$(ts)] Verified all starts"

BM_F=""; BM_R=999999
pick_m4() { if [[ -n "$LAST_MOD4_FILE" && "$LAST_MOD4_RANK" -lt "$BM_R" ]]; then BM_F="$LAST_MOD4_FILE"; BM_R="$LAST_MOD4_RANK"; fi; }
n=0
for x in 1:3183:6 2:3183:6 3:3183:6 4:3183:6 5:3183:6 6:3183:6 1:68719:8 2:68719:8; do
  IFS=: read -r s fl sl <<< "$x"; n=$((n + 1))
  run_seeded_f2 0${n}_ul6_77_${s}_st1_${fl}_s$sl ul 6 ul6 "$DIR/starts/ul6_r77_$s.f2.txt" 77 76 66 76 "$fl" 2048 "$sl" 120 $((97800 + n)) 12 76; pick_m4
done
if [[ -n "$BM_F" && "$BM_R" -le 76 ]]; then
  run_seeded_f2 09_ul6_st2_s6 ul 6 ul6 "$BM_F" "$BM_R" "$BM_R" 66 "$BM_R" 3183  2048 6 120 97809 12 76
  run_seeded_f2 10_ul6_st2_bb ul 6 ul6 "$BM_F" "$BM_R" "$BM_R" 66 "$BM_R" 68719 2048 8 120 97810 12 76
  run_seeded_f2 11_ul6_st2_s4 ul 6 ul6 "$BM_F" "$BM_R" "$BM_R" 66 "$BM_R" 3183  2048 4 120 97811 12 76
else
  run_seeded_f2 09_ul6_77_3_st1_bb ul 6 ul6 "$DIR/starts/ul6_r77_3.f2.txt" 77 76 66 76 68719 2048 8 120 97809 12 76
  run_seeded_f2 10_ul6_77_4_st1_s4 ul 6 ul6 "$DIR/starts/ul6_r77_4.f2.txt" 77 76 66 76 3183  2048 4 120 97810 12 76
  run_seeded_f2 11_ul6_77_5_st1_s8 ul 6 ul6 "$DIR/starts/ul6_r77_5.f2.txt" 77 76 66 76 3183  2048 8 120 97811 12 76
fi
run_seeded_f2 12_ul7_119_3183_s6  ul 7 ul7 "$DIR/starts/ul7_r119.f2.txt" 119 118 104 118 3183  2048 6 120 97812 12 118
run_seeded_f2 13_ul7_119_68719_s8 ul 7 ul7 "$DIR/starts/ul7_r119.f2.txt" 119 118 104 118 68719 2048 8 120 97813 12 118
run_seeded_f2 14_ul7_119_3183_s4  ul 7 ul7 "$DIR/starts/ul7_r119.f2.txt" 119 118 104 118 3183  2048 4 120 97814 12 118
run_seeded_f2 15_ul7_119_3183_s8  ul 7 ul7 "$DIR/starts/ul7_r119.f2.txt" 119 118 104 118 3183  2048 8 120 97815 12 118

echo "[$(ts)] === CYCLE 77/v78 COMPLETE ==="
