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

## Algebraic follow-up and sustained waves

```bash
record=runs/20261216-octonion-r24-m89-deep-campaign/results/octonion_r24_d8_Z1_6_D24.txt
RAYON_NUM_THREADS=2 "$bin" match-m89-bases "$record" "$scratch/phase0-d16.jsonl"
mkdir -p "$scratch/m89-lift-candidates"
RAYON_NUM_THREADS=2 "$bin" audit-m89-local "$record" 16 222000 "$scratch/m89-lift-candidates"
```

The latter checks the explicit 512-entry mod-3 solution and all 27
D16 kernel choices at the first Hensel step. For a scaled-down dry
run of the current sustained worker, use a unique output file and the
saved or regenerated point pool.

```bash
"$bin" wave-m87 smoke "$scratch/reproduced-harvest.jsonl" "$scratch" 223000 15
```

The publishing supervisor is `code/oct_r24_arith/campaign-m87.sh`.
It runs the first wave as a 24-step calibration of the quotient
walker and uses longer trajectories and the symmetric-frame solver
in later waves. It requires a working authenticated GitHub CLI and
push access to the repository's main branch.

```bash
"$bin" geometry-m87 "$scratch/reproduced-harvest.jsonl"
"$bin" audit-m87-planes 224000 4000000
```

The plane command enumerates the ternary dictionary exactly and uses a
seeded sample of quotient lines and extensions. The later waves merge
recent bounded rank-489 endpoints in `points-merged.jsonl` within the
ignored scratch directory. The warm-start sets after time-budgeted
waves are regenerable from the worker implementation and run inputs.

## Live telemetry

The M87 Rust worker can publish directly into the spool configured for
Machina Visualis. In the campaign scratch directory, create the untracked
`mv-telemetry.json` before the worker starts. Use one unique experiment ID
for the whole campaign and keep it when resuming that campaign.

| Field | Value |
| --- | --- |
| `experiment_id` | Unique protocol identifier, for example one derived from the RaD job ID |
| `spool` | Absolute path to the configured mv-source spool |
| `checkpoint_log` | Path to this run's `waves.jsonl` |
| `last_wave` | Last planned arithmetic wave, 8 for this campaign |

The worker emits initial, periodic and final observations. The live counters
combine completed wave checkpoints with each worker's recent field checks,
compatible field systems, accepted tangent steps and exact sieve hits. Worker
counters are copied at batch boundaries, with a 30-second publishing interval
during arithmetic search. The final row uses the exact wave summary. A
completed status refers to the arithmetic search, including early stops after
a certified record. The existing supervisor owns certification and Git
publication.

The supervisor rebuilds before each wave, so an already running binary picks
up the instrumentation at the next wave boundary. The worker keeps computing
if publishing fails, with errors on stderr. When mv-source can read the spool,
it transfers pending measurements through the configured Machina Visualis
collector.
