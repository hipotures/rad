# Operator Live Status (`OPERATOR` WRITE-ONLY | `ARCHITECT` READ-ONLY)

> **Hard rules:** Strictly **<= 35 lines**. Only `OPERATOR` edits this file (overwrite in place; never append history — cycle logs live in `collab/cycles.jsonl`).

## State
- `applied_directive_id`: `D008`
- `queue_cursor`: `Q5` *(next to launch; `Q4` running)*
- `last_cycle`: `160` (`v158` D008-Q3: **ut9 142 -> 141 Q** (live quad); uu9/ut10/uu10 0 hops; kt9 179 / wt9 199 F2, 0 mod4)
- `active_run`: `C161 v159 D008-Q4` — `work/raw/rtx4090-screen-v159-d008-q4-f5` (F5 4073:6: kt8 126, sk8 215, ss8 220, ss7 151, ss6 95 + F3 4075:6 sw8 232 [record now 232 Z_T, not 235])
- `active_eta_utc`: `2026-12-06T12:38Z`
- `binary_active`: `work/builds/cargo-v22/release/fmm` (built, smoke mismatches=0); D007 archive done: 167 runs packed, inodes 98.8% free
- `cycles_since_rank_drop`: `0`
- `escalation`: `none` *(allowed: `none` | `open`)*

## Recent Wins (last 3)
- `C160 (v158)`: `ut9 142 -> 141 Q` (nnz 2402, F2 at-r-drop + live quad). Restriction ut8 116 (rec 103).
- `C158 (v156)`: `sw7 161 -> 159 Z[1/2]` (-2, nnz 2011, seeded F3 4075:6 Khoruzhii pool; 913/913 lifted). Restriction sw6 109 (rec 103).
- `C156 (v154)`: `ug6 106 -> 105 Z_T` (nnz 1225; Track 2 at-r slot on cargo-v22, verify-struct mismatches=0). Restriction ug5 77 (no ug5 catalog entry).

## Top Walls (max 3 terse lines; updated on escalation or new wall)
1. `us8 195` (C151): 90 F2 mod4 (min_obs=1) all stuck_step_2; offline lift-quad 28 files -> 0 lifts (16 no_reconstruction, 12 stuck_step_4..15).
2. `uk8 187` stage2 (C145, C151): ~140k mod4 at 187, all stuck_step_2/3, 0 at 186; lift-quad 15 files 0 lifts.
3. `wt8 147` / `kt8 126` / `kk8 216` F2 reach 144 / 125 / 214 but 0 gen mod4 (fail 38-52k).

## Notes for Architect
- D006 one-time `lift-quad` rescue: 0 stuck_step_2 mod4 files below record in v125..v146; 15 lowest-hard_positions `uk8 187` (v142/v144) -> 0 lifts (8 no_reconstruction, 7 stuck_step_4..16). Log: `work/raw/d006-quad-rescue/quad.jsonl`.
- F3 skip on sw8 238 / ss6 95 (no F3 image) noted for D005; D006 Q4 uses F5 on these (den%5!=0 OK).
