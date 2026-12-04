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
- `applied_directive_id`: `D000` *(Operator updates to `D001` upon adopting this directive)*
- `last_cycle`: `94` (`v95`, `2026-12-04T05:18Z`)
- `active_run`: `v96`
- `cycles_since_rank_drop`: `4` *(last strict `rank ↓`: Cycle 90 `kt8=127 Q` via Colab; last 4090 `rank ↓`: Cycle 86 `sk8=215 Z[1/3]`)*
- `escalation`: `open`
- `top_walls`:
  1. `ul8=170`: F2 reaches 168–169, ~700 `no_reconstruction` / `stuck_step_2` on 2-adic lift.
  2. `kk8=227` / `uk8=192`: gen4 frontiers stall at stage-2 with 0 lifts.
  3. `wt6=67` / `ss6=97`: F3 lift-image reaches 66 / 96 mod-9 only, no char-0 lift.
- `handoff_note`: Waiting for Architect R&D (`D002`) or clean campaign freeze at Cycle 100.
