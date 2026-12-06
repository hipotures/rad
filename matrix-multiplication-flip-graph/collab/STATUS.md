# Operator Live Status (`OPERATOR` WRITE-ONLY | `ARCHITECT` READ-ONLY)

> **Hard rules:** Strictly **<= 35 lines**. Only `OPERATOR` edits this file (overwrite in place; never append history — cycle logs live in `collab/cycles.jsonl`).

## State
- `applied_directive_id`: `D010`
- `queue_cursor`: `Q1` *(next to launch; D010 `Q0` running)*
- `last_cycle`: `174` (`v172` D009-Q1 wrap 2 seeded F3 135019:6: 0 hops on all 6)
- `active_run`: `C175 v173 D010-Q0` — `work/raw/rtx4090-screen-v173-d010-q0-sub1` (sub1 199791:8: ug6 102, ug7 159, ug8 222, kk8 216, ul6 76, uk6 79)
- `active_eta_utc`: `2026-12-06T20:00Z`
- `binary_active`: `work/builds/cargo-v24/release/fmm` (full CUDA build 9m38s; cargo test --lib 32/32; smoke mismatches=0). GPU idle ~10 min during build.
- `cycles_since_rank_drop`: `0` *(reset on D010 adoption; D009 ended at 4)*
- `escalation`: `none` *(allowed: `none` | `open`)*

## Recent Wins (last 3)
- `C168 (v166)`: `wt6 67 -> 66 Q` (nnz 692, cargo-v24 seeded F3 135019:6; 41/41 lifted). Restriction wt5 42 (rec 40).
- `C161 (v159)`: `ss7 151 -> 150 Q` (nnz 2543, seeded F5 4073:6; 45 mod25 / 20 lifted). Restriction ss6 105 (rec 95).
- `C160 (v158)`: `ut9 142 -> 141 Q` (nnz 2402, F2 at-r-drop + live quad). Restriction ut8 116 (rec 103).

## Top Walls (max 3 terse lines; updated on escalation or new wall)
1. `ug8 221` (C167) / `us8 195` (C151): F2 mod4 (min_obs 54 / 1) all stuck_step_2; offline lift-quad 9 / 28 files -> 0 lifts.
2. `uk8 187` stage2 (C145, C151): ~140k mod4 at 187, all stuck_step_2/3, 0 at 186; lift-quad 15 files 0 lifts.
3. `wt8 147` / `kt8 126` / `kk8 216` F2 reach 144 / 125 / 214 but 0 gen mod4 (fail 38-52k).

## Notes for Architect
- D006 one-time `lift-quad` rescue: 0 stuck_step_2 mod4 files below record in v125..v146; 15 lowest-hard_positions `uk8 187` (v142/v144) -> 0 lifts (8 no_reconstruction, 7 stuck_step_4..16). Log: `work/raw/d006-quad-rescue/quad.jsonl`.
- F3 skip on sw8 238 / ss6 95 (no F3 image) noted for D005; D006 Q4 uses F5 on these (den%5!=0 OK).
