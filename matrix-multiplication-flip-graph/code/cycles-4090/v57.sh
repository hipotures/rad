#!/usr/bin/env bash
# Agent 4090 Cycle 56 (v57): 15 x 120 s = 1800 s, cargo-v16, seeds 95701-95715.
set -euo pipefail
ROOT="/home/user/DEV/rad/matrix-multiplication-flip-graph"; cd "$ROOT"
FMM="$ROOT/work/builds/cargo-v16/release/fmm"
RES="$ROOT/runs/20261129T1003Z-structured-formats-n6/results"
V55="$ROOT/work/raw/rtx4090-screen-v55-30min-sk8-222-uw8-197-kk8-228-ul8-blockrev174-and-sw6-110"
V56="$ROOT/work/raw/rtx4090-screen-v56-30min-sk8-220-hunt-ul8-blockrev-quad-sw8-249-kk8-f3-us7-border"
UL4="$ROOT/work/raw/rtx4090-screen-v33-30min-panels-lie-blockrev-and-fulljac-f3/jobs/11_ul4_rev_f2/lifted"
DIR="$ROOT/work/raw/rtx4090-screen-v57-30min-sk8-219-sw8-244-relay-ul8-169-f2-and-n78-borders"
source "$ROOT/code/gpu_cycle_lib.sh"
echo "[$(ts)] === CYCLE 56/v57 (15x120s): sk8<=219 (4) + sw8 244 Relay4/5 (2) + ul8<=169 (5) + us7 relay + borders us8<-us7_135, sw7<-sw6_110, ww7<-ww6_115 ==="

# sk8: v56/03 gen4 at 220 + other deep v55 221 frontiers + the 220 Q lift
SK220_M4=$(ls "$V56/jobs/03_sk8_ss6b_s10/mod4/"sk8_r220_*.scheme.txt | head -n 1)
cp "$SK220_M4" "$DIR/starts/sk8_r220_gen4.f2.txt"
cp "$V55/jobs/01_sk8_222_a_s6/mod4/sk8_r221_09be0255afa9bb4e.scheme.txt" "$DIR/starts/sk8_r221_ss5c.f2.txt"
cp "$V55/jobs/01_sk8_222_a_s6/mod4/sk8_r221_75a8bf5e8a4b90e4.scheme.txt" "$DIR/starts/sk8_r221_ss5d.f2.txt"
q_to_f2 "$RES/sk8_r220_q.scheme.txt" "$DIR/starts/sk8_r220_q.f2.txt" sk8 sk8_r220_q_f2
# sw8 244
cp "$RES/sw8_r244_zt.scheme.txt" "$DIR/starts/sw8_r244.zt.txt"
# ul8: F2 gen4 at 170 (v56/07), revA 170 Z_T, fresh block-rev 175 seeds
cp "$(ls "$V56/jobs/07_ul8_171_f2_bb/mod4/"ul8_r170_*.scheme.txt | head -n 1)" "$DIR/starts/ul8_r170_gen4.f2.txt"
cp "$V56/jobs/08_ul8_revA_relay/ul8_r170_aad1c986e9eff383.scheme.txt" "$DIR/starts/ul8_r170_revA.zt.txt"
"$FMM" block-rev ul 4 "$UL4/ul4_r27_2c5550206a526e4e_zt.scheme.txt" > "$DIR/starts/ul8_r175_revC.zt.txt"
"$FMM" block-rev ul 4 "$UL4/ul4_r27_41c56675b333766b_zt.scheme.txt" > "$DIR/starts/ul8_r175_revD.zt.txt"
# us7 + fresh borders
cp "$RES/us7_r135_zt.scheme.txt" "$DIR/starts/us7_r135.zt.txt"
"$FMM" border us 8 zt "$RES/us7_r135_zt.scheme.txt" > "$DIR/starts/us8_border135.zt.txt"
"$FMM" border sw 7 zt "$RES/sw6_r110_zt.scheme.txt" > "$DIR/starts/sw7_border110.zt.txt"
"$FMM" border ww 7 zt "$RES/ww6_r115_zt.scheme.txt" > "$DIR/starts/ww7_border115.zt.txt"
verify_starts
ULC=$(scheme_rank "$DIR/starts/ul8_r175_revC.zt.txt"); ULD=$(scheme_rank "$DIR/starts/ul8_r175_revD.zt.txt")
US8B=$(scheme_rank "$DIR/starts/us8_border135.zt.txt"); SW7B=$(scheme_rank "$DIR/starts/sw7_border110.zt.txt"); WW7B=$(scheme_rank "$DIR/starts/ww7_border115.zt.txt")
echo "[$(ts)] Verified all starts (ul8 revC=$ULC revD=$ULD us8B=$US8B sw7B=$SW7B ww7B=$WW7B)"

# ---- Block A (01..04): sk8 <= 219 (recipe that worked in v56/03: flags 3183, slack 10)
run_seeded_f2 01_sk8_220g4_s10 sk 8 sk8 "$DIR/starts/sk8_r220_gen4.f2.txt" 220 220 200 220 3183 2048 10 120 95701 12 220
A_M4F="$LAST_MOD4_FILE"; A_M4R="$LAST_MOD4_RANK"
run_seeded_f2 02_sk8_ss5c_s10 sk 8 sk8 "$DIR/starts/sk8_r221_ss5c.f2.txt" 221 220 200 220 3183 2048 10 120 95702 12 220
if [[ -n "$LAST_MOD4_FILE" && "$LAST_MOD4_RANK" -lt "$A_M4R" ]]; then A_M4F="$LAST_MOD4_FILE"; A_M4R="$LAST_MOD4_RANK"; fi
if [[ -n "$A_M4F" && "$A_M4R" -le 219 ]]; then
  run_seeded_f2 03_sk8_chain_s6 sk 8 sk8 "$A_M4F" "$A_M4R" "$A_M4R" 200 "$A_M4R" 3183 2048 6 120 95703 12 219
else
  run_seeded_f2 03_sk8_220q_s8 sk 8 sk8 "$DIR/starts/sk8_r220_q.f2.txt" 220 219 200 219 3183 2048 8 120 95703 12 219
fi
run_seeded_f2 04_sk8_ss5d_s10 sk 8 sk8 "$DIR/starts/sk8_r221_ss5d.f2.txt" 221 220 200 220 3183 2048 10 120 95704 12 220

# ---- Block B (05..06): sw8 244 Z_T (Relay still moving in v56/10)
run_zt_relay 05_sw8_244_relay4_s6 sw 8 sw8 "$DIR/starts/sw8_r244.zt.txt" 244 1597 2048 6 50000 120 95705 243
run_zt_relay 06_sw8_relay5_s4     sw 8 sw8 "$LAST_RELAY_FILE" "$LAST_RELAY_RANK" 1597 2048 4 50000 120 95706 243

# ---- Block C (07..11): ul8 <= 169
run_seeded_f2 07_ul8_170g4_f2_s6  ul 8 ul8 "$DIR/starts/ul8_r170_gen4.f2.txt" 170 169 150 169 3183 2048 6 120 95707 12 169
run_seeded_f2 08_ul8_170g4_f2_bb  ul 8 ul8 "$DIR/starts/ul8_r170_gen4.f2.txt" 170 169 150 169 68719 2048 8 120 95708 12 169
run_zt_relay  09_ul8_revA170_relay_s6 ul 8 ul8 "$DIR/starts/ul8_r170_revA.zt.txt" 170 1597 2048 6 50000 120 95709 169
run_zt_relay  10_ul8_revC_relay   ul 8 ul8 "$DIR/starts/ul8_r175_revC.zt.txt" "$ULC" 1597 2048 8 50000 120 95710 169
run_zt_relay  11_ul8_revD_relay   ul 8 ul8 "$DIR/starts/ul8_r175_revD.zt.txt" "$ULD" 1597 2048 8 50000 120 95711 169

# ---- Block D (12..15): us7 relay + fresh borders
run_zt_relay 12_us7_135_relay_s6   us 7 us7 "$DIR/starts/us7_r135.zt.txt" 135 1597 2048 6 50000 120 95712 134
run_zt_relay 13_us8_border135_relay us 8 us8 "$DIR/starts/us8_border135.zt.txt" "$US8B" 1597 2048 8 50000 120 95713 196
run_zt_relay 14_sw7_border110_relay sw 7 sw7 "$DIR/starts/sw7_border110.zt.txt" "$SW7B" 1597 2048 8 50000 120 95714 171
run_zt_relay 15_ww7_border115_relay ww 7 ww7 "$DIR/starts/ww7_border115.zt.txt" "$WW7B" 1597 2048 8 50000 120 95715 180

echo "[$(ts)] === CYCLE 56/v57 COMPLETE ==="
