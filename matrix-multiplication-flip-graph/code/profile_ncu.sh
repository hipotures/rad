#!/usr/bin/env bash
# Nsight Compute profiles of the walk kernel in a representative state: launches 1-20 run
# unprofiled (50,000 steps each), launch 21 is profiled with --set full (source counters, PC sampling).
#   code/profile_ncu.sh OUTDIR NAME BIN GPU-ARGS...
# Writes OUTDIR/NAME.ncu-repz (large, keep in work/) and OUTDIR/NAME.csv (raw metrics page).
set -euo pipefail
cd "$(dirname "$0")/.."
NCU=${NCU:-work/envs/cuda-13.4.3/nsight-compute/ncu}
out=$1 name=$2 bin=$3; shift 3
mkdir -p "$out"
"$NCU" --set full --import-source yes --launch-skip 20 --launch-count 1 -f -o "$out/$name" \
  "$bin" gpu --launches 21 --launch-steps 50000 "$@" > "$out/$name.stdout" 2> "$out/$name.stderr"
"$NCU" --import "$out/$name.ncu-repz" --csv --page raw > "$out/$name.csv"
