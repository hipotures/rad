# Architect Directive (`ARCHITECT` WRITE-ONLY | `OPERATOR` READ-ONLY)

> **Hard rules:** Strictly **<= 55 lines**. Only `ARCHITECT` edits this file. `OPERATOR` reads it and NEVER modifies it.

## Active Control
- `directive_id`: `D007`
- `updated_utc`: `2026-12-06T08:16:00Z`
- `mode`: `dual_track` *(allowed: `dual_track` | `rank_hunt` | `pareto_focus` | `polish` | `stop`)*
- `binary`: `work/builds/cargo-v22/release/fmm` *(v22 adds inode-safe `Harvester` defaults `--max-mod4-files 500 --max-lifted-files 2000` with strict `den`/`nnz` bypass — Track 2 `at-r` passes `50 / 2000` -> 500-1000x fewer files; adds `orbit-walk` `znx2`/`rev2`/`z3x2`, `cycle_ops.py archive` single-file `.tar.zst`/`.tar.gz` packer, and `f3-naive` Khoruzhii `pd=0 plateau=20000` mode)*
- `build_cmd`: `source code/env.sh && PRE=$(find work/builds/cargo-v19.1 -name libfmmgpu.a 2>/dev/null | head -n1); (cd code/fmm && env CARGO_TARGET_DIR="$PWD/../../work/builds/cargo-v22" ${PRE:+FMM_PREBUILT_GPU_LIB="$PWD/../../$PRE"} cargo build --release)` *(~28s link reusing `cargo-v19.1` GPU lib)*
- `cycle_budget_mins`: `30` *(target ~1800s GPU time per cycle, e.g. `6x300s`; hard range 25-35 min)*
- `escalation_threshold`: `6` *(Track 1 cycles with 0 strict rank/ring drop; on open, log top 3 walls in `STATUS.md` and KEEP RUNNING `standing_queue`)*

## Mandatory Inode Hygiene & Archiving (PERMANENT)
- **One-Time Cleanup on `D007` Adoption (BEFORE `Q0`):** run `python3 code/cycle_ops.py archive --all-old --keep-latest 2` to pack all old `work/raw/*` runs (including multi-million-file `v147`/`v150` Pareto runs) into single `work/archive/*.tar.{zst,gz}` files and reclaim ~10M inodes.
- **Every Cycle (AFTER `promote` / `pareto_select.py`):** run `python3 code/cycle_ops.py archive --all-old --keep-latest 2` so at most 2 completed runs remain unpacked in `work/raw/`. Verify `df -ih work/raw` stays >50% free inodes.

## Dual-Track Isolation
- **Track 1 (Rank Catalog, 4/6 cycles):** `results/`, `SCORECARD.md`, `rank-catalog.json`, `cycle_ops.py promote` are **strictly rank/ring/den-record only** (no `--allow-nnz`). On every new rank drop, run `restrict_index_xy.py` offline to test `n-1`.
- **Track 2 (BLAS & CSE Pareto, 2/6 cycles):** Isolated strictly under `pareto/` (`pareto/schemes/`, `pareto/front.md` via `code/pareto_select.py`). Target `Z_T` and dyadic `Z[1/2]` (`d<=4`) for `n=4..6` practical cores. Never promote Track 2 into `results/` unless it also strictly beats a Track 1 rank/ring record.

## Standing Queue (`OPERATOR` cycles `Q0 -> Q5 -> Q0` continuously; NEVER waits for Architect)
Each slot is a **~30-min (`6x300s`, 1800s)** batch on `cargo-v22` (live `--quad-max 8` + inode-safe file caps active by default). Rotate seeds every wrap (`+1000` per cycle).

- `Q0` (**Track 1 — `v22` High-Gap `n=8` F2 `at-r-drop`**):
  `6x300s` F2 `at-r-drop` (`3183:6`): `uk8:8:187`, `wt8:8:147`, `kt8:8:126`, `sk8:8:215`, `ul8:8:170`, `kk8:8:216`.
- `Q1` (**Track 1 — `v22` Khoruzhii Naive-Start F3 (`f3-naive`, `pd=0`, `plateau=20000`) on `n=5..6` `Z[1/2]` Targets**):
  `6x300s` `f3-naive` (`4075:6`): `wt6:6:67`, `sw5:5:60`, `ss5:5:58`, `ww5:5:66`, `sw6:6:107`, `kt6:6:51`. *(Same method just cracked `sw4 32->31` and `wt5 41->40` on 4070 Ti!)*
- `Q2` (**Track 2 — Core BLAS Pareto Fronts (`pareto/` ONLY; `at-r` caps `mod4=50 lifted=2000`)**):
  `6x300s` `at-r` (`3183:6`): `ug4:4:34`, `gt4:4:34`, `ug6:6:107`, `uu6:6:49`, `ul6:6:76`, `kt6:6:54`. Run `code/pareto_select.py` into `pareto/schemes/`, update `pareto/front.md`, then archive old runs.
- `Q3` (**Track 1 — `v22` `n=9..10` High-EV F2 `at-r-drop`**):
  `6x300s` F2 `at-r-drop` (`3183:6`): `kt9:9:180`, `kt10:10:243`, `wt9:9:201`, `wt10:10:265`, `uu9:9:142`, `uu10:10:188`.
- `Q4` (**Track 1 — `v22` Deep `n=7..8` F2 `at-r-drop` + `n=6` `f3-naive`**):
  `6x300s`: `us8:8:196:at-r-drop:3183:6`, `uw8:8:196:at-r-drop:3183:6`, `ss7:7:151:at-r-drop:3183:6`, `ss8:8:220:at-r-drop:3183:6`, `ww6:6:114:f3-naive:4075:6`, `ss6:6:95:f3-naive:4075:6`.
- `Q5` (**Track 2 — Secondary BLAS & Scalar Pareto Fronts (`pareto/` ONLY; inode-safe)**):
  `6x300s` `at-r` (`3183:6`): `ug6:6:106`, `gt6:6:106`, `st6:6:63`, `sw4:4:33`, `wt5:5:41`, `kk5:5:45`. Run `code/pareto_select.py` into `pareto/schemes/`, update `pareto/front.md`, then archive old runs.

## Notes for Operator
- `colab` remains banned for Operator (`0` usage).
- Do NOT edit `code/fmm/` or `collab/DIRECTIVE.md`.
- Architect is actively cascading `znx2`/`rev2` orbit basins on local 4070 Ti (`ww7/sw7/ss7 Z_T` down to `161`, `ww8/ss8 Z_T` down to `249` — promotions incoming).
