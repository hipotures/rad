#!/usr/bin/env bash
# Agent 4090 Cycle 74 (v75): 15 x 120 s, cargo-v16, seeds 97501-97515.
# uw8 two-stage below the new 196 record: stage 1 (harvest only 195) from 4 lift images (8), auto-chained
# stage 2 at the best 195 gen4 (3); lift-image F2 probes on us7 / uw6 / uk6 (3183 s6) and uw8 196 frontier (1).
set -euo pipefail
ROOT="/home/user/DEV/rad/matrix-multiplication-flip-graph"; cd "$ROOT"
FMM="$ROOT/work/builds/cargo-v16/release/fmm"
J74="$ROOT/work/raw/rtx4090-screen-v74-30min-uw8-196-frontier-seeded-and-3183-sweep/jobs"
RES="$ROOT/runs/20261129T1003Z-structured-formats-n6/results"
DIR="$ROOT/work/raw/rtx4090-screen-v75-30min-uw8-195-two-stage-and-us7-uw6-uk6-probe"
source "$ROOT/code/gpu_cycle_lib.sh"
echo "[$(ts)] === CYCLE 74/v75 (15x120s): uw8 195 stage 1 (8) + stage 2 (3) + us7 uw6 uk6 probes (3) + uw8 196 frontier (1) ==="

i=0
for f in $(ls "$J74"/*/lifted/uw8_r196_*_zt.scheme.txt | sed -n '1,4p'); do
  i=$((i + 1)); q_to_f2 "$f" "$DIR/starts/uw8_r196_$i.f2.txt" uw8 uw8_r196_$i
done
for x in us7_r135_zt uw6_r86_zt uk6_r81_zt; do q_to_f2 "$RES/$x.scheme.txt" "$DIR/starts/${x%_*}.f2.txt" "${x%%_*}" "${x%_*}_f2"; done
cp "$(ls "$J74/08_uw8_196_4_3183_s4/mod4"/*.scheme.txt | sed -n '50p')" "$DIR/starts/uw8_r196_fr.f2.txt"
verify_starts
echo "[$(ts)] Verified all starts"

BM_F=""; BM_R=999999
pick_m4() { if [[ -n "$LAST_MOD4_FILE" && "$LAST_MOD4_RANK" -lt "$BM_R" ]]; then BM_F="$LAST_MOD4_FILE"; BM_R="$LAST_MOD4_RANK"; fi; }
n=0
for x in 1:3183:6 2:3183:6 3:3183:6 4:3183:6 1:68719:8 2:68719:8 3:3183:4 4:3183:8; do
  IFS=: read -r s fl sl <<< "$x"; n=$((n + 1))
  run_seeded_f2 0${n}_uw8_196_${s}_st1_${fl}_s$sl uw 8 uw8 "$DIR/starts/uw8_r196_$s.f2.txt" 196 195 180 195 "$fl" 2048 "$sl" 120 $((97500 + n)) 12 195; pick_m4
done
if [[ -n "$BM_F" && "$BM_R" -le 195 ]]; then
  run_seeded_f2 09_uw8_st2_s6 uw 8 uw8 "$BM_F" "$BM_R" "$BM_R" 180 "$BM_R" 3183  2048 6 120 97509 12 195
  run_seeded_f2 10_uw8_st2_bb uw 8 uw8 "$BM_F" "$BM_R" "$BM_R" 180 "$BM_R" 68719 2048 8 120 97510 12 195
  run_seeded_f2 11_uw8_st2_s4 uw 8 uw8 "$BM_F" "$BM_R" "$BM_R" 180 "$BM_R" 3183  2048 4 120 97511 12 195
else
  run_seeded_f2 09_uw8_196_1_st1_s6b uw 8 uw8 "$DIR/starts/uw8_r196_1.f2.txt" 196 195 180 195 3183 2048 6 120 97509 12 195
  run_seeded_f2 10_uw8_196_2_st1_s6b uw 8 uw8 "$DIR/starts/uw8_r196_2.f2.txt" 196 195 180 195 3183 2048 6 120 97510 12 195
  run_seeded_f2 11_uw8_196_3_st1_s6b uw 8 uw8 "$DIR/starts/uw8_r196_3.f2.txt" 196 195 180 195 3183 2048 6 120 97511 12 195
fi
run_seeded_f2 12_us7_135_3183_s6 us 7 us7 "$DIR/starts/us7_r135.f2.txt" 135 134 119 134 3183 2048 6 120 97512 12 134
run_seeded_f2 13_uw6_86_3183_s6  uw 6 uw6 "$DIR/starts/uw6_r86.f2.txt"  86 85 72 85 3183 2048 6 120 97513 12 85
run_seeded_f2 14_uk6_81_3183_s6  uk 6 uk6 "$DIR/starts/uk6_r81.f2.txt"  81 80 68 80 3183 2048 6 120 97514 12 80
run_seeded_f2 15_uw8_196fr_s6    uw 8 uw8 "$DIR/starts/uw8_r196_fr.f2.txt" 196 196 180 196 3183 2048 6 120 97515 12 196

echo "[$(ts)] === CYCLE 74/v75 COMPLETE ==="
