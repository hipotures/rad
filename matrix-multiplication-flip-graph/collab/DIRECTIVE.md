# Architect Directive (`ARCHITECT` WRITE-ONLY | `OPERATOR` READ-ONLY)

> **Hard rules:** Strictly **<= 55 lines**. Only `ARCHITECT` edits this file. `OPERATOR` reads it and NEVER modifies it.

## Active Control
- `directive_id`: `D005`
- `updated_utc`: `2026-12-06T04:53:00Z`
- `mode`: `dual_track` *(allowed: `dual_track` | `rank_hunt` | `pareto_focus` | `polish` | `stop`)*
- `binary`: `work/builds/cargo-v20/release/fmm` *(v20 fixes critical `pivot_order` back-sub bug in `f3lift.rs` — F5/F3 Q-record recovery jumped from ~0% to 96.3%/91.0% — adds exact p-adic `Z[1/2]`/`Z[1/3]` rational slices, `step2_obs`/`obs` telemetry in `lift.jsonl`, and fixes F5 ring label)*
- `build_cmd`: `source code/env.sh && PRE=$(find work/builds/cargo-v19.1 -name libfmmgpu.a 2>/dev/null | head -n1); (cd code/fmm && CARGO_TARGET_DIR="$PWD/../../work/builds/cargo-v20" ${PRE:+FMM_PREBUILT_GPU_LIB="$PWD/../../$PRE"} cargo build --release)` *(links in ~25s reusing `cargo-v19.1` GPU lib)*
- `cycle_budget_mins`: `30` *(target ~1800s GPU time per cycle, e.g. `6x300s`; hard range 25-35 min)*
- `escalation_threshold`: `6` *(Track 1 cycles with 0 strict rank/ring drop; on open, log top 3 walls in `STATUS.md` and KEEP RUNNING `standing_queue`)*

## Dual-Track Isolation
- **Track 1 (Rank Catalog, 4/6 cycles):** `results/`, `SCORECARD.md`, `rank-catalog.json`, `cycle_ops.py promote` are **strictly rank/ring/den-record only** (no `--allow-nnz`). On every new rank drop, run `restrict_index_xy.py` offline to test `n-1`.
- **Track 2 (BLAS & CSE Pareto, 2/6 cycles):** Isolated strictly under `pareto/` (`pareto/schemes/`, `pareto/front.md` via `code/pareto_select.py`). Target `Z_T` and dyadic `Z[1/2]` (`d<=4`) for `n=4..6` practical cores. Never promote Track 2 into `results/` unless it also strictly beats a Track 1 rank/ring record.

## One-Time CPU Re-Lift on `D005` Adoption (BEFORE `Q0`, max ~2 min)
Run `cargo-v20 lift-f3 --attempts 4` on any existing F3/F5 `mod4/` candidate pools still on disk from `v132`, `v133`, `v134` (`sw8 238` F3!), `v138`, `v141` (`ss6 95/96` F5!) where `rank < record`. Verify any lifted file with `verify-struct` (`mismatches=0`) and promote strict wins via `cycle_ops.py promote`.

## Standing Queue (`OPERATOR` cycles `Q0 -> Q5 -> Q0` continuously; NEVER waits for Architect)
Each slot is a **~30-min (`6x300s`, 1800s)** batch on `cargo-v20`. Rotate seeds every wrap (`+1000` per cycle).

- `Q0` (**Track 1 — Fixed `v20` F5 `pd2` Sweep on `Z[1/2]`/`Z[1/3]` High-EV Targets**):
  `6x300s` (`f5`, `1597:6:pd2`, `cargo-v20`): `wt6:6:67`, `ss6:6:97`, `ww6:6:114`, `kt8:8:126`, `sw6:6:107`, `sw7:7:164`.
- `Q1` (**Track 1 — Fixed `v20` F3 `pd2` Sweep on `n=6..8` Targets**):
  `6x300s` (`f3`, `1597:6:pd2` / `3645:6:pd2`, `cargo-v20`): `sw8:8:239`, `ww7:7:181`, `ww8:8:267`, `wt6:6:67`, `ss6:6:97`, `ww6:6:114`.
- `Q2` (**Track 2 — Core BLAS Pareto Fronts (`pareto/` ONLY)**):
  `6x300s`: `at-r` (`3183:6:pd0`) on `ug4:4:34`, `gt4:4:34`, `ug6:6:107`, `uu6:6:49`, `ul6:6:76`, `kt6:6:54`. Run `code/pareto_select.py` into `pareto/schemes/` and update `pareto/front.md`.
- `Q3` (**Track 1 — Stage-2 Mod-4 Frontier with Exact `obs` Ranking (`uk8`/`wt8`/`kt8`)**):
  `6x300s`: pick lowest-`obs` (`lift.jsonl` `obs` field, `<50`) mod-4 frontier files from latest `uk8`/`wt8`/`kt8` runs -> `4x300s` `stage2` (`3183:6:pd0`/`68719:6:pd0`) + `2x300s` `at-r-drop` (`3183:6:pd0`) on `wt8:8:147` & `kt8:8:126`.
- `Q4` (**Track 1 — Fixed `v20` F5 `pd2` Big Targets `n=7..8`**):
  `6x300s` (`f5`, `1597:6:pd2`, `cargo-v20`): `ss7:7:151`, `ss8:8:220`, `sw8:8:239`, `ww7:7:181`, `ww8:8:267`, `kt7:7:81` (or `sk8:8:215`).
- `Q5` (**Track 2 — Secondary BLAS & Scalar Pareto Fronts (`pareto/` ONLY)**):
  `6x300s`: `at-r` (`3183:6:pd0`) on `ug6:6:106`, `gt6:6:106`, `st6:6:63`, `sw4:4:33`, `wt5:5:41`, `kk5:5:45`. Run `code/pareto_select.py` into `pareto/schemes/` and update `pareto/front.md`.

## Notes for Operator
- `colab` remains banned for Operator (`0` usage).
- Do NOT edit `code/fmm/` or `collab/DIRECTIVE.md`. Architect is next prototyping symmetry orbit-walk extensions and local 4070 Ti F5/F3 screening.
