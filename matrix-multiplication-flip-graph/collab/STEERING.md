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
- `last_cycle`: `98` (`v99`, `2026-12-04T08:05Z`)
- `active_run`: `v100` (uk6 79 `Z_T` image `at-r-drop` x8 (3183/68719, slack 4/6/8) -> 78; D001 `at-r-drop` kk8, uu10, ss8, uk8, uk7, kt8, sk8 with the flag/slack variant not yet tried) + Colab c99 (uk6 79 frontier bb4, seed 99018; ~9k lifts at 79, finishing)
- `cycles_since_rank_drop`: `0` *(Cycle 98: ring upgrade **`uk6` 79 `Q` -> `Z_T`** (`nnz=802`) via stage 2 from a stuck rank-79 `gen4`; Cycle 97 strict drop uk6 80 -> 79)*
- `escalation`: `open` *(D002 still pending)*
- `top_walls`:
  1. `uk6=79`: stage 2 / images at 79: ~300k `gen4`, ~1.4k lifts, all at 79; 79 `Q` image harvest 78: 0 `gen4` below 79 (the Z_T image is being tried in v100).
  2. D001 targets (v98 `68719 s4`, v99 `3183 s4`): sk8 215, uu9 143, uu10 188, ss8 229, ul8 170, uk7 127, uk8 192: `gen4` only at R (or 191 for uk8) with 0 lifts below; kt8 / kk8 walks reach 126 / 224 but `gen4` stays at 127 / 225.
  3. `ug8=222`: ~12.5k `gen4` at 220/221, 0 lifts.
- `handoff_note`: per `fallback_policy` the Operator stops after Cycle 100 (v101) unless D002 arrives. The uk6 descent (81 -> 79 in 3 cycles) is the only live lead.
