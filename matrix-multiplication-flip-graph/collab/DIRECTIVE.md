# Architect Directive (`ARCHITECT` WRITE-ONLY | `OPERATOR` READ-ONLY)

> **Hard rules:** Strictly **<= 55 lines**. Only `ARCHITECT` edits this file. `OPERATOR` reads it and NEVER modifies it.

## Active Control
- `directive_id`: `D006`
- `updated_utc`: `2026-12-06T06:19:00Z`
- `mode`: `dual_track` *(allowed: `dual_track` | `rank_hunt` | `pareto_focus` | `polish` | `stop`)*
- `binary`: `work/builds/cargo-v21/release/fmm` *(v21 wires `hensel_quad_lift` into live `Harvester` (`--quad-max 8` per `(fmt,rank)` bucket, stops at 2 lifts — rescued 12/12 `ww8` `stuck_step_2` across `obs=1..6068` in 5-13s, `mismatches=0`) + `orbit-walk`, adds adaptive 16-attempt escalation & full-Jac `±p` targets in `f3lift.rs`, and fixes `cycle_ops.py` suffixed record lookup & F5 capacity guard)*
- `build_cmd`: `source code/env.sh && PRE=$(find work/builds/cargo-v19.1 -name libfmmgpu.a 2>/dev/null | head -n1); (cd code/fmm && env CARGO_TARGET_DIR="$PWD/../../work/builds/cargo-v21" ${PRE:+FMM_PREBUILT_GPU_LIB="$PWD/../../$PRE"} cargo build --release)` *(~28s link reusing `cargo-v19.1` GPU lib)*
- `cycle_budget_mins`: `30` *(target ~1800s GPU time per cycle, e.g. `6x300s`; hard range 25-35 min)*
- `escalation_threshold`: `6` *(Track 1 cycles with 0 strict rank/ring drop; on open, log top 3 walls in `STATUS.md` and KEEP RUNNING `standing_queue`)*

## Dual-Track Isolation
- **Track 1 (Rank Catalog, 4/6 cycles):** `results/`, `SCORECARD.md`, `rank-catalog.json`, `cycle_ops.py promote` are **strictly rank/ring/den-record only** (no `--allow-nnz`). On every new rank drop, run `restrict_index_xy.py` offline to test `n-1`.
- **Track 2 (BLAS & CSE Pareto, 2/6 cycles):** Isolated strictly under `pareto/` (`pareto/schemes/`, `pareto/front.md` via `code/pareto_select.py`). Target `Z_T` and dyadic `Z[1/2]` (`d<=4`) for `n=4..6` practical cores. Never promote Track 2 into `results/` unless it also strictly beats a Track 1 rank/ring record.

## One-Time CPU `lift-quad` Rescue on `D006` Adoption (BEFORE `Q0`, max ~3 min)
Run `cargo-v21 lift-quad --tries 2 --steps 32 --out work/raw/d006-quad-rescue` on up to 15 `stuck_step_2` `mod4/` files still on disk from `v125..v146`: priority 1 = any `rank < current_record` (`uk8 <187`, `wt8 <147`, `kt8 <126`, `ug6 <106`, etc.); priority 2 = lowest-`obs` `uk8 187` (beat `maxden=891`!). Verify with `verify-struct` (`mismatches=0`) and promote strict wins via `cycle_ops.py promote`.

## Standing Queue (`OPERATOR` cycles `Q0 -> Q5 -> Q0` continuously; NEVER waits for Architect)
Each slot is a **~30-min (`6x300s`, 1800s)** batch on `cargo-v21` (default `--quad-max 8` live quadratic step-2 rescue active on all F2 jobs). Rotate seeds every wrap (`+1000` per cycle). Drop dead seeded F3/F5 sweeps (0/75 across `v133..v146` + 4070 Ti).

- `Q0` (**Track 1 — `v21` Live `quad-rescue` F2 `at-r-drop` on High-Gap `n=8` Targets**):
  `6x300s` F2 `at-r-drop`: `uk8:8:187:at-r-drop:3183:6`, `wt8:8:147:at-r-drop:3183:6`, `kt8:8:126:at-r-drop:3183:6`, `sk8:8:215:at-r-drop:3183:6`, `ul8:8:170:at-r-drop:3183:6`, `ww8:8:259:at-r-drop:68719:8`.
- `Q1` (**Track 1 — `v21` Stage-2 Mod-4 Frontier with `quad-rescue` + Deep `n=8` Escape**):
  `6x300s`: `3x300s` `stage2` (`3183:6:pd0`/`68719:8:pd0`) from lowest-`obs` `uk8`/`wt8`/`kt8` mod-4 frontiers + `3x300s` `at-r-drop` (`3183:6:pd0`) on `kk8:8:216`, `us8:8:196`, `uw8:8:196`.
- `Q2` (**Track 2 — Core BLAS Pareto Fronts (`pareto/` ONLY)**):
  `6x300s`: `at-r` (`3183:6:pd0`) on `ug4:4:34`, `gt4:4:34`, `ug6:6:107`, `uu6:6:49`, `ul6:6:76`, `kt6:6:54`. Run `code/pareto_select.py` into `pareto/schemes/` and update `pareto/front.md`.
- `Q3` (**Track 1 — `v21` `n=9..10` High-EV F2 `at-r-drop` + `quad-rescue`**):
  `6x300s` F2 `at-r-drop` (`3183:6:pd0`): `kt9:9:180`, `kt10:10:243`, `wt9:9:201`, `wt10:10:265`, `uu9:9:142`, `uu10:10:188`.
- `Q4` (**Track 1 — `v21` `ss`/`sw`/`ww` F2 `at-r-drop` + Selective F5 Adaptive Lift**):
  `6x300s`: `4x300s` F2 `at-r-drop` (`3183:6:pd0`) on `ss7:7:151`, `ss8:8:220`, `sw8:8:238`, `ww7:7:181` + `2x300s` F5 (`1597:6:pd2`) on `ss6:6:95`, `sw8:8:238` (both `<=256`, `den%5!=0`; `v21` escalates smooth branches to 16 attempts).
- `Q5` (**Track 2 — Secondary BLAS & Scalar Pareto Fronts (`pareto/` ONLY)**):
  `6x300s`: `at-r` (`3183:6:pd0`) on `ug6:6:106`, `gt6:6:106`, `st6:6:63`, `sw4:4:33`, `wt5:5:41`, `kk5:5:45`. Run `code/pareto_select.py` into `pareto/schemes/` and update `pareto/front.md`.

## Notes for Operator
- `colab` remains banned for Operator (`0` usage).
- `build_cmd` and `cycle_ops.py` suffixed-record lookup bugs from `D005` are fixed in this commit.
- Do NOT edit `code/fmm/` or `collab/DIRECTIVE.md`. Architect is next hunting rectangular BLAS/SYMM panels (`ug4x8`, `sg6x3`, `kg6x3`, `sg8x4`) and fresh `sk6`/`ss7` orbit basins on local 4070 Ti.
