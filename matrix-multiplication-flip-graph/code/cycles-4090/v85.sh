#!/usr/bin/env bash
# Agent 4090 Cycle 84 (v85): 15 x 120 s, cargo-v16, seeds 98501-98515.
# Ring-upgrade sweep (the v78 recipe that turned ul7 118 Z[1/3] into 118 Z): F2 from the mod-2 image of a scheme at
# rank R+1 (or R+2..R+3, or the record itself), harvesting only up to the record rank R, so any exact lift at R in a
# better ring (Z_T > Z > Z[1/2] > Z[1/3] > Q) or with a smaller maximum denominator is an improvement, and R-1 a rank record.
# Targets: uk7 127 Q(d<=21), uu8 103 Z[1/3], uu9 143 Z[1/3], uu10 188 Q(d<=15), ss7 152 Z[1/3], ss8 229 Q(d<=21),
# sk6 89 Q(d<=17), sk7 142 Z[1/3], sk8 218 Z[1/3].
set -euo pipefail
ROOT="/home/user/DEV/rad/matrix-multiplication-flip-graph"; cd "$ROOT"
FMM="$ROOT/work/builds/cargo-v16/release/fmm"
RES="$ROOT/runs/20261129T1003Z-structured-formats-n6/results"
DIR="$ROOT/work/raw/rtx4090-screen-v85-30min-ring-upgrade-sweep-q-and-z13-records"
source "$ROOT/code/gpu_cycle_lib.sh"
echo "[$(ts)] === CYCLE 84/v85 (15x120s): ring-upgrade sweep uk7 uu8 uu9 uu10 ss7 ss8 sk6 sk7 sk8 ==="
for x in uk7_r128_q uk7_r129_zt uk7_r127_q uu8_r104_zt uu9_r144_z uu10_r189_q uu10_r190_z ss7_r153_q ss8_r230_q sk6_r89_q sk7_r142_q sk8_r219_q sk8_r221_z; do
  q_to_f2 "$RES/$x.scheme.txt" "$DIR/starts/$x.f2.txt" "${x%%_*}" "$x"
done
verify_starts
echo "[$(ts)] Verified all starts"
S="$DIR/starts"
run_seeded_f2 01_uk7_128_to127_s6  uk 7 uk7 "$S/uk7_r128_q.f2.txt"   128 127 114 127 3183  2048 6 120 98501 12 127
run_seeded_f2 02_uk7_129_to127_s6  uk 7 uk7 "$S/uk7_r129_zt.f2.txt"  129 127 114 127 3183  2048 6 120 98502 12 127
run_seeded_f2 03_uk7_127_at127_s6  uk 7 uk7 "$S/uk7_r127_q.f2.txt"   127 127 114 127 3183  2048 6 120 98503 12 127
run_seeded_f2 04_uu8_104_to103_s6  uu 8 uu8 "$S/uu8_r104_zt.f2.txt"  104 103  90 103 3183  2048 6 120 98504 12 103
run_seeded_f2 05_uu8_104_to103_bb  uu 8 uu8 "$S/uu8_r104_zt.f2.txt"  104 103  90 103 68719 2048 8 120 98505 12 103
run_seeded_f2 06_uu9_144_to143_s6  uu 9 uu9 "$S/uu9_r144_z.f2.txt"   144 143 130 143 3183  2048 6 120 98506 12 143
run_seeded_f2 07_uu9_144_to143_bb  uu 9 uu9 "$S/uu9_r144_z.f2.txt"   144 143 130 143 68719 2048 8 120 98507 12 143
run_seeded_f2 08_uu10_189_to188_s6 uu 10 uu10 "$S/uu10_r189_q.f2.txt" 189 188 175 188 3183 2048 6 120 98508 12 188
run_seeded_f2 09_uu10_190_to188_s6 uu 10 uu10 "$S/uu10_r190_z.f2.txt" 190 188 175 188 3183 2048 6 120 98509 12 188
run_seeded_f2 10_ss7_153_to152_s6  ss 7 ss7 "$S/ss7_r153_q.f2.txt"   153 152 139 152 3183  2048 6 120 98510 12 152
run_seeded_f2 11_ss8_230_to229_s6  ss 8 ss8 "$S/ss8_r230_q.f2.txt"   230 229 216 229 3183  2048 6 120 98511 12 229
run_seeded_f2 12_sk6_89_at89_s6    sk 6 sk6 "$S/sk6_r89_q.f2.txt"     89  89  78  89 3183  2048 6 120 98512 12 89
run_seeded_f2 13_sk7_142_at142_s6  sk 7 sk7 "$S/sk7_r142_q.f2.txt"   142 142 129 142 3183  2048 6 120 98513 12 142
run_seeded_f2 14_sk8_219_to218_s6  sk 8 sk8 "$S/sk8_r219_q.f2.txt"   219 218 205 218 3183  2048 6 120 98514 12 218
run_seeded_f2 15_sk8_221_to218_s6  sk 8 sk8 "$S/sk8_r221_z.f2.txt"   221 218 205 218 3183  2048 6 120 98515 12 218

echo "[$(ts)] === CYCLE 84/v85 COMPLETE ==="
