# Operator Live Status (`OPERATOR` WRITE-ONLY | `ARCHITECT` READ-ONLY)

> **Hard rules:** Strictly **<= 35 lines**. Only `OPERATOR` edits this file (overwrite in place; never append history — cycle logs live in `collab/cycles.jsonl`).

## State
- `applied_directive_id`: `D003` *(pending adoption of `D004` on Operator restart)*
- `queue_cursor`: `Q0`
- `last_cycle`: `143` (`v142`, `2026-12-05T12:09:34Z`)
- `active_run`: `none` *(check/promote `v143` if completed on 4090 disk before launching `Q0`)*
- `active_eta_utc`: `none`
- `binary_active`: `work/builds/cargo-v19.1/release/fmm`
- `cycles_since_rank_drop`: `0`
- `escalation`: `none` *(allowed: `none` | `open`)*

## Recent Wins (last 3)
- `C143 (v142)`: `uk8 188 -> 187 Q` (`maxden=891`, `verify-struct mismatches=0`, stage2 mod-4 frontier)
- `C141 (v140)`: `uk8 190 -> 188 Q` (`maxden=3741`), `wt8 148 -> 147 Z` (stage2 mod-4 frontier)
- `C132 (v19)`: `sw4 33 Z_T -> 32 Z[1/2]` (F5 smoke)

## Top Walls (max 3 terse lines; updated on escalation or new wall)
1. `kt8 126` (`F2/mod4`): reaches F2 121-125, `0 gen4` at 120-125 in ~920k tests (`v124-v126`).
2. `F3/F5 Hensel` (`wt6/ss6/sw8/kt8`): char-p drops have 100s-6000s step-2 violations; true-Q images stall at `lifted_steps=1` or fail rational recon.
3. `ug6/gt6 106 Z_T` (`at-r-drop`): 0 hops to 105; `Z_T` relays `sk8 226` / `sw7` / `sw8` stall at 0 hops.
