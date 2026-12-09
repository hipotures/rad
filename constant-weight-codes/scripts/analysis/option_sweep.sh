#!/bin/bash
# Generic short-run option sweep. Usage: option_sweep.sh <plan-file> <out-dir>
# Plan lines: "<name>|<full cwc arguments without --out-dir/--records-dir/--run-dir>".
# Every run is capped by `timeout 150` (runs themselves use --seconds <= 120).
cd "$(dirname "$0")/../.."
PLAN=$1; O=$2; mkdir -p "$O"
while IFS='|' read -r name args; do
  [ -z "$name" ] && continue; case "$name" in \#*) continue;; esac
  echo "=== $name: $args"
  timeout 150 ./target/release/cwc $args --out-dir "$O/$name/out" --records-dir "$O/$name/rec" \
    --run-dir "$O/$name/tel" --metrics-sec 5 --report-sec 30 > "$O/$name.log" 2>&1
  echo "    rc=$? $(grep -E 'NEW RECORD' "$O/$name.log" | head -1)"
  grep -E '^\{"label"' "$O/$name.log" | tail -1 | grep -oE '"(best_size|best_valid_size|max_out_of_hull_valid|max_valid_out_of_hull|unique_states_visited|escape_accepts|snap_novel_hits|snap_escape_hits)":[0-9]+' | tr '\n' ' '; echo
done < "$PLAN"
echo "SWEEP-DONE $(basename "$PLAN")"
