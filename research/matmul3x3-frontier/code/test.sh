#!/usr/bin/env bash
set -euo pipefail
mkdir -p work
root=$(mktemp -d work/test-XXXXXXXX)
export MV_SPOOL=$PWD/$root/spool
mkdir "$MV_SPOOL"
bin=work/target/release/frontier
CARGO_TARGET_DIR="$PWD/work/target" cargo test --release --locked --manifest-path code/Cargo.toml
CARGO_TARGET_DIR="$PWD/work/target" cargo build --release --locked --manifest-path code/Cargo.toml
for mode in one-shot core; do
    if [[ $mode == one-shot ]]; then
        w1=5
        w2=32
    else
        w1=2
        w2=4
    fi
    "$bin" "$mode" 50 "$root/$mode" --walks "$w1" --threads 2
    "$bin" "$mode" 50 "$root/$mode" --walks "$w2" --threads 4
    "$bin" "$mode" 50 "$root/$mode-direct" --walks "$w2" --threads 1
    cmp "$root/$mode/checkpoint.json" "$root/$mode-direct/checkpoint.json"
    cmp "$root/$mode/dedup.bin" "$root/$mode-direct/dedup.bin"
    "$bin" verify "$mode" "$root/$mode/baseline.json"
    python3 code/check.py "$mode" "$root/$mode/baseline.json"
    if "$bin" "$mode" 51 "$root/$mode" --walks "$((w2 + 1))" 2>/dev/null; then exit 1; fi
done
"$bin" core 53 "$root/hit" --threads 2 --walks 2
python3 code/check.py core "$root/hit"/cost-*.json
PYTHONPATH=code python3 - "$root" <<'PY'
import json, sys, pathlib
import check as checker

root = pathlib.Path(sys.argv[1])
base = json.loads((root / "core/baseline.json").read_text())
# Construct a valid core certificate with a unimodular basis distinct from all seeds.
seeds = [json.loads(pathlib.Path(f"fixtures/{n}.json").read_text())["bases"] for n in ("flat", "core", "alt")]
alt = json.loads(json.dumps(base))
b0 = alt["bases"][0]
b0[0] = [b0[0][k] + b0[1][k] for k in range(9)]
assert abs(checker.det(b0)) == 1
have_old = [checker.canon(r) for r in base["bases"][0]]
have_new = [checker.canon(r) for r in b0]
new_steps = [(0, 1, -1)]
have_new.append(checker.canon([have_new[0][k] - have_new[1][k] for k in range(9)]))
for i, j, s in base["steps"][0]:
    tv = checker.canon([have_old[i][k] + s * have_old[j][k] for k in range(9)])
    ni = have_new.index(have_old[i])
    nj = have_new.index(have_old[j])
    ns = 1 if checker.canon([have_new[ni][k] + have_new[nj][k] for k in range(9)]) == tv else -1
    new_steps.append((ni, nj, ns))
    have_old.append(tv)
    have_new.append(tv)
alt["steps"][0] = new_steps
assert all(alt["bases"] != sb for sb in seeds)
alt_path = root / "core-new-basis.json"
alt_path.write_text(json.dumps(alt))
checker.check("core", str(alt_path))
# Reject a basis with |det(B)| != 1.
bad = json.loads(json.dumps(base))
bad["bases"][0][0] = [v * 2 for v in bad["bases"][0][0]]
bad_path = root / "core-bad-det.json"
bad_path.write_text(json.dumps(bad))
try:
    checker.check("core", str(bad_path))
except AssertionError:
    print("PASS rejected non-unimodular basis")
else:
    raise SystemExit("check.py accepted non-unimodular basis")
PY
"$bin" verify core "$root/core-new-basis.json"
if "$bin" verify core "$root/core-bad-det.json" 2>/dev/null; then exit 1; fi
if "$bin" verify one-shot "$root/core-new-basis.json" 2>/dev/null; then exit 1; fi
mv_bin=$(command -v machina-visualis || ls "$HOME/.local/bin/machina-visualis" "$HOME/.local/libexec/machina-visualis/mv-protocol" 2>/dev/null | head -n1 || true)
if [[ -n $mv_bin ]]; then
    for exp in "$MV_SPOOL"/*; do
        if [[ $mv_bin == *mv-protocol ]]; then
            "$mv_bin" "$exp"/definitions/*.json "$exp"/pending/*.json
        else
            "$mv_bin" validate "$exp"/definitions/*.json "$exp"/pending/*.json
        fi
    done
else
    echo "WARN machina-visualis validator not found; skipping telemetry validation" >&2
fi
touch "$root/core/STOP"
"$bin" core 50 "$root/core" --walks 40 --threads 2
cmp "$root/core/checkpoint.json" "$root/core-direct/checkpoint.json"
echo "PASS $root"
