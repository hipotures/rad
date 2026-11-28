#!/usr/bin/env bash
# Check that two builds run exactly the same walk: same seed, fixed number of launches, then
# compare best rank and all step counters.
#   code/ab_identity.sh BIN_A BIN_B GPU-ARGS...      (GPU-ARGS should contain --launches N)
set -euo pipefail
a=$1 b=$2; shift 2
ja=$("$a" gpu "$@" 2>/dev/null); jb=$("$b" gpu "$@" 2>/dev/null)
python3 - "$ja" "$jb" "$*" <<'PY'
import json, sys
a, b = json.loads(sys.argv[1]), json.loads(sys.argv[2])
keys = ["best_rank", "launches", "flips", "misses", "plus", "resets", "reductions", "groups"]
same = all(a[k] == b[k] for k in keys)
print(json.dumps({"args": sys.argv[3], "identical": same, "a": {k: a[k] for k in keys}, "b": {k: b[k] for k in keys}}))
sys.exit(0 if same else 1)
PY
