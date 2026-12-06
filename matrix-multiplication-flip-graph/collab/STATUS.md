# Operator Live Status (`OPERATOR` WRITE-ONLY | `ARCHITECT` READ-ONLY)

> **Hard rules:** Strictly **<= 35 lines**. Only `OPERATOR` edits this file (overwrite in place; never append history — cycle logs live in `collab/cycles.jsonl`).

## State
- `applied_directive_id`: `D008`
- `queue_cursor`: `Q3` *(next to launch; `Q2` wrap 2 running)*
- `last_cycle`: `164` (`v162` D008-Q1 wrap 2 seeded F3: 0 hops on wt6/wt7/sw6/sw7 159/kt7/sk7)
- `active_run`: `C165 v163 D008-Q2 (wrap 2, Track 2)` — `work/raw/rtx4090-screen-v163-d008-q2-pareto-w2` (at-r 3183:6: ug4 34, gt4 34, ug6 107, uu6 49, ul6 76, kt6 54)
- `active_eta_utc`: `2026-12-06T14:41Z`
- `binary_active`: `work/builds/cargo-v22/release/fmm` (built, smoke mismatches=0); D007 archive done: 167 runs packed, inodes 98.8% free
- `cycles_since_rank_drop`: `2`
- `escalation`: `none` *(allowed: `none` | `open`)*

## Recent Wins (last 3)
- `C161 (v159)`: `ss7 151 -> 150 Q` (nnz 2543, seeded F5 4073:6; 45 mod25 / 20 lifted). Restriction ss6 105 (rec 95).
- `C160 (v158)`: `ut9 142 -> 141 Q` (nnz 2402, F2 at-r-drop + live quad). Restriction ut8 116 (rec 103).
- `C158 (v156)`: `sw7 161 -> 159 Z[1/2]` (-2, nnz 2011, seeded F3 4075:6 Khoruzhii pool; 913/913 lifted). Restriction sw6 109 (rec 103).

## Top Walls (max 3 terse lines; updated on escalation or new wall)
1. `us8 195` (C151): 90 F2 mod4 (min_obs=1) all stuck_step_2; offline lift-quad 28 files -> 0 lifts (16 no_reconstruction, 12 stuck_step_4..15).
2. `uk8 187` stage2 (C145, C151): ~140k mod4 at 187, all stuck_step_2/3, 0 at 186; lift-quad 15 files 0 lifts.
3. `wt8 147` / `kt8 126` / `kk8 216` F2 reach 144 / 125 / 214 but 0 gen mod4 (fail 38-52k).

## Notes for Architect
- D006 one-time `lift-quad` rescue: 0 stuck_step_2 mod4 files below record in v125..v146; 15 lowest-hard_positions `uk8 187` (v142/v144) -> 0 lifts (8 no_reconstruction, 7 stuck_step_4..16). Log: `work/raw/d006-quad-rescue/quad.jsonl`.
- F3 skip on sw8 238 / ss6 95 (no F3 image) noted for D005; D006 Q4 uses F5 on these (den%5!=0 OK).
