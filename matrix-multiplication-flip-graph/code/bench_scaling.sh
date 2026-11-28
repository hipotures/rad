#!/usr/bin/env bash
# Scaling benchmark <3,3,3> .. <8,8,8> over F2: ALENEX (Medley et al.) kernels against our fmm build.
#   code/bench_scaling.sh PHASE RESULTS_DIR [FMM_BINARY]
# PHASE throughput: ALENEX benchmark mode (scripts/throughput.py bench_ours: naive start, 4096 walks,
#                   k=4, plus-denom 4, 5 x 200000 steps) for sizes 3-8, then our build for 30 s from the
#                   naive scheme (seed 1) with shared memory (flags 9) and registers only (flags 1).
# PHASE quality:    best rank after 300 s from the naive scheme, sizes 6-8, seeds 1-2: ALENEX
#                   scripts/run_bench.py --tools ours_gf (paper settings per size), then our build
#                   (flags 9 on all sizes, flags 1 on 7 and 8).
# Run from the topic directory; one GPU job at a time (the GPU queue runner guarantees this).
set -euo pipefail
TOPIC="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$TOPIC"
phase=$1 out=$2 fmm=${3:-work/builds/cargo-v9-lean/release/fmm}
ROOT="$TOPIC/work/repos/medley-alenex/ALENEX-artifacts"
mkdir -p "$out"
opts="--probes 4 --plus-denom 4 --plateau 1000 --slack 4"

case $phase in
throughput)
  for n in 3 4 5 6 7 8; do
    (cd "$ROOT/scripts" && python3 -c '
import json, sys, throughput as t
n = int(sys.argv[1]); rate, note = t.bench_ours(n)
print(json.dumps({"tool": "alenex_nogf", "size": n, "steps_per_s": rate, "method": note,
                  "binary": str(t.OURS_BENCH[n][0].name), "capacity": t.OURS_BENCH[n][1]}))' "$n") \
      >> "$out/throughput-alenex.jsonl"
  done
  cases=()
  for n in 3 4 5 6 7 8; do cases+=("${n}x${n}x${n}|f2|$opts"); done
  code/bench_variants.sh "$out/throughput-fmm.jsonl" 30 1 \
    "fmm-smem|$fmm|9" "fmm-reg|$fmm|1" -- "${cases[@]}"
  ;;
quality)
  (cd "$ROOT" && python3 scripts/run_bench.py --tools ours_gf --sizes 6,7,8 --seeds 2 --seed-start 1 \
     --cap 300 --results "$TOPIC/$out/quality-alenex")
  for n in 6 7 8; do
    for seed in 1 2; do
      for f in 9 1; do
        [[ $n == 6 && $f == 1 ]] && continue
        json=$("$fmm" gpu --start "${n}x${n}x${n}" --ring f2 --seconds 300 --seed "$seed" --flags "$f" \
                 $opts 2> "$out/quality-fmm-${n}-s${seed}-f${f}.log")
        python3 -c 'import json,sys; d=json.loads(sys.argv[1]); d.update(variant=sys.argv[2]); print(json.dumps(d))' \
          "$json" "fmm-flags$f" >> "$out/quality-fmm.jsonl"
      done
    done
  done
  ;;
*) echo "unknown phase $phase" >&2; exit 2 ;;
esac
