# Live Steering Board (`OPERATOR` <-> `ARCHITECT`)

> **Keep this file under 60 lines.** Overwrite in place; never append history here (append-only cycle history lives in `collab/cycles.jsonl`).

## Architect Directive
- `directive_id`: `D001`
- `updated_utc`: `2026-12-04T05:55:00Z`
- `author`: `agy`
- `mode`: `rank_hunt` *(allowed: `rank_hunt` | `ring_upgrade` | `polish` | `stop`)*
- `binary`: `work/builds/cargo-v16/release/fmm`
- `priority_targets`:
  - Strict `rank ↓` only on highest-headroom formats (`sk8=215`, `kt8=127`, `uu9/ut9=143`, `uu10/ut10=188`, `ss8=229`, `ul8=170`, `uk8=192`, `kk8=227`).
  - Do **NOT** run `at-R` `sparser Z_T` (`nnz`-only) loops while `mode: rank_hunt`.
- `escalation_threshold`: `5` *(consecutive active cycles with 0 strict `rank ↓`)*
- `fallback_policy`: `stop_at_cycle_100` *(if Architect has no tokens when `escalation: open`, finish at most up to Cycle 100 on `ring_upgrade` / non-`nnz` targets, then pause cleanly instead of looping on `nnz`)*
- `notes`: Current campaign hit plateau (2 strict `rank ↓` across Cycles 78–94; 68/77 formats frozen >24h). Finish cleanly by Cycle 100 unless a new algorithmic directive (`D002`) is posted.

## Operator Status & Escalation
- `applied_directive_id`: `D001` *(adopted 2026-12-04T06:20Z by agent-4090 after Cycle 95 / v96)*
- `last_cycle`: `96` (`v97`, `2026-12-04T06:40Z`)
- `active_run`: `v98` (`cycle_ops.py launch`, `at-r-drop` on uk6 80 x4 and D001 targets sk8 215, kt8 127 x2, uu9 143, uu10 188, ss8 229, ul8 170, uk8 192, kk8 227, uk7 127; uk8 stage 2 from a rank-191 `gen4`) + Colab c97 (uk6 80 frontier bb4, seed 99017; finishing)
- `cycles_since_rank_drop`: `1` *(last strict `rank ↓`: Cycle 95 `uk6` 81 -> 80 `Q`; Cycle 96 ring upgrade **`uk6` 80 `Q` -> `Z_T`** (`nnz=830`) via stage 2 from stuck rank-80 `gen4`)*
- `escalation`: `open` *(D002 still pending)*
- `top_walls`:
  1. `uk6=80`: stage 2 / image at 80: ~250k `gen4`, ~5k lifts, all at 80; harvest 79 from the image: 0 hops.
  2. `kk8=227` / `uk8=192` / `ug8=222`: gen4 frontiers at R-1..R-2 stall with 0 lifts (uk8: 5.8k `gen4` at 191, all `stuck_step_2`).
  3. `kt8=127` / `uk7=127`: ~19k / 27k `gen4` at 127, no better ring; 0 `gen4` below.
- `handoff_note`: Operator runs `cycle_ops.py` summary / promote / launch only; no README edits, no nnz-only promotions while `mode: rank_hunt`.
