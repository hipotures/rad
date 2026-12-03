#!/usr/bin/env bash
# Agent 4090 Cycle 82 (v83): 15 x 120 s, cargo-v16, seeds 98301-98315.
# F3 lift-image sweep (mod-3 image of the record, flags 2027, 3-adic lift):
#  - records with even denominators (no mod-2 image): ww6 114, wt6 67, sw5 60 (Z[1/2]) -> harvest only R-1;
#    ug6 106, ss5 58, ww5 66 (Q, denominators 7/8/...) -> harvest up to R (a Z[1/2]/Z lift at R is a ring upgrade);
#  - ss6 97 (Z[1/2]) with slack 8;
#  - F2 parity-wall formats (search goes far below the record but no gen4): wt5 41, kk5 45, kk6 82, sw6 110, kk7 135.
set -euo pipefail
ROOT="/home/user/DEV/rad/matrix-multiplication-flip-graph"; cd "$ROOT"
FMM="$ROOT/work/builds/cargo-v16/release/fmm"
RES="$ROOT/runs/20261129T1003Z-structured-formats-n6/results"
DIR="$ROOT/work/raw/rtx4090-screen-v83-30min-f3-lift-image-sweep-even-den-and-parity-wall-formats"
source "$ROOT/code/gpu_cycle_lib.sh"
echo "[$(ts)] === CYCLE 82/v83 (15x120s): F3 lift-image sweep ww6 wt6 ug6 ss5 ww5 sw5 ss6 + parity-wall wt5 kk5 kk6 sw6 kk7 ==="
for x in ww6_r114_q wt6_r67_q ug6_r106_q ss5_r58_q ww5_r66_q sw5_r60_q ss6_r97_q kk5_r45_z kk7_r135_z; do
  q_to_f3 "$RES/$x.scheme.txt" "$DIR/starts/$x.f3.txt" "${x%%_*}" "$x"
done
for x in wt5_r41_zt kk6_r82_zt sw6_r110_zt; do
  zt_to_f3 "$RES/$x.scheme.txt" "$DIR/starts/$x.f3.txt" "${x%%_*}" "$x"
done
verify_starts
echo "[$(ts)] Verified all starts"
S="$DIR/starts"
run_seeded_f3 01_ww6_114_f3_s6 ww 6 ww6 "$S/ww6_r114_q.f3.txt" 114 113 100 2027 2048 6 120 98301 12 113
run_seeded_f3 02_ww6_114_f3_s8 ww 6 ww6 "$S/ww6_r114_q.f3.txt" 114 113 100 2027 2048 8 120 98302 12 113
run_seeded_f3 03_wt6_67_f3_s6  wt 6 wt6 "$S/wt6_r67_q.f3.txt"   67  66  56 2027 2048 6 120 98303 12 66
run_seeded_f3 04_wt6_67_f3_s8  wt 6 wt6 "$S/wt6_r67_q.f3.txt"   67  66  56 2027 2048 8 120 98304 12 66
run_seeded_f3 05_ug6_106_f3_s6 ug 6 ug6 "$S/ug6_r106_q.f3.txt" 106 106  94 2027 2048 6 120 98305 12 106
run_seeded_f3 06_ug6_106_f3_s8 ug 6 ug6 "$S/ug6_r106_q.f3.txt" 106 106  94 2027 2048 8 120 98306 12 106
run_seeded_f3 07_ss5_58_f3_s6  ss 5 ss5 "$S/ss5_r58_q.f3.txt"   58  58  48 2027 2048 6 120 98307 12 58
run_seeded_f3 08_ww5_66_f3_s6  ww 5 ww5 "$S/ww5_r66_q.f3.txt"   66  66  56 2027 2048 6 120 98308 12 66
run_seeded_f3 09_sw5_60_f3_s6  sw 5 sw5 "$S/sw5_r60_q.f3.txt"   60  59  50 2027 2048 6 120 98309 12 59
run_seeded_f3 10_ss6_97_f3_s8  ss 6 ss6 "$S/ss6_r97_q.f3.txt"   97  96  84 2027 2048 8 120 98310 12 96
run_seeded_f3 11_wt5_41_f3_s6  wt 5 wt5 "$S/wt5_r41_zt.f3.txt"  41  40  32 2027 2048 6 120 98311 12 40
run_seeded_f3 12_kk5_45_f3_s6  kk 5 kk5 "$S/kk5_r45_z.f3.txt"   45  44  36 2027 2048 6 120 98312 12 44
run_seeded_f3 13_kk6_82_f3_s6  kk 6 kk6 "$S/kk6_r82_zt.f3.txt"  82  81  70 2027 2048 6 120 98313 12 81
run_seeded_f3 14_sw6_110_f3_s6 sw 6 sw6 "$S/sw6_r110_zt.f3.txt" 110 109  96 2027 2048 6 120 98314 12 109
run_seeded_f3 15_kk7_135_f3_s6 kk 7 kk7 "$S/kk7_r135_z.f3.txt" 135 134 120 2027 2048 6 120 98315 12 134

echo "[$(ts)] === CYCLE 82/v83 COMPLETE ==="
