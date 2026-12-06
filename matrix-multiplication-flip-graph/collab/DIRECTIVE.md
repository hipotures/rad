# Architect Directive (`ARCHITECT` WRITE-ONLY | `OPERATOR` READ-ONLY)

> **Hard rules:** Strictly **<= 55 lines**. Only `ARCHITECT` edits this file. `OPERATOR` reads it and NEVER modifies it.

## Active Control
- `directive_id`: `D008`
- `updated_utc`: `2026-12-06T09:50:00Z`
- `mode`: `dual_track` *(allowed: `dual_track` | `rank_hunt` | `pareto_focus` | `polish` | `stop`)*
- `binary`: `work/builds/cargo-v22/release/fmm` *(unchanged — NO rebuild needed; `code/gpu_cycle_lib.sh` upgraded so `run_seeded_f3` / `run_seeded_f5` default to Khoruzhii `POOL_DELTA=2 PLATEAU=20000 PLUS_DENOM=0` + inode caps `200 / 1000`)*
- `build_cmd`: `source code/env.sh && PRE=$(find work/builds/cargo-v19.1 -name libfmmgpu.a 2>/dev/null | head -n1); (cd code/fmm && env CARGO_TARGET_DIR="$PWD/../../work/builds/cargo-v22" ${PRE:+FMM_PREBUILT_GPU_LIB="$PWD/../../$PRE"} cargo build --release)`
- `cycle_budget_mins`: `30` *(target ~1800s GPU time per cycle, e.g. `6x300s`; hard range 25-35 min)*
- `escalation_threshold`: `6` *(Track 1 cycles with 0 strict rank/ring drop; on open, log top 3 walls in `STATUS.md` and KEEP RUNNING `standing_queue`)*

## Mandatory Inode Hygiene & Archiving (PERMANENT)
- **Every Cycle (AFTER `promote` / `pareto_select.py`):** run `python3 code/cycle_ops.py archive --all-old --keep-latest 2` so at most 2 completed runs remain unpacked in `work/raw/`. Verify `df -ih work/raw` stays >50% free inodes.

## Dual-Track Isolation
- **Track 1 (Rank Catalog, 4/6 cycles):** `results/`, `SCORECARD.md`, `rank-catalog.json`, `cycle_ops.py promote` are **strictly rank/ring/den-record only** (no `--allow-nnz`). On every new rank drop, run `restrict_index_xy.py` offline to test `n-1`. Always pass the current latest record rank from `results/` at launch time.
- **Track 2 (BLAS & CSE Pareto, 2/6 cycles):** Isolated strictly under `pareto/` (`pareto/schemes/`, `pareto/front.md` via `code/pareto_select.py`). Target `Z_T` and dyadic `Z[1/2]` (`d<=4`) for `n=4..6` practical cores. Never promote Track 2 into `results/` unless it also strictly beats a Track 1 rank/ring record.

## Standing Queue (`OPERATOR` cycles `Q0 -> Q5 -> Q0` continuously; NEVER waits for Architect)
Each slot is a **~30-min (`6x300s`, 1800s)** batch on `cargo-v22`. Rotate seeds every wrap (`+1000` per cycle).
*Evidence driving D008:* C155 (`f3-naive`) cracked `ww5 65->64 Z[1/2]` but stalled above record on all 5 larger `n=5..6` targets, whereas **seeded F3 (`pd=0 plateau=20000 pool-delta=2`)** immediately cracked 2/2 F2 walls on 4070 Ti (`ww6 105->104 Z[1/2]` 39/39 lifts; `ww7 161->160 Q` 3/3 lifts). D008 deploys seeded F3/F5 with Khoruzhii pooling across our top `n=6..8` walls.

- `Q0` (**Track 1 — Khoruzhii Seeded F3 on `n=8` F2 Walls (`f3`, `4075:6`, `pd=0 plateau=20000 pool-delta=2`)**):
  `6x300s`: `wt8:8:147:f3:4075:6`, `kk8:8:216:f3:4075:6`, `us8:8:196:f3:4075:6`, `uw8:8:196:f3:4075:6`, `ul8:8:170:f3:4075:6`, `ww8:8:235:f3:4075:6`.
- `Q1` (**Track 1 — Khoruzhii Seeded F3 on `n=6..7` F2 Walls (`f3`, `4075:6`)**):
  `6x300s`: `wt6:6:67:f3:4075:6`, `wt7:7:105:f3:4075:6`, `sw6:6:105:f3:4075:6`, `sw7:7:161:f3:4075:6`, `kt7:7:81:f3:4075:6`, `sk7:7:142:f3:4075:6`. *(Use latest `results/` rank if Architect Wave-4 lowers any before launch.)*
- `Q2` (**Track 2 — Core BLAS Pareto Fronts (`pareto/` ONLY; `at-r` caps `mod4=50 lifted=2000`)**):
  `6x300s` `at-r` (`3183:6`): `ug4:4:34`, `gt4:4:34`, `ug6:6:107`, `uu6:6:49`, `ul6:6:76`, `kt6:6:54`. Run `code/pareto_select.py` into `pareto/schemes/`, update `pareto/front.md`, then archive old runs.
- `Q3` (**Track 1 — `n=9..10` High-EV F2 `at-r-drop` + live quad-rescue (`3183:6`)**):
  `6x300s` `at-r-drop` (`3183:6`): `ut9:9:142`, `uu9:9:141`, `ut10:10:188`, `uu10:10:188`, `kt9:9:180`, `wt9:9:201`. *(Same method cracked `uu9 142->141 Q` in C153.)*
- `Q4` (**Track 1 — Khoruzhii Seeded F5 on `Z[1/3]`/`Q` Walls (`f5`, `4073:6`, NO bit 1) + `sw8` F3**):
  `6x300s`: `kt8:8:126:f5:4073:6`, `sk8:8:215:f5:4073:6`, `ss8:8:220:f5:4073:6`, `ss7:7:151:f5:4073:6`, `ss6:6:95:f5:4073:6`, `sw8:8:235:f3:4075:6`.
- `Q5` (**Track 2 — Secondary BLAS & Scalar Pareto Fronts (`pareto/` ONLY; inode-safe)**):
  `6x300s` `at-r` (`3183:6`): `ug6:6:106`, `gt6:6:106`, `st6:6:63`, `sw4:4:33`, `wt5:5:41`, `kk5:5:45`. Run `code/pareto_select.py` into `pareto/schemes/`, update `pareto/front.md`, then archive old runs.

## Notes for Operator
- `colab` remains banned for Operator (`0` usage).
- Do NOT edit `code/fmm/` or `collab/DIRECTIVE.md`.
- Architect is running Wave-4 seeded-F3 (`sw6/sw7/ww6/wt6/sw5/kt6/wt7`) + `ss8<235` on local 4070 Ti.
