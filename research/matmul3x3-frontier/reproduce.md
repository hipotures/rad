# Foreground operation

From this topic on Linux with Cargo and Rust 1.100.1 as tested, use one of the following commands. The wrapper builds with Cargo.lock, then replaces itself with the Rust process. The sibling ring51 lift module is required. No external SAT solver or session manager is required.

```bash
bash code/run.sh one-shot 54
bash code/run.sh core 50 --seed 23 --threads 16
bash code/run.sh one-shot 55 --seconds 3600 --seed 42
```

Any integer from 50 through 55 is accepted. Defaults use available parallelism, seed 1 and unlimited time. Set distinct seeds for independent panes and divide CPU threads between them. The binary also accepts an explicit output directory, as shown by `work/target/release/frontier --help`. A directory lock prevents concurrent writers. The wrapper names the directory `work/frontier-MODE-TARGET-SEED`.

* Monitor stdout and checkpoint.json. Each cost-N.json is a strict improvement among walk candidates. baseline.json is the separate known reference. A successful process exit may also mean a budget or STOP was reached. Read met=true for a hit.
* For a clean pause, create an empty STOP file in the run directory. Move it away before restarting. Ctrl-C can lose work since the last atomic checkpoint, written at improvements, every ten seconds at batch boundaries and at normal exit. Resume with identical mode, seed, target and code. Thread count may change. The walk limit is cumulative, seconds reset per invocation. Both are checked between batches of up to 32 walks.
* The wrapper respects MV_SPOOL, then checks the Machina Visualis CLI or plain MV_SPOOL entry in the source configuration, otherwise uses work/spool. Each invocation gets a fresh experiment with cumulative counters, a progress row and a histogram at startup, about every 30 seconds and at exit. Files accumulate when the collector is offline. Monitor disk space. Telemetry counts visits, including repeats across walks.

## Bounded reproduction

```bash
export CARGO_TARGET_DIR="$PWD/work/target"
export MV_SPOOL="$PWD/work/spool"
mkdir -p "$MV_SPOOL"
cargo test --manifest-path code/Cargo.toml --release --locked
bash code/run.sh one-shot 54 --threads 4 --walks 2048
python3 code/check.py one-shot work/frontier-one-shot-54-1/cost-56.json
bash code/test.sh
```

Use a fresh work directory for the pilot. The test script requires Python 3 and the Machina Visualis validator. It compares a 5+27 walk restart against 32 uninterrupted walks, checks both baselines, a threshold hit, incompatible targets and STOP. Run `python3 code/check.py core PATH` for core results. The checker verifies determinants, signed wires and ordered-product coefficients independently.

Inputs are extracted from the gzip sources in input-manifest.json by keeping model and mapping legs to their basis arrays under bases. No large external assets are needed.
