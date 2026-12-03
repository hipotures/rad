#!/usr/bin/env bash
# Agent 4090 Cycle 61 (v62): 15 x 120 s = 1800 s, cargo-v16, seeds 96201-96215.
set -euo pipefail
ROOT="/home/user/DEV/rad/matrix-multiplication-flip-graph"; cd "$ROOT"
FMM="$ROOT/work/builds/cargo-v16/release/fmm"
RES="$ROOT/runs/20261129T1003Z-structured-formats-n6/results"
V58="$ROOT/work/raw/rtx4090-screen-v58-30min-sk8-218-chain-ul8-f3-n78-borders-relay2"
V61="$ROOT/work/raw/rtx4090-screen-v61-30min-f3-basin-switch-sk8-sw8-uk8-uw8-slack16-sg-kg-wt8-kt8"
DIR="$ROOT/work/raw/rtx4090-screen-v62-30min-border-sweep-wt-kt-uu-kk-uw-uk-plus-ul8-171-sk8"
source "$ROOT/code/gpu_cycle_lib.sh"
echo "[$(ts)] === CYCLE 61/v62 (15x120s): Z_T border sweep n-1 -> n (10 never-bordered pairs) + sw8/us8 border reseed + ul8 revE 171 (2) + sk8 218 ==="

# name op n src_record thresh
BORDERS="wt8:wt:8:wt7_r105_zt:147 kt8:kt:8:kt7_r88_zt:129 uu8:uu:8:uu7_r74_zt:103 kt9:kt:9:kt8_r130_zt:181 wt9:wt:9:wt8_r148_zt:200 kk7:kk:7:kk6_r82_zt:134 uw7:uw:7:uw6_r86_zt:132 uk7:uk:7:uk6_r81_zt:127 uu9:uu:9:uu8_r104_zt:143 kt10:kt:10:kt9_r182_zt:244 sw8:sw:8:sw7_r172_zt:243 us8:us:8:us7_r135_zt:196"
for b in $BORDERS; do
  IFS=: read -r f op n src thr <<< "$b"
  "$FMM" border "$op" "$n" zt "$RES/$src.scheme.txt" > "$DIR/starts/${f}_border.zt.txt"
done
cp "$V61/jobs/09_ul8_revE_relay/ul8_r171_398ac9789fb8f8c9.scheme.txt" "$DIR/starts/ul8_r171_revE.zt.txt"
q_to_f2 "$DIR/starts/ul8_r171_revE.zt.txt" "$DIR/starts/ul8_r171_revE.f2.txt" ul8 ul8_r171_revE_f2
q_to_f2 "$V58/jobs/02_sk8_218b_bb/lifted/sk8_r218_019cc8cb8985ee4e_q.txt" "$DIR/starts/sk8_r218_b.f2.txt" sk8 sk8_r218_b_f2
verify_starts
echo "[$(ts)] Verified all starts: $(for b in $BORDERS; do f=${b%%:*}; printf '%s=%s ' "$f" "$(scheme_rank "$DIR/starts/${f}_border.zt.txt")"; done)"

i=1
for b in $BORDERS; do
  IFS=: read -r f op n src thr <<< "$b"
  jid=$(printf '%02d_%s_border_relay' "$i" "$f")
  run_zt_relay "$jid" "$op" "$n" "$f" "$DIR/starts/${f}_border.zt.txt" "$(scheme_rank "$DIR/starts/${f}_border.zt.txt")" 1597 2048 8 50000 120 $((96200 + i)) "$thr"
  i=$((i + 1))
done

run_zt_relay  13_ul8_171revE_relay_s6 ul 8 ul8 "$DIR/starts/ul8_r171_revE.zt.txt" 171 1597 2048 6 50000 120 96213 170
run_seeded_f2 14_ul8_171revE_f2_s10   ul 8 ul8 "$DIR/starts/ul8_r171_revE.f2.txt" 171 169 150 169 3183 2048 10 120 96214 12 169
run_seeded_f2 15_sk8_218b_s10         sk 8 sk8 "$DIR/starts/sk8_r218_b.f2.txt"     218 217 200 217 3183 2048 10 120 96215 12 217

echo "[$(ts)] === CYCLE 61/v62 COMPLETE ==="
