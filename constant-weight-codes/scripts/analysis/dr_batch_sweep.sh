#!/bin/bash
# D&R batch-size sweep: A(32,12,13), start = Mode B best M=441 ooh5 code, hull reference = original
# 441 seed, --prefer-escape, 120 s per --batch-holes value, seed 2026.
cd /home/user/DEV/rad/constant-weight-codes
S=work/phase2/modeb_a32_12_13_M442_modeb_best_M441_ooh5_drift15.hex
O=work/dr_batch_sweep_20261209
for B in 4 8 16; do
  echo "=== batch-holes $B ==="
  timeout 180 ./target/release/cwc dr --n 32 --d 12 --w 13 --seed-file $S --orig-seed-file seeds/a32_12_13_441.hex \
    --k-list 14,16,18,20 --surgical --adaptive-policy --prefer-escape --batch-holes $B --seconds 120 --seed 2026 \
    --out-dir $O/b$B/out --records-dir $O/b$B/rec --run-dir $O/b$B/tel --metrics-sec 5 --report-sec 30 2>&1 | tee $O/b$B.log | grep -E 'Starting|HULL ESCAPE|NEW RECORD|STATUS|Health|^\[' 
done
echo "DR-BATCH-SWEEP DONE"
