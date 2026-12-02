#!/usr/bin/env bash
# Agent 4090 Cycle 58 (v59): 15 x 120 s = 1800 s, cargo-v16, seeds 95901-95915.
set -euo pipefail
ROOT="/home/user/DEV/rad/matrix-multiplication-flip-graph"; cd "$ROOT"
FMM="$ROOT/work/builds/cargo-v16/release/fmm"
RES="$ROOT/runs/20261129T1003Z-structured-formats-n6/results"
V56="$ROOT/work/raw/rtx4090-screen-v56-30min-sk8-220-hunt-ul8-blockrev-quad-sw8-249-kk8-f3-us7-border"
V58="$ROOT/work/raw/rtx4090-screen-v58-30min-sk8-218-chain-ul8-f3-n78-borders-relay2"
DIR="$ROOT/work/raw/rtx4090-screen-v59-30min-ul8-169-frontier-quint-sk8-217-uk8-191"
source "$ROOT/code/gpu_cycle_lib.sh"
echo "[$(ts)] === CYCLE 58/v59 (15x120s): ul8<=169 frontier-seeded F2 (5) + sk8<=217 (5) + uk8 192 relay2/F2 (2) + ss7/ss8 F2 (2) + kk8 relay from border ==="

U=$V58/jobs/09_ul8_170_f2_s10/mod4
cp "$U/ul8_r169_3906d37af405092d.scheme.txt" "$DIR/starts/ul8_r169_ss7.f2.txt"
cp "$U/ul8_r169_99bd553ac909ad9e.scheme.txt" "$DIR/starts/ul8_r169_ss6.f2.txt"
cp "$U/ul8_r169_9523ff68ed49d135.scheme.txt" "$DIR/starts/ul8_r169_norec.f2.txt"
q_to_f2 "$V56/jobs/08_ul8_revA_relay/ul8_r170_aad1c986e9eff383.scheme.txt" "$DIR/starts/ul8_r170_revA.f2.txt" ul8 ul8_r170_revA_f2
q_to_f2 "$RES/sk8_r218_q.scheme.txt" "$DIR/starts/sk8_r218_q.f2.txt" sk8 sk8_r218_q_f2
cp "$V58/jobs/05_sk8_219ss5_s10/mod4/sk8_r218_f2dac69317fff319.scheme.txt" "$DIR/starts/sk8_r218_ss9.f2.txt"
cp "$V58/jobs/02_sk8_218b_bb/mod4/sk8_r218_ed237a7bdcbcf52b.scheme.txt" "$DIR/starts/sk8_r218_ss8a.f2.txt"
cp "$V58/jobs/01_sk8_218a_s6/mod4/sk8_r218_a1a4817726689d9c.scheme.txt" "$DIR/starts/sk8_r218_ss8b.f2.txt"
cp "$RES/uk8_r192_zt.scheme.txt" "$DIR/starts/uk8_r192.zt.txt"
q_to_f2 "$RES/uk8_r192_zt.scheme.txt" "$DIR/starts/uk8_r192.f2.txt" uk8 uk8_r192_f2
q_to_f2 "$RES/ss7_r152_q.scheme.txt" "$DIR/starts/ss7_r152.f2.txt" ss7 ss7_r152_f2
q_to_f2 "$RES/ss8_r229_q.scheme.txt" "$DIR/starts/ss8_r229.f2.txt" ss8 ss8_r229_f2
verify_starts
echo "[$(ts)] Verified all starts"

# ---- Block A (01..05): ul8 <= 169 — first-ever rank-169 gen4 frontiers (9 no_reconstruction + stuck_step_6/7 in v58/09)
run_seeded_f2 01_ul8_169ss7_s6  ul 8 ul8 "$DIR/starts/ul8_r169_ss7.f2.txt"   169 169 150 169 3183 2048 6 120 95901 12 169
M_F="$LAST_MOD4_FILE"; M_R="$LAST_MOD4_RANK"
run_seeded_f2 02_ul8_169ss6_bb  ul 8 ul8 "$DIR/starts/ul8_r169_ss6.f2.txt"   169 169 150 169 68719 2048 8 120 95902 12 169
if [[ -n "$LAST_MOD4_FILE" && "$LAST_MOD4_RANK" -lt "$M_R" ]]; then M_F="$LAST_MOD4_FILE"; M_R="$LAST_MOD4_RANK"; fi
run_seeded_f2 03_ul8_169nr_s4   ul 8 ul8 "$DIR/starts/ul8_r169_norec.f2.txt" 169 169 150 169 3183 2048 4 120 95903 12 169
if [[ -n "$LAST_MOD4_FILE" && "$LAST_MOD4_RANK" -lt "$M_R" ]]; then M_F="$LAST_MOD4_FILE"; M_R="$LAST_MOD4_RANK"; fi
run_seeded_f2 04_ul8_170revA_s10 ul 8 ul8 "$DIR/starts/ul8_r170_revA.f2.txt" 170 169 150 169 3183 2048 10 120 95904 12 169
if [[ -n "$M_F" && "$M_R" -le 168 ]]; then
  run_seeded_f2 05_ul8_chain_s6 ul 8 ul8 "$M_F" "$M_R" "$M_R" 150 "$M_R" 3183 2048 6 120 95905 12 169
else
  run_seeded_f2 05_ul8_169ss7_s10 ul 8 ul8 "$DIR/starts/ul8_r169_ss7.f2.txt" 169 169 150 169 3183 2048 10 120 95905 12 169
fi

# ---- Block B (06..10): sk8 <= 217 (217 gen4 in v58 were all stuck_step_2 -> seed from deep 218 frontiers / 218 lift)
run_seeded_f2 06_sk8_218q_s8    sk 8 sk8 "$DIR/starts/sk8_r218_q.f2.txt"    218 217 200 217 3183 2048 8 120 95906 12 217
S_F="$LAST_MOD4_FILE"; S_R="$LAST_MOD4_RANK"
run_seeded_f2 07_sk8_218ss9_s10 sk 8 sk8 "$DIR/starts/sk8_r218_ss9.f2.txt"  218 217 200 217 3183 2048 10 120 95907 12 217
if [[ -n "$LAST_MOD4_FILE" && "$LAST_MOD4_RANK" -lt "$S_R" ]]; then S_F="$LAST_MOD4_FILE"; S_R="$LAST_MOD4_RANK"; fi
run_seeded_f2 08_sk8_218ss8a_s8 sk 8 sk8 "$DIR/starts/sk8_r218_ss8a.f2.txt" 218 217 200 217 3183 2048 8 120 95908 12 217
if [[ -n "$LAST_MOD4_FILE" && "$LAST_MOD4_RANK" -lt "$S_R" ]]; then S_F="$LAST_MOD4_FILE"; S_R="$LAST_MOD4_RANK"; fi
run_seeded_f2 09_sk8_218q_s10   sk 8 sk8 "$DIR/starts/sk8_r218_q.f2.txt"    218 217 200 217 3183 2048 10 120 95909 12 217
if [[ -n "$S_F" && "$S_R" -le 216 ]]; then
  run_seeded_f2 10_sk8_chain_s6 sk 8 sk8 "$S_F" "$S_R" "$S_R" 200 "$S_R" 3183 2048 6 120 95910 12 217
else
  run_seeded_f2 10_sk8_218ss8b_s10 sk 8 sk8 "$DIR/starts/sk8_r218_ss8b.f2.txt" 218 217 200 217 3183 2048 10 120 95910 12 217
fi

# ---- Block C (11..15): uk8 192 (fresh border basin) + ss7/ss8 F2 + extra ul8
run_zt_relay  11_uk8_192_relay2_s6 uk 8 uk8 "$DIR/starts/uk8_r192.zt.txt" 192 1597 2048 6 50000 120 95911 191
run_seeded_f2 12_uk8_192_f2_s6     uk 8 uk8 "$DIR/starts/uk8_r192.f2.txt" 192 191 175 191 3183 2048 6 120 95912 12 191
run_seeded_f2 13_ss7_152_f2_s8     ss 7 ss7 "$DIR/starts/ss7_r152.f2.txt" 152 151 138 151 3183 2048 8 120 95913 12 151
run_seeded_f2 14_ss8_229_f2_s8     ss 8 ss8 "$DIR/starts/ss8_r229.f2.txt" 229 228 210 228 3183 2048 8 120 95914 12 228
run_seeded_f2 15_ul8_169ss6_s10    ul 8 ul8 "$DIR/starts/ul8_r169_ss6.f2.txt" 169 169 150 169 3183 2048 10 120 95915 12 169

echo "[$(ts)] === CYCLE 58/v59 COMPLETE ==="
