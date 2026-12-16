# Reproduce the 41-orbit sweep

Run from the matrix multiplication topic root. The archived [representatives](evidence/20261216-all41/representatives.jsonl.gz) are the exact f64 inputs. Their SHA-256 is `b33c4004290c759e577e916f93e36792c5bdc2f5b6b79fa0f6560f07d97a891e`. The inputs include each historical Wave 08 ID and the selected local cache line or committed control path.

```bash
run=runs/20261216-octonion-m76-all41-polish
scratch=work/oct-4090/m76-all41
mkdir -p "$scratch"
gzip -dc "$run/evidence/20261216-all41/representatives.jsonl.gz" > "$scratch/representatives.jsonl"
sha256sum "$scratch/representatives.jsonl"
CARGO_TARGET_DIR="$scratch/target-cpu" cargo build --release --no-default-features \
  --manifest-path code/oct_r23_spin8/Cargo.toml
"$scratch/target-cpu/release/oct_r23_spin8" m76-sweep-all41 2> "$scratch/reproduction.log"
"$scratch/target-cpu/release/oct_r23_spin8" m76-verify-witness "$scratch"/certificates/*.txt
```

The sweep overwrites the run's summary and scratch witness files. The numerical results, match counts, and exclusions should reproduce on the same architecture and toolchain. Timing fields vary. The witness loader recomputes the exact original contraction and refined root bound from stored integers. The three lowest historical `min_tn` witnesses are also retained in [results](results/).

To recover candidate inputs without the archive, use the historical GPU search. This requires CUDA 13.4.3 and a compatible RTX 4090, or the local Wave 08 hit cache and a build with the GPU feature. The two committed controls are always loaded directly. The replay targets the two V4 groups using Wave 08 seeds `450000 + 1000000 * group_index + 10000 * chunk`, with 16 chunks per group, 4,096 starts per chunk, a 320-step first stage, a 384-candidate shortlist, and a 700-step second stage. Cross-host candidate coordinates can vary.

```bash
source code/env.sh
CARGO_TARGET_DIR="$scratch/target" cargo build --release \
  --manifest-path code/oct_r23_spin8/Cargo.toml
"$scratch/target/release/oct_r23_spin8" m76-harvest-all41 replay
```

The local-cache recovery and CPU-only data path ran in this campaign. The fallback GPU replay was unnecessary. The [run protocol](protocol.json) records the source identities and numerical settings.
