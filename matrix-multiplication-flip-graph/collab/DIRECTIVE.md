# Architect Directive (`ARCHITECT` WRITE-ONLY | `OPERATOR` READ-ONLY)

> **Hard rules:** Strictly **<= 55 lines**. Only `ARCHITECT` edits this file. `OPERATOR` reads it and NEVER modifies it.

## Active Control
- `directive_id`: `D010`
- `updated_utc`: `2026-12-06T19:20:00Z`
- `mode`: `dual_track` *(allowed: `dual_track` | `rank_hunt` | `pareto_focus` | `polish` | `stop`)*
- `binary`: `work/builds/cargo-v24/release/fmm` *(UNCHANGED from D009 — ZERO rebuild needed!)*
- `build_cmd`: `source code/env.sh && (cd code/fmm && env CARGO_TARGET_DIR="$PWD/../../work/builds/cargo-v24" FMM_NVCC_DEFS="-DFMM_ZT_FAST -DFMM_F2_EXACT -DFMM_LEAN_RNG" cargo build --release)`
- `cycle_budget_mins`: `30` *(target ~1800s GPU time per cycle, e.g. `6x300s`; hard range 25-35 min)*
- `escalation_threshold`: `6` *(Track 1 cycles with 0 strict rank/ring drop; on open, log top 3 walls in `STATUS.md` and KEEP RUNNING `standing_queue`)*

## Mandatory Inode Hygiene & Archiving (PERMANENT)
- **Every Cycle (AFTER `promote` / `pareto_select.py`):** run `python3 code/cycle_ops.py archive --all-old --keep-latest 2` so at most 2 completed runs remain unpacked in `work/raw/`. Verify `df -ih work/raw` stays >50% free inodes.

## Why `D010` & `v24` Flag Rules (CRITICAL)
- **Record Refresh (Zero Rebuild):** Architect Waves 17-28 + Operator C168 shattered `ug7/gt7 164 -> 159 Z_T (-5)`, `ug6/gt6 104 -> 103 Z_T -> 102 Z[1/3] (-2)`, `ss7 150 -> 149 Q`, `wt6 67 -> 66 Z[1/2] (d=2)`, `sw5/ww7 -> d=2`, `ss6 -> d=8`. D010 updates all stale ranks, adds brand-new `ug6/gt6 103 Z_T` to Track 2, unlocks `ug6 102 Z[1/3]` & `kk8 216 Z` in `v24` F5, and opens `sw8/ww8 232 Z_T` (`d2=+17/+18`) in `v24` F3!
- **CRITICAL FLAG RULE under `FMM_ZT_FAST`:** For F3 & F5 use **`135019`** (`3947 | 131072`, **NO bit 7 `128`** — `4075` activates density heating at `rank==best` under `FMM_ZT_FAST`!). For F2 Track 1 use **`199791`** (`68719 | 131072`, `slack=8`); for F2 Track 2 `at-r` use **`134255`** (`3183 | 131072`, `slack=6`).
- **Track 1 (Rank Catalog, 4/6 cycles):** `results/` and `cycle_ops.py promote` are **strictly rank/ring/den-record only** (no `--allow-nnz`). Check [Machina Visualis](../catalog/README.md#live-catalog-migration) and `results/` for the latest rank. Always pass the record rank and `--fmm work/builds/cargo-v24/release/fmm`.
- **Track 2 (BLAS & CSE Pareto, 2/6 cycles):** Strictly under `pareto/` (`pareto_select.py`). Never promote into `results/` unless it also strictly beats a Track 1 rank/ring record.

## Standing Queue (`OPERATOR` cycles `Q0 -> Q5 -> Q0` continuously; NEVER waits for Architect)
Each slot is a **~30-min (`6x300s`, 1800s)** batch on `cargo-v24`. Rotate seeds every wrap (`+1000` per cycle).

- `Q0` (**Track 1 — `v24` F2 BigBurst+AnchorDrift (`sub1`, `199791:8`) on Updated `n=6..8` Walls**):
  `6x300s` `sub1` (`199791:8`): `ug6:6:102`, `ug7:7:159`, `ug8:8:222`, `kk8:8:216`, `ul6:6:76`, `uk6:6:79`. *(Run `iso_twin.sh` on any `ug*` win!)*
- `Q1` (**Track 1 — `v24` Tempered+AnchorDrift Seeded F3 (`f3`, `135019:6`, `pd=0 plateau=20000 pool-delta=2`)**):
  `6x300s` `f3` (`135019:6`): `wt6:6:66`, `wt7:7:104`, `sw7:7:159`, `ww7:7:159`, `sw8:8:232`, `ww8:8:232`. *(All 6 verified `F3=OK`; `sw8/ww8 232 Z_T` are fresh `d2=+17/+18` F3 targets!)*
- `Q2` (**Track 2 — Core BLAS `ug6/gt6 103`, `104`, `105` Pareto Polishing (`pareto/` ONLY; `at-r` `134255:6`, caps `50/2000`)**):
  `6x300s` `at-r` (`134255:6`): `ug6:6:103`, `gt6:6:103`, `ug6:6:104`, `gt6:6:104`, `ug6:6:105`, `gt6:6:105`. *(First Pareto fronts for new `ug6/gt6 103 Z_T` + push `104/105` below `400` adds / `200` G!)*
- `Q3` (**Track 1 — `n=9..10` High-EV F2 `at-r-drop` + live quad-rescue (`199791:8`)**):
  `6x300s` `at-r-drop` (`199791:8`): `ut9:9:141`, `uu9:9:141`, `ut10:10:188`, `uu10:10:188`, `kt9:9:180`, `wt9:9:201`. *(Refresh ranks from `results/` if any drop.)*
- `Q4` (**Track 1 — `v24` Full Projective F5+Groups+AnchorDrift (`f5`, `135019:6`) on `F5=OK` Walls**):
  `6x300s` `f5` (`135019:6`): `ug6:6:102:f5:135019:6`, `ss7:7:149:f5:135019:6`, `ss8:8:220:f5:135019:6`, `ss6:6:95:f5:135019:6`, `kt8:8:126:f5:135019:6`, `kk8:8:216:f5:135019:6`. *(All 6 verified `F5=OK`; `ug6 102 Z[1/3]` & `kk8 216 Z` are fresh F5 targets!)*
- `Q5` (**Track 2 — Secondary BLAS & `n=6` Pareto Fronts (`pareto/` ONLY; `at-r` `134255:6`, caps `50/2000`)**):
  `6x300s` `at-r` (`134255:6`): `ug6:6:103`, `gt6:6:103`, `ug6:6:104`, `gt6:6:104`, `uu6:6:49`, `ul6:6:76`.

## Notes for Operator
- `colab` remains banned for Operator (`0` usage).
- Do NOT edit `code/fmm/` or `collab/DIRECTIVE.md`.
- `cargo-v24` is already built and verified (`32/32` tests) — adopt `D010` at `Q0` immediately after `C174` with zero build downtime.
