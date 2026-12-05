#!/usr/bin/env bash
# Cycle 132 (v131) — D003 Track 2: rectangular TRMM panels U_{m x m} * G_{m x p} (ug3x6, ug4x8, ug4x12, ug4x16) below the
# stacked-square block baselines (34, 68, 102, 136), Z_T relays + F2 descent with 2-adic lift; plus 2 Track 2 at-r slots.
# Hand-written (cycle_ops.py launch does not parse rectangular formats). Output stays in work/ and pareto/rect/, never results/.
set -euo pipefail
ROOT="/home/user/DEV/rad/matrix-multiplication-flip-graph"
cd "$ROOT"
FMM="/home/user/DEV/rad/matrix-multiplication-flip-graph/work/builds/cargo-v18.1/release/fmm"
RES="$ROOT/runs/20261129T1003Z-structured-formats-n6/results"
DIR="$ROOT/work/raw/rtx4090-screen-v131-rect-trmm"
SEEDS="$ROOT/work/raw/v131-rect"
source "$ROOT/code/gpu_cycle_lib.sh"
echo "[$(ts)] === CYCLE 132/v131 (D003 rect TRMM panels: 4 Z_T relays x240s + 8 F2 x120s + 2 Track 2 at-r x120s) ==="
for s in ug3x6_r33 ug4x8_r68 ug4x12_r102 ug4x16_r136; do
  fmt=${s%_r*}; cp "$SEEDS/$s.zt.txt" "$DIR/starts/$s.zt.txt"
  q_to_f2 "$SEEDS/$s.zt.txt" "$DIR/starts/$s.f2.txt" "$fmt" "$s"
done
q_to_f2 "$RES/sw4_r33_zt.scheme.txt" "$DIR/starts/sw4_r33.f2.txt" sw4 sw4_r33
q_to_f2 "$RES/st6_r63_zt.scheme.txt" "$DIR/starts/st6_r63.f2.txt" st6 st6_r63
verify_starts
echo "[$(ts)] Verified all starts"
run_zt_relay "01_ug4x8_68_ztrelay_1597s6"   ug4x8  4 ug4x8  "$DIR/starts/ug4x8_r68.zt.txt"   68  1597 2048 6 50000 240 131201 67
run_zt_relay "02_ug4x12_102_ztrelay_1597s6" ug4x12 4 ug4x12 "$DIR/starts/ug4x12_r102.zt.txt" 102 1597 2048 6 50000 240 131202 101
run_zt_relay "03_ug4x16_136_ztrelay_1597s6" ug4x16 4 ug4x16 "$DIR/starts/ug4x16_r136.zt.txt" 136 1597 2048 6 50000 240 131203 135
run_zt_relay "04_ug3x6_33_ztrelay_1597s6"   ug3x6  3 ug3x6  "$DIR/starts/ug3x6_r33.zt.txt"   33  1597 2048 6 50000 240 131204 32
PLUS_DENOM=0 run_seeded_f2 "05_ug4x8_68_drop_3183s6_pd0"    ug4x8  4 ug4x8  "$DIR/starts/ug4x8_r68.f2.txt"   68  68  62  67  3183  3584 6 120 131205 12 67  "--lift-as ug4x8:67"
PLUS_DENOM=4 run_seeded_f2 "06_ug4x8_68_drop_68719s6_pd4"   ug4x8  4 ug4x8  "$DIR/starts/ug4x8_r68.f2.txt"   68  68  62  67  68719 2048 6 120 131206 12 67  "--lift-as ug4x8:67"
PLUS_DENOM=0 run_seeded_f2 "07_ug4x12_102_drop_3183s6_pd0"  ug4x12 4 ug4x12 "$DIR/starts/ug4x12_r102.f2.txt" 102 102 96  101 3183  3584 6 120 131207 12 101 "--lift-as ug4x12:101"
PLUS_DENOM=4 run_seeded_f2 "08_ug4x12_102_drop_68719s6_pd4" ug4x12 4 ug4x12 "$DIR/starts/ug4x12_r102.f2.txt" 102 102 96  101 68719 2048 6 120 131208 12 101 "--lift-as ug4x12:101"
PLUS_DENOM=0 run_seeded_f2 "09_ug4x16_136_drop_3183s6_pd0"  ug4x16 4 ug4x16 "$DIR/starts/ug4x16_r136.f2.txt" 136 136 130 135 3183  3584 6 120 131209 12 135 "--lift-as ug4x16:135"
PLUS_DENOM=4 run_seeded_f2 "10_ug4x16_136_drop_68719s6_pd4" ug4x16 4 ug4x16 "$DIR/starts/ug4x16_r136.f2.txt" 136 136 130 135 68719 2048 6 120 131210 12 135 "--lift-as ug4x16:135"
PLUS_DENOM=0 run_seeded_f2 "11_ug3x6_33_drop_3183s6_pd0"    ug3x6  3 ug3x6  "$DIR/starts/ug3x6_r33.f2.txt"   33  33  29  32  3183  3584 6 120 131211 12 32  "--lift-as ug3x6:32"
PLUS_DENOM=4 run_seeded_f2 "12_ug3x6_33_drop_68719s6_pd4"   ug3x6  3 ug3x6  "$DIR/starts/ug3x6_r33.f2.txt"   33  33  29  32  68719 2048 6 120 131212 12 32  "--lift-as ug3x6:32"
PLUS_DENOM=0 run_seeded_f2 "13_sw4_33_atR_3183s6_pd0"       sw 4 sw4 "$DIR/starts/sw4_r33.f2.txt" 33 33 20 33 3183 3584 6 120 131213 12 33 ""
PLUS_DENOM=0 run_seeded_f2 "14_st6_63_atR_3183s6_pd0"       st 6 st6 "$DIR/starts/st6_r63.f2.txt" 63 63 50 63 3183 3584 6 120 131214 12 63 ""
echo "[$(ts)] === CYCLE 132/v131 COMPLETE ==="
