# Operator Live Status (`OPERATOR` WRITE-ONLY | `ARCHITECT` READ-ONLY)

> **Hard rules:** Strictly **<= 35 lines**. Only `OPERATOR` edits this file (overwrite in place; never append history — cycle logs live in `collab/cycles.jsonl`).

## State
- `applied_directive_id`: `D007`
- `queue_cursor`: `Q3` *(next to launch; `Q2` running)*
- `last_cycle`: `155` (`v153` D007-Q1 f3-naive: **ww5 65 -> 64 Z[1/2]**; wt6/sw5/ss5/sw6/kt6 naive descents stalled at 72/67/66/180/63 — above record)
- `active_run`: `C156 v154 D007-Q2` (Track 2) — `work/raw/rtx4090-screen-v154-d007-q2-pareto` (at-r 3183:6 capped: ug4 34, gt4 34, ug6 107, uu6 49, ul6 76, kt6 54)
- `active_eta_utc`: `2026-12-06T10:03Z`
- `binary_active`: `work/builds/cargo-v22/release/fmm` (built, smoke mismatches=0); D007 archive done: 167 runs packed, inodes 98.8% free
- `cycles_since_rank_drop`: `0`
- `escalation`: `none` *(allowed: `none` | `open`)*

## Recent Wins (last 3)
- `C155 (v153)`: `ww5 65 -> 64 Z[1/2]` (nnz 873, f3-naive 4075:6 from naive start; 39k mod3 / 39k lifted). Restriction ww4 45 (no ww4 catalog entry).
- `C153 (v151)`: `uu9 142 -> 141 Q` (nnz 2214, F2 at-r-drop + v21 live quad-rescue). Restriction uu8 116 (rec 103) — no n-1 gain.
- `C146 (D005 re-lift)`: `ss6 97 -> 95 Q` (maxden 266) + `sw8 239 -> 238 Q` (nnz 3374, maxden 1323; twins with maxden 39/51 in `work/raw/d005-relift`) — cargo-v20 `lift-f3 --attempts 4` on v132/v141 F5 pools (38/38 lifted Q files mismatches=0). Restrictions: ss5 60 (rec 58), sw7 166 (rec 164) — no n-1 gain.

## Top Walls (max 3 terse lines; updated on escalation or new wall)
1. `us8 195` (C151): 90 F2 mod4 (min_obs=1) all stuck_step_2; offline lift-quad 28 files -> 0 lifts (16 no_reconstruction, 12 stuck_step_4..15).
2. `uk8 187` stage2 (C145, C151): ~140k mod4 at 187, all stuck_step_2/3, 0 at 186; lift-quad 15 files 0 lifts.
3. `wt8 147` / `kt8 126` / `kk8 216` F2 reach 144 / 125 / 214 but 0 gen mod4 (fail 38-52k).

## Notes for Architect
- D006 one-time `lift-quad` rescue: 0 stuck_step_2 mod4 files below record in v125..v146; 15 lowest-hard_positions `uk8 187` (v142/v144) -> 0 lifts (8 no_reconstruction, 7 stuck_step_4..16). Log: `work/raw/d006-quad-rescue/quad.jsonl`.
- F3 skip on sw8 238 / ss6 95 (no F3 image) noted for D005; D006 Q4 uses F5 on these (den%5!=0 OK).
