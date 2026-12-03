#!/usr/bin/env bash
# Agent 4090 Cycle 62 (v63): 15 x 120 s = 1800 s, cargo-v16, seeds 96301-96315.
# Hypothesis: direct Z_T relay with slack 10-12 (previously 4-8) escapes record minima without any lifting.
set -euo pipefail
ROOT="/home/user/DEV/rad/matrix-multiplication-flip-graph"; cd "$ROOT"
FMM="$ROOT/work/builds/cargo-v16/release/fmm"
RES="$ROOT/runs/20261129T1003Z-structured-formats-n6/results"
V56="$ROOT/work/raw/rtx4090-screen-v56-30min-sk8-220-hunt-ul8-blockrev-quad-sw8-249-kk8-f3-us7-border"
L58="$ROOT/work/raw/rtx4090-screen-v58-30min-sk8-218-chain-ul8-f3-n78-borders-relay2/jobs/01_sk8_218a_s6/lifted"
DIR="$ROOT/work/raw/rtx4090-screen-v63-30min-wide-slack-zt-relay-sweep-and-sk8-218-diversity"
source "$ROOT/code/gpu_cycle_lib.sh"
echo "[$(ts)] === CYCLE 62/v63 (15x120s): wide-slack (10/12) Z_T relay on 12 records/basins + sk8 218 lift diversity (3) ==="

for x in ww7_r181 wt8_r148 kt8_r130 sw8_r244 kk8_r227 uw8_r197 us8_r197 uk8_r192 uw7_r133 sw7_r172; do
  cp "$RES/${x}_zt.scheme.txt" "$DIR/starts/${x}.zt.txt"
done
cp "$V56/jobs/08_ul8_revA_relay/ul8_r170_aad1c986e9eff383.scheme.txt" "$DIR/starts/ul8_r170_revA.zt.txt"
n=1
for f in sk8_r218_12de94dec6bd69f6_q sk8_r218_88e71a3fc923c30d_q sk8_r218_feae0d4e9e0eeff6_q; do
  q_to_f2 "$L58/$f.txt" "$DIR/starts/sk8_r218_l$n.f2.txt" sk8 "sk8_r218_l${n}_f2"; n=$((n + 1))
done
verify_starts
echo "[$(ts)] Verified all starts"

# job op n fmt start rank slack thresh
RELAYS="01:ww:7:ww7:ww7_r181:181:12:180 02:wt:8:wt8:wt8_r148:148:12:147 03:kt:8:kt8:kt8_r130:130:12:129 04:ul:8:ul8:ul8_r170_revA:170:10:169 05:ul:8:ul8:ul8_r170_revA:170:12:169 06:sw:8:sw8:sw8_r244:244:12:243 07:kk:8:kk8:kk8_r227:227:12:226 08:uw:8:uw8:uw8_r197:197:12:196 09:us:8:us8:us8_r197:197:12:196 10:uk:8:uk8:uk8_r192:192:12:191 11:uw:7:uw7:uw7_r133:133:12:132 12:sw:7:sw7:sw7_r172:172:12:171"
for r in $RELAYS; do
  IFS=: read -r j op n fmt st rk sl thr <<< "$r"
  run_zt_relay "${j}_${fmt}_${rk}_relay_s${sl}" "$op" "$n" "$fmt" "$DIR/starts/$st.zt.txt" "$rk" 1597 2048 "$sl" 50000 120 $((96300 + 10#$j)) "$thr"
done

run_seeded_f2 13_sk8_218l1_s10 sk 8 sk8 "$DIR/starts/sk8_r218_l1.f2.txt" 218 217 200 217 3183 2048 10 120 96313 12 217
run_seeded_f2 14_sk8_218l2_s8  sk 8 sk8 "$DIR/starts/sk8_r218_l2.f2.txt" 218 217 200 217 3183 2048 8 120 96314 12 217
run_seeded_f2 15_sk8_218l3_s12 sk 8 sk8 "$DIR/starts/sk8_r218_l3.f2.txt" 218 217 200 217 3183 2048 12 120 96315 12 217

echo "[$(ts)] === CYCLE 62/v63 COMPLETE ==="
