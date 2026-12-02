#!/usr/bin/env bash
# Agent 4090 Cycle 57 (v58): 15 x 120 s = 1800 s, cargo-v16, seeds 95801-95815.
set -euo pipefail
ROOT="/home/user/DEV/rad/matrix-multiplication-flip-graph"; cd "$ROOT"
FMM="$ROOT/work/builds/cargo-v16/release/fmm"
RES="$ROOT/runs/20261129T1003Z-structured-formats-n6/results"
V56="$ROOT/work/raw/rtx4090-screen-v56-30min-sk8-220-hunt-ul8-blockrev-quad-sw8-249-kk8-f3-us7-border"
V57="$ROOT/work/raw/rtx4090-screen-v57-30min-sk8-219-sw8-244-relay-ul8-169-f2-and-n78-borders"
DIR="$ROOT/work/raw/rtx4090-screen-v58-30min-sk8-218-chain-ul8-f3-n78-borders-relay2"
source "$ROOT/code/gpu_cycle_lib.sh"
echo "[$(ts)] === CYCLE 57/v58 (15x120s): sk8<=218 chain (6) + sw8 244 F2 + ul8 F3/F2 (2) + ww7 182/us8 199 relay2 + ul8<-ul7_123 & uk8<-uk7_129 borders + kk8/uw7/ss8 F2 ==="

M4=$V57/jobs/03_sk8_220q_s8/mod4
cp "$M4/sk8_r218_0603a6674efa1c41.scheme.txt" "$DIR/starts/sk8_r218_ss3a.f2.txt"
cp "$M4/sk8_r218_65009420f84846ac.scheme.txt" "$DIR/starts/sk8_r218_ss3b.f2.txt" 2>/dev/null || cp "$(ls "$M4"/sk8_r218_*.scheme.txt | tail -n 1)" "$DIR/starts/sk8_r218_ss3b.f2.txt"
cp "$M4/sk8_r219_a8a5ab8788e4cbf4.scheme.txt" "$DIR/starts/sk8_r219_ss5.f2.txt" 2>/dev/null || cp "$(ls "$M4"/sk8_r219_*.scheme.txt | head -n 1)" "$DIR/starts/sk8_r219_ss5.f2.txt"
q_to_f2 "$RES/sk8_r219_q.scheme.txt" "$DIR/starts/sk8_r219_q.f2.txt" sk8 sk8_r219_q_f2
q_to_f2 "$RES/sw8_r244_zt.scheme.txt" "$DIR/starts/sw8_r244.f2.txt" sw8 sw8_r244_f2
cp "$V56/jobs/08_ul8_revA_relay/ul8_r170_aad1c986e9eff383.scheme.txt" "$DIR/starts/ul8_r170_revA.zt.txt"
zt_to_f3 "$DIR/starts/ul8_r170_revA.zt.txt" "$DIR/starts/ul8_r170_revA.f3.txt" ul8 ul8_r170_revA_f3
q_to_f2 "$DIR/starts/ul8_r170_revA.zt.txt" "$DIR/starts/ul8_r170_revA.f2.txt" ul8 ul8_r170_revA_f2
cp "$V57/jobs/15_ww7_border115_relay/ww7_r182_506083e5f6b5b86b.scheme.txt" "$DIR/starts/ww7_r182_b115.zt.txt"
cp "$V57/jobs/13_us8_border135_relay/us8_r199_53cc9c5815b75b78.scheme.txt" "$DIR/starts/us8_r199_b135.zt.txt"
"$FMM" border ul 8 zt "$RES/ul7_r123_zt.scheme.txt" > "$DIR/starts/ul8_border123.zt.txt"
"$FMM" border uk 8 zt "$RES/uk7_r129_zt.scheme.txt" > "$DIR/starts/uk8_border129.zt.txt"
q_to_f2 "$RES/kk8_r227_zt.scheme.txt" "$DIR/starts/kk8_r227.f2.txt" kk8 kk8_r227_f2
q_to_f2 "$RES/uw7_r133_zt.scheme.txt" "$DIR/starts/uw7_r133.f2.txt" uw7 uw7_r133_f2
q_to_f2 "$RES/ss8_r229_q.scheme.txt" "$DIR/starts/ss8_r229.f2.txt" ss8 ss8_r229_f2
verify_starts
ULB=$(scheme_rank "$DIR/starts/ul8_border123.zt.txt"); UKB=$(scheme_rank "$DIR/starts/uk8_border129.zt.txt")
echo "[$(ts)] Verified all starts (ul8_border123=$ULB uk8_border129=$UKB)"

# ---- Block A (01..06): sk8 <= 218 auto-chain
run_seeded_f2 01_sk8_218a_s6 sk 8 sk8 "$DIR/starts/sk8_r218_ss3a.f2.txt" 218 218 200 218 3183 2048 6 120 95801 12 218
B_F="$LAST_MOD4_FILE"; B_R="$LAST_MOD4_RANK"
run_seeded_f2 02_sk8_218b_bb sk 8 sk8 "$DIR/starts/sk8_r218_ss3b.f2.txt" 218 218 200 218 68719 2048 8 120 95802 12 218
if [[ -n "$LAST_MOD4_FILE" && "$LAST_MOD4_RANK" -lt "$B_R" ]]; then B_F="$LAST_MOD4_FILE"; B_R="$LAST_MOD4_RANK"; fi
if [[ -n "$B_F" && "$B_R" -le 217 ]]; then
  run_seeded_f2 03_sk8_chain1_s6 sk 8 sk8 "$B_F" "$B_R" "$B_R" 200 "$B_R" 3183 2048 6 120 95803 12 218
  C_F="$LAST_MOD4_FILE"; C_R="$LAST_MOD4_RANK"
  if [[ -n "$C_F" && "$C_R" -lt "$B_R" ]]; then B_F="$C_F"; B_R="$C_R"; fi
  run_seeded_f2 04_sk8_chain2_s4 sk 8 sk8 "$B_F" "$B_R" "$B_R" 200 "$B_R" 3183 2048 4 120 95804 12 218
else
  run_seeded_f2 03_sk8_219q_s8  sk 8 sk8 "$DIR/starts/sk8_r219_q.f2.txt" 219 218 200 218 3183 2048 8 120 95803 12 218
  run_seeded_f2 04_sk8_218a_s4  sk 8 sk8 "$DIR/starts/sk8_r218_ss3a.f2.txt" 218 218 200 218 3183 2048 4 120 95804 12 218
fi
run_seeded_f2 05_sk8_219ss5_s10 sk 8 sk8 "$DIR/starts/sk8_r219_ss5.f2.txt" 219 218 200 218 3183 2048 10 120 95805 12 218
run_seeded_f2 06_sk8_219q_s10   sk 8 sk8 "$DIR/starts/sk8_r219_q.f2.txt" 219 218 200 218 3183 2048 10 120 95806 12 218

# ---- Block B (07..09): sw8 244 F2 (Relay stalled), ul8 170 F3 + F2 slack 10
run_seeded_f2 07_sw8_244_f2_s6  sw 8 sw8 "$DIR/starts/sw8_r244.f2.txt" 244 243 225 243 3183 2048 6 120 95807 12 243
run_seeded_f3 08_ul8_170_f3_s6  ul 8 ul8 "$DIR/starts/ul8_r170_revA.f3.txt" 170 169 155 2027 2048 6 120 95808 12 169
run_seeded_f2 09_ul8_170_f2_s10 ul 8 ul8 "$DIR/starts/ul8_r170_revA.f2.txt" 170 169 150 169 3183 2048 10 120 95809 12 169

# ---- Block C (10..13): border basins (relay2 + two fresh n=8 borders)
run_zt_relay 10_ww7_182_relay2_s6  ww 7 ww7 "$DIR/starts/ww7_r182_b115.zt.txt" 182 1597 2048 6 50000 120 95810 180
run_zt_relay 11_us8_199_relay2_s6  us 8 us8 "$DIR/starts/us8_r199_b135.zt.txt" 199 1597 2048 6 50000 120 95811 196
run_zt_relay 12_ul8_border123_relay ul 8 ul8 "$DIR/starts/ul8_border123.zt.txt" "$ULB" 1597 2048 8 50000 120 95812 169
run_zt_relay 13_uk8_border129_relay uk 8 uk8 "$DIR/starts/uk8_border129.zt.txt" "$UKB" 1597 2048 8 50000 120 95813 191

# ---- Block D (14..15): kBigBurst F2 on kk8 227 / uw7 133 / (ss8 if time)
run_seeded_f2 14_kk8_227_bb_s10 kk 8 kk8 "$DIR/starts/kk8_r227.f2.txt" 227 226 208 226 68719 2048 10 120 95814 12 226
run_seeded_f2 15_uw7_133_f2_s8  uw 7 uw7 "$DIR/starts/uw7_r133.f2.txt" 133 132 118 132 3183 2048 8 120 95815 12 132

echo "[$(ts)] === CYCLE 57/v58 COMPLETE ==="
