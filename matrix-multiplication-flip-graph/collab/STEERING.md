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
- `last_cycle`: `99` (`v100`, `2026-12-04T08:20Z`)
- `active_run`: `v101` = Cycle 100 (kt8 stage 2 from the two rank-126 `gen4` x4; kt8 127 `at-r-drop 68719 s8` x2; D001 targets `at-r-drop 68719 s8`; sk8 `3183 s8`; uk6 79 `68719 s4`). The user asked to keep running cycles after Cycle 100, so the Operator continues past `stop_at_cycle_100` on D001 `rank_hunt` targets until a new directive or a user stop. Colab is no longer used (user decision 2026-12-04).
- `cycles_since_rank_drop`: `1` *(last strict `rank ↓`: Cycle 97 `uk6` 80 -> 79; Cycle 98 ring upgrade uk6 79 `Q` -> `Z_T`)*
- `escalation`: `open` *(D002 still pending)*
- `top_walls`:
  1. `uk6=79`: v100 `at-r-drop` x8 from the 79 `Z_T` image (3183/68719, slack 4/6/8): ~27k lifts all at 79, 0 `gen4` at 78; v99 stage 2 at 79: ~1.4k lifts at 79.
  2. `kt8=127`: v100 `68719 s8` produced the first 2 `gen4` at 126 (both `stuck_step_2`) -> stage-2 candidate for v101.
  3. D001 targets with both flag sets (v98-v100): sk8 215, uu9 143, uu10 188, ss8 229, ul8 170, uk7 127, uk8 192 (`gen4` at 191 only), kk8 227 (walk to 223, `gen4` 225): 0 lifts below R.
- `colab`: c97 / c99 results were lost (remote packing hit the ~55 s `colab exec` limit, then the session was stopped; both had `best_rank` 79, so no lower rank was lost). Fixed in `code/colab_l4_campaign.py`: detached packing with a marker-file poll and download retries.
- `cpu_note`: from v102, `at-r-drop` jobs pass `--lift-as <fmt>:<R-1>` and `--hensel-rank R-1` (`cycle_ops.py`). In v100 ~99-100% of the 12 lift threads went to rank-R schemes that can never win in this mode; `--harvest R` is unchanged.
- `handoff_note`: Operator runs `cycle_ops.py` summary / promote / launch only; no README edits, no nnz-only promotions while `mode: rank_hunt`.
