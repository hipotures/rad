# ISSAC CPU campaign preparation

The 19-family catalog on the preflight base `cd023e591` lacked all 12 assigned cells. The [runner](runner.py) accepts a CPU-only `fmm` binary, the upstream `mv-protocol` validator, a fresh ignored work directory and a private spool. It uses six 50-minute wave budgets for N=9 and six 70-minute budgets for N=10, in the order `ul us uw uk sk kk` in each phase. The slots include verification and publication. Seeds are `26121600 + 2*wave` for the fast screen and the next integer for the standard path. Each walk requests 16 workers. Lifting is serial and bounded separately.

Each wave builds an exact border baseline. The first screen uses a two-minute, 16-thread F2 search followed by general/support Hensel reconstruction and exact verification, within a hard 600-second budget. A rational hit must strictly beat both the exact border baseline and the current ternary rank, when present. The standard F2 walk and ternary lift use the remaining budget and run immediately after a miss or timeout. When a rational hit survives, the standard path can still improve it. Acceptance requires Rust and independent Python exact verification. N=10 uses each corresponding exact N=9 border as its parent, so rational denominators from a winning N=9 search cannot prevent conversion to F2.

The runner appends scientific checkpoints to `waves.jsonl`, writes `collab/STATUS_ISSAC_CPU.md` and stores accepted schemes in `../20261129T1003Z-structured-formats-n6/results/` (relative to this run directory). It uses clean `main`, rebases before waves, audits staged paths and pushes each accepted checkpoint. The [historical scorecard generator](https://github.com/hipotures/rad/blob/3457ae09eda2b441170cf40e8d65b0b365592fab/matrix-multiplication-flip-graph/code/build_scorecard.py) read fixed canonical scheme directories and embedded the current wall-clock time and Git HEAD. Local regeneration was disabled because `update-scorecard.yml` verified new schemes and regenerated the shared `rank-catalog.json` and `SCORECARD.md`. This avoided simultaneous writers to those tracked outputs.

**Migration note.** The above describes the original run. The current runner reads seeds from a local [Machina Visualis checkout](../../catalog/README.md#live-catalog-migration). RaD no longer publishes a live feed.

## Machina Visualis

Use the host's configured `MV_SPOOL`. The configured spool on this host was `$HOME/.local/state/machina-visualis/spool`; `mv-source.service` was active and its private health endpoint returned `pass`. The runner publishes `<experiment_id>/definitions/00000001.json` followed by immutable `<experiment_id>/pending/<measurement_id>.json` files on wave entry, at ten-second intervals during running worker subprocesses, at completed checkpoints and on terminal status. The producer uses no HTTP. The source transports definitions and measurements over `/api/v1/experiments/<id>/definitions/<version>` and `/api/v1/experiments/<id>/measurements`.

The input schema and semantic validator come from [Machina Visualis protocol v1](https://github.com/hipotures/machina-visualis/tree/f0a29d4/protocol), including `schemas/definition.schema.json` and `schemas/measurement.schema.json`. Envelope fields are `protocol_version`, `experiment_id`, `measurement_id`, `definition_version`, `observed_at`, `datasets`, and optional `status` and `resources`. The CPU `progress` dataset uses the [4090 runner's v1 definition](../20261216-issac19-n9-n10-4090/evidence/preflight-20261216/control/telemetry/definition.json.gz) for `time`, `format`, `ring`, `start_rank`, `best_rank`, `rank`, `flips` and `lift_tested`, with CPU `wave` and `waves_done`. The current search ring is F2. The seed header supplies `start_rank`. Worker stderr rank events and the final walk summary supply `best_rank` in F2. `rank` is the best independently verified characteristic-zero rank retained in the wave. `flips` sums exact Rust summary counters for completed walks in the wave and stays null until the first walk finishes. While a walk is in flight, it only includes previously completed walks. `lift_tested` counts complete per-candidate output rows from the CPU lifter across both phases of the wave. The CPU producer has no CUDA launch counter.

Each document is validated before same-directory atomic publication using Linux `renameat2(RENAME_NOREPLACE)` and file and directory fsync. The smoke uses an isolated spool and a 16-second walk followed by bounded Hensel and ternary lifts. Rust and Python both verify the exact baseline and the resulting lifts.

The diagnostic dimensions distinguish `rational_screen` from `zt_fallback`. The `screen_outcome` moves from `running` to `improved` after a retained exact screen hit or `timeout_fallback` after the screen closes without one, and to `done` after the target checkpoint. `lift_ok` counts candidate assessments with at least one successful engine lift; publication still requires independent exact verification. `flips_per_s` is the latest completed Rust walk rate. `since_improve_s` uses monotonic elapsed time from a wave's start or the latest F2 or independently verified exact rank improvement. `saved` compares the current F2 best with its starting rank. `targets_done` counts completed targets and `targets_total` is fixed for the experiment. Host utilization stays in the source-managed resource fields.

## Engine readiness

Commit `0acdfc681` widens the CPU factor masks, mode index, Hensel support and seed conversion to 128 coordinates and gates the GPU harvest code in CPU-only builds. See the [shared engine notes](../20261216-issac19-n9-n10-4090/engine-u128.md). The initial 64-bit blocker is preserved in the first preflight evidence. There are no shared engine edits in this run.

## Commands

From the topic directory:

```bash
run=runs/20261216-issac19-n9-n10-cpu
scratch=work/issac19-n9-n10-cpu/u128-0acdfc681
mkdir -p "$scratch"
export CARGO_TARGET_DIR="$PWD/$scratch/build"
cargo test --locked --no-default-features --manifest-path code/fmm/Cargo.toml
cargo build --locked --release --no-default-features --manifest-path code/fmm/Cargo.toml
fmm="$CARGO_TARGET_DIR/release/fmm"
validator=../../machina-visualis/target/release/mv-protocol

for format in ul9 ul10; do
  out="$scratch/smoke-$format-repeat"
  python3 "$run/runner.py" smoke --smoke-format "$format" --fmm "$fmm" \
    --validator "$validator" --work "$out" --spool "$out/spool"
  experiment=$(find "$out/spool" -mindepth 1 -maxdepth 1 -type d)
  "$validator" "$experiment/definitions/00000001.json" "$experiment"/pending/*.json
done
python3 "$run/runner.py" gate --fmm "$fmm" --work "$scratch/gate-repeat"
```

The host command below is reserved for explicit operator approval after those checks. Pass the configured spool via `MV_SPOOL`; the runner does not need the source token. The runtime limit leaves 15 minutes above the 12-hour wave budget for its startup gate and finalization.

```bash
rad-agent launch issac-n9-n10-cpu --timeout 44100 --resources cpu-only --min-cpu 0.75 -- \
  python3 "$run/runner.py" campaign --fmm "$fmm" --validator "$validator" \
  --work "$scratch/campaign-01" --spool "${MV_SPOOL:?Set the configured source spool}"
```
