#!/usr/bin/env bash
# Agent 4090 Cycle 68 (v69): 15 x 120 s, cargo-v16, seeds 96901-96915.
# Two-stage kt recipe: (1) F2 68719 from lift images at R with harvest only R-1 -> gen4 at R-1;
# (2) frontier-seeded F2 from those gen4 files (auto-chained here). Same stage 2 on old uk8 191 / kk8 226 walls.
set -euo pipefail
ROOT="/home/user/DEV/rad/matrix-multiplication-flip-graph"; cd "$ROOT"
FMM="$ROOT/work/builds/cargo-v16/release/fmm"
J68="$ROOT/work/raw/rtx4090-screen-v68-30min-kt10-243-kt8-128-kt9-179-frontier-seeded/jobs"
DIR="$ROOT/work/raw/rtx4090-screen-v69-30min-kt10-242-kt8-127-two-stage-and-uk8-kk8-frontier-seeded"
source "$ROOT/code/gpu_cycle_lib.sh"
echo "[$(ts)] === CYCLE 68/v69 (15x120s): kt10<=242 (5) + kt8<=127 (4) two-stage + kt9 179 frontiers (2) + uk8 191 / kk8 226 frontier-seeded (4) ==="

q_to_f2 "$J68/01_kt10_243a_s6/lifted/kt10_r243_03602436e0ba868b_zt.scheme.txt" "$DIR/starts/kt10_r243_a.f2.txt" kt10 kt10_r243_a
q_to_f2 "$J68/03_kt10_243c_s4/lifted/kt10_r243_2e2f450d30414019_zt.scheme.txt" "$DIR/starts/kt10_r243_b.f2.txt" kt10 kt10_r243_b
q_to_f2 "$J68/05_kt10_243a_bb/lifted/kt10_r243_003fc4837d24d6bf_zt.scheme.txt" "$DIR/starts/kt10_r243_c.f2.txt" kt10 kt10_r243_c
q_to_f2 "$J68/06_kt8_128a_s6/lifted/kt8_r128_5aa2ca72794d5c3c_zt.scheme.txt" "$DIR/starts/kt8_r128_a.f2.txt" kt8 kt8_r128_a
q_to_f2 "$J68/08_kt8_128c_s4/lifted/kt8_r128_334353d18eddde90_zt.scheme.txt" "$DIR/starts/kt8_r128_b.f2.txt" kt8 kt8_r128_b
q_to_f2 "$J68/10_kt8_128a_s8/lifted/kt8_r128_0e0f779861a116c7_zt.scheme.txt" "$DIR/starts/kt8_r128_c.f2.txt" kt8 kt8_r128_c
cp "$J68/11_kt9_179a_s6/mod4/kt9_r179_43b86a5076065f6b.scheme.txt" "$DIR/starts/kt9_r179_a.f2.txt"
cp "$J68/12_kt9_179a_bb/mod4/kt9_r179_4059edd917c8109a.scheme.txt" "$DIR/starts/kt9_r179_b.f2.txt"
cp "$(ls -d "$ROOT"/work/raw/rtx4090-screen-v59-*/jobs/12_uk8_192_f2_s6/mod4)/uk8_r191_006a618312fab0e0.scheme.txt" "$DIR/starts/uk8_r191_a.f2.txt"
cp "$(ls -d "$ROOT"/work/raw/rtx4090-screen-v59-*/jobs/12_uk8_192_f2_s6/mod4)/uk8_r191_63f2d1fefe03f702.scheme.txt" "$DIR/starts/uk8_r191_b.f2.txt"
cp "$(ls -d "$ROOT"/work/raw/rtx4090-screen-v55-*/jobs/09_kk8_chain_f2_bb/mod4)/kk8_r226_002d4e7a184e16dd.scheme.txt" "$DIR/starts/kk8_r226_a.f2.txt"
cp "$(ls -d "$ROOT"/work/raw/rtx4090-screen-v55-*/jobs/09_kk8_chain_f2_bb/mod4)/kk8_r226_87fcecce0b99453e.scheme.txt" "$DIR/starts/kk8_r226_b.f2.txt"
verify_starts
echo "[$(ts)] Verified all starts"

BM_F=""; BM_R=999999
pick_m4() { if [[ -n "$LAST_MOD4_FILE" && "$LAST_MOD4_RANK" -lt "$BM_R" ]]; then BM_F="$LAST_MOD4_FILE"; BM_R="$LAST_MOD4_RANK"; fi; }

# ---- kt10: stage 1 x3 (harvest only 242), stage 2 x2 from the best 242 frontier
for x in a:96901:10 b:96902:10 c:96903:8; do
  IFS=: read -r t sd sl <<< "$x"
  run_seeded_f2 0$((sd - 96900))_kt10_243${t}_st1_s$sl kt 10 kt10 "$DIR/starts/kt10_r243_$t.f2.txt" 243 242 242 242 68719 2048 "$sl" 120 "$sd" 12 242; pick_m4
done
if [[ -n "$BM_F" && "$BM_R" -le 242 ]]; then
  run_seeded_f2 04_kt10_st2_s6 kt 10 kt10 "$BM_F" "$BM_R" "$BM_R" 225 "$BM_R" 3183  2048 6 120 96904 12 242
  run_seeded_f2 05_kt10_st2_bb kt 10 kt10 "$BM_F" "$BM_R" "$BM_R" 225 "$BM_R" 68719 2048 8 120 96905 12 242
else
  run_seeded_f2 04_kt10_243a_st1_s12 kt 10 kt10 "$DIR/starts/kt10_r243_a.f2.txt" 243 242 242 242 68719 2048 12 120 96904 12 242
  run_seeded_f2 05_kt10_243b_st1_s8  kt 10 kt10 "$DIR/starts/kt10_r243_b.f2.txt" 243 242 242 242 68719 2048 8  120 96905 12 242
fi

# ---- kt8: stage 1 x2 (harvest only 127), stage 2 x2
BM_F=""; BM_R=999999
run_seeded_f2 06_kt8_128a_st1_s8  kt 8 kt8 "$DIR/starts/kt8_r128_a.f2.txt" 128 127 127 127 68719 2048 8  120 96906 12 127; pick_m4
run_seeded_f2 07_kt8_128b_st1_s10 kt 8 kt8 "$DIR/starts/kt8_r128_b.f2.txt" 128 127 127 127 68719 2048 10 120 96907 12 127; pick_m4
if [[ -n "$BM_F" && "$BM_R" -le 127 ]]; then
  run_seeded_f2 08_kt8_st2_s6 kt 8 kt8 "$BM_F" "$BM_R" "$BM_R" 110 "$BM_R" 3183  2048 6 120 96908 12 127
  run_seeded_f2 09_kt8_st2_bb kt 8 kt8 "$BM_F" "$BM_R" "$BM_R" 110 "$BM_R" 68719 2048 8 120 96909 12 127
else
  run_seeded_f2 08_kt8_128c_st1_s8  kt 8 kt8 "$DIR/starts/kt8_r128_c.f2.txt" 128 127 127 127 68719 2048 8  120 96908 12 127
  run_seeded_f2 09_kt8_128a_st1_s12 kt 8 kt8 "$DIR/starts/kt8_r128_a.f2.txt" 128 127 127 127 68719 2048 12 120 96909 12 127
fi

# ---- kt9 179 frontiers (more stage-2 attempts)
run_seeded_f2 10_kt9_179a_s4 kt 9 kt9 "$DIR/starts/kt9_r179_a.f2.txt" 179 179 160 179 3183  2048 4 120 96910 12 179
run_seeded_f2 11_kt9_179b_bb kt 9 kt9 "$DIR/starts/kt9_r179_b.f2.txt" 179 179 160 179 68719 2048 8 120 96911 12 179

# ---- stage 2 on old stuck_step_2 walls never frontier-seeded
run_seeded_f2 12_uk8_191a_s6 uk 8 uk8 "$DIR/starts/uk8_r191_a.f2.txt" 191 191 175 191 3183  2048 6 120 96912 12 191
run_seeded_f2 13_uk8_191b_bb uk 8 uk8 "$DIR/starts/uk8_r191_b.f2.txt" 191 191 175 191 68719 2048 8 120 96913 12 191
run_seeded_f2 14_kk8_226a_s6 kk 8 kk8 "$DIR/starts/kk8_r226_a.f2.txt" 226 226 208 226 3183  2048 6 120 96914 12 226
run_seeded_f2 15_kk8_226b_bb kk 8 kk8 "$DIR/starts/kk8_r226_b.f2.txt" 226 226 208 226 68719 2048 8 120 96915 12 226

echo "[$(ts)] === CYCLE 68/v69 COMPLETE ==="
