# `cwc-dash` — Pure-Rust Live Telemetry Dashboard for CWC

Standalone Rust web application mirroring the `frontier-dash` architecture (`laravel-rust` 0.2 + `axum` 0.8 + `tokio` 1 + `sqlx` 0.9 SQLite WAL + embedded *The Mechanics* ECharts frontend).

- **100% Decoupled:** The main CWC solver crate (`../Cargo.toml`) stays **100% zero-dependency** and appends plain JSONL/JSON files under `--run-dir`. Starting, stopping, restarting, or killing `cwc-dash` never affects a running `cwc` process.
- **Rebuildable SQLite WAL Cache:** Deleting the `.db` file and restarting `cwc-dash` cleanly re-ingests every run directory from byte offset `0`.
- **Single Self-Contained Binary:** All CSS, JavaScript, and ECharts assets are embedded directly into `cwc-dash` via `laravel::embed!("assets")` and served at `./vendor/cwc-dash/...`.

## Directory Layout

```text
dashboard/
  Cargo.toml                          # Standalone Rust workspace/crate (zero deps added to ../Cargo.toml)
  build.rs                            # Tracks migrations & assets for rebuilds
  dashboard.example.toml              # Example configuration file
  database/migrations/
    20261208000000_create_read_model.sql
  assets/                             # Embedded Mechanics UI (Dark / Light / Coffee themes + ECharts)
  src/
    lib.rs, main.rs, app.rs, server.rs, settings.rs, time.rs
    routes/{mod,web,api}.rs
    http/{mod.rs, handlers/{mod,ui,api}.rs, middleware/{mod,auth}.rs}
    services/{mod,db,ingest,read_model}.rs
    charts/mod.rs
  tests/{ingest,api}.rs
```

## Build & Test

```bash
# Build release binary (from constant-weight-codes/)
cargo build --release --manifest-path dashboard/Cargo.toml

# Run unit + integration tests
cargo test --release --manifest-path dashboard/Cargo.toml
```

## Launch

```bash
# Default: auto-discovers runs under work/runs/, caches in work/dashboard/cwc_dash.db, listens on 127.0.0.1:8788
./dashboard/target/release/cwc-dash

# Custom root, DB, bind address, poll cadence, or shared LAN auth token:
./dashboard/target/release/cwc-dash \
  --runs-root work/runs \
  --db work/dashboard/cwc_dash.db \
  --bind 0.0.0.0:8788 \
  --poll-ms 2500 \
  --host-poll-sec 5 \
  --auth-token "$(openssl rand -hex 16)"

# Or via TOML config file (precedence: CLI > CWC_DASH_* env > TOML):
./dashboard/target/release/cwc-dash --config dashboard/dashboard.example.toml
```

## Streaming Telemetry from `cwc`

Pass `--run-dir auto` (creates `work/runs/<UTC>-<mode>-<label>/`) or an explicit directory to `mode-b`, `dr` / `dr-bench`, or `lift-seed`:

```bash
./target/release/cwc mode-b --n 32 --d 12 --w 13 \
  --seed-file seeds/a32_12_13_441.hex --target-m 442 \
  --seconds 300 --run-dir auto --metrics-sec 5
```

## Read-Only HTTP API

- `GET /` — Single-page Mechanics UI (`Dark` / `Light` / `Coffee`, `5m`/`15m`/`1h`/`6h`/`all`, baseline comparison, Pause/Refresh/Reset, chart zoom modal).
- `GET /vendor/cwc-dash/*` — Embedded static CSS/JS/ECharts assets.
- `GET /api/runs` — Discovered runs with effective status (`ACTIVE` / `COMPLETED` / `INTERRUPTED` / `STALE`), modes, targets, and watch config.
- `GET /api/runs/{run_id}/snapshot?window=15m&baseline=<id>` — Full KPIs, 8 ChartDelta panels across 4 groups, and diagnostics (funnel, islands, distance spectrum, milestone log).
- `GET /api/runs/{run_id}/diff?window=15m&gen=<g>&since_rev=<r>&since_host_id=<h>` — Lightweight diff returning `{unchanged: true}` when idle or `{reset: true}` after file truncation/inode change.
- `GET /api/runs/{run_id}/spectrum` — Latest atomic distance-spectrum & island snapshot.
- `GET /api/runs/{run_id}/events?limit=100` — Milestone event log (`STARTED`, `RESUMED`, `NEW_RECORD`, `NEW_BEST_E`, `HULL_ESCAPE`, `CHECKPOINT`, `COMPLETED`, `INTERRUPTED`).
- `GET /api/host?window=15m` — Independent host CPU/RAM/RSS and RTX 4090 GPU utilization/VRAM/power/temp/clock samples.
