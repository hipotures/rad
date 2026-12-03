#!/usr/bin/env bash
# Agent 4090 Cycle 79 (v80): 15 x 120 s, cargo-v16, seeds 98001-98015.
# ul6 below 76 from non-liftable (stuck_step_2) rank-76 gen4 files of v78 stage 2, harvest only 75 (2);
# lift-image F2 (harvest only R-1) on formats never pushed with this recipe: uu7, kt7 (x2 each), sg7, wg7, kg8, sg8, wg8, kk8, uk8, sw8, sk8 (x1).
set -euo pipefail
ROOT="/home/user/DEV/rad/matrix-multiplication-flip-graph"; cd "$ROOT"
FMM="$ROOT/work/builds/cargo-v16/release/fmm"
J78="$ROOT/work/raw/rtx4090-screen-v78-30min-ul6-76-two-stage-and-ul7-118-ring/jobs"
RES="$ROOT/runs/20261129T1003Z-structured-formats-n6/results"
DIR="$ROOT/work/raw/rtx4090-screen-v80-30min-ul6-75-from-stuck-gen4-and-lift-image-sweep-11-formats"
source "$ROOT/code/gpu_cycle_lib.sh"
echo "[$(ts)] === CYCLE 79/v80 (15x120s): ul6 75 from stuck 76 gen4 (2) + lift-image sweep uu7 kt7 sg7 wg7 kg8 sg8 wg8 kk8 uk8 sw8 sk8 (13) ==="

for x in uu7_r74_zt kt7_r88_zt sg7_r196_zt wg7_r196_zt kg8_r280_zt sg8_r288_zt wg8_r288_zt kk8_r227_zt uk8_r192_zt sw8_r244_zt sk8_r218_q; do
  q_to_f2 "$RES/$x.scheme.txt" "$DIR/starts/$x.f2.txt" "${x%%_*}" "$x"
done
verify_starts
echo "[$(ts)] Verified all starts"

run_seeded_f2 01_ul6_76stuck_a_s6 ul 6 ul6 "$J78/09_ul6_st2_s6/mod4/ul6_r76_b994ba3688c86e31.scheme.txt" 76 75 65 75 3183 2048 6 120 98001 12 75
run_seeded_f2 02_ul6_76stuck_b_s6 ul 6 ul6 "$J78/11_ul6_st2_s4/mod4/ul6_r76_01c827f147a0f09a.scheme.txt" 76 75 65 75 3183 2048 6 120 98002 12 75
run_seeded_f2 03_uu7_74_3183_s6   uu 7 uu7 "$DIR/starts/uu7_r74_zt.f2.txt"  74  73  63  73 3183  2048 6 120 98003 12 73
run_seeded_f2 04_uu7_74_68719_s8  uu 7 uu7 "$DIR/starts/uu7_r74_zt.f2.txt"  74  73  63  73 68719 2048 8 120 98004 12 73
run_seeded_f2 05_kt7_88_3183_s6   kt 7 kt7 "$DIR/starts/kt7_r88_zt.f2.txt"  88  87  77  87 3183  2048 6 120 98005 12 87
run_seeded_f2 06_kt7_88_68719_s8  kt 7 kt7 "$DIR/starts/kt7_r88_zt.f2.txt"  88  87  77  87 68719 2048 8 120 98006 12 87
run_seeded_f2 07_sg7_196_3183_s6  sg 7 sg7 "$DIR/starts/sg7_r196_zt.f2.txt" 196 195 181 195 3183 2048 6 120 98007 12 195
run_seeded_f2 08_wg7_196_3183_s6  wg 7 wg7 "$DIR/starts/wg7_r196_zt.f2.txt" 196 195 181 195 3183 2048 6 120 98008 12 195
run_seeded_f2 09_kg8_280_3183_s6  kg 8 kg8 "$DIR/starts/kg8_r280_zt.f2.txt" 280 279 265 279 3183 2048 6 120 98009 12 279
run_seeded_f2 10_sg8_288_3183_s6  sg 8 sg8 "$DIR/starts/sg8_r288_zt.f2.txt" 288 287 273 287 3183 2048 6 120 98010 12 287
run_seeded_f2 11_wg8_288_3183_s6  wg 8 wg8 "$DIR/starts/wg8_r288_zt.f2.txt" 288 287 273 287 3183 2048 6 120 98011 12 287
run_seeded_f2 12_kk8_227_3183_s6  kk 8 kk8 "$DIR/starts/kk8_r227_zt.f2.txt" 227 226 212 226 3183 2048 6 120 98012 12 226
run_seeded_f2 13_uk8_192_3183_s6  uk 8 uk8 "$DIR/starts/uk8_r192_zt.f2.txt" 192 191 177 191 3183 2048 6 120 98013 12 191
run_seeded_f2 14_sw8_244_3183_s6  sw 8 sw8 "$DIR/starts/sw8_r244_zt.f2.txt" 244 243 229 243 3183 2048 6 120 98014 12 243
run_seeded_f2 15_sk8_218_3183_s6  sk 8 sk8 "$DIR/starts/sk8_r218_q.f2.txt"  218 217 203 217 3183 2048 6 120 98015 12 217

echo "[$(ts)] === CYCLE 79/v80 COMPLETE ==="
