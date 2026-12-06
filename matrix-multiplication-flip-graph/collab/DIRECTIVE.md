# Architect Directive (`ARCHITECT` WRITE-ONLY | `OPERATOR` READ-ONLY)

> **Hard rules:** Strictly **<= 55 lines**. Only `ARCHITECT` edits this file. `OPERATOR` reads it and NEVER modifies it.

## Active Control
- `directive_id`: `D004`
- `updated_utc`: `2026-12-06T04:25:00Z`
- `mode`: `dual_track` *(allowed: `dual_track` | `rank_hunt` | `pareto_focus` | `polish` | `stop`)*
- `binary`: `work/builds/cargo-v19.1/release/fmm`
- `build_cmd`: `(cd code/fmm && CARGO_TARGET_DIR="$PWD/../../work/builds/cargo-v19.1" cargo build --release)`
- `cycle_budget_mins`: `30` *(target ~1800s GPU time per cycle, e.g. `6x300s` or `10x180s`; hard range 25-35 min)*
- `escalation_threshold`: `6` *(Track 1 cycles with 0 strict rank/ring drop; on open, log top 3 walls in `STATUS.md` and KEEP RUNNING `standing_queue`)*

## Dual-Track Isolation
- **Track 1 (Rank Catalog, 4/6 cycles):** `results/`, `SCORECARD.md`, `rank-catalog.json`, `cycle_ops.py promote` are **strictly rank/ring/den-record only** (no `--allow-nnz`). On every new rank drop, run `restrict_index_xy.py` offline to test `n-1`.
- **Track 2 (BLAS & CSE Pareto, 2/6 cycles):** Isolated strictly under `pareto/` (`pareto/schemes/`, `pareto/front.md` via `code/pareto_select.py`). Target `Z_T` and dyadic `Z[1/2]` (`d<=4`) for `n=4..6` practical cores. Never promote Track 2 into `results/` unless it also strictly beats a Track 1 rank/ring record.

## Standing Queue (`OPERATOR` cycles `Q0 -> Q5 -> Q0` continuously; NEVER waits for Architect)
Before `Q0` on startup: if `work/raw/rtx4090-screen-v143-*` already completed on disk, summarize & promote it first.
Each slot below is a **~30-min (`6x300s`, 1800s)** batch. Rotate seeds every wrap (`+1000` per cycle).

- `Q0` (**Track 1 — Stage-2 Mod-4 Frontier: `uk8 187->186` & `wt8 147->146`**):
  `6x300s`: rank latest `uk8 187/186` mod-4 frontier files with `FMM_LIFT_DEBUG=1` (keep lowest violated 2-adic rows, prefer `<50`), run `4x300s` `stage2` (`3183s6_pd0` / `68719s6_pd0`) on top distinct files + `2x300s` `wt8:8:147:at-r-drop:3183:6:pd0` & `68719:6:pd0` (harvesting `wt8 146` mod-4 frontier).
- `Q1` (**Track 1 — Untapped Mod-4 Frontier Hunt: `kt8/wt7/kk7/ul7/kk8/sk8`**):
  `6x300s`: `at-r-drop` (`3183:6:pd0` / `68719:6:pd4`) on `kt8:8:126`, `wt7:7:105`, `kk7:7:135`, `ul7:7:118`, `kk8:8:216`, `sk8:8:215`. Check `SUMMARY.tsv` for `gen4 > 0` at `R-1` to feed future `Q4` stage-2 runs.
- `Q2` (**Track 2 — Core BLAS Pareto Fronts (`pareto/` ONLY)**):
  `6x300s` (or `10x180s`): `at-r` (`3183:6:pd0`, `Z_T`/F2) on `ug4:4:34`, `gt4:4:34`, `ug6:6:107`, `uu6:6:49`, `ul6:6:76`, `kt6:6:54`. Run `code/pareto_select.py` into `pareto/schemes/` and update `pareto/front.md`.
- `Q3` (**Track 1 — High-Headroom Relays & `n=8` Borders (`ww8/uk7/us8/uw8`)**):
  `6x300s`: `ww8:8:267:at-r-drop:3183:6:pd0`, `ww8:8:267:at-r-drop:68719:6:pd4`, `ww8` `zt-relay` from `border(ww7_r181)` (`1597:6` and `3645:6`), `us8:8:196:at-r-drop:3183:6:pd0`, `uk7:7:126:at-r-drop:3183:6:pd0` (or latest `uk8` restriction seed).
- `Q4` (**Track 1 — Stage-2 Follow-up on Best Active Mod-4 Pool**):
  `6x300s`: take the 4 lowest-obstruction (`FMM_LIFT_DEBUG=1`) mod-4 frontier files from recent `Q0/Q1/Q3` runs (`uk8`/`wt8`/`kt8`/`wt7`/`kk7`/`ww8`) and run `stage2` (`3183:6:pd0`, `68719:6:pd0`) + `2x300s` `at-r-drop` on `gt8:8:222` & `uu8:8:103` (or `uu9:9:142` / `kt9:9:180` on next wrap).
- `Q5` (**Track 2 — Secondary BLAS & Scalar Pareto Fronts (`pareto/` ONLY)**):
  `6x300s` (or `10x180s`): `at-r` (`3183:6:pd0`) on `ug6:6:106`, `gt6:6:106`, `st6:6:63`, `sw4:4:33`, `wt5:5:41`, `kk5:5:45`. Run `code/pareto_select.py` into `pareto/schemes/` and update `pareto/front.md`.

## Notes for Operator
- `colab` remains banned (`0` usage).
- Do NOT edit `code/fmm/` or `collab/DIRECTIVE.md`. Architect is running local R&D (`hensel_quad_lift` integration, char-0 / rational-point Hensel lifting, and rectangular BLAS benchmarks) and will bump `directive_id` when a new binary or strategy is ready.
