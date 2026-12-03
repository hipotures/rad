#!/usr/bin/env bash
# Agent 4090 Cycle 60 (v61): 15 x 120 s = 1800 s, cargo-v16, seeds 96101-96115.
# CPU side-lane: fmm lift-quad on 3 ul8 rank-169 no_reconstruction frontiers (nice 19, 1700 s timeout).
set -euo pipefail
ROOT="/home/user/DEV/rad/matrix-multiplication-flip-graph"; cd "$ROOT"
FMM="$ROOT/work/builds/cargo-v16/release/fmm"
RES="$ROOT/runs/20261129T1003Z-structured-formats-n6/results"
V59="$ROOT/work/raw/rtx4090-screen-v59-30min-ul8-169-frontier-quint-sk8-217-uk8-191"
UL4="$ROOT/work/raw/rtx4090-screen-v33-30min-panels-lie-blockrev-and-fulljac-f3/jobs/11_ul4_rev_f2/lifted"
DIR="$ROOT/work/raw/rtx4090-screen-v61-30min-f3-basin-switch-sk8-sw8-uk8-uw8-slack16-sg-kg-wt8-kt8"
source "$ROOT/code/gpu_cycle_lib.sh"
echo "[$(ts)] === CYCLE 60/v61 (15x120s): F3 basin switch on 2-adic walls (sk8 x2, sw8, uk8, uw8) + slack-16 kBigBurst on sg8/kg8/sg7 + ul8 block-rev x2 + wt8/kt8/us8/ww7 F2 ==="

# CPU side-lane
QL="$DIR/requad"; mkdir -p "$QL"
for j in 01_ul8_169ss7_s6 15_ul8_169ss6_s10; do
  for fp in $(grep -m 2 -E '"rank":169,"general_mod4":true,"hensel":"no_reconstruction"' "$V59/jobs/$j/lift.jsonl" | grep -oE '"fingerprint":"[0-9a-f]+' | cut -d'"' -f4); do
    ls "$V59/jobs/$j/mod4/"ul8_r169_${fp}*.scheme.txt
  done
done > "$QL/list.all"
sed -n '1,3p' "$QL/list.all" > "$QL/list.txt"
( xargs -P 3 -I{} sh -c 'timeout 1700 nice -n 19 "$0" lift-quad --out "$1" "{}" > "$1/$(basename {}).log" 2>&1' "$FMM" "$QL" < "$QL/list.txt" || true ) &
QPID=$!

q_to_f3 "$RES/sk8_r221_z.scheme.txt"  "$DIR/starts/sk8_r221_z.f3.txt" sk8 sk8_r221_z_f3
q_to_f3 "$RES/sw8_r244_zt.scheme.txt" "$DIR/starts/sw8_r244.f3.txt"   sw8 sw8_r244_f3
q_to_f3 "$RES/uk8_r192_zt.scheme.txt" "$DIR/starts/uk8_r192.f3.txt"   uk8 uk8_r192_f3
q_to_f3 "$RES/uw8_r197_zt.scheme.txt" "$DIR/starts/uw8_r197.f3.txt"   uw8 uw8_r197_f3
for x in sg8_r288_zt:sg8 kg8_r280_zt:kg8 sg7_r196_zt:sg7 wt8_r148_zt:wt8 kt8_r130_zt:kt8 us8_r197_zt:us8 ww7_r181_zt:ww7; do
  q_to_f2 "$RES/${x%%:*}.scheme.txt" "$DIR/starts/${x%%:*}.f2.txt" "${x##*:}" "${x%%:*}_f2"
done
cp "$RES/wt8_r148_zt.scheme.txt" "$DIR/starts/wt8_r148.zt.txt"
"$FMM" block-rev ul 4 "$UL4/ul4_r27_a9ddd0ca7390476d_zt.scheme.txt" > "$DIR/starts/ul8_r175_revE.zt.txt"
"$FMM" block-rev ul 4 "$UL4/ul4_r27_e213d07bcc440721_zt.scheme.txt" > "$DIR/starts/ul8_r175_revF.zt.txt"
verify_starts
ULE=$(scheme_rank "$DIR/starts/ul8_r175_revE.zt.txt"); ULF=$(scheme_rank "$DIR/starts/ul8_r175_revF.zt.txt")
echo "[$(ts)] Verified all starts (ul8 revE=$ULE revF=$ULF; lift-quad list: $(wc -l < "$QL/list.txt"))"

# ---- Block A (01..05): F3 + 3-adic lift on 2-adic walls
run_seeded_f3 01_sk8_221z_f3_s6 sk 8 sk8 "$DIR/starts/sk8_r221_z.f3.txt" 221 217 200 2027 2048 6 120 96101 12 217
run_seeded_f3 02_sk8_221z_f3_s8 sk 8 sk8 "$DIR/starts/sk8_r221_z.f3.txt" 221 217 200 2027 2048 8 120 96102 12 217
run_seeded_f3 03_sw8_244_f3_s6  sw 8 sw8 "$DIR/starts/sw8_r244.f3.txt"   244 243 225 2027 2048 6 120 96103 12 243
run_seeded_f3 04_uk8_192_f3_s6  uk 8 uk8 "$DIR/starts/uk8_r192.f3.txt"   192 191 175 2027 2048 6 120 96104 12 191
run_seeded_f3 05_uw8_197_f3_s6  uw 8 uw8 "$DIR/starts/uw8_r197.f3.txt"   197 196 180 2027 2048 6 120 96105 12 196

# ---- Block B (06..08): closed-form sg/kg did not move at slack 6/8 -> slack 16 kBigBurst
run_seeded_f2 06_sg8_288_bb_s16 sg 8 sg8 "$DIR/starts/sg8_r288_zt.f2.txt" 288 287 255 287 68719 2048 16 120 96106 12 287
run_seeded_f2 07_kg8_280_bb_s16 kg 8 kg8 "$DIR/starts/kg8_r280_zt.f2.txt" 280 279 250 279 68719 2048 16 120 96107 12 279
run_seeded_f2 08_sg7_196_bb_s16 sg 7 sg7 "$DIR/starts/sg7_r196_zt.f2.txt" 196 195 175 195 68719 2048 16 120 96108 12 195

# ---- Block C (09..10): two more fresh rank-175 block-rev ul8 basins
run_zt_relay 09_ul8_revE_relay ul 8 ul8 "$DIR/starts/ul8_r175_revE.zt.txt" "$ULE" 1597 2048 8 50000 120 96109 170
run_zt_relay 10_ul8_revF_relay ul 8 ul8 "$DIR/starts/ul8_r175_revF.zt.txt" "$ULF" 1597 2048 8 50000 120 96110 170

# ---- Block D (11..15): high-ratio formats never pushed in F2 here (wt8 .514 vs wt9 .496; kt8 .580 vs kt9 .562)
run_seeded_f2 11_wt8_148_f2_s6  wt 8 wt8 "$DIR/starts/wt8_r148_zt.f2.txt" 148 147 132 147 3183 2048 6 120 96111 12 147
run_zt_relay  12_wt8_148_relay  wt 8 wt8 "$DIR/starts/wt8_r148.zt.txt" 148 1597 2048 8 50000 120 96112 147
run_seeded_f2 13_kt8_130_f2_s6  kt 8 kt8 "$DIR/starts/kt8_r130_zt.f2.txt" 130 129 115 129 3183 2048 6 120 96113 12 129
run_seeded_f2 14_us8_197_f2_s6  us 8 us8 "$DIR/starts/us8_r197_zt.f2.txt" 197 196 180 196 3183 2048 6 120 96114 12 196
run_seeded_f2 15_ww7_181_f2_s6  ww 7 ww7 "$DIR/starts/ww7_r181_zt.f2.txt" 181 180 165 180 3183 2048 6 120 96115 12 180

wait "$QPID" || true
echo "[$(ts)] lift-quad side-lane: $(ls "$QL" | grep -c "_q\." || true) exact lifts; $(cat "$QL"/*.log 2>/dev/null | tail -n 3 | tr '\n' ' ' | cut -c1-300)"
echo "[$(ts)] === CYCLE 60/v61 COMPLETE ==="
