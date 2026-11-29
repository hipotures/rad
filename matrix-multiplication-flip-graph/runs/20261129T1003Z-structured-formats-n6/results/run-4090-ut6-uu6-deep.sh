#!/usr/bin/env bash
cd ~/DEV/rad/matrix-multiplication-flip-graph; source code/env.sh
B=/home/user/DEV/rad/matrix-multiplication-flip-graph/work/builds/cargo-v9-f3/release/fmm
for spec in "ut6 48" "uu6 49"; do set -- $spec; f=$1; h=$2
  mkdir -p work/raw/ut6-deep/$f
  $B gpu --start $f --ring F2 --flags 9 --walks 6144 --launch-steps 50000 --plateau 2000 --plus-denom 4 --slack 6 --pool-delta 2 --pool-every 5 --seconds 600 --harvest $h --lift-threads 12 --hensel-rank $h --seed 4090 --out work/raw/ut6-deep/$f 2>work/raw/ut6-deep/$f.err | tail -1 >> work/raw/ut6-deep/summary.jsonl
done
echo done > work/raw/ut6-deep/DONE
