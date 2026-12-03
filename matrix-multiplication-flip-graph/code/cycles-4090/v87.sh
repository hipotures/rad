#!/usr/bin/env bash
# Agent 4090 Cycle 86 (v87): 15 x 120 s, cargo-v16, seeds 98701-98715.
# sk8 stage 2 (record 218 Z[1/3]): frontier-seeded F2 from v86 gen4 files at 216 (2) and 217 (2);
# ring-upgrade "at R" from the new v86 record images: ss8 229, uu8 103, ss7 152 (Z[1/3] -> Z?), plus uu9 143 s4, uk7 127 s4, uu10 188 bb;
# F3 "at R" (mod-3 image, harvest up to R) on the Z[1/2] records ss6 97, ww6 114, wt6 67, sw5 60 (a Z lift would be a ring upgrade).
set -euo pipefail
ROOT="/home/user/DEV/rad/matrix-multiplication-flip-graph"; cd "$ROOT"
FMM="$ROOT/work/builds/cargo-v16/release/fmm"
RES="$ROOT/runs/20261129T1003Z-structured-formats-n6/results"
J86="$ROOT/work/raw/rtx4090-screen-v86-30min-ring-upgrade-sweep-2-at-record-rank/jobs"
DIR="$ROOT/work/raw/rtx4090-screen-v87-30min-sk8-216-stage2-ring-upgrade-3-f3-at-r"
source "$ROOT/code/gpu_cycle_lib.sh"
echo "[$(ts)] === CYCLE 86/v87 (15x120s): sk8 stage 2 (4) + ring-upgrade at R (6) + F3 at R (4) ==="
for x in ss8_r229_q uu8_r103_q ss7_r152_q uu9_r143_q uk7_r127_q uu10_r188_q; do
  q_to_f2 "$RES/$x.scheme.txt" "$DIR/starts/$x.f2.txt" "${x%%_*}" "$x"
done
for x in ss6_r97_q ww6_r114_q wt6_r67_q sw5_r60_q; do
  q_to_f3 "$RES/$x.scheme.txt" "$DIR/starts/$x.f3.txt" "${x%%_*}" "$x"
done
verify_starts
echo "[$(ts)] Verified all starts"
S="$DIR/starts"; K="$J86/05_sk8_218_at218_bb/mod4"; K7="$J86/04_sk8_218_at218_s6/mod4"
run_seeded_f2 01_sk8_216a_fr_s6 sk 8 sk8 "$K/sk8_r216_62afcbc0f332b94e.scheme.txt"  216 216 205 216 3183  2048 6 120 98701 12 217
run_seeded_f2 02_sk8_216b_fr_bb sk 8 sk8 "$K/sk8_r216_db6751ef3440054f.scheme.txt"  216 216 205 216 68719 2048 8 120 98702 12 217
run_seeded_f2 03_sk8_217a_fr_s6 sk 8 sk8 "$K7/sk8_r217_05e0fe23c54d34b3.scheme.txt" 217 217 205 217 3183  2048 6 120 98703 12 217
run_seeded_f2 04_sk8_217b_fr_bb sk 8 sk8 "$K7/sk8_r217_076b6dfdce89cf8c.scheme.txt" 217 217 205 217 68719 2048 8 120 98704 12 217
run_seeded_f2 05_ss8_229_at229_s6  ss 8 ss8 "$S/ss8_r229_q.f2.txt"  229 229 216 229 3183  2048 6 120 98705 12 229
run_seeded_f2 06_uu8_103_at103_s6  uu 8 uu8 "$S/uu8_r103_q.f2.txt"  103 103  90 103 3183  2048 6 120 98706 12 103
run_seeded_f2 07_ss7_152_at152_s6  ss 7 ss7 "$S/ss7_r152_q.f2.txt"  152 152 139 152 3183  2048 6 120 98707 12 152
run_seeded_f2 08_uu9_143_at143_s4  uu 9 uu9 "$S/uu9_r143_q.f2.txt"  143 143 130 143 3183  2048 4 120 98708 12 143
run_seeded_f2 09_uk7_127_at127_s4  uk 7 uk7 "$S/uk7_r127_q.f2.txt"  127 127 114 127 3183  2048 4 120 98709 12 127
run_seeded_f2 10_uu10_188_at188_bb uu 10 uu10 "$S/uu10_r188_q.f2.txt" 188 188 175 188 68719 2048 8 120 98710 12 188
run_seeded_f2 11_ss8_229_at229_bb  ss 8 ss8 "$S/ss8_r229_q.f2.txt"  229 229 216 229 68719 2048 8 120 98711 12 229
run_seeded_f3 12_ss6_97_f3_at97    ss 6 ss6 "$S/ss6_r97_q.f3.txt"    97  97  84 2027 2048 6 120 98712 12 97
run_seeded_f3 13_ww6_114_f3_at114  ww 6 ww6 "$S/ww6_r114_q.f3.txt"  114 114 100 2027 2048 6 120 98713 12 114
run_seeded_f3 14_wt6_67_f3_at67    wt 6 wt6 "$S/wt6_r67_q.f3.txt"    67  67  56 2027 2048 6 120 98714 12 67
run_seeded_f3 15_sw5_60_f3_at60    sw 5 sw5 "$S/sw5_r60_q.f3.txt"    60  60  50 2027 2048 6 120 98715 12 60

echo "[$(ts)] === CYCLE 86/v87 COMPLETE ==="
