#!/usr/bin/env bash
# Agent 4090 Cycle 87 (v88): 15 x 120 s, cargo-v16, seeds 98801-98815.
# sk8 below the new 215 record: stage 2 (frontier-seeded F2 from v87 rank-215 gen4 files, harvest 215) (6);
# stage 1 from 3 rank-215 lift images, harvest only 214 (3);
# ring-upgrade "at R" / R-1 from the new images: uu8 103 Z (-> Z_T, or 102) (2), ss8 229 and ss7 152 Z[1/3] (-> Z) (2);
# sk7 142 Z image harvest 141 (1), sk6 89 Z image harvest 88 bb (1).
set -euo pipefail
ROOT="/home/user/DEV/rad/matrix-multiplication-flip-graph"; cd "$ROOT"
FMM="$ROOT/work/builds/cargo-v16/release/fmm"
RES="$ROOT/runs/20261129T1003Z-structured-formats-n6/results"
J87="$ROOT/work/raw/rtx4090-screen-v87-30min-sk8-216-stage2-ring-upgrade-3-f3-at-r/jobs"
DIR="$ROOT/work/raw/rtx4090-screen-v88-30min-sk8-214-two-stage-uu8-zt-ring-upgrade-4"
source "$ROOT/code/gpu_cycle_lib.sh"
echo "[$(ts)] === CYCLE 87/v88 (15x120s): sk8 214 stage 2 (6) + stage 1 (3) + ring-upgrade uu8/ss8/ss7 (4) + sk7 141 / sk6 88 (2) ==="
i=0
for h in d369faa38761486d d28ad054cc7f4924 a7b68d0c704aa0ec; do
  i=$((i + 1)); q_to_f2 "$J87/02_sk8_216b_fr_bb/lifted/sk8_r215_${h}_q.txt" "$DIR/starts/sk8_r215_$i.f2.txt" sk8 sk8_r215_$i
done
for x in uu8_r103_z ss8_r229_q ss7_r152_q sk7_r142_z sk6_r89_z; do
  q_to_f2 "$RES/$x.scheme.txt" "$DIR/starts/$x.f2.txt" "${x%%_*}" "$x"
done
verify_starts
echo "[$(ts)] Verified all starts"
S="$DIR/starts"; A="$J87/02_sk8_216b_fr_bb/mod4"; B="$J87/01_sk8_216a_fr_s6/mod4"
run_seeded_f2 01_sk8_215a_fr_s6 sk 8 sk8 "$A/sk8_r215_08bfe3e130c45ed9.scheme.txt" 215 215 203 215 3183  2048 6 120 98801 12 215
run_seeded_f2 02_sk8_215b_fr_bb sk 8 sk8 "$A/sk8_r215_4e57e360af13f6c9.scheme.txt" 215 215 203 215 68719 2048 8 120 98802 12 215
run_seeded_f2 03_sk8_215c_fr_bb sk 8 sk8 "$A/sk8_r215_a1921ae5c0dd7266.scheme.txt" 215 215 203 215 68719 2048 8 120 98803 12 215
run_seeded_f2 04_sk8_215d_fr_s6 sk 8 sk8 "$B/sk8_r215_110d4f0ed7ecfdb3.scheme.txt" 215 215 203 215 3183  2048 6 120 98804 12 215
run_seeded_f2 05_sk8_215e_fr_bb sk 8 sk8 "$B/sk8_r215_6382f8f2eadedaf6.scheme.txt" 215 215 203 215 68719 2048 8 120 98805 12 215
run_seeded_f2 06_sk8_215f_fr_s6 sk 8 sk8 "$B/sk8_r215_ce27602b8dfc6f02.scheme.txt" 215 215 203 215 3183  2048 6 120 98806 12 215
run_seeded_f2 07_sk8_215_1_st1_bb sk 8 sk8 "$S/sk8_r215_1.f2.txt" 215 214 203 214 68719 2048 8 120 98807 12 214
run_seeded_f2 08_sk8_215_2_st1_bb sk 8 sk8 "$S/sk8_r215_2.f2.txt" 215 214 203 214 68719 2048 8 120 98808 12 214
run_seeded_f2 09_sk8_215_3_st1_s6 sk 8 sk8 "$S/sk8_r215_3.f2.txt" 215 214 203 214 3183  2048 6 120 98809 12 214
run_seeded_f2 10_uu8_103z_at103_s6 uu 8 uu8 "$S/uu8_r103_z.f2.txt" 103 103 90 103 3183  2048 6 120 98810 12 103
run_seeded_f2 11_uu8_103z_to102_bb uu 8 uu8 "$S/uu8_r103_z.f2.txt" 103 102 90 102 68719 2048 8 120 98811 12 102
run_seeded_f2 12_ss8_229_at229_s4  ss 8 ss8 "$S/ss8_r229_q.f2.txt" 229 229 216 229 3183  2048 4 120 98812 12 229
run_seeded_f2 13_ss7_152_at152_s4  ss 7 ss7 "$S/ss7_r152_q.f2.txt" 152 152 139 152 3183  2048 4 120 98813 12 152
run_seeded_f2 14_sk7_142z_to141_s6 sk 7 sk7 "$S/sk7_r142_z.f2.txt" 142 141 129 141 3183  2048 6 120 98814 12 141
run_seeded_f2 15_sk6_89z_to88_bb   sk 6 sk6 "$S/sk6_r89_z.f2.txt"   89  88  78  88 68719 2048 8 120 98815 12 88

echo "[$(ts)] === CYCLE 87/v88 COMPLETE ==="
