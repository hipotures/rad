#!/usr/bin/env bash
# Agent 4090 Cycle 55 (v56): 15 x 120 s = 1800 s, cargo-v16, seeds 95601-95615.
set -euo pipefail
ROOT="/home/user/DEV/rad/matrix-multiplication-flip-graph"; cd "$ROOT"
FMM="$ROOT/work/builds/cargo-v16/release/fmm"
RES="$ROOT/runs/20261129T1003Z-structured-formats-n6/results"
V55="$ROOT/work/raw/rtx4090-screen-v55-30min-sk8-222-uw8-197-kk8-228-ul8-blockrev174-and-sw6-110"
UL4="$ROOT/work/raw/rtx4090-screen-v33-30min-panels-lie-blockrev-and-fulljac-f3/jobs/11_ul4_rev_f2/lifted"
DIR="$ROOT/work/raw/rtx4090-screen-v56-30min-sk8-220-hunt-ul8-blockrev-quad-sw8-249-kk8-f3-us7-border"
source "$ROOT/code/gpu_cycle_lib.sh"
echo "[$(ts)] === CYCLE 55/v56 (15x120s): sk8<=220 kBigBurst (3) + kk8 Relay4/F3 (2) + ul8 block-rev quad (5) + sw8 Relay2 chain (2) + uw8 border-basin relay2 + us7 border(us6=86) + ss7 ternary-only ==="

# A: sk8 deep 2-adic frontiers (stuck_step_5/6 at 221) + pure-Z record
cp "$V55/jobs/01_sk8_222_a_s6/mod4/sk8_r221_82d99bec683c1871.scheme.txt" "$DIR/starts/sk8_r221_ss6a.f2.txt"
cp "$V55/jobs/02_sk8_chain1_bb/mod4/sk8_r221_c2294d0dd975af26.scheme.txt" "$DIR/starts/sk8_r221_ss6b.f2.txt"
q_to_f2 "$RES/sk8_r221_z.scheme.txt" "$DIR/starts/sk8_r221_z.f2.txt" sk8 sk8_r221_z_f2
# B: kk8 227 Z_T
cp "$RES/kk8_r227_zt.scheme.txt" "$DIR/starts/kk8_r227.zt.txt"
zt_to_f3 "$RES/kk8_r227_zt.scheme.txt" "$DIR/starts/kk8_r227.f3.txt" kk8 kk8_r227_f3
# C: ul8 block-rev (v55 live descents + 3 fresh rank-175 block-rev seeds from a 12,099-seed scan)
cp "$V55/jobs/12_ul8_rev175_zt_relay/ul8_r171_8c2dd99bdfb3244c.scheme.txt" "$DIR/starts/ul8_r171_rev.zt.txt"
cp "$V55/jobs/10_ul8_rev174_zt_relay/ul8_r172_8244171bc1c8fe22.scheme.txt" "$DIR/starts/ul8_r172_rev.zt.txt"
q_to_f2 "$DIR/starts/ul8_r171_rev.zt.txt" "$DIR/starts/ul8_r171_rev.f2.txt" ul8 ul8_r171_rev_f2
"$FMM" block-rev ul 4 "$UL4/ul4_r27_13c6596ccf6f030b_zt.scheme.txt" > "$DIR/starts/ul8_r175_revA.zt.txt"
"$FMM" block-rev ul 4 "$UL4/ul4_r27_1e6337068da99a99_zt.scheme.txt" > "$DIR/starts/ul8_r175_revB.zt.txt"
# D/E/F: relay endpoints, borders, ring promotion
cp "$V55/jobs/15_sw8_border172_relay/sw8_r249_544fd778a3b26b12.scheme.txt" "$DIR/starts/sw8_r249.zt.txt"
cp "$V55/jobs/06_uw8_border133_relay/uw8_r198_b59ec1f7930900e9.scheme.txt" "$DIR/starts/uw8_r198_b133.zt.txt"
"$FMM" border us 7 zt "$RES/us6_r86_zt.scheme.txt" > "$DIR/starts/us7_border86.zt.txt"
q_to_f2 "$RES/ss7_r152_q.scheme.txt" "$DIR/starts/ss7_r152.f2.txt" ss7 ss7_r152_f2
verify_starts
ULA=$(scheme_rank "$DIR/starts/ul8_r175_revA.zt.txt"); ULB=$(scheme_rank "$DIR/starts/ul8_r175_revB.zt.txt"); US7B=$(scheme_rank "$DIR/starts/us7_border86.zt.txt")
echo "[$(ts)] Verified all starts (ul8 revA=$ULA revB=$ULB us7_border=$US7B)"

# ---- Block A (01..03): sk8 <= 220 (F2 never left 221 in v55 -> larger slack, harvest only <= 220)
run_seeded_f2 01_sk8_ss6a_bb_s10 sk 8 sk8 "$DIR/starts/sk8_r221_ss6a.f2.txt" 221 220 200 220 68719 2048 10 120 95601 12 220
A_M4F="$LAST_MOD4_FILE"; A_M4R="$LAST_MOD4_RANK"
run_seeded_f2 02_sk8_z_bb_s12    sk 8 sk8 "$DIR/starts/sk8_r221_z.f2.txt"    221 220 200 220 68719 2048 12 120 95602 12 220
if [[ -n "$LAST_MOD4_FILE" && "$LAST_MOD4_RANK" -le 220 ]]; then A_M4F="$LAST_MOD4_FILE"; A_M4R="$LAST_MOD4_RANK"; fi
if [[ -n "$A_M4F" && "$A_M4R" -le 220 ]]; then
  run_seeded_f2 03_sk8_chain_s6 sk 8 sk8 "$A_M4F" "$A_M4R" "$A_M4R" 200 "$A_M4R" 3183 2048 6 120 95603 12 220
else
  run_seeded_f2 03_sk8_ss6b_s10 sk 8 sk8 "$DIR/starts/sk8_r221_ss6b.f2.txt" 221 220 200 220 3183 2048 10 120 95603 12 220
fi

# ---- Block B (04..05): kk8 227 Z_T (F2 wall at 226 = stuck_step_2) -> Relay4 + full-Jacobian F3
run_zt_relay  04_kk8_227_zt_relay4 kk 8 kk8 "$DIR/starts/kk8_r227.zt.txt" 227 1597 2048 8 50000 120 95604 226
run_seeded_f3 05_kk8_227_f3_s6     kk 8 kk8 "$DIR/starts/kk8_r227.f3.txt" 227 226 210 2027 2048 6 120 95605 12 226

# ---- Block C (06..08 + 14..15): ul8 <= 169 via block-rev (4x4 (x) 2x2)
run_zt_relay  06_ul8_171_zt_relay_s8 ul 8 ul8 "$DIR/starts/ul8_r171_rev.zt.txt" 171 1597 2048 8 50000 120 95606 170
run_seeded_f2 07_ul8_171_f2_bb       ul 8 ul8 "$DIR/starts/ul8_r171_rev.f2.txt" 171 170 150 170 68719 2048 8 120 95607 12 170
run_zt_relay  08_ul8_revA_relay      ul 8 ul8 "$DIR/starts/ul8_r175_revA.zt.txt" "$ULA" 1597 2048 8 50000 120 95608 170

# ---- Block D (09..10): sw8 249 Z_T border basin (85 hops in v55) -> Relay2 s8 then s6 chain
run_zt_relay  09_sw8_249_relay2_s8 sw 8 sw8 "$DIR/starts/sw8_r249.zt.txt" 249 1597 2048 8 50000 120 95609 247
run_zt_relay  10_sw8_relay3_s6     sw 8 sw8 "$LAST_RELAY_FILE" "$LAST_RELAY_RANK" 1597 2048 6 50000 120 95610 247

# ---- Block E/F (11..13): uw8 border basin, us7 fresh border, ss7 ring promotion
run_zt_relay  11_uw8_198_b133_relay2 uw 8 uw8 "$DIR/starts/uw8_r198_b133.zt.txt" 198 1597 2048 8 50000 120 95611 196
run_zt_relay  12_us7_border86_relay  us 7 us7 "$DIR/starts/us7_border86.zt.txt" "$US7B" 1597 2048 8 50000 120 95612 134
run_seeded_f2 13_ss7_152_f2_zt       ss 7 ss7 "$DIR/starts/ss7_r152.f2.txt" 152 153 140 0 3183 2048 6 120 95613 12 152 "--ternary-only"

# ---- Block C cont. (14..15)
run_zt_relay  14_ul8_revB_relay      ul 8 ul8 "$DIR/starts/ul8_r175_revB.zt.txt" "$ULB" 1597 2048 8 50000 120 95614 170
run_zt_relay  15_ul8_172_zt_relay_s6 ul 8 ul8 "$DIR/starts/ul8_r172_rev.zt.txt" 172 1597 2048 6 50000 120 95615 170

echo "[$(ts)] === CYCLE 55/v56 COMPLETE ==="
