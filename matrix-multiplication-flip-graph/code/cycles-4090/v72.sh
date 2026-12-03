#!/usr/bin/env bash
# Agent 4090 Cycle 71 (v72): 15 x 120 s, cargo-v16, seeds 97201-97215.
# ug7 two-stage below the new 164 record: stage 1 (harvest only 163) from 5 lift images, auto-chained
# stage 2 (frontier-seeded F2 at the best 163 gen4); uu10 188 frontier-seeded; ug8 wide slack probe.
set -euo pipefail
ROOT="/home/user/DEV/rad/matrix-multiplication-flip-graph"; cd "$ROOT"
FMM="$ROOT/work/builds/cargo-v16/release/fmm"
J71="$ROOT/work/raw/rtx4090-screen-v71-30min-ug7-164-frontier-and-uu8-102-uu9-142-uu10-188-stage1/jobs"
RES="$ROOT/runs/20261129T1003Z-structured-formats-n6/results"
DIR="$ROOT/work/raw/rtx4090-screen-v72-30min-ug7-163-two-stage-and-uu10-188-frontier"
source "$ROOT/code/gpu_cycle_lib.sh"
echo "[$(ts)] === CYCLE 71/v72 (15x120s): ug7 163 stage 1 (8) + stage 2 (3) + uu10 188 frontier (3) + ug8 s12 (1) ==="

i=0
for f in 03_ug7_164s10_s6/lifted/ug7_r164_212e41fc949bd009_zt 03_ug7_164s10_s6/lifted/ug7_r164_3892360c0d2f2298_zt \
         04_ug7_164s10_bb/lifted/ug7_r164_0ab311d7bddbb3af_zt 04_ug7_164s10_bb/lifted/ug7_r164_2dd245b186b06dc7_zt \
         05_ug7_164s3a_s6/lifted/ug7_r164_704982be5ad48601_zt; do
  i=$((i + 1)); q_to_f2 "$J71/$f.scheme.txt" "$DIR/starts/ug7_r164_$i.f2.txt" ug7 ug7_r164_$i
done
cp "$J71/13_uu10_189a_st1_s6/mod4/uu10_r188_0411d11ea683a1b3.scheme.txt" "$DIR/starts/uu10_r188_a.f2.txt"
cp "$J71/13_uu10_189a_st1_s6/mod4/uu10_r188_0661d527f84e7108.scheme.txt" "$DIR/starts/uu10_r188_b.f2.txt"
cp "$J71/15_uu10_189a_st1_bb/mod4/uu10_r188_2494867f419297aa.scheme.txt" "$DIR/starts/uu10_r188_c.f2.txt"
q_to_f2 "$RES/ug8_r222_zt.scheme.txt" "$DIR/starts/ug8_r222.f2.txt" ug8 ug8_r222
verify_starts
echo "[$(ts)] Verified all starts"

BM_F=""; BM_R=999999
pick_m4() { if [[ -n "$LAST_MOD4_FILE" && "$LAST_MOD4_RANK" -lt "$BM_R" ]]; then BM_F="$LAST_MOD4_FILE"; BM_R="$LAST_MOD4_RANK"; fi; }
n=0
for x in 1:68719:8 2:3183:6 3:68719:8 4:3183:6 5:68719:8 1:3183:6 3:68719:10 5:3183:6; do
  IFS=: read -r s fl sl <<< "$x"; n=$((n + 1))
  run_seeded_f2 0${n}_ug7_164_${s}_st1_${fl}_s$sl ug 7 ug7 "$DIR/starts/ug7_r164_$s.f2.txt" 164 163 148 163 "$fl" 2048 "$sl" 120 $((97200 + n)) 12 163; pick_m4
done
if [[ -n "$BM_F" && "$BM_R" -le 163 ]]; then
  run_seeded_f2 09_ug7_st2_s6 ug 7 ug7 "$BM_F" "$BM_R" "$BM_R" 148 "$BM_R" 3183  2048 6 120 97209 12 163
  run_seeded_f2 10_ug7_st2_bb ug 7 ug7 "$BM_F" "$BM_R" "$BM_R" 148 "$BM_R" 68719 2048 8 120 97210 12 163
  run_seeded_f2 11_ug7_st2_s4 ug 7 ug7 "$BM_F" "$BM_R" "$BM_R" 148 "$BM_R" 3183  2048 4 120 97211 12 163
else
  run_seeded_f2 09_ug7_164_2_st1_bb ug 7 ug7 "$DIR/starts/ug7_r164_2.f2.txt" 164 163 148 163 68719 2048 8 120 97209 12 163
  run_seeded_f2 10_ug7_164_4_st1_bb ug 7 ug7 "$DIR/starts/ug7_r164_4.f2.txt" 164 163 148 163 68719 2048 8 120 97210 12 163
  run_seeded_f2 11_ug7_164_5_st1_s4 ug 7 ug7 "$DIR/starts/ug7_r164_5.f2.txt" 164 163 148 163 3183  2048 4 120 97211 12 163
fi
run_seeded_f2 12_uu10_188a_s6 uu 10 uu10 "$DIR/starts/uu10_r188_a.f2.txt" 188 188 170 188 3183  2048 6 120 97212 12 188
run_seeded_f2 13_uu10_188b_bb uu 10 uu10 "$DIR/starts/uu10_r188_b.f2.txt" 188 188 170 188 68719 2048 8 120 97213 12 188
run_seeded_f2 14_uu10_188c_s6 uu 10 uu10 "$DIR/starts/uu10_r188_c.f2.txt" 188 188 170 188 3183  2048 6 120 97214 12 188
run_seeded_f2 15_ug8_222_s12  ug 8 ug8 "$DIR/starts/ug8_r222.f2.txt" 222 221 200 221 68719 2048 12 120 97215 12 221

echo "[$(ts)] === CYCLE 71/v72 COMPLETE ==="
