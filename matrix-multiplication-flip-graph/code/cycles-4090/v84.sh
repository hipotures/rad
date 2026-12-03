#!/usr/bin/env bash
# Agent 4090 Cycle 83 (v84): 15 x 120 s, cargo-v16, seeds 98401-98415.
# ul7 117: lift-image F2 (harvest only 117) from 6 non-record rank-118 lifts of v78 (Z[1/3]/Q, odd denominators) (8);
# ul6 75: lift-image F2 from 3 rank-76 lifts of the v78 stage-2 (frontier) jobs, other basins than the stage-1 lifts (4);
# F3 frontier-seeded (harvest at the gen4 rank) from v83 full_mod9 files: wt6 66 (record 67 Z[1/2]) (2), ss6 96 (record 97) (1).
set -euo pipefail
ROOT="/home/user/DEV/rad/matrix-multiplication-flip-graph"; cd "$ROOT"
FMM="$ROOT/work/builds/cargo-v16/release/fmm"
J78="$ROOT/work/raw/rtx4090-screen-v78-30min-ul6-76-two-stage-and-ul7-118-ring/jobs"
J83="$ROOT/work/raw/rtx4090-screen-v83-30min-f3-lift-image-sweep-even-den-and-parity-wall-formats/jobs"
DIR="$ROOT/work/raw/rtx4090-screen-v84-30min-ul7-117-multi-image-ul6-st2-images-wt6-ss6-f3-frontier"
source "$ROOT/code/gpu_cycle_lib.sh"
echo "[$(ts)] === CYCLE 83/v84 (15x120s): ul7 117 multi-image (8) + ul6 75 st2 images (4) + wt6/ss6 F3 frontier (3) ==="
i=0
for x in 14_ul7_119_3183_s4:005079e7537a5f73 14_ul7_119_3183_s4:0e4847a58bfece43 15_ul7_119_3183_s8:01ed91a1dafe8d79 \
         15_ul7_119_3183_s8:0cc0f77b008d80c0 13_ul7_119_68719_s8:307bb09ce73bda80 13_ul7_119_68719_s8:906aeca7bb37b35e; do
  i=$((i + 1)); IFS=: read -r j h <<< "$x"
  q_to_f2 "$J78/$j/lifted/ul7_r118_${h}_q.txt" "$DIR/starts/ul7_r118_$i.f2.txt" ul7 ul7_r118_$i
done
i=0
for x in 09_ul6_st2_s6:0177a5d03330b725 10_ul6_st2_bb:05f179f8d9f64417 11_ul6_st2_s4:01c9eaa8a626f2e0; do
  i=$((i + 1)); IFS=: read -r j h <<< "$x"
  q_to_f2 "$J78/$j/lifted/ul6_r76_${h}_zt.scheme.txt" "$DIR/starts/ul6_r76_$i.f2.txt" ul6 ul6_r76_$i
done
verify_starts
echo "[$(ts)] Verified all starts"
S="$DIR/starts"
for s in 1 2 3 4 5 6; do
  run_seeded_f2 0${s}_ul7_118_${s}_s6 ul 7 ul7 "$S/ul7_r118_$s.f2.txt" 118 117 104 117 3183 2048 6 120 $((98400 + s)) 12 117
done
run_seeded_f2 07_ul7_118_1_bb ul 7 ul7 "$S/ul7_r118_1.f2.txt" 118 117 104 117 68719 2048 8 120 98407 12 117
run_seeded_f2 08_ul7_118_5_bb ul 7 ul7 "$S/ul7_r118_5.f2.txt" 118 117 104 117 68719 2048 8 120 98408 12 117
run_seeded_f2 09_ul6_76_1_s6  ul 6 ul6 "$S/ul6_r76_1.f2.txt" 76 75 65 75 3183  2048 6 120 98409 12 75
run_seeded_f2 10_ul6_76_2_s6  ul 6 ul6 "$S/ul6_r76_2.f2.txt" 76 75 65 75 3183  2048 6 120 98410 12 75
run_seeded_f2 11_ul6_76_3_s6  ul 6 ul6 "$S/ul6_r76_3.f2.txt" 76 75 65 75 3183  2048 6 120 98411 12 75
run_seeded_f2 12_ul6_76_2_bb  ul 6 ul6 "$S/ul6_r76_2.f2.txt" 76 75 65 75 68719 2048 8 120 98412 12 75
run_seeded_f3 13_wt6_66a_f3fr_s6 wt 6 wt6 "$J83/03_wt6_67_f3_s6/mod4/wt6_r66_09a6f58e916ef3a1.scheme.txt" 66 66 56 2027 2048 6 120 98413 12 66
run_seeded_f3 14_wt6_66b_f3fr_s8 wt 6 wt6 "$J83/03_wt6_67_f3_s6/mod4/wt6_r66_12dfc8401d528648.scheme.txt" 66 66 56 2027 2048 8 120 98414 12 66
run_seeded_f3 15_ss6_96_f3fr_s6  ss 6 ss6 "$J83/10_ss6_97_f3_s8/mod4/ss6_r96_10268c7fa981a8b3.scheme.txt"  96 96 84 2027 2048 6 120 98415 12 96

echo "[$(ts)] === CYCLE 83/v84 COMPLETE ==="
