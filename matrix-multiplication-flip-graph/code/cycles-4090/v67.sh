#!/usr/bin/env bash
# Agent 4090 Cycle 66 (v67): 15 x 120 s = 1800 s, cargo-v16, seeds 96701-96715. kt family: F2 68719 slack 8 from lift images.
set -euo pipefail
ROOT="/home/user/DEV/rad/matrix-multiplication-flip-graph"; cd "$ROOT"
FMM="$ROOT/work/builds/cargo-v16/release/fmm"
RES="$ROOT/runs/20261129T1003Z-structured-formats-n6/results"
L66="$ROOT/work/raw/rtx4090-screen-v66-30min-kt6-53-kt9-180-kt-borders-kt8-kt7-wt7/jobs/06_kt9_181b_f2_bb/lifted"
DIR="$ROOT/work/raw/rtx4090-screen-v67-30min-kt9-179-kt8-128-kt10-243-chains"
source "$ROOT/code/gpu_cycle_lib.sh"
echo "[$(ts)] === CYCLE 66/v67 (15x120s): kt9<=179 (5) + kt8<=128 (4) + kt10<=243 (4) + kt7 + wt8 ==="

q_to_f2 "$RES/kt9_r180_zt.scheme.txt" "$DIR/starts/kt9_r180.f2.txt" kt9 kt9_r180_f2
q_to_f2 "$L66/kt9_r180_901f40d4b4e04734_zt.scheme.txt" "$DIR/starts/kt9_r180_b.f2.txt" kt9 kt9_r180_b_f2
q_to_f2 "$L66/kt9_r180_a90f452ed46375ab_zt.scheme.txt" "$DIR/starts/kt9_r180_c.f2.txt" kt9 kt9_r180_c_f2
q_to_f2 "$RES/kt8_r129_zt.scheme.txt" "$DIR/starts/kt8_r129.f2.txt" kt8 kt8_r129_f2
q_to_f2 "$RES/kt10_r244_zt.scheme.txt" "$DIR/starts/kt10_r244.f2.txt" kt10 kt10_r244_f2
q_to_f2 "$RES/kt7_r88_zt.scheme.txt" "$DIR/starts/kt7_r88.f2.txt" kt7 kt7_r88_f2
q_to_f2 "$RES/wt8_r148_zt.scheme.txt" "$DIR/starts/wt8_r148.f2.txt" wt8 wt8_r148_f2
"$FMM" border kt 10 zt "$RES/kt9_r180_zt.scheme.txt" > "$DIR/starts/kt10_border180.zt.txt"
verify_starts
K10B=$(scheme_rank "$DIR/starts/kt10_border180.zt.txt")
echo "[$(ts)] Verified all starts (kt10_border180=$K10B)"

# chain helper: run 2 stages then chain from the best lift (rank-1 harvest) if any
pick_better() { if [[ -n "$LAST_WIN_FILE" && "$LAST_WIN_RANK" -lt "$BW_R" ]]; then BW_F="$LAST_WIN_FILE"; BW_R="$LAST_WIN_RANK"; fi; }

# ---- kt9 <= 179
BW_F=""; BW_R=999999
run_seeded_f2 01_kt9_180_bb   kt 9 kt9 "$DIR/starts/kt9_r180.f2.txt"   180 179 160 179 68719 2048 8 120 96701 12 179; pick_better
run_seeded_f2 02_kt9_180b_bb  kt 9 kt9 "$DIR/starts/kt9_r180_b.f2.txt" 180 179 160 179 68719 2048 8 120 96702 12 179; pick_better
run_seeded_f2 03_kt9_180c_bb  kt 9 kt9 "$DIR/starts/kt9_r180_c.f2.txt" 180 179 160 179 68719 2048 8 120 96703 12 179; pick_better
run_seeded_f2 04_kt9_180_bb10 kt 9 kt9 "$DIR/starts/kt9_r180.f2.txt"   180 179 160 179 68719 2048 10 120 96704 12 179; pick_better
if [[ -n "$BW_F" ]]; then
  q_to_f2 "$BW_F" "$DIR/starts/kt9_chain.f2.txt" kt9 kt9_chain_f2
  run_seeded_f2 05_kt9_chain_bb kt 9 kt9 "$DIR/starts/kt9_chain.f2.txt" "$BW_R" $((BW_R - 1)) 160 $((BW_R - 1)) 68719 2048 8 120 96705 12 $((BW_R - 1))
else
  run_seeded_f2 05_kt9_180b_bb2 kt 9 kt9 "$DIR/starts/kt9_r180_b.f2.txt" 180 179 160 179 68719 2048 8 120 96705 12 179
fi

# ---- kt8 <= 128
BW_F=""; BW_R=999999
run_seeded_f2 06_kt8_129_bb   kt 8 kt8 "$DIR/starts/kt8_r129.f2.txt" 129 128 112 128 68719 2048 8 120 96706 12 128; pick_better
run_seeded_f2 07_kt8_129_bb2  kt 8 kt8 "$DIR/starts/kt8_r129.f2.txt" 129 128 112 128 68719 2048 8 120 96707 12 128; pick_better
run_seeded_f2 08_kt8_129_s10  kt 8 kt8 "$DIR/starts/kt8_r129.f2.txt" 129 128 112 128 3183 2048 10 120 96708 12 128; pick_better
if [[ -n "$BW_F" ]]; then
  q_to_f2 "$BW_F" "$DIR/starts/kt8_chain.f2.txt" kt8 kt8_chain_f2
  run_seeded_f2 09_kt8_chain_bb kt 8 kt8 "$DIR/starts/kt8_chain.f2.txt" "$BW_R" $((BW_R - 1)) 110 $((BW_R - 1)) 68719 2048 8 120 96709 12 $((BW_R - 1))
else
  run_seeded_f2 09_kt8_129_bb10 kt 8 kt8 "$DIR/starts/kt8_r129.f2.txt" 129 128 112 128 68719 2048 10 120 96709 12 128
fi

# ---- kt10 <= 243 (parity wall at 243 so far) + fresh border from kt9_r180
run_seeded_f2 10_kt10_244_bb10 kt 10 kt10 "$DIR/starts/kt10_r244.f2.txt" 244 243 225 243 68719 2048 10 120 96710 12 243
run_seeded_f2 11_kt10_244_bb12 kt 10 kt10 "$DIR/starts/kt10_r244.f2.txt" 244 243 225 243 68719 2048 12 120 96711 12 243
run_seeded_f2 12_kt10_244_bb8c kt 10 kt10 "$DIR/starts/kt10_r244.f2.txt" 244 243 225 243 68719 2048 8 120 96712 12 243
run_zt_relay  13_kt10_border180_relay kt 10 kt10 "$DIR/starts/kt10_border180.zt.txt" "$K10B" 1597 2048 8 50000 120 96713 243

# ---- kt7 / wt8
run_seeded_f2 14_kt7_88_bb10 kt 7 kt7 "$DIR/starts/kt7_r88.f2.txt"   88 87 78 87 68719 2048 10 120 96714 12 87
run_seeded_f2 15_wt8_148_bb  wt 8 wt8 "$DIR/starts/wt8_r148.f2.txt" 148 147 132 147 68719 2048 8 120 96715 12 147

echo "[$(ts)] === CYCLE 66/v67 COMPLETE ==="
