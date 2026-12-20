# Reproduction

Run in this directory in the full RaD checkout. The driver imports the sibling ring51 Rust search and lift modules. Python uses its SLP emitter and independent gauge utilities. Use Linux, Rust edition 2024, Python 3.10+ and GNU date. The archived verification needs only Python.

```bash
python3 code/check.py evidence/20261220T1719Z-baseline
mkdir -p work/spool
export MV_SPOOL="$PWD/work/spool" RAYON_NUM_THREADS=4 CARGO_TARGET_DIR="$PWD/work/target"
cargo build --release --locked --manifest-path code/Cargo.toml
run=$(mktemp -d "$PWD/work/run.XXXXXXXX")
work/target/release/ring52 "$run/out"
python3 code/emit_tensor_lean.py fixtures/frontier.bits "$run/proofs" "$run"/out/{converted,orbit}-000[37].json
for d in "$MV_SPOOL"/ring52-*; do machina-visualis validate "$d"/definitions/*.json "$d"/pending/*.json; done
```

For live collection set MV_SPOOL to the output of machina-visualis spool before running and skip offline validation of the live spool. Use fresh output directories. Expect winners 3 and 7. Parallel search can choose different valid chains. To reproduce the binary control, set LOGIC to a checkout of gsidebottom/logic at the revision in input-manifest.json.

```bash
cut -c208-414 fixtures/frontier.bits | fold -w9 > "$run/B.legs"
cargo run --release --manifest-path "$LOGIC/Cargo.toml" --bin fbmin -- --threads 4 --tier3 "$run/B.legs"
```

For the proofs use a Lake project with Lean 4.37.1 and Mathlib 58f6e1abecd1dd1ec62c854c5c1d0aa266502bcf (v4.37.1). Set FORMAL to that project with its Mathlib cache installed.

```bash
set -e
for file in "$PWD"/runs/20261220T1719Z-baseline/results/*.lean; do
  output=$(cd "$FORMAL" && lake env lean "$file")
  echo "$output"
  grep -Fx "'$(basename "$file" .lean).correct' depends on axioms: [propext, Classical.choice, Quot.sound]" <<< "$output"
done
```
