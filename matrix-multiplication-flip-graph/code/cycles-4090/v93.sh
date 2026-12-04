#!/usr/bin/env bash
# Agent 4090 Cycle 92 (v93): 15 x 120 s, cargo-v16, seeds 99401-99415. SCAN_MAX now 400 (see gpu_cycle_lib.sh).
# v92 hit its 45-min timeout after 8 jobs (6000-file winner scans); rerun its 7 "at R" jobs with 68719 slack 8 on kt10 243,
# kt9 180, ww7 181, wt8 148, wt9 201, ug7 164, us7 135 (7);
# kt8 from the new 127 Q image (Cycle 90 Colab): at 127 (ring upgrade, s6) and harvest 126 (s6, bb) (3);
# "at R" (3183 s6) on kt7 88, wt5 41, sg8 288, wg8 288, kg8 280 (5).
set -euo pipefail
ROOT="/home/user/DEV/rad/matrix-multiplication-flip-graph"; cd "$ROOT"
FMM="$ROOT/work/builds/cargo-v16/release/fmm"
RES="$ROOT/runs/20261129T1003Z-structured-formats-n6/results"
DIR="$ROOT/work/raw/rtx4090-screen-v93-30min-at-r-bb-7-kt8-127-image-at-r-5"
source "$ROOT/code/gpu_cycle_lib.sh"
echo "[$(ts)] === CYCLE 92/v93 (15x120s): at-R bb x7 + kt8 127 Q image x3 + at-R s6 x5 ==="
T="kt10:10:243:bb kt9:9:180:bb ww7:7:181:bb wt8:8:148:bb wt9:9:201:bb ug7:7:164:bb us7:7:135:bb kt7:7:88:s6 wt5:5:41:s6 sg8:8:288:s6 wg8:8:288:s6 kg8:8:280:s6"
for t in $T; do IFS=: read -r f n r v <<< "$t"; q_to_f2 "$RES/${f}_r${r}_zt.scheme.txt" "$DIR/starts/${f}_r$r.f2.txt" "$f" "${f}_r$r"; done
q_to_f2 "$RES/kt8_r127_q.scheme.txt" "$DIR/starts/kt8_r127.f2.txt" kt8 kt8_r127
verify_starts
echo "[$(ts)] Verified all starts"
K="$DIR/starts/kt8_r127.f2.txt"
run_seeded_f2 01_kt8_127q_at127_s6 kt 8 kt8 "$K" 127 127 114 127 3183  2048 6 120 99401 12 127
run_seeded_f2 02_kt8_127q_to126_s6 kt 8 kt8 "$K" 127 126 114 126 3183  2048 6 120 99402 12 126
run_seeded_f2 03_kt8_127q_to126_bb kt 8 kt8 "$K" 127 126 114 126 68719 2048 8 120 99403 12 126
k=3
for t in $T; do
  IFS=: read -r f n r v <<< "$t"; k=$((k + 1)); op="${f%%[0-9]*}"
  if [[ $v == s6 ]]; then fl=3183; sl=6; else fl=68719; sl=8; fi
  run_seeded_f2 "$(printf %02d $k)_${f}_${r}_atR_$v" "$op" "$n" "$f" "$DIR/starts/${f}_r$r.f2.txt" "$r" "$r" $((r - 13)) "$r" $fl 2048 $sl 120 $((99400 + k)) 12 "$r"
done
echo "[$(ts)] === CYCLE 92/v93 COMPLETE ==="
