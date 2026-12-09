#!/usr/bin/env bash
# Upward ladder for A(31,14,15): run `cwc cavity` from a sub-record base, take a verified M+1 code
# as the next base, repeat until no M+1 is found or MAX_M is reached. Finally compare the top code's
# pairwise-overlap distribution with the 72-word record (equal => possibly isomorphic, different => new basin).
#
# Usage (from constant-weight-codes/): scripts/analysis/ladder_cavity.sh <start.hex> <label> [seed=42] [seconds=60] [max_m=73]
# Each rung also writes cwc-dash telemetry to work/runs/<UTC>-cavity-<label>_M<m> (--run-dir auto).
# Output: ${LADDER_ROOT:-work/ladder}/<label>/M<m>/{records,basins}, M<m>.json (summary), M<m>.log (stderr), ladder.tsv
set -euo pipefail
START=$1; LABEL=$2; SEED=${3:-42}; SECS=${4:-60}; MAX_M=${5:-73}
ROOT=${LADDER_ROOT:-work/ladder}/$LABEL
REF=seeds/a31_14_15_72.hex
mkdir -p "$ROOT"
base=$START
printf 'm\tseconds\tnext_base\n' > "$ROOT/ladder.tsv"
while :; do
  m=$(grep -vc '^\$' "$base")
  if [ "$m" -ge "$MAX_M" ]; then echo "reached M=$m (max_m)"; break; fi
  rung=$ROOT/M$m
  echo "== rung M=$m base=$base"
  ./target/release/cwc cavity --n 31 --d 14 --w 15 --seed-file "$base" --seconds "$SECS" --seed "$SEED" \
    --workers 12 --out-dir "$rung/basins" --records-dir "$rung/records" --label "${LABEL}_M$m" --run-dir auto \
    > "$rung.json" 2> "$rung.log"
  next=$(ls "$rung/records"/*_M$((m + 1))_*.hex 2>/dev/null | head -1 || true)
  if [ -z "$next" ]; then
    echo "STOP: no M=$((m + 1)) found from M=$m"; printf '%s\t%s\t-\n' "$m" "$SECS" >> "$ROOT/ladder.tsv"; break
  fi
  python3 scripts/verify_cwc.py 31 14 15 "$next" | grep -q '"VERIFIED"' || { echo "STOP: verify failed for $next"; exit 1; }
  printf '%s\t%s\t%s\n' "$m" "$SECS" "$next" >> "$ROOT/ladder.tsv"
  base=$next
done
python3 - "$base" "$REF" <<'EOF'
import sys, itertools, collections
def load(p): return [int(l, 16) for l in open(p) if l.strip() and not l.startswith('$')]
def dist(ws): return sorted(collections.Counter(bin(a & b).count('1') for a, b in itertools.combinations(ws, 2)).items())
top, ref = load(sys.argv[1]), load(sys.argv[2])
print(f"top M={len(top)} file={sys.argv[1]}")
if len(top) >= len(ref):
    print("overlap distribution equal to record:", dist(top[:len(ref)]) == dist(ref) if len(top) == len(ref) else "n/a (M>72!)")
EOF
