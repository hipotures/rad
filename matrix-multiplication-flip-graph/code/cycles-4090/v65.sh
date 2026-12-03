#!/usr/bin/env bash
# Agent 4090 Cycle 64 (v65): 15 x 120 s = 1800 s, cargo-v16, seeds 96501-96515. Exploit the kt family (kt10 245 -> 244 in v64).
set -euo pipefail
ROOT="/home/user/DEV/rad/matrix-multiplication-flip-graph"; cd "$ROOT"
FMM="$ROOT/work/builds/cargo-v16/release/fmm"
RES="$ROOT/runs/20261129T1003Z-structured-formats-n6/results"
V64="$ROOT/work/raw/rtx4090-screen-v64-30min-n9-n10-kt-wt-f2-relay-and-st8-st9-f3"
DIR="$ROOT/work/raw/rtx4090-screen-v65-30min-kt10-244-chain-kt9-kt8-kt7-kt6-f2"
source "$ROOT/code/gpu_cycle_lib.sh"
echo "[$(ts)] === CYCLE 64/v65 (15x120s): kt10 <= 243 (8 incl. auto-chain) + kt9 (3) + kt8/kt7/kt6 F2 + uk7 F2 ==="

cp "$RES/kt10_r244_zt.scheme.txt" "$DIR/starts/kt10_r244.zt.txt"
q_to_f2 "$RES/kt10_r244_zt.scheme.txt" "$DIR/starts/kt10_r244.f2.txt" kt10 kt10_r244_f2
q_to_f2 "$RES/kt10_r245_zt.scheme.txt" "$DIR/starts/kt10_r245.f2.txt" kt10 kt10_r245_f2
cp "$V64/jobs/02_kt10_245_f2_bb/mod4/kt10_r244_00afaf0d631ccc27.scheme.txt" "$DIR/starts/kt10_r244_gen4.f2.txt"
for x in kt9_r182_zt:kt9 kt8_r130_zt:kt8 kt7_r88_zt:kt7 kt6_r55_zt:kt6 uk7_r127_q:uk7; do
  q_to_f2 "$RES/${x%%:*}.scheme.txt" "$DIR/starts/${x%%:*}.f2.txt" "${x##*:}" "${x%%:*}_f2"
done
verify_starts
echo "[$(ts)] Verified all starts"

# ---- kt10 <= 243
run_seeded_f2 01_kt10_244_f2_s6  kt 10 kt10 "$DIR/starts/kt10_r244.f2.txt" 244 243 225 243 3183 2048 6 120 96501 12 243
B_F="$LAST_MOD4_FILE"; B_R="$LAST_MOD4_RANK"; W_F="$LAST_WIN_FILE"; W_R="$LAST_WIN_RANK"
run_seeded_f2 02_kt10_244_f2_bb  kt 10 kt10 "$DIR/starts/kt10_r244.f2.txt" 244 243 225 243 68719 2048 8 120 96502 12 243
if [[ -n "$LAST_MOD4_FILE" && "$LAST_MOD4_RANK" -lt "$B_R" ]]; then B_F="$LAST_MOD4_FILE"; B_R="$LAST_MOD4_RANK"; fi
if [[ -n "$LAST_WIN_FILE" && "$LAST_WIN_RANK" -lt "$W_R" ]]; then W_F="$LAST_WIN_FILE"; W_R="$LAST_WIN_RANK"; fi
run_seeded_f2 03_kt10_244_f2_s10 kt 10 kt10 "$DIR/starts/kt10_r244.f2.txt" 244 243 225 243 3183 2048 10 120 96503 12 243
if [[ -n "$LAST_MOD4_FILE" && "$LAST_MOD4_RANK" -lt "$B_R" ]]; then B_F="$LAST_MOD4_FILE"; B_R="$LAST_MOD4_RANK"; fi
if [[ -n "$LAST_WIN_FILE" && "$LAST_WIN_RANK" -lt "$W_R" ]]; then W_F="$LAST_WIN_FILE"; W_R="$LAST_WIN_RANK"; fi
run_zt_relay  04_kt10_244_relay  kt 10 kt10 "$DIR/starts/kt10_r244.zt.txt" 244 1597 2048 6 50000 120 96504 243
run_seeded_f2 05_kt10_244g4_s8   kt 10 kt10 "$DIR/starts/kt10_r244_gen4.f2.txt" 244 243 225 243 3183 2048 8 120 96505 12 243
run_seeded_f2 06_kt10_245_f2_s6b kt 10 kt10 "$DIR/starts/kt10_r245.f2.txt" 245 243 225 243 3183 2048 6 120 96506 12 243
if [[ -n "$W_F" && "$W_R" -le 243 ]]; then
  q_to_f2 "$W_F" "$DIR/starts/kt10_chain.f2.txt" kt10 kt10_chain_f2
  run_seeded_f2 07_kt10_chainW_s6 kt 10 kt10 "$DIR/starts/kt10_chain.f2.txt" "$W_R" $((W_R - 1)) 225 $((W_R - 1)) 3183 2048 6 120 96507 12 $((W_R - 1))
  run_seeded_f2 08_kt10_chainW_bb kt 10 kt10 "$DIR/starts/kt10_chain.f2.txt" "$W_R" $((W_R - 1)) 225 $((W_R - 1)) 68719 2048 8 120 96508 12 $((W_R - 1))
elif [[ -n "$B_F" && "$B_R" -le 243 ]]; then
  run_seeded_f2 07_kt10_chainM_s6 kt 10 kt10 "$B_F" "$B_R" "$B_R" 225 "$B_R" 3183 2048 6 120 96507 12 243
  run_seeded_f2 08_kt10_chainM_bb kt 10 kt10 "$B_F" "$B_R" "$B_R" 225 "$B_R" 68719 2048 8 120 96508 12 243
else
  run_seeded_f2 07_kt10_244_f2_s4  kt 10 kt10 "$DIR/starts/kt10_r244.f2.txt" 244 243 225 243 3183 2048 4 120 96507 12 243
  run_seeded_f2 08_kt10_245_f2_bb10 kt 10 kt10 "$DIR/starts/kt10_r245.f2.txt" 245 243 225 243 68719 2048 10 120 96508 12 243
fi

# ---- kt9 <= 181 (23 gen4 at 181 in v64, all stuck_step_2)
run_seeded_f2 09_kt9_182_f2_bb  kt 9 kt9 "$DIR/starts/kt9_r182_zt.f2.txt" 182 181 165 181 68719 2048 8 120 96509 12 181
run_seeded_f2 10_kt9_182_f2_s8  kt 9 kt9 "$DIR/starts/kt9_r182_zt.f2.txt" 182 181 165 181 3183 2048 8 120 96510 12 181
run_seeded_f2 11_kt9_182_f2_s10 kt 9 kt9 "$DIR/starts/kt9_r182_zt.f2.txt" 182 181 165 181 3183 2048 10 120 96511 12 181

# ---- smaller kt + uk7
run_seeded_f2 12_kt8_130_f2_bb  kt 8 kt8 "$DIR/starts/kt8_r130_zt.f2.txt" 130 129 115 129 68719 2048 8 120 96512 12 129
run_seeded_f2 13_kt7_88_f2_s6   kt 7 kt7 "$DIR/starts/kt7_r88_zt.f2.txt" 88 87 78 87 3183 2048 6 120 96513 12 87
run_seeded_f2 14_kt6_55_f2_s6   kt 6 kt6 "$DIR/starts/kt6_r55_zt.f2.txt" 55 54 48 54 3183 2048 6 120 96514 12 54
run_seeded_f2 15_uk7_127_f2_s8  uk 7 uk7 "$DIR/starts/uk7_r127_q.f2.txt" 127 126 115 126 3183 2048 8 120 96515 12 126

echo "[$(ts)] === CYCLE 64/v65 COMPLETE ==="
