#!/usr/bin/env bash
# Agent 4090 Cycle 85 (v86): 15 x 120 s, cargo-v16, seeds 98601-98615.
# Ring-upgrade sweep 2: F2 from the mod-2 image of the record itself, harvesting only up to the record rank R
# (v85: sk6 89 Q -> Z, sk7 142 Z[1/3] -> Z, uk7 127 maxden 21 -> 7 all came from this "at R" variant).
# Targets: sk8 218, ss7 152, uu8 103, uu9 143 (Z[1/3]); ss8 229, uu10 188, uk7 127 (Q); sk6 89 Z (-> Z_T, or 88); sk7 142 Z (-> Z_T).
set -euo pipefail
ROOT="/home/user/DEV/rad/matrix-multiplication-flip-graph"; cd "$ROOT"
FMM="$ROOT/work/builds/cargo-v16/release/fmm"
RES="$ROOT/runs/20261129T1003Z-structured-formats-n6/results"
DIR="$ROOT/work/raw/rtx4090-screen-v86-30min-ring-upgrade-sweep-2-at-record-rank"
source "$ROOT/code/gpu_cycle_lib.sh"
echo "[$(ts)] === CYCLE 85/v86 (15x120s): ring-upgrade sweep 2 at record rank ==="
for x in sk6_r89_z sk7_r142_z sk8_r218_q ss7_r152_q ss8_r229_q uu8_r103_q uu9_r143_q uu10_r188_q uk7_r127_q; do
  q_to_f2 "$RES/$x.scheme.txt" "$DIR/starts/$x.f2.txt" "${x%%_*}" "$x"
done
verify_starts
echo "[$(ts)] Verified all starts"
S="$DIR/starts"
run_seeded_f2 01_sk6_89z_at89_s6    sk 6 sk6 "$S/sk6_r89_z.f2.txt"    89  89  78  89 3183  2048 6 120 98601 12 89
run_seeded_f2 02_sk6_89z_to88_s6    sk 6 sk6 "$S/sk6_r89_z.f2.txt"    89  88  78  88 3183  2048 6 120 98602 12 88
run_seeded_f2 03_sk7_142z_at142_s6  sk 7 sk7 "$S/sk7_r142_z.f2.txt"  142 142 129 142 3183  2048 6 120 98603 12 142
run_seeded_f2 04_sk8_218_at218_s6   sk 8 sk8 "$S/sk8_r218_q.f2.txt"  218 218 205 218 3183  2048 6 120 98604 12 218
run_seeded_f2 05_sk8_218_at218_bb   sk 8 sk8 "$S/sk8_r218_q.f2.txt"  218 218 205 218 68719 2048 8 120 98605 12 218
run_seeded_f2 06_ss7_152_at152_s6   ss 7 ss7 "$S/ss7_r152_q.f2.txt"  152 152 139 152 3183  2048 6 120 98606 12 152
run_seeded_f2 07_ss7_152_at152_bb   ss 7 ss7 "$S/ss7_r152_q.f2.txt"  152 152 139 152 68719 2048 8 120 98607 12 152
run_seeded_f2 08_ss8_229_at229_s6   ss 8 ss8 "$S/ss8_r229_q.f2.txt"  229 229 216 229 3183  2048 6 120 98608 12 229
run_seeded_f2 09_uu8_103_at103_s6   uu 8 uu8 "$S/uu8_r103_q.f2.txt"  103 103  90 103 3183  2048 6 120 98609 12 103
run_seeded_f2 10_uu8_103_at103_bb   uu 8 uu8 "$S/uu8_r103_q.f2.txt"  103 103  90 103 68719 2048 8 120 98610 12 103
run_seeded_f2 11_uu9_143_at143_s6   uu 9 uu9 "$S/uu9_r143_q.f2.txt"  143 143 130 143 3183  2048 6 120 98611 12 143
run_seeded_f2 12_uu9_143_at143_bb   uu 9 uu9 "$S/uu9_r143_q.f2.txt"  143 143 130 143 68719 2048 8 120 98612 12 143
run_seeded_f2 13_uu10_188_at188_s6  uu 10 uu10 "$S/uu10_r188_q.f2.txt" 188 188 175 188 3183 2048 6 120 98613 12 188
run_seeded_f2 14_uk7_127_at127_s6   uk 7 uk7 "$S/uk7_r127_q.f2.txt"  127 127 114 127 3183  2048 6 120 98614 12 127
run_seeded_f2 15_uk7_127_at127_bb   uk 7 uk7 "$S/uk7_r127_q.f2.txt"  127 127 114 127 68719 2048 8 120 98615 12 127

echo "[$(ts)] === CYCLE 85/v86 COMPLETE ==="
