#!/usr/bin/env bash
# Run from the topic directory. The Lake project and caches stay in work/.
set -euo pipefail
version=${1:-4.37.1}
case "$version" in
    4.37.1) project=work/formal437; revision=58f6e1abecd1dd1ec62c854c5c1d0aa266502bcf ;;
    4.36.0) project=work/formal; revision=fc4f59e577feb1a4956671bc04ac18aaaf8cd842 ;;
    *) echo "Expected 4.36.0 or 4.37.1" >&2; exit 2 ;;
esac
bits=fixtures/i12w219c23fg.bits
data=evidence/20261220T1624Z-tensor
run=runs/20261220T1624Z-tensor
python3 code/test_verify_ring51.py
python3 code/audit_sweep.py "$bits" "$data"
python3 code/emit_tensor_lean.py "$bits" work/server-proofs "$data"/orbit-00{04,16}.json.gz
python3 code/emit_tensor_lean.py "$bits" work/local-proof evidence/20261220T1617Z-signs/orbit-0004.json.gz
for file in "$run"/Ring51Orbit*.{py,lean}; do
    cmp "$file" "work/server-proofs/${file##*/}"
done
converted=evidence/20261220T1634Z-conversions
optimized=runs/20261220T1634Z-conversions
python3 code/audit_conversions.py "$bits" "$data" "$converted"
python3 code/emit_tensor_lean.py "$bits" work/converted-proofs "$converted"/orbit-*.json.gz
for file in "$optimized"/Ring51Converted*.{py,lean}; do
    cmp "$file" "work/converted-proofs/${file##*/}"
done
if [[ ! -e "$project/lakefile.toml" ]]; then
    mkdir -p "$project"
    echo "leanprover/lean4:v$version" > "$project/lean-toolchain"
    cat > "$project/lakefile.toml" <<TOML
name = "ring51"
version = "0.1.0"
[[require]]
name = "mathlib"
git = "https://github.com/leanprover-community/mathlib4.git"
rev = "v$version"
TOML
fi
root=$PWD
cd "$project"
[[ $(cat lean-toolchain) == "leanprover/lean4:v$version" ]]
if [[ ! -f lake-manifest.json ]]; then
    MATHLIB_NO_CACHE_ON_UPDATE=1 lake update
fi
[[ $(git -C .lake/packages/mathlib rev-parse HEAD) == "$revision" ]]
lake exe cache get Mathlib.Data.Matrix.Mul Mathlib.LinearAlgebra.Matrix.Notation \
    Mathlib.Tactic.FinCases Mathlib.Tactic.NoncommRing
lake env lean --version
for proof in "$root"/code/Ring51_i12w219c23fg.lean "$root/$run"/Ring51Orbit*.lean \
             "$root"/work/local-proof/Ring51Orbit0004.lean "$root/$optimized"/Ring51Converted*.lean; do
    echo "Checking $proof"
    output=$(lake env lean -j4 -s65536 "$proof") || { echo "$output"; exit 1; }
    echo "$output"
    [[ "$output" == *"depends on axioms: [propext, Classical.choice, Quot.sound]"* ]]
    if grep 'depends on axioms' <<<"$output" | grep -Ev 'depends on axioms: (\[propext\]|\[propext, Classical.choice, Quot.sound\])$'; then
        exit 1
    fi
done
