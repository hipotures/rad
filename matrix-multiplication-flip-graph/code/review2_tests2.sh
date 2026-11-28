#!/usr/bin/env bash
# Second pass of review-2 checks: unit tests of all v7 builds after the test fix, and the
# v6-compact vs v7-compact identity pair (stderr kept).
set -uo pipefail
cd "$(dirname "$0")/.."
source code/env.sh
O=work/raw/bench-review2
for b in "v7:" "v7-compact:-DFMM_COMPACT" "v7-compact-ztfast:-DFMM_COMPACT -DFMM_ZT_FAST" "v7-ztfast:-DFMM_ZT_FAST" "v7-subsonly:-DFMM_GROUP_SUBSETS_ONLY" "v7-compact-lean2:-DFMM_COMPACT -DFMM_LEAN_RNG" "v8-compact-ztfast:-DFMM_COMPACT -DFMM_ZT_FAST" "v8-compact-ztfast-spec:-DFMM_COMPACT -DFMM_ZT_FAST -DFMM_SPEC_RNG" "v9:-DFMM_COMPACT -DFMM_ZT_FAST -DFMM_F2_EXACT"; do
  n=${b%%:*}
  (cd code/fmm && FMM_NVCC_DEFS="${b#*:}" CARGO_TARGET_DIR=$PWD/../../work/builds/cargo-$n cargo test --release 2>&1) \
    | grep -E "^test |test result|panicked" | sed "s/^/$n: /" >> $O/tests2.txt
done
B=work/builds
for a in "4x4x4|f2|" "4x4x5|zt|--plus-denom 0 --plateau 50000"; do
  IFS='|' read -r f r x <<< "$a"
  code/ab_identity.sh $B/cargo-v6-compact/release/fmm $B/cargo-v7-compact/release/fmm --flags 9 --ring $r --start $f --seed 3 --probes 4 --launches 6 --slack 4 $x \
    | sed 's/^{/{"pair": "cargo-v6-compact vs cargo-v7-compact", /' >> $O/identity.jsonl 2>> $O/identity.err
done
