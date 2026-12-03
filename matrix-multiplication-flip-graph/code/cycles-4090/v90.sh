#!/usr/bin/env bash
# Agent 4090 Cycle 89 (v90): 15 x 120 s, cargo-v16, seeds 99101-99115.
# ug8 below the 222 record: stage 2 (frontier-seeded F2 from 6 of the 9 rank-221 gen4 files that the v89 "at R" run
# on the ug8 222 image produced; harvest 221) -- the route that took sk8 218 -> 216/217 gen4 -> 215 in v86-v87 (6);
# "at R" sweep on 9 further Z_T records not covered by v89, looking for gen4 below R (stage-2 seeds) and sparser
# Z_T lifts at R (v89 gave sparser kt9 180, uw6 86, uk6 81, us6 86, uu7 74): ug7 164, kt8 128, uw8 196, wt7 105,
# wt8 148, sw7 172, sw6 110, kk6 82, wt9 201 (9).
set -euo pipefail
ROOT="/home/user/DEV/rad/matrix-multiplication-flip-graph"; cd "$ROOT"
FMM="$ROOT/work/builds/cargo-v16/release/fmm"
RES="$ROOT/runs/20261129T1003Z-structured-formats-n6/results"
J89="$ROOT/work/raw/rtx4090-screen-v89-30min-at-record-rank-sweep-15-zt-records/jobs"
DIR="$ROOT/work/raw/rtx4090-screen-v90-30min-ug8-221-stage2-at-r-sweep-9-zt-records"
source "$ROOT/code/gpu_cycle_lib.sh"
echo "[$(ts)] === CYCLE 89/v90 (15x120s): ug8 221 stage 2 (6) + at-R sweep on 9 Z_T records (9) ==="
T="ug7:7:164 kt8:8:128 uw8:8:196 wt7:7:105 wt8:8:148 sw7:7:172 sw6:6:110 kk6:6:82 wt9:9:201"
for t in $T; do IFS=: read -r f n r <<< "$t"; q_to_f2 "$RES/${f}_r${r}_zt.scheme.txt" "$DIR/starts/${f}_r$r.f2.txt" "$f" "${f}_r$r"; done
verify_starts
echo "[$(ts)] Verified all starts"
M="$J89/05_ug8_222_atR_s6/mod4"
k=0
for h in 0569fedae437cc48 5888b7b96d2ad949 5b3f63855a98fbbc 685503bf0b783619 a726c692d180db8c b4d1fc55789fe67b; do
  k=$((k + 1))
  if (( k % 2 )); then fl=3183; sl=6; tag=s6; else fl=68719; sl=8; tag=bb; fi
  run_seeded_f2 "$(printf %02d $k)_ug8_221_fr_$tag" ug 8 ug8 "$M/ug8_r221_$h.scheme.txt" 221 221 208 221 $fl 2048 $sl 120 $((99100 + k)) 12 221
done
for t in $T; do
  IFS=: read -r f n r <<< "$t"; k=$((k + 1)); op="${f%%[0-9]*}"
  run_seeded_f2 "$(printf %02d $k)_${f}_${r}_atR_s6" "$op" "$n" "$f" "$DIR/starts/${f}_r$r.f2.txt" "$r" "$r" $((r - 13)) "$r" 3183 2048 6 120 $((99100 + k)) 12 "$r"
done
echo "[$(ts)] === CYCLE 89/v90 COMPLETE ==="
