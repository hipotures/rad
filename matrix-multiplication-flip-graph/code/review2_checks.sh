#!/usr/bin/env bash
# Second-review checks (runs/20261128T1015Z-gpu-review2): unit tests per build, bit-identity of
# neutral changes, then throughput and ZT quality of the new variants.
set -uo pipefail
cd "$(dirname "$0")/.."
source code/env.sh
O=work/raw/bench-review2
mkdir -p $O
defs() { case $1 in
  v7) echo "";; v7-ztfast) echo "-DFMM_ZT_FAST";; v7-compact) echo "-DFMM_COMPACT";;
  v7-compact-ztfast) echo "-DFMM_COMPACT -DFMM_ZT_FAST";; v7-compact-lean2) echo "-DFMM_COMPACT -DFMM_LEAN_RNG";;
  v7-subsonly) echo "-DFMM_GROUP_SUBSETS_ONLY";; v7-compact-ztfast-minb8) echo "-DFMM_COMPACT -DFMM_ZT_FAST -DFMM_MINBLOCKS=8";; esac; }
if [ "${1:-all}" = all ] || [ "$1" = tests ]; then
  for b in v7 v7-compact v7-compact-ztfast v7-ztfast; do
    (cd code/fmm && FMM_NVCC_DEFS="$(defs $b)" CARGO_TARGET_DIR=$PWD/../../work/builds/cargo-$b cargo test --release 2>&1) \
      | grep -E "^test |test result" | sed "s/^/$b: /" >> $O/tests.txt
  done
  B=work/builds
  for a in "4x4x4|f2|--flags 9" "6x6x6|f2|--flags 9" "4x4x5|zt|--flags 9 --plus-denom 0 --plateau 50000" "4x5x6|zt|--flags 9 --plus-denom 0 --plateau 50000"; do
    IFS='|' read -r f r x <<< "$a"
    for pair in "cargo-v6 cargo-v7" "cargo-v6-compact cargo-v7-compact" "cargo-v7 cargo-v7-ztfast" "cargo-v7-compact cargo-v7-compact-ztfast"; do
      set -- $pair
      code/ab_identity.sh $B/$1/release/fmm $B/$2/release/fmm --ring $r --start $f --seed 3 --probes 4 --launches 6 --slack 4 $x \
        | sed "s/^{/{\"pair\": \"$1 vs $2\", /" >> $O/identity.jsonl
    done
  done
fi
