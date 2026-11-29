#!/usr/bin/env bash
# F3 + 3-adic lift pushes from ZT-derived starts. Usage: f3_push.sh OUTDIR  (reads starts from OUTDIR/starts/{st6,wt6,kt6}.scheme.txt, field=F3)
set -u
out="$1"
here="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
source "$here/code/env.sh"
B="${FMM_BIN:-$here/work/builds/cargo-v9-lean/release/fmm}"
run() { # tag format hr seed seconds
  local tag="$1" f="$2" hr="$3" sd="$4" secs="$5"
  mkdir -p "$out/$tag"
  "$B" gpu --start "$out/starts/$f.scheme.txt" --flags 9 --walks 2880 --launch-steps 50000 --plateau 1000 --plus-denom 4 --slack 4 \
    --pool-delta 2 --pool-every 5 --seconds "$secs" --seed "$sd" --harvest "$hr" --harvest-every 5 --lift-threads 12 \
    --out "$out/$tag" 2>"$out/$tag.err" | tail -1 | python3 -c "import sys,json; d=json.loads(sys.stdin.read()); d['tag']='$tag'; print(json.dumps(d))" >>"$out/summary.jsonl"
}
run wt6-h68 wt6 68 1 60
run kt6-h57 kt6 57 1 60
for sd in 11 12 13 14; do run st6-h62-s$sd st6 62 $sd 60; done
echo done >"$out/DONE"
