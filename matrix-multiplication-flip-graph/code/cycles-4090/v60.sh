#!/usr/bin/env bash
# Agent 4090 Cycle 59 (v60): 15 x 120 s = 1800 s, cargo-v16, seeds 96001-96015.
set -euo pipefail
ROOT="/home/user/DEV/rad/matrix-multiplication-flip-graph"; cd "$ROOT"
FMM="$ROOT/work/builds/cargo-v16/release/fmm"
RES="$ROOT/runs/20261129T1003Z-structured-formats-n6/results"
V59="$ROOT/work/raw/rtx4090-screen-v59-30min-ul8-169-frontier-quint-sk8-217-uk8-191"
DIR="$ROOT/work/raw/rtx4090-screen-v60-30min-ul8-168-frontier-sk8-217-and-untouched-sg-wg-kg-f2"
source "$ROOT/code/gpu_cycle_lib.sh"
echo "[$(ts)] === CYCLE 59/v60 (15x120s): ul8 168/169 deep frontiers (5) + sk8 (2) + first F2 on closed-form sg8/wg8/kg8/sg7/kg7 (6) + ul7/sk7 F2 ==="

J=$V59/jobs
cp "$J/05_ul8_chain_s6/mod4/ul8_r168_b1f94e0eda0b6712.scheme.txt"   "$DIR/starts/ul8_r168_ss11.f2.txt"
cp "$J/15_ul8_169ss6_s10/mod4/ul8_r169_2078e3f0b11450dd.scheme.txt" "$DIR/starts/ul8_r169_ss28.f2.txt"
cp "$J/03_ul8_169nr_s4/mod4/ul8_r168_258e2cae96ab9efd.scheme.txt"   "$DIR/starts/ul8_r168_norec.f2.txt"
cp "$J/01_ul8_169ss7_s6/mod4/ul8_r169_44189fb562b6a7f4.scheme.txt"  "$DIR/starts/ul8_r169_ss19.f2.txt"
cp "$J/10_sk8_chain_s6/mod4/sk8_r215_2f661185b50d8557.scheme.txt"   "$DIR/starts/sk8_r215_ss3.f2.txt"
q_to_f2 "$RES/sk8_r218_q.scheme.txt"  "$DIR/starts/sk8_r218_q.f2.txt" sk8 sk8_r218_q_f2
for x in sg8_r288_zt:sg8 wg8_r288_zt:wg8 kg8_r280_zt:kg8 sg7_r196_zt:sg7 kg7_r189_zt:kg7 ul7_r118_q:ul7 sk7_r142_q:sk7; do
  q_to_f2 "$RES/${x%%:*}.scheme.txt" "$DIR/starts/${x%%:*}.f2.txt" "${x##*:}" "${x%%:*}_f2"
done
verify_starts
echo "[$(ts)] Verified all starts"

# ---- Block A (01..05): ul8 <= 169 from the deepest 2-adic frontiers (harvest/Hensel at <= 169)
run_seeded_f2 01_ul8_168ss11_s6  ul 8 ul8 "$DIR/starts/ul8_r168_ss11.f2.txt"  168 169 150 169 3183 2048 6 120 96001 12 169
M_F="$LAST_MOD4_FILE"; M_R="$LAST_MOD4_RANK"
run_seeded_f2 02_ul8_169ss28_s6  ul 8 ul8 "$DIR/starts/ul8_r169_ss28.f2.txt"  169 169 150 169 3183 2048 6 120 96002 12 169
if [[ -n "$LAST_MOD4_FILE" && "$LAST_MOD4_RANK" -lt "$M_R" ]]; then M_F="$LAST_MOD4_FILE"; M_R="$LAST_MOD4_RANK"; fi
run_seeded_f2 03_ul8_168nr_bb    ul 8 ul8 "$DIR/starts/ul8_r168_norec.f2.txt" 168 169 150 169 68719 2048 8 120 96003 12 169
if [[ -n "$LAST_MOD4_FILE" && "$LAST_MOD4_RANK" -lt "$M_R" ]]; then M_F="$LAST_MOD4_FILE"; M_R="$LAST_MOD4_RANK"; fi
run_seeded_f2 04_ul8_169ss19_s10 ul 8 ul8 "$DIR/starts/ul8_r169_ss19.f2.txt"  169 169 150 169 3183 2048 10 120 96004 12 169
if [[ -n "$M_F" && "$M_R" -le 167 ]]; then
  run_seeded_f2 05_ul8_chain_s6 ul 8 ul8 "$M_F" "$M_R" 169 150 169 3183 2048 6 120 96005 12 169
else
  run_seeded_f2 05_ul8_168ss11_s4 ul 8 ul8 "$DIR/starts/ul8_r168_ss11.f2.txt" 168 169 150 169 3183 2048 4 120 96005 12 169
fi

# ---- Block B (06..07): sk8 <= 217 (215/216/217 are stuck_step_2 walls; try deep 215 frontier + kBigBurst from 218 lift)
run_seeded_f2 06_sk8_215ss3_s6   sk 8 sk8 "$DIR/starts/sk8_r215_ss3.f2.txt" 215 217 200 217 3183 2048 6 120 96006 12 217
run_seeded_f2 07_sk8_218q_bb_s10 sk 8 sk8 "$DIR/starts/sk8_r218_q.f2.txt"   218 217 200 217 68719 2048 10 120 96007 12 217

# ---- Block C (08..13): first-ever F2 C6 on closed-form sg/wg/kg records (only Z_T saturation runs before)
run_seeded_f2 08_sg8_288_f2_s6 sg 8 sg8 "$DIR/starts/sg8_r288_zt.f2.txt" 288 287 255 287 3183 2048 6 120 96008 12 287
run_seeded_f2 09_sg8_288_f2_bb sg 8 sg8 "$DIR/starts/sg8_r288_zt.f2.txt" 288 287 255 287 68719 2048 8 120 96009 12 287
run_seeded_f2 10_wg8_288_f2_s6 wg 8 wg8 "$DIR/starts/wg8_r288_zt.f2.txt" 288 287 255 287 3183 2048 6 120 96010 12 287
run_seeded_f2 11_kg8_280_f2_s6 kg 8 kg8 "$DIR/starts/kg8_r280_zt.f2.txt" 280 279 250 279 3183 2048 6 120 96011 12 279
run_seeded_f2 12_sg7_196_f2_s6 sg 7 sg7 "$DIR/starts/sg7_r196_zt.f2.txt" 196 195 175 195 3183 2048 6 120 96012 12 195
run_seeded_f2 13_kg7_189_f2_s6 kg 7 kg7 "$DIR/starts/kg7_r189_zt.f2.txt" 189 188 168 188 3183 2048 6 120 96013 12 188

# ---- Block D (14..15): ul7 / sk7 F2 with the sk8 recipe (slack 8 from the lift image, harvest rank-1)
run_seeded_f2 14_ul7_118_f2_s8 ul 7 ul7 "$DIR/starts/ul7_r118_q.f2.txt" 118 117 105 117 3183 2048 8 120 96014 12 117
run_seeded_f2 15_sk7_142_f2_s8 sk 7 sk7 "$DIR/starts/sk7_r142_q.f2.txt" 142 141 128 141 3183 2048 8 120 96015 12 141

echo "[$(ts)] === CYCLE 59/v60 COMPLETE ==="
