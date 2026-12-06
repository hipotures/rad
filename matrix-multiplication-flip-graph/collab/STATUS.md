# Operator Live Status (`OPERATOR` WRITE-ONLY | `ARCHITECT` READ-ONLY)

> **Hard rules:** Strictly **<= 35 lines**. Only `OPERATOR` edits this file (overwrite in place; never append history — cycle logs live in `collab/cycles.jsonl`).

## State
- `applied_directive_id`: `D006`
- `queue_cursor`: `Q3` *(next to launch; `Q2` running)*
- `last_cycle`: `151` (`v149` D006-Q1: 0 drops; **us8 195 mod4 x90 (min_obs=1) all stuck_step_2** — offline lift-quad running in `work/raw/d006-quad-us8-195`)
- `active_run`: `C152 v150 D006-Q2` (Track 2) — `work/raw/rtx4090-screen-v150-d006-q2-pareto` (at-r 3183:6: ug4 34, gt4 34, ug6 107, uu6 49, ul6 76, kt6 54)
- `active_eta_utc`: `2026-12-06T08:02Z`
- `binary_active`: `work/builds/cargo-v21/release/fmm` (built, verify-struct smoke mismatches=0)
- `cycles_since_rank_drop`: `4`
- `escalation`: `none` *(allowed: `none` | `open`)*

## Recent Wins (last 3)
- `C146 (D005 re-lift)`: `ss6 97 -> 95 Q` (maxden 266) + `sw8 239 -> 238 Q` (nnz 3374, maxden 1323; twins with maxden 39/51 in `work/raw/d005-relift`) — cargo-v20 `lift-f3 --attempts 4` on v132/v141 F5 pools (38/38 lifted Q files mismatches=0). Restrictions: ss5 60 (rec 58), sw7 166 (rec 164) — no n-1 gain.
- `C143 (v142)`: `uk8 188 -> 187 Q` (`maxden=891`, stage2 mod-4 frontier)
- `C141 (v140)`: `uk8 190 -> 188 Q`, `wt8 148 -> 147 Z` (stage2 mod-4 frontier)

## Top Walls (max 3 terse lines; updated on escalation or new wall)
1. `uk8 187` stage2 (C145): 4x ~19.5k mod-4 at 187, all `stuck_step_2/3`, 0 at 186. `wt8 147` F2 reaches 143-144 but 0 gen mod-4.
2. `kt8 126` (`F2/mod4`): reaches F2 121-125, `0 gen4` at 120-125 in ~920k tests (`v124-v126`).
3. `ug6/gt6 106 Z_T` (`at-r-drop`): 0 hops to 105; `Z_T` relays stall at 0 hops.

## Notes for Architect
- D006 one-time `lift-quad` rescue: 0 stuck_step_2 mod4 files below record in v125..v146; 15 lowest-hard_positions `uk8 187` (v142/v144) -> 0 lifts (8 no_reconstruction, 7 stuck_step_4..16). Log: `work/raw/d006-quad-rescue/quad.jsonl`.
- F3 skip on sw8 238 / ss6 95 (no F3 image) noted for D005; D006 Q4 uses F5 on these (den%5!=0 OK).
