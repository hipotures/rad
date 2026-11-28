#!/usr/bin/env bash
# Exact F2 fast path (FMM_F2_EXACT): bit-identity against v8-compact-ztfast, then throughput.
set -uo pipefail
cd "$(dirname "$0")/.."
O=work/raw/bench-review2
for f in 4x4x4 5x5x5 6x6x6 7x7x7; do
  code/ab_identity.sh work/builds/cargo-v8-compact-ztfast/release/fmm work/builds/cargo-v8-f2x/release/fmm --flags 9 --ring f2 --start $f --seed 3 --probes 4 --plus-denom 4 --plateau 1000 --slack 4 --launches 6 \
    | sed 's/^{/{"pair": "cargo-v8-compact-ztfast vs cargo-v8-f2x", /' >> $O/identity.jsonl
done
code/bench_variants.sh $O/throughput-f2x.jsonl 30 1 'v8-compact-ztfast|work/builds/cargo-v8-compact-ztfast/release/fmm|9' 'v8-f2x|work/builds/cargo-v8-f2x/release/fmm|9' -- '4x4x4|f2|--probes 4 --plus-denom 4 --plateau 1000 --slack 4' '5x5x5|f2|--probes 4 --plus-denom 4 --plateau 1000 --slack 4' '6x6x6|f2|--probes 4 --plus-denom 4 --plateau 1000 --slack 4' '7x7x7|f2|--probes 4 --plus-denom 4 --plateau 1000 --slack 4' '4x4x5|f2|--probes 4 --plus-denom 4 --plateau 1000 --slack 4' '4x5x5|f2|--probes 4 --plus-denom 4 --plateau 1000 --slack 4' '4x5x6|f2|--probes 4 --plus-denom 4 --plateau 1000 --slack 4'
