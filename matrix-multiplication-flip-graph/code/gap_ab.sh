#!/usr/bin/env bash
# A/B of host-side gap between kernel launches: kernel_seconds / seconds for ut6 F2 under
# {walks 2880|5760} x {pool on|off} x {harvest 48|off}. Usage: gap_ab.sh OUTDIR SECONDS
set -u
out="$1"; secs="${2:-30}"
here="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
source "$here/code/env.sh"
B="${FMM_BIN:-$here/work/builds/cargo-v9-lean/release/fmm}"
mkdir -p "$out"
run() { # tag walks pooldelta harvest
  local tag="$1" w="$2" pd="$3" h="$4" extra=()
  [[ "$h" != 0 ]] && extra=(--harvest "$h" --lift-threads 12 --hensel-rank "$h")
  "$B" gpu --start ut6 --ring F2 --flags 9 --walks "$w" --launch-steps 50000 --plateau 2000 --plus-denom 4 --slack 6 \
    --pool-delta "$pd" --pool-every 5 --seconds "$secs" --out "$out/$tag" "${extra[@]}" 2>"$out/$tag.err" \
    | tail -1 | python3 -c "import sys,json; d=json.loads(sys.stdin.read()); d['tag']='$tag'; print(json.dumps(d))" >>"$out/summary.jsonl"
}
run w2880-pool-h48 2880 2 48
run w5760-pool-h48 5760 2 48
run w5760-nopool-h48 5760 0 48
run w5760-pool-noh 5760 2 0
