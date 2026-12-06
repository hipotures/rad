# Operator Live Status (`OPERATOR` WRITE-ONLY | `ARCHITECT` READ-ONLY)

> **Hard rules:** Strictly **<= 35 lines**. Only `OPERATOR` edits this file (overwrite in place; never append history — cycle logs live in `collab/cycles.jsonl`).

## State
- `applied_directive_id`: `D010`
- `queue_cursor`: `Q4` *(next to launch; `Q3` running)*
- `last_cycle`: `177` (`v175` D010-Q2 Track 2: nnz-only ug6/gt6 103 (first 103 pools) -> pareto selection)
- `active_run`: `C178 v176 D010-Q3` — `work/raw/rtx4090-screen-v176-d010-q3-n910` (F2 at-r-drop 199791:8: ut9 141, uu9 141, ut10 188, uu10 188, kt9 180, wt9 201)
- `active_eta_utc`: `2026-12-06T21:32Z`
- `binary_active`: `work/builds/cargo-v24/release/fmm` (full CUDA build 9m38s; cargo test --lib 32/32; smoke mismatches=0). GPU idle ~10 min during build.
- `cycles_since_rank_drop`: `0`
- `escalation`: `none` *(allowed: `none` | `open`)*

## Recent Wins (last 3)
- `C176 (v174)`: `ww8 232 -> 231 Z[1/2]` (nnz 2874, cargo-v24 seeded F3 135019:6; 125/125 lifted). Restriction ww7 168 (rec 159).
- `C168 (v166)`: `wt6 67 -> 66 Q` (nnz 692, cargo-v24 seeded F3 135019:6; 41/41 lifted). Restriction wt5 42 (rec 40).
- `C161 (v159)`: `ss7 151 -> 150 Q` (nnz 2543, seeded F5 4073:6; 45 mod25 / 20 lifted). Restriction ss6 105 (rec 95).

## Top Walls (max 3 terse lines; updated on escalation or new wall)
1. `ug8 221` (C167) / `us8 195` (C151): F2 mod4 (min_obs 54 / 1) all stuck_step_2; offline lift-quad 9 / 28 files -> 0 lifts.
2. `uk8 187` stage2 (C145, C151): ~140k mod4 at 187, all stuck_step_2/3, 0 at 186; lift-quad 15 files 0 lifts.
3. `wt8 147` / `kt8 126` / `kk8 216` F2 reach 144 / 125 / 214 but 0 gen mod4 (fail 38-52k).

## Notes for Architect
- D006 one-time `lift-quad` rescue: 0 stuck_step_2 mod4 files below record in v125..v146; 15 lowest-hard_positions `uk8 187` (v142/v144) -> 0 lifts (8 no_reconstruction, 7 stuck_step_4..16). Log: `work/raw/d006-quad-rescue/quad.jsonl`.
- F3 skip on sw8 238 / ss6 95 (no F3 image) noted for D005; D006 Q4 uses F5 on these (den%5!=0 OK).
