# Foreground operation

From this topic on Linux with Cargo and Rust as tested, use one of the following commands. The wrapper builds with Cargo.lock, then replaces itself with the Rust process. The sibling ring51 lift module is required. No external SAT solver or session manager is required.

```bash
bash code/run.sh one-shot 54 --threads 10
bash code/run.sh core 50 --seed 23 --threads 6
bash code/run.sh one-shot 54 --seconds 3600 --seed 42
```

Any integer from 50 through 55 is accepted. Defaults use available parallelism, seed 1 and unlimited time. Set distinct seeds for independent panes and divide CPU threads between them. The binary also accepts an explicit output directory, as shown by `work/target/release/frontier --help`. A directory lock prevents concurrent writers. The wrapper names the directory `work/frontier-MODE-TARGET-SEED`.

* Monitor stdout, `checkpoint.json` (version 3), and `dedup.bin`. Each `cost-N.json` is a strict improvement among walk candidates. `baseline.json` is the separate known reference. A successful process exit may also mean a budget, `STOP`, or `exhausted=true` was reached. Read `met=true` for a hit.
* Optional flags: `--max-stale-gens N` (default `4` consecutive 32-walk generations with `0` new `global_unique` schemes when `dedup_len < dedup_cap`) and `--start-stage 0..3` (`0=f2_flips`, `1=f2_plus_reduce`, `2=extra_f2_seeds`, `3=z_nonbinary`).
* For a clean pause, create an empty `STOP` file in the run directory. Move it away before restarting. Ctrl-C can lose work since the last atomic checkpoint, written at improvements, every ten seconds at batch boundaries and at normal exit. Resume with identical mode, seed, target, checkpoint version and code. Thread count may change. The walk limit is cumulative; seconds reset per invocation. Both are checked between generations of up to 32 walks.
* The wrapper respects `MV_SPOOL`, then checks the Machina Visualis CLI or plain `MV_SPOOL` entry in the source configuration, otherwise uses `work/spool`. Each invocation gets a fresh experiment with cumulative counters (`global_unique`, `global_duplicates`, `new_unique_last_gen`, `stale_gens`, `core_stage`, `stage_transitions`, `plus_attempts`, `plus_reduced`, `plus_escaped`, `z_nonbin_evals`, `best_metric`, `best_f2_d`, `best_z_d`, `best_floor`, `lifted_ok`, `lifted_fail`, `lifted_models`, `shear_proposed`, `shear_accepted`, `elites`), a progress row and a histogram at startup, about every 30 seconds and at exit. Files accumulate when the collector is offline. Monitor disk space.

## Bounded reproduction

```bash
export CARGO_TARGET_DIR="$PWD/work/target"
export MV_SPOOL="$PWD/work/spool"
mkdir -p "$MV_SPOOL"
cargo test --manifest-path code/Cargo.toml --release --locked
bash code/test.sh
python3 code/check.py core work/pilot-v2-core-50/baseline.json
python3 code/check.py one-shot work/pilot-v2-one-shot-54/baseline.json
```

`code/test.sh` runs Rust unit tests, checks deterministic checkpoint and `dedup.bin` restart equality (`one-shot`: 5+27 vs 32; `core`: 2+2 vs 4), verifies both baselines, verifies a `core` threshold hit (`target = 53`), verifies acceptance of a valid `core` certificate with a new unimodular basis distinct from all seeds, verifies rejection of a non-unimodular basis (`|det(B)| != 1`) and non-identity `one-shot` basis, checks `STOP`, and validates Machina Visualis telemetry JSON files when a validator is available.

Inputs are extracted from the gzip sources in [input-manifest.json](input-manifest.json). No large external assets are needed.
