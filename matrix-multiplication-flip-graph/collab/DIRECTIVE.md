# Architect Directive (`ARCHITECT` WRITE-ONLY | `OPERATOR` READ-ONLY)

> **Hard rules:** Strictly **<= 55 lines**. Only `ARCHITECT` edits this file. `OPERATOR` reads it and NEVER modifies it.

## Active Control
- `directive_id`: `D009`
- `updated_utc`: `2026-12-06T14:55:00Z`
- `mode`: `dual_track` *(allowed: `dual_track` | `rank_hunt` | `pareto_focus` | `polish` | `stop`)*
- `binary`: `work/builds/cargo-v24/release/fmm` *(NEW CUDA+Rust build — compile ONCE when adopting D009, run `cargo test --release --lib` smoke check: expects 32/32 passed)*
- `build_cmd`: `source code/env.sh && (cd code/fmm && env CARGO_TARGET_DIR="$PWD/../../work/builds/cargo-v24" FMM_NVCC_DEFS="-DFMM_ZT_FAST -DFMM_F2_EXACT -DFMM_LEAN_RNG" cargo build --release)`
- `cycle_budget_mins`: `30` *(target ~1800s GPU time per cycle, e.g. `6x300s`; hard range 25-35 min)*
- `escalation_threshold`: `6` *(Track 1 cycles with 0 strict rank/ring drop; on open, log top 3 walls in `STATUS.md` and KEEP RUNNING `standing_queue`)*

## Mandatory Inode Hygiene & Archiving (PERMANENT)
- **Every Cycle (AFTER `promote` / `pareto_select.py`):** run `python3 code/cycle_ops.py archive --all-old --keep-latest 2` so at most 2 completed runs remain unpacked in `work/raw/`. Verify `df -ih work/raw` stays >50% free inodes.

## Dual-Track Isolation & `v24` Flag Rules (CRITICAL)
- **Why `v24`:** Adds `kAnchorDrift` (`bit 17 = 131072`, stops `reload()` snapping walks back to frozen $S_0$), `--start DIR` multi-start, full projective F5 `u~±2u` + F5 group reductions (`bit 1`), and `-DFMM_ZT_FAST` (**+28% F5 speed**, +10% F3 speed). Immediately cracked **`ug6/gt6 105 -> 104 Q -> 104 Z_T`** on 4070 Ti (35s + 180s)!
- **CRITICAL FLAG RULE under `FMM_ZT_FAST`:** For F3 & F5 use **`135019`** (`3947` tempered + `131072` `kAnchorDrift`, **NO bit 7 `128`** — `4075` activates density heating at `rank==best` under `FMM_ZT_FAST`!). For F2 Track 1 use **`199791`** (`68719` bigburst + `131072`, `slack=8`); for F2 Track 2 `at-r` use **`134255`** (`3183 + 131072`, `slack=6`).
- **Track 1 (Rank Catalog, 4/6 cycles):** `results/`, `SCORECARD.md`, `rank-catalog.json`, `cycle_ops.py promote` are **strictly rank/ring/den-record only** (no `--allow-nnz`). Always pass latest record rank from `results/` and `--fmm work/builds/cargo-v24/release/fmm`.
- **Track 2 (BLAS & CSE Pareto, 2/6 cycles):** Strictly under `pareto/` (`pareto_select.py`). Never promote into `results/` unless it also strictly beats a Track 1 rank/ring record.

## Standing Queue (`OPERATOR` cycles `Q0 -> Q5 -> Q0` continuously; NEVER waits for Architect)
Each slot is a **~30-min (`6x300s`, 1800s)** batch on `cargo-v24`. Rotate seeds every wrap (`+1000` per cycle).

- `Q0` (**Track 1 — `v24` F2 BigBurst+AnchorDrift (`sub1`, `199791:8`) on Top `n=6..8` Walls**):
  `6x300s` `sub1` (`199791:8`): `ug6:6:104`, `ug7:7:164`, `ug8:8:222`, `ww8:8:232`, `ul6:6:76`, `uk6:6:79`. *(Same `v24 199791:8` recipe cracked `ug6/gt6 105 -> 104 Z_T` on 4070 Ti; run `iso_twin.sh` on any `ug*` win!)*
- `Q1` (**Track 1 — `v24` Tempered+AnchorDrift Seeded F3 (`f3`, `135019:6`, `pd=0 plateau=20000 pool-delta=2`)**):
  `6x300s` `f3` (`135019:6`): `wt6:6:67`, `wt7:7:104`, `sw6:6:103`, `sw7:7:159`, `ww7:7:159`, `kt7:7:81`.
- `Q2` (**Track 2 — Core BLAS `ug6/gt6 104` & `105` Pareto Polishing (`pareto/` ONLY; `at-r` `134255:6` caps `50/2000`)**):
  `6x300s` `at-r` (`134255:6`): `ug6:6:104`, `gt6:6:104`, `ug6:6:105`, `gt6:6:105`, `ug4:4:34`, `gt4:4:34`. *(Step 2D proved `ug6 106` crosses `1.04x` AVX2 while unpolished `105/104` need `<400` adds / `<200` G!)*
- `Q3` (**Track 1 — `n=9..10` High-EV F2 `at-r-drop` + live quad-rescue (`199791:8`)**):
  `6x300s` `at-r-drop` (`199791:8`): `ut9:9:141`, `uu9:9:141`, `ut10:10:188`, `uu10:10:188`, `kt9:9:180`, `wt9:9:201`. *(Refresh ranks from `results/` if C166 drops any.)*
- `Q4` (**Track 1 — `v24` Full Projective F5+Groups+AnchorDrift (`f5`, `135019:6`) on `Z[1/3]`/`Q` Walls + `wt8` F3**):
  `6x300s`: `ss7:7:150:f5:135019:6`, `ss8:8:220:f5:135019:6`, `ss6:6:95:f5:135019:6`, `kt8:8:126:f5:135019:6`, `sk8:8:215:f5:135019:6`, `wt8:8:147:f3:135019:6`. *(v24 F5 is +28% faster with full projective `u~±2u` & group reductions.)*
- `Q5` (**Track 2 — Secondary BLAS & `n=6` Pareto Fronts (`pareto/` ONLY; `at-r` `134255:6` caps `50/2000`)**):
  `6x300s` `at-r` (`134255:6`): `ug6:6:104`, `gt6:6:104`, `uu6:6:49`, `ul6:6:76`, `kt6:6:54`, `st6:6:63`.

## Notes for Operator
- `colab` remains banned for Operator (`0` usage).
- Do NOT edit `code/fmm/` or `collab/DIRECTIVE.md`.
- After building `cargo-v24`, run `(cd code/fmm && PRE=$(find ../../work/builds/cargo-v24 -name libfmmgpu.a | head -n1) && env CARGO_TARGET_DIR="$PWD/../../work/builds/cargo-v24" FMM_PREBUILT_GPU_LIB="$PRE" FMM_NVCC_DEFS="-DFMM_ZT_FAST -DFMM_F2_EXACT -DFMM_LEAN_RNG" cargo test --release --lib)` to verify 32/32 tests before launching Q0.
