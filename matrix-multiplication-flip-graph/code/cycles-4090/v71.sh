#!/usr/bin/env bash
# Agent 4090 Cycle 70 (v71): 15 x 120 s, cargo-v16, seeds 97101-97115.
# ug7 164 (record 165, double prize with gt7): CPU multi-attempt Hensel on 2 deep-stuck (step 9/10) gen4 files,
# then frontier-seeded F2 from them (6). uu8/uu9/uu10 stage 1 (harvest only R-1) from v70 lift images (8).
set -euo pipefail
ROOT="/home/user/DEV/rad/matrix-multiplication-flip-graph"; cd "$ROOT"
FMM="$ROOT/work/builds/cargo-v16/release/fmm"
FMM17="$ROOT/work/builds/cargo-v17/release/fmm"
J70="$ROOT/work/raw/rtx4090-screen-v70-30min-ug7-ug8-uu8-uu9-uu10-double-prize-f2-and-kt10-kt8-stage1/jobs"
DIR="$ROOT/work/raw/rtx4090-screen-v71-30min-ug7-164-frontier-and-uu8-102-uu9-142-uu10-188-stage1"
source "$ROOT/code/gpu_cycle_lib.sh"
echo "[$(ts)] === CYCLE 70/v71 (15x120s): ug7 164 prelift + frontier (7) + uu8 102 (3) + uu9 142 (3) + uu10 188 (2) ==="

cp "$J70/02_ug7_165_s6/mod4/ug7_r164_42069ad6374d82d0.scheme.txt" "$DIR/starts/ug7_r164_s9.f2.txt"
cp "$J70/01_ug7_165_bb/mod4/ug7_r164_2114c440d54cd423.scheme.txt" "$DIR/starts/ug7_r164_s10.f2.txt"
cp "$J70/02_ug7_165_s6/mod4/ug7_r164_2a749a0590a73926.scheme.txt" "$DIR/starts/ug7_r164_s3a.f2.txt"
cp "$J70/02_ug7_165_s6/mod4/ug7_r164_d546b6651955340b.scheme.txt" "$DIR/starts/ug7_r164_s3b.f2.txt"
q_to_f2 "$J70/06_uu8_103_bb/lifted/uu8_r103_0018e1f3648d86e8_q.txt" "$DIR/starts/uu8_r103_a.f2.txt" uu8 uu8_r103_a
q_to_f2 "$J70/07_uu8_103_s6/lifted/uu8_r103_c4e9ab9835cf80d9_q.txt" "$DIR/starts/uu8_r103_b.f2.txt" uu8 uu8_r103_b
q_to_f2 "$J70/06_uu8_103_bb/lifted/uu8_r103_814221eb4371ea33_q.txt" "$DIR/starts/uu8_r103_c.f2.txt" uu8 uu8_r103_c
q_to_f2 "$J70/09_uu9_143_bb/lifted/uu9_r143_02280d7dad645f45_q.txt" "$DIR/starts/uu9_r143_a.f2.txt" uu9 uu9_r143_a
q_to_f2 "$J70/09_uu9_143_bb/lifted/uu9_r143_2e0cfdca72c1988e_q.txt" "$DIR/starts/uu9_r143_b.f2.txt" uu9 uu9_r143_b
q_to_f2 "$J70/09_uu9_143_bb/lifted/uu9_r143_730cf052b3939724_q.txt" "$DIR/starts/uu9_r143_c.f2.txt" uu9 uu9_r143_c
q_to_f2 "$J70/10_uu10_189_bb/lifted/uu10_r189_a9ecc665f6173c68_q.txt" "$DIR/starts/uu10_r189_a.f2.txt" uu10 uu10_r189_a
verify_starts
echo "[$(ts)] Verified all starts"

# CPU prelift (64 Hensel attempts each) on the deep-stuck ug7 164 files; short, does not use the GPU
mkdir -p "$DIR/prelift"
timeout 240 "$FMM17" lift --budget 1 --hensel --attempts 64 --out "$DIR/prelift" "$DIR/starts/ug7_r164_s9.f2.txt" "$DIR/starts/ug7_r164_s10.f2.txt" > "$DIR/prelift/lift.log" 2>&1 || echo "[$(ts)] prelift rc=$?"
echo "[$(ts)] prelift: $(grep -oE '"hensel":"[a-z_0-9]+' "$DIR/prelift/lift.log" | tr '\n' ' ') files=$(ls "$DIR/prelift" | grep -vc lift.log)"

run_seeded_f2 01_ug7_164s9_s6   ug 7 ug7 "$DIR/starts/ug7_r164_s9.f2.txt"  164 164 148 164 3183  2048 6 120 97101 12 164
run_seeded_f2 02_ug7_164s9_bb   ug 7 ug7 "$DIR/starts/ug7_r164_s9.f2.txt"  164 164 148 164 68719 2048 8 120 97102 12 164
run_seeded_f2 03_ug7_164s10_s6  ug 7 ug7 "$DIR/starts/ug7_r164_s10.f2.txt" 164 164 148 164 3183  2048 6 120 97103 12 164
run_seeded_f2 04_ug7_164s10_bb  ug 7 ug7 "$DIR/starts/ug7_r164_s10.f2.txt" 164 164 148 164 68719 2048 8 120 97104 12 164
run_seeded_f2 05_ug7_164s3a_s6  ug 7 ug7 "$DIR/starts/ug7_r164_s3a.f2.txt" 164 164 148 164 3183  2048 6 120 97105 12 164
run_seeded_f2 06_ug7_164s3b_s4  ug 7 ug7 "$DIR/starts/ug7_r164_s3b.f2.txt" 164 164 148 164 3183  2048 4 120 97106 12 164
run_seeded_f2 07_uu8_103a_st1_bb  uu 8 uu8 "$DIR/starts/uu8_r103_a.f2.txt" 103 102 92 102 68719 2048 8  120 97107 12 102
run_seeded_f2 08_uu8_103b_st1_s10 uu 8 uu8 "$DIR/starts/uu8_r103_b.f2.txt" 103 102 92 102 68719 2048 10 120 97108 12 102
run_seeded_f2 09_uu8_103c_st1_s6  uu 8 uu8 "$DIR/starts/uu8_r103_c.f2.txt" 103 102 92 102 3183  2048 6  120 97109 12 102
run_seeded_f2 10_uu9_143a_st1_bb  uu 9 uu9 "$DIR/starts/uu9_r143_a.f2.txt" 143 142 128 142 68719 2048 8  120 97110 12 142
run_seeded_f2 11_uu9_143b_st1_s10 uu 9 uu9 "$DIR/starts/uu9_r143_b.f2.txt" 143 142 128 142 68719 2048 10 120 97111 12 142
run_seeded_f2 12_uu9_143c_st1_s6  uu 9 uu9 "$DIR/starts/uu9_r143_c.f2.txt" 143 142 128 142 3183  2048 6  120 97112 12 142
run_seeded_f2 13_uu10_189a_st1_s6 uu 10 uu10 "$DIR/starts/uu10_r189_a.f2.txt" 189 188 170 188 3183 2048 6 120 97113 12 188
run_seeded_f2 14_ug7_164s9_s8   ug 7 ug7 "$DIR/starts/ug7_r164_s9.f2.txt"  164 164 148 164 3183  2048 8 120 97114 12 164
run_seeded_f2 15_uu10_189a_st1_bb uu 10 uu10 "$DIR/starts/uu10_r189_a.f2.txt" 189 188 170 188 68719 2048 8 120 97115 12 188

echo "[$(ts)] === CYCLE 70/v71 COMPLETE ==="
