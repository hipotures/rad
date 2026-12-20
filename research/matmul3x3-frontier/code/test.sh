#!/usr/bin/env bash
set -euo pipefail
mkdir -p work
root=$(mktemp -d work/test-XXXXXXXX)
export MV_SPOOL=$PWD/$root/spool
mkdir "$MV_SPOOL"
bin=work/target/release/frontier
for mode in one-shot core; do
    "$bin" "$mode" 50 "$root/$mode" --walks 5 --threads 2
    "$bin" "$mode" 50 "$root/$mode" --walks 32 --threads 4
    "$bin" "$mode" 50 "$root/$mode-direct" --walks 32 --threads 1
    cmp "$root/$mode/checkpoint.json" "$root/$mode-direct/checkpoint.json"
    "$bin" verify "$mode" "$root/$mode/baseline.json"
    python3 code/check.py "$mode" "$root/$mode/baseline.json"
    if "$bin" "$mode" 51 "$root/$mode" --walks 33 2>/dev/null; then exit 1; fi
done
"$bin" core 53 "$root/hit" --threads 4 --walks 32
python3 code/check.py core "$root/hit"/cost-*.json
for exp in "$MV_SPOOL"/*; do
    machina-visualis validate "$exp"/definitions/*.json "$exp"/pending/*.json
done
touch "$root/core/STOP"
"$bin" core 50 "$root/core" --walks 40 --threads 2
cmp "$root/core/checkpoint.json" "$root/core-direct/checkpoint.json"
echo "PASS $root"
