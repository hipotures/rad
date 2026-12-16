# ISSAC CPU campaign preparation

The 19-family catalog on the preflight base `cd023e591` lacked all 12 assigned cells. The [runner](runner.py) accepts a CPU-only `fmm` binary, the upstream `mv-protocol` validator, a fresh ignored work directory and a private spool. It uses six 50-minute wave budgets for N=9 and six 70-minute budgets for N=10, in the order `ul us uw uk sk kk` in each phase. The slots include verification and publication. Seeds are `26121600 + 2*wave` for the fast screen and the next integer for the standard path. Each walk requests 16 workers. Lifting is serial and bounded separately.

Each wave builds an exact border baseline. The first screen uses a two-minute, 16-thread F2 search followed by general/support Hensel reconstruction and exact verification, within a hard 600-second budget. A rational hit must strictly beat both the exact border baseline and the current ternary rank, when present. The standard F2 walk and ternary lift use the remaining budget and run immediately after a miss or timeout. When a rational hit survives, the standard path can still improve it. Acceptance requires Rust and independent Python exact verification. N=10 uses each corresponding exact N=9 border as its parent, so rational denominators from a winning N=9 search cannot prevent conversion to F2.

The runner appends scientific checkpoints to `waves.jsonl`, writes `collab/STATUS_ISSAC_CPU.md` and stores accepted schemes in `../20261129T1003Z-structured-formats-n6/results/` (relative to this run directory). It uses clean `main`, rebases before waves, audits staged paths and pushes each accepted checkpoint. The existing [scorecard generator](../../code/build_scorecard.py) reads fixed canonical scheme directories and embeds the current wall-clock time and Git HEAD. It is not byte-deterministic across runs. Local regeneration is disabled because `update-scorecard.yml` already verifies new schemes and owns regeneration of the shared `rank-catalog.json` and `SCORECARD.md`. This avoids simultaneous writers to those tracked outputs.

## Machina Visualis

Use the host's configured `MV_SPOOL`. The configured spool on this host was `$HOME/.local/state/machina-visualis/spool`; `mv-source.service` was active and its private health endpoint returned `pass`. The runner publishes `<experiment_id>/definitions/00000001.json` followed by immutable `<experiment_id>/pending/<measurement_id>.json` files on wave entry, at ten-second intervals during running worker subprocesses, at completed checkpoints and on terminal status. The producer uses no HTTP. The source transports definitions and measurements over `/api/v1/experiments/<id>/definitions/<version>` and `/api/v1/experiments/<id>/measurements`.

The input schema and semantic validator come from [Machina Visualis protocol v1](https://github.com/hipotures/machina-visualis/tree/f0a29d4/protocol), including `schemas/definition.schema.json` and `schemas/measurement.schema.json`. Envelope fields are `protocol_version`, `experiment_id`, `measurement_id`, `definition_version`, `observed_at`, `datasets`, and optional `status` and `resources`. The CPU `progress` dataset uses the [4090 runner's v1 definition](../20261216-issac19-n9-n10-4090/evidence/preflight-20261216/control/telemetry/definition.json.gz) for `time`, `format`, `ring`, `start_rank`, `best_rank`, `rank`, `flips` and `lift_tested`, with CPU `wave` and `waves_done`. The current search ring is F2. The seed header supplies `start_rank`. Worker stderr rank events and the final walk summary supply `best_rank` in F2. `rank` is the best independently verified characteristic-zero rank retained in the wave. `flips` sums exact Rust summary counters for completed walks in the wave and stays null until the first walk finishes. While a walk is in flight, it only includes previously completed walks. `lift_tested` counts complete per-candidate output rows from the CPU lifter across both phases of the wave. The CPU producer has no CUDA launch counter.

Each document is validated before same-directory atomic publication using Linux `renameat2(RENAME_NOREPLACE)` and file and directory fsync. The short smoke uses an isolated spool and a 16-second walk followed by a bounded ternary lift. For `ul8`, it independently checks the tracked exact catalog scheme to supply a characteristic-zero reference rank.

## Readiness and required shared changes

CPU-only `cargo build --locked --release --no-default-features` fails at the preflight base because unconditional `Harvester::new` refers to GPU-gated `scheme_nnz`. The smoke binary was built after temporarily removing that attribute from the helper only, then restoring the shared file. The call site for `fmm gpu`, CUDA module and default GPU Cargo feature are independent. A coordinated patch can instead gate the GPU-only harvester and its related implementation consistently. No shared Rust changes are in this preparation.

For CPU widths of 81 and 100 the following changes still require coordination and verification:

1. In `scheme.rs`, give structured CPU formats up to 128 coordinates a wide representation. Cover `Format::parse_struct`, `Format::masks`, `Term` and signed planes, `Scheme::naive_in`, `Scheme::parse`, text round-trips, tensor verification, and fingerprints. Full-width masks must handle 128 without shifting by 128. Include the high half in hash and equality and preserve the narrow serialization and fingerprint behavior.
2. In `walk.rs`, use full-width mode-index keys and hash both halves. Check all flips, reductions and plus transitions with bits above 63. Keep time budgets, independent thread seeds and the 16-worker integration in `main.rs`.
3. In `lift.rs`, widen coordinate masks and set-bit/term loops in ternary lifting, Brent-system construction and exact reconstruction verification. Keep the existing 64-bit packed elimination words and 2-adic residue precision as separate representations. Update `structcheck.rs::border_main` and conversions used by the CPU pipeline to emit wide F2/ternary seeds. The standalone rational `verify-struct` and Python exact verifier already pass at both widths.
4. Keep a checked narrow boundary for GPU uploads, downloads and CUDA dispatch. If the shared `Term` changes, adapt narrow consumers in `gpu.rs`, `orbit.rs`, `f3lift.rs` and other typed callers, or isolate the wide CPU type. Test the GPU build and existing narrow formats without changing GPU family ownership.
5. Exercise high-bit scheme round-trips, flip invariant checks after moves, real Hensel reconstruction and exact verification with the full dimensions. Repeat the smoke on `ul9` and `ul10` with 16 threads and run the complete readiness gate. The preparatory test used `ul8` because both wide entry points currently reject all assigned formats.

## Commands

From the topic directory, using the reviewed CPU build and the Machina Visualis validator:

```bash
run=runs/20261216-issac19-n9-n10-cpu
scratch=work/issac19-n9-n10-cpu
mkdir -p "$scratch"
fmm="$scratch/build/release/fmm"
validator=../../machina-visualis/target/release/mv-protocol

python3 "$run/runner.py" preflight --fmm "$fmm" --work "$scratch/preflight-repeat"
python3 "$run/runner.py" smoke --fmm "$fmm" --validator "$validator" \
  --work "$scratch/smoke-repeat" --spool "$scratch/smoke-repeat/spool"
python3 "$run/runner.py" gate --fmm "$fmm" --work "$scratch/gate-repeat"
```

To reproduce the narrow-path inspection build at the preflight base, copy the tracked `code/fmm` crate to a fresh `$scratch/fmm-preflight`, remove only the `#[cfg(feature = "gpu")]` directly above `fn scheme_nnz` in the copy, and run:

```bash
CARGO_TARGET_DIR="$PWD/$scratch/build" cargo build --locked --release --no-default-features \
  --manifest-path "$scratch/fmm-preflight/Cargo.toml"
```

With the current engine the gate fails before live telemetry or repository publication. After verification of a coordinated engine patch, repeat smoke with `--smoke-format ul9` and `--smoke-format ul10`, using separate work and spool paths. Run the gate again. The host command below is reserved for explicit operator approval after those checks. Pass the configured spool via `MV_SPOOL`; the runner does not need the source token. The runtime limit leaves 15 minutes above the 12-hour wave budget for its startup gate and finalization.

```bash
rad-agent launch issac-n9-n10-cpu --timeout 44100 --resources cpu-only --min-cpu 0.75 -- \
  python3 "$run/runner.py" campaign --fmm "$fmm" --validator "$validator" \
  --work "$scratch/campaign-01" --spool "${MV_SPOOL:?Set the configured source spool}"
```
