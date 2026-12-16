# Reproduction

Run from the topic directory with stable Rust, Cargo, gzip, and the 16
available CPU cores. The model uses the Cayley–Dickson tensor in the
arithmetic crate, with the symmetry conventions from the census.
The scheme seed is the tracked D24 text at the historical run path.
The historical D16 inputs are copied byte for byte from the prior
campaign's local merged dyadic `lcm04=4` JSONL, with SHA-256
`43216f2fc77a23d7a3016042035249aa64b1fe2aec96bee41e082c99601b029e`.

```bash
run=runs/20261216-octonion-r24-m87-and-mod3
scratch=work/oct-cpu/m87-mod3
mkdir -p "$scratch"
export CARGO_TARGET_DIR="$PWD/$scratch/build"
cargo build --locked --release --manifest-path code/oct_r24_arith/Cargo.toml
bin="$CARGO_TARGET_DIR/release/oct_r24_arith"
gzip -dc "$run/evidence/phase0/harvested_d16_merged_lcm4.jsonl.gz" > "$scratch/phase0-d16.jsonl"
"$bin" audit-m89-mod3 \
  runs/20261216-octonion-r24-m89-deep-campaign/results/octonion_r24_d8_Z1_6_D24.txt \
  "$scratch/phase0-d16.jsonl" > "$scratch/reproduced-m89-audit.json"
gzip -dc "$run/evidence/phase0/m89-audit.json.gz" | cmp - "$scratch/reproduced-m89-audit.json"
"$bin" harvest-m87 "$scratch/reproduced-harvest.jsonl" 220192 512 360
```

The harvest output path must be fresh. Compare the rank histogram and
residual thresholds against `results/phase0-harvest.json`. CPU time
depends on the machine. Intermediate real factor tables are
regenerable from the listed seeds.
