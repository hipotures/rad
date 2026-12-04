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
- `last_cycle`: `97` (`v98`, `2026-12-04T07:20Z`)
- `active_run`: `v99` (uk6 stage 2 from 6 stuck rank-79 `gen4` x6; 79 `Q` image `at-r` x2 (ring) and `at-r-drop` x2 (-> 78); 80 `Z_T` image `at-r-drop` x1; D001 `at-r-drop` `3183 s4` on kt8 127, sk8 215, uu9 143, ul8 170) + Colab c99 (uk6 79 frontier bb4, seed 99018)
- `cycles_since_rank_drop`: `0` *(Cycle 97: **`uk6` 80 -> 79 `Q`** (`maxden=153`, `nnz=1091`) via `at-r-drop 68719 s4` on the 80 `Z_T` image; uk6 went 81 -> 79 in 3 cycles)*
- `escalation`: `open` *(D002 still pending)*
- `top_walls`:
  1. D001 targets `at-r-drop 68719 s4` (v98): sk8 215, uu9 143, uu10 188, ss8 229, ul8 170, uk7 127: `gen4` only at R, 0 lifts below; kt8 / kk8 walks reach 126 / 224 but `gen4` stays at 127 / 225.
  2. `uk8=192`: ~11k `gen4` at 191 (at-R and stage 2), all `stuck_step_2`.
  3. `ug8=222`: ~12.5k `gen4` at 220/221, 0 lifts.
- `handoff_note`: Operator runs `cycle_ops.py` summary / promote / launch only; no README edits, no nnz-only promotions while `mode: rank_hunt`.
