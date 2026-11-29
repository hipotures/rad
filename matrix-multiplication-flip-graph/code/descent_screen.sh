#!/usr/bin/env bash
# Short descent screens: one fmm gpu run per (label, seed), no harvest/lift (GPU + one host thread).
# Usage: descent_screen.sh OUTDIR SECONDS START "label|extra fmm args" ... -- seed1 seed2 ...
# Fixed: --flags 9 --launch-steps 50000 --pool-every 5; each variant string supplies the rest
# (e.g. "base|--walks 2880 --plateau 1000 --plus-denom 4 --slack 4 --pool-delta 2").
# One JSON line per run in OUTDIR/screen.jsonl: label, seed, best rank, first time (s) at each rank.
set -u
out="$1"; secs="$2"; start="$3"; shift 3
variants=(); while [[ $# -gt 0 && $1 != -- ]]; do variants+=("$1"); shift; done; shift
here="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
source "$here/code/env.sh" >/dev/null 2>&1
B="${FMM_BIN:-$here/work/builds/cargo-v9-lean/release/fmm}"
mkdir -p "$out"
for v in "${variants[@]}"; do
  label="${v%%|*}"; extra="${v#*|}"
  for sd in "$@"; do
    log="$out/$label-s$sd.err"
    # shellcheck disable=SC2086
    "$B" gpu --start "$start" --flags 9 --launch-steps 50000 --pool-every 5 $extra --seconds "$secs" --seed "$sd" \
      2>"$log" >"$out/$label-s$sd.json"
    best=$(jq -r .best_rank "$out/$label-s$sd.json" 2>/dev/null)
    fps=$(jq -r .flips_per_s "$out/$label-s$sd.json" 2>/dev/null)
    firsts=$(grep -oE '^\[ *[0-9.]+s\] walk [0-9]+: rank [0-9]+' "$log" | tr -d '[]' \
      | awk '{r=$NF; if(!(r in s)){s[r]=$1+0; o=o sprintf("%s\"%d\": %.1f", (o==""?"":", "), r, $1+0)}} END{print o}' | sed 's/s"/"/g')
    echo "{\"label\": \"$label\", \"seed\": $sd, \"seconds\": $secs, \"best_rank\": ${best:-null}, \"flips_per_s\": ${fps:-null}, \"first_time_at_rank\": {${firsts}}, \"args\": \"$extra\"}" \
      | tee -a "$out/screen.jsonl"
  done
done
