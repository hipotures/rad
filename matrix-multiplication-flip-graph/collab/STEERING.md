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
- `last_cycle`: `95` (`v96`, `2026-12-04T05:58Z`)
- `active_run`: `v97` (uk6 80 rank hunt: stage 2 from 6 stuck rank-80 `gen4`, 80 `Q` image at 80 / harvest 79, uk7 127 / uk8 192 bb4; launched before D001 adoption, finishes ~06:40Z) + Colab c97 (uk6 80 frontier bb4, seed 99017)
- `cycles_since_rank_drop`: `0` *(Cycle 95: **`uk6` 81 `Z_T` -> 80 `Q`** (`maxden=55`), the only lift among 24 rank-80 `gen4` of "at R" `68719 s4`)*
- `escalation`: `open` *(D002 still pending; counter reset by the uk6 drop)*
- `top_walls`:
  1. `ul8=170`: F2 reaches 168–169, ~700 `no_reconstruction` / `stuck_step_2` on 2-adic lift.
  2. `kk8=227` / `uk8=192` / `ug8=222`: gen4 frontiers at R-1..R-2 stall with 0 lifts (ug8: ~12.5k `gen4` at 220/221, all `stuck_step_2`).
  3. `kt8=127`: ~19k `gen4` at 127, 1 extra lift (`maxden` 21); 0 `gen4` at 126.
- `handoff_note`: From v97 on: `cycle_ops.py` summary / promote / launch, no README edits, no nnz-only promotions while `mode: rank_hunt`.
