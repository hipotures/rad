#!/usr/bin/env bash
# Agent 4090 Cycle 65 (v66): 15 x 120 s = 1800 s, cargo-v16, seeds 96601-96615. kt family exploitation + fresh kt borders.
set -euo pipefail
ROOT="/home/user/DEV/rad/matrix-multiplication-flip-graph"; cd "$ROOT"
FMM="$ROOT/work/builds/cargo-v16/release/fmm"
RES="$ROOT/runs/20261129T1003Z-structured-formats-n6/results"
V65="$ROOT/work/raw/rtx4090-screen-v65-30min-kt10-244-chain-kt9-kt8-kt7-kt6-f2"
DIR="$ROOT/work/raw/rtx4090-screen-v66-30min-kt6-53-kt9-180-kt-borders-kt8-kt7-wt7"
source "$ROOT/code/gpu_cycle_lib.sh"
echo "[$(ts)] === CYCLE 65/v66 (15x120s): kt6<=53 (4) + kt9<=180 (4) + borders kt10<-kt9_181, kt7<-kt6_54 + kt8 (2) + kt7 + kt10 + wt7 ==="

q_to_f2 "$RES/kt6_r54_zt.scheme.txt" "$DIR/starts/kt6_r54.f2.txt" kt6 kt6_r54_f2
q_to_f2 "$V65/jobs/14_kt6_55_f2_s6/lifted/kt6_r54_3c6aed43c04e7495_q.txt" "$DIR/starts/kt6_r54_b.f2.txt" kt6 kt6_r54_b_f2
q_to_f2 "$RES/kt9_r181_zt.scheme.txt" "$DIR/starts/kt9_r181.f2.txt" kt9 kt9_r181_f2
q_to_f2 "$V65/jobs/09_kt9_182_f2_bb/lifted/kt9_r181_08ff3e7dde2ad89f_q.txt" "$DIR/starts/kt9_r181_b.f2.txt" kt9 kt9_r181_b_f2
"$FMM" border kt 10 zt "$RES/kt9_r181_zt.scheme.txt" > "$DIR/starts/kt10_border181.zt.txt"
"$FMM" border kt 7 zt "$RES/kt6_r54_zt.scheme.txt" > "$DIR/starts/kt7_border54.zt.txt"
for x in kt8_r130_zt:kt8 kt7_r88_zt:kt7 kt10_r244_zt:kt10 wt7_r105_zt:wt7; do
  q_to_f2 "$RES/${x%%:*}.scheme.txt" "$DIR/starts/${x%%:*}.f2.txt" "${x##*:}" "${x%%:*}_f2"
done
verify_starts
K10B=$(scheme_rank "$DIR/starts/kt10_border181.zt.txt"); K7B=$(scheme_rank "$DIR/starts/kt7_border54.zt.txt")
echo "[$(ts)] Verified all starts (kt10_border181=$K10B kt7_border54=$K7B)"

# ---- kt6 <= 53
run_seeded_f2 01_kt6_54_f2_s6  kt 6 kt6 "$DIR/starts/kt6_r54.f2.txt"   54 53 46 53 3183 2048 6 120 96601 12 53
K6W_F="$LAST_WIN_FILE"; K6W_R="$LAST_WIN_RANK"
run_seeded_f2 02_kt6_54_f2_bb  kt 6 kt6 "$DIR/starts/kt6_r54.f2.txt"   54 53 46 53 68719 2048 8 120 96602 12 53
if [[ -n "$LAST_WIN_FILE" && "$LAST_WIN_RANK" -lt "$K6W_R" ]]; then K6W_F="$LAST_WIN_FILE"; K6W_R="$LAST_WIN_RANK"; fi
run_seeded_f2 03_kt6_54b_f2_s8 kt 6 kt6 "$DIR/starts/kt6_r54_b.f2.txt" 54 53 46 53 3183 2048 8 120 96603 12 53
if [[ -n "$LAST_WIN_FILE" && "$LAST_WIN_RANK" -lt "$K6W_R" ]]; then K6W_F="$LAST_WIN_FILE"; K6W_R="$LAST_WIN_RANK"; fi
if [[ -n "$K6W_F" && "$K6W_R" -le 53 ]]; then
  q_to_f2 "$K6W_F" "$DIR/starts/kt6_chain.f2.txt" kt6 kt6_chain_f2
  run_seeded_f2 04_kt6_chain_s6 kt 6 kt6 "$DIR/starts/kt6_chain.f2.txt" "$K6W_R" $((K6W_R - 1)) 44 $((K6W_R - 1)) 3183 2048 6 120 96604 12 $((K6W_R - 1))
else
  run_seeded_f2 04_kt6_54_f2_s10 kt 6 kt6 "$DIR/starts/kt6_r54.f2.txt" 54 53 46 53 3183 2048 10 120 96604 12 53
fi

# ---- kt9 <= 180
run_seeded_f2 05_kt9_181_f2_bb  kt 9 kt9 "$DIR/starts/kt9_r181.f2.txt"   181 180 165 180 68719 2048 8 120 96605 12 180
K9W_F="$LAST_WIN_FILE"; K9W_R="$LAST_WIN_RANK"
run_seeded_f2 06_kt9_181b_f2_bb kt 9 kt9 "$DIR/starts/kt9_r181_b.f2.txt" 181 180 165 180 68719 2048 8 120 96606 12 180
if [[ -n "$LAST_WIN_FILE" && "$LAST_WIN_RANK" -lt "$K9W_R" ]]; then K9W_F="$LAST_WIN_FILE"; K9W_R="$LAST_WIN_RANK"; fi
run_seeded_f2 07_kt9_181_f2_s6  kt 9 kt9 "$DIR/starts/kt9_r181.f2.txt"   181 180 165 180 3183 2048 6 120 96607 12 180
if [[ -n "$LAST_WIN_FILE" && "$LAST_WIN_RANK" -lt "$K9W_R" ]]; then K9W_F="$LAST_WIN_FILE"; K9W_R="$LAST_WIN_RANK"; fi
if [[ -n "$K9W_F" && "$K9W_R" -le 180 ]]; then
  q_to_f2 "$K9W_F" "$DIR/starts/kt9_chain.f2.txt" kt9 kt9_chain_f2
  run_seeded_f2 08_kt9_chain_bb kt 9 kt9 "$DIR/starts/kt9_chain.f2.txt" "$K9W_R" $((K9W_R - 1)) 160 $((K9W_R - 1)) 68719 2048 8 120 96608 12 $((K9W_R - 1))
else
  run_seeded_f2 08_kt9_181_f2_s10 kt 9 kt9 "$DIR/starts/kt9_r181.f2.txt" 181 180 165 180 3183 2048 10 120 96608 12 180
fi

# ---- fresh kt borders from the new records
run_zt_relay 09_kt10_border181_relay kt 10 kt10 "$DIR/starts/kt10_border181.zt.txt" "$K10B" 1597 2048 8 50000 120 96609 243
run_zt_relay 10_kt7_border54_relay   kt 7 kt7   "$DIR/starts/kt7_border54.zt.txt"   "$K7B"  1597 2048 8 50000 120 96610 87

# ---- kt8 / kt7 / kt10 / wt7
run_seeded_f2 11_kt8_130_f2_s10 kt 8 kt8 "$DIR/starts/kt8_r130_zt.f2.txt" 130 129 115 129 3183 2048 10 120 96611 12 129
run_seeded_f2 12_kt8_130_f2_bb2 kt 8 kt8 "$DIR/starts/kt8_r130_zt.f2.txt" 130 129 115 129 68719 2048 8 120 96612 12 129
run_seeded_f2 13_kt7_88_f2_bb   kt 7 kt7 "$DIR/starts/kt7_r88_zt.f2.txt"  88 87 78 87 68719 2048 8 120 96613 12 87
run_seeded_f2 14_kt10_244_f2_bb2 kt 10 kt10 "$DIR/starts/kt10_r244_zt.f2.txt" 244 243 225 243 68719 2048 8 120 96614 12 243
run_seeded_f2 15_wt7_105_f2_s6  wt 7 wt7 "$DIR/starts/wt7_r105_zt.f2.txt" 105 104 92 104 3183 2048 6 120 96615 12 104

echo "[$(ts)] === CYCLE 65/v66 COMPLETE ==="
