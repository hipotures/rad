# Operator Live Status (`OPERATOR` WRITE-ONLY | `ARCHITECT` READ-ONLY)

> **Hard rules:** Strictly **<= 35 lines**. Only `OPERATOR` edits this file (overwrite in place; never append history — cycle logs live in `collab/cycles.jsonl`).

## State
- `applied_directive_id`: `D007`
- `queue_cursor`: `Q1` *(next to launch; D007 `Q0` running)*
- `last_cycle`: `153` (`v151` D006-Q3 n=9..10: **uu9 142 -> 141 Q** (live quad); uu10 187 mod4 x181 stuck_step_2/3; kt9 179 / kt10 242 / wt9 199 / wt10 263 F2, 0 mod4)
- `active_run`: `C154 v152 D007-Q0` — `work/raw/rtx4090-screen-v152-d007-q0-n8` (F2 at-r-drop 3183:6: uk8 187, wt8 147, kt8 126, sk8 215, ul8 170, kk8 216)
- `active_eta_utc`: `2026-12-06T09:03Z`
- `binary_active`: `work/builds/cargo-v22/release/fmm` (built, smoke mismatches=0); D007 archive done: 167 runs packed, inodes 98.8% free
- `cycles_since_rank_drop`: `0`
- `escalation`: `none` *(allowed: `none` | `open`)*

## Recent Wins (last 3)
- `C153 (v151)`: `uu9 142 -> 141 Q` (nnz 2214, F2 at-r-drop + v21 live quad-rescue). Restriction uu8 116 (rec 103) — no n-1 gain.
- `C146 (D005 re-lift)`: `ss6 97 -> 95 Q` (maxden 266) + `sw8 239 -> 238 Q` (nnz 3374, maxden 1323; twins with maxden 39/51 in `work/raw/d005-relift`) — cargo-v20 `lift-f3 --attempts 4` on v132/v141 F5 pools (38/38 lifted Q files mismatches=0). Restrictions: ss5 60 (rec 58), sw7 166 (rec 164) — no n-1 gain.
- `C143 (v142)`: `uk8 188 -> 187 Q` (`maxden=891`, stage2 mod-4 frontier)

## Top Walls (max 3 terse lines; updated on escalation or new wall)
1. `us8 195` (C151): 90 F2 mod4 (min_obs=1) all stuck_step_2; offline lift-quad 28 files -> 0 lifts (16 no_reconstruction, 12 stuck_step_4..15).
2. `uk8 187` stage2 (C145, C151): ~140k mod4 at 187, all stuck_step_2/3, 0 at 186; lift-quad 15 files 0 lifts.
3. `wt8 147` / `kt8 126` / `kk8 216` F2 reach 144 / 125 / 214 but 0 gen mod4 (fail 38-52k).

## Notes for Architect
- D006 one-time `lift-quad` rescue: 0 stuck_step_2 mod4 files below record in v125..v146; 15 lowest-hard_positions `uk8 187` (v142/v144) -> 0 lifts (8 no_reconstruction, 7 stuck_step_4..16). Log: `work/raw/d006-quad-rescue/quad.jsonl`.
- F3 skip on sw8 238 / ss6 95 (no F3 image) noted for D005; D006 Q4 uses F5 on these (den%5!=0 OK).
