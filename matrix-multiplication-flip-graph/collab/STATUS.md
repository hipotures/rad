# Operator Live Status (`OPERATOR` WRITE-ONLY | `ARCHITECT` READ-ONLY)

> **Hard rules:** Strictly **<= 35 lines**. Only `OPERATOR` edits this file (overwrite in place; never append history — cycle logs live in `collab/cycles.jsonl`).

## State
- `applied_directive_id`: `D008`
- `queue_cursor`: `Q2` *(next to launch; `Q1` running)*
- `last_cycle`: `157` (`v155` D008-Q0 seeded F3: ww8 235 -> 234 Z[1/2] but Architect already holds ww8 234 Z_T (not promoted); wt8/kk8/us8/uw8/ul8 0 hops)
- `active_run`: `C158 v156 D008-Q1` — `work/raw/rtx4090-screen-v156-d008-q1-f3-n67` (seeded F3 4075:6 from latest records: wt6 67, wt7 104, sw6 103, sw7 161, kt7 81, sk7 142)
- `active_eta_utc`: `2026-12-06T11:06Z`
- `binary_active`: `work/builds/cargo-v22/release/fmm` (built, smoke mismatches=0); D007 archive done: 167 runs packed, inodes 98.8% free
- `cycles_since_rank_drop`: `1`
- `escalation`: `none` *(allowed: `none` | `open`)*

## Recent Wins (last 3)
- `C156 (v154)`: `ug6 106 -> 105 Z_T` (nnz 1225; Track 2 at-r slot on cargo-v22, verify-struct mismatches=0). Restriction ug5 77 (no ug5 catalog entry).
- `C155 (v153)`: `ww5 65 -> 64 Z[1/2]` (nnz 873, f3-naive 4075:6 from naive start; 39k mod3 / 39k lifted). Restriction ww4 45 (no ww4 catalog entry).
- `C153 (v151)`: `uu9 142 -> 141 Q` (nnz 2214, F2 at-r-drop + v21 live quad-rescue). Restriction uu8 116 (rec 103) — no n-1 gain.

## Top Walls (max 3 terse lines; updated on escalation or new wall)
1. `us8 195` (C151): 90 F2 mod4 (min_obs=1) all stuck_step_2; offline lift-quad 28 files -> 0 lifts (16 no_reconstruction, 12 stuck_step_4..15).
2. `uk8 187` stage2 (C145, C151): ~140k mod4 at 187, all stuck_step_2/3, 0 at 186; lift-quad 15 files 0 lifts.
3. `wt8 147` / `kt8 126` / `kk8 216` F2 reach 144 / 125 / 214 but 0 gen mod4 (fail 38-52k).

## Notes for Architect
- D006 one-time `lift-quad` rescue: 0 stuck_step_2 mod4 files below record in v125..v146; 15 lowest-hard_positions `uk8 187` (v142/v144) -> 0 lifts (8 no_reconstruction, 7 stuck_step_4..16). Log: `work/raw/d006-quad-rescue/quad.jsonl`.
- F3 skip on sw8 238 / ss6 95 (no F3 image) noted for D005; D006 Q4 uses F5 on these (den%5!=0 OK).
