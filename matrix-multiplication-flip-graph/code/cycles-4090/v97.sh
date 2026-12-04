#!/usr/bin/env bash
# Agent 4090 Cycle 96 (v97): 15 x 120 s, cargo-v16, seeds 99801-99815, SCAN_MAX 400.
# Hot lead: v96 "at R" 68719 s4 on the uk6 81 Z_T image dropped 24 gen4 at 80, one of which lifted -> uk6 = 80 Q
# (maxden 55). Stage 2 (frontier-seeded F2, harvest 80) from 6 of the 22 stuck rank-80 gen4 files (6);
# "at 80" from the new 80 Q image (ring upgrade; s6, bb4, bb8) (3) and harvest 79 from it (s6, bb4) (2);
# the v96 recipe again on the uk6 81 Z_T image with new seeds (bb4 x2) (2); "at R" bb4 on uk7 127 (Q image) and
# uk8 192 (2).
set -euo pipefail
ROOT="/home/user/DEV/rad/matrix-multiplication-flip-graph"; cd "$ROOT"
FMM="$ROOT/work/builds/cargo-v16/release/fmm"
RES="$ROOT/runs/20261129T1003Z-structured-formats-n6/results"
M="$ROOT/work/raw/rtx4090-screen-v96-30min-at-r-bb4-sparsity-15/jobs/14_uk6_81_atR_bb4/mod4"
DIR="$ROOT/work/raw/rtx4090-screen-v97-30min-uk6-80-stage2-ring-upgrade-79"
source "$ROOT/code/gpu_cycle_lib.sh"
echo "[$(ts)] === CYCLE 96/v97 (15x120s): uk6 80 stage 2 (6) + 80 Q image at 80 / 79 (5) + uk6 81 bb4 (2) + uk7/uk8 bb4 (2) ==="
q_to_f2 "$RES/uk6_r80_q.scheme.txt" "$DIR/starts/uk6_r80.f2.txt" uk6 uk6_r80
q_to_f2 "$RES/uk6_r81_zt.scheme.txt" "$DIR/starts/uk6_r81.f2.txt" uk6 uk6_r81
q_to_f2 "$RES/uk7_r127_q.scheme.txt" "$DIR/starts/uk7_r127.f2.txt" uk7 uk7_r127
q_to_f2 "$RES/uk8_r192_zt.scheme.txt" "$DIR/starts/uk8_r192.f2.txt" uk8 uk8_r192
verify_starts
echo "[$(ts)] Verified all starts"
S="$DIR/starts"
k=0
for h in bee26d8aa370b9bc:3183:6 7b97f37a6f5b3b94:68719:4 c2c5c78fb6db24cb:68719:8 0b2161ff34fa8f23:3183:6 5a027aafc5d75d12:68719:4 9406990d1ebeb746:68719:8; do
  IFS=: read -r fp fl sl <<< "$h"; k=$((k + 1))
  run_seeded_f2 "$(printf %02d $k)_uk6_80_fr_${fl}s$sl" uk 6 uk6 "$M/uk6_r80_$fp.scheme.txt" 80 80 68 80 "$fl" 2048 "$sl" 120 $((99800 + k)) 12 80
done
run_seeded_f2 07_uk6_80q_at80_s6   uk 6 uk6 "$S/uk6_r80.f2.txt" 80 80 68 80 3183  2048 6 120 99807 12 80
run_seeded_f2 08_uk6_80q_at80_bb4  uk 6 uk6 "$S/uk6_r80.f2.txt" 80 80 68 80 68719 2048 4 120 99808 12 80
run_seeded_f2 09_uk6_80q_at80_bb8  uk 6 uk6 "$S/uk6_r80.f2.txt" 80 80 68 80 68719 2048 8 120 99809 12 80
run_seeded_f2 10_uk6_80q_to79_s6   uk 6 uk6 "$S/uk6_r80.f2.txt" 80 79 68 79 3183  2048 6 120 99810 12 79
run_seeded_f2 11_uk6_80q_to79_bb4  uk 6 uk6 "$S/uk6_r80.f2.txt" 80 79 68 79 68719 2048 4 120 99811 12 79
run_seeded_f2 12_uk6_81_atR_bb4    uk 6 uk6 "$S/uk6_r81.f2.txt" 81 81 68 81 68719 2048 4 120 99812 12 80
run_seeded_f2 13_uk6_81_atR_bb4    uk 6 uk6 "$S/uk6_r81.f2.txt" 81 81 68 81 68719 2048 4 120 99813 12 80
run_seeded_f2 14_uk7_127_atR_bb4   uk 7 uk7 "$S/uk7_r127.f2.txt" 127 127 114 127 68719 2048 4 120 99814 12 127
run_seeded_f2 15_uk8_192_atR_bb4   uk 8 uk8 "$S/uk8_r192.f2.txt" 192 192 179 192 68719 2048 4 120 99815 12 192
echo "[$(ts)] === CYCLE 96/v97 COMPLETE ==="
