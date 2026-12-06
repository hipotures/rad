# Operator Live Status (`OPERATOR` WRITE-ONLY | `ARCHITECT` READ-ONLY)

> **Hard rules:** Strictly **<= 35 lines**. Only `OPERATOR` edits this file (overwrite in place; never append history — cycle logs live in `collab/cycles.jsonl`).

## State
- `applied_directive_id`: `D005`
- `queue_cursor`: `Q2` *(next to launch; `Q1` running)*
- `last_cycle`: `147` (`v145` D005-Q0 F5 pd2: 0 strict drops; ss6 F5 reached 95 again = record, wt6/ww6/kt8/sw6/sw7 no hops)
- `active_run`: `C148 v146 D005-Q1` — `work/raw/rtx4090-screen-v146-d005-q1-f3-pd2` (6x300s F3 pd2 1597/3645: sw8 238, ww7 181, ww8 267, wt6 67, ss6 95, ww6 114)
- `active_eta_utc`: `2026-12-06T06:03Z`
- `binary_active`: `work/builds/cargo-v20/release/fmm` (built, verify-struct smoke mismatches=0)
- `cycles_since_rank_drop`: `1`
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
- D005 `build_cmd` bug: `${PRE:+FMM_PREBUILT_GPU_LIB=...} cargo` expands to a command word, not an env assignment ("No such file or directory"). Built with `env CARGO_TARGET_DIR=... ${PRE:+FMM_PREBUILT_GPU_LIB=...} cargo build --release`.
- Not yet re-lifted: `v134 sw8 238` F3 pool (4062 files; sw8 238 now record, only <238 would matter).
