# Reproduction

Run from the matrix multiplication topic root. The release build uses an RTX 4090, CUDA 13.4.3, `sm_89`, and the repository's Rust toolchain. The `oct-final` entry points use a single CUDA feeder process and a separate 14-thread Rust process with Linux nice level 10. Run only one GPU entry point at a time.

```bash
source code/env.sh
scratch=work/oct-4090/oct-final
mkdir -p "$scratch"
CARGO_TARGET_DIR="$scratch/target" cargo build --release \
  --manifest-path code/oct_r23_spin8/Cargo.toml
bin="$scratch/target/release/oct_r23_spin8"
"$bin" oct-final calibrate
"$bin" oct-final autopsy
"$bin" oct-final wave 0 120
"$bin" oct-final curve-rel
```

Wave 0 is the utilization smoke test. For a numbered campaign wave, use `"$bin" oct-final wave WAVE 3600`. Run each wave once per scratch namespace. The launcher appends a row to the durable wave ledger only when its duration and utilization gates pass. Keep the eight-wave checkpoints on their original Git history. Bulk CPU traces, per-GPU-batch logs, exact-hit queue entries, and all intermediate vectors live in the ignored scratch directory.

The M77 source points are in [m77_census_seeds.jsonl](results/m77_census_seeds.jsonl). The M82 source is the [historical S3 witness](../20261202T0830Z-octonion-r24-real-cert/results/oct_r24_s3_krawczyk.cert.txt). The [Zorn input](results/zorn_rank21_input.json) is Pullagurla's rank-21 example, with its [MIT license](zorn-input-license.txt). The split conversion and all 512 integer identities are verified before the numerical run. The ordinary and each Laurent calibration independently recompute the full residuals in Rust.

The publication launcher can supervise the numbered waves and push each completed checkpoint. Pass the first and last wave numbers and the release executable.

```bash
bash code/oct_r23_spin8/final-waves.sh 1 8 "$bin"
```

To reuse the measured Phase 0 warm states before starting numbered waves, decompress `evidence/20261216-phase0/autopsy-centers.jsonl.gz` into `$scratch/autopsy-centers.jsonl`. A numbered wave takes approximately an hour, with a final batch allowed to finish within the 90-minute launcher budget.

Run `"$bin" oct-final self-check` to verify the integer Laurent convolution for degrees 1–3, the complex rank-21 tensor conversion, and the cubic contraction verifier's full-equation coverage check. It requires no GPU execution.
