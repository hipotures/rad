#!/usr/bin/env bash
# Throughput / quality comparison of kernel variants on the same GPU, one run at a time.
#   code/bench_variants.sh OUT.jsonl SECONDS SEEDS "label|binary|flags[|variant options]" ... -- "format|ring|extra options" ...
# Each (variant, case, seed) runs `BIN gpu --start FORMAT --ring RING --seconds SECONDS --seed SEED
# --flags FLAGS EXTRA` and appends its JSON summary with fields variant, case and bin added.
set -euo pipefail
out=$1 secs=$2 seeds=$3; shift 3
variants=(); cases=()
while [ $# -gt 0 ] && [ "$1" != "--" ]; do variants+=("$1"); shift; done
shift
cases=("$@")
for c in "${cases[@]}"; do
  IFS='|' read -r fmt ring extra <<<"$c"
  for seed in $seeds; do
    for v in "${variants[@]}"; do
      IFS='|' read -r label bin flags vopts <<<"$v"
      # shellcheck disable=SC2086
      json=$("$bin" gpu --start "$fmt" --ring "$ring" --seconds "$secs" --seed "$seed" --flags "$flags" $extra ${vopts:-} 2>/dev/null)
      python3 -c 'import json,sys; d=json.loads(sys.argv[1]); d.update(variant=sys.argv[2], case=sys.argv[3], bin=sys.argv[4]); print(json.dumps(d))' \
        "$json" "$label" "$fmt|$ring|$extra" "$bin" >> "$out"
    done
  done
done
