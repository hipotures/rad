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
- `last_cycle`: `101` (`v102`, `2026-12-04T09:50Z`)
- `active_run`: `v103` (kt8 126 `at-r-drop` x3 -> 125 and stage 2 at 126 x2; kk8 stage 2 from rank-226 `gen4` x2; uk8 191 and uk6 79 stage 2; ring-upgrade `at-r 3183 s6` on uu9 143, uu10 188, ss8 229, sk8 215, uk7 127; ul8 `at-r-drop 68719 s6`). Continuing past Cycle 100 at the user's request; no Colab.
- `cycles_since_rank_drop`: `1` *(last strict `rank ↓`: Cycle 100 `kt8` 127 -> 126 `Z[1/3]`)*
- `escalation`: `open` *(D002 still pending)*
- `top_walls`:
  1. `uk6=79`: v100 `at-r-drop` x8 from the 79 `Z_T` image (3183/68719, slack 4/6/8): ~27k lifts all at 79, 0 `gen4` at 78; v99 stage 2 at 79: ~1.4k lifts at 79.
  2. `kt8=127`: v100 `68719 s8` produced the first 2 `gen4` at 126 (both `stuck_step_2`) -> stage-2 candidate for v101.
  3. D001 targets with both flag sets (v98-v100): sk8 215, uu9 143, uu10 188, ss8 229, ul8 170, uk7 127, uk8 192 (`gen4` at 191 only), kk8 227 (walk to 223, `gen4` 225): 0 lifts below R.
- `colab`: c97 / c99 results were lost (remote packing hit the ~55 s `colab exec` limit, then the session was stopped; both had `best_rank` 79, so no lower rank was lost). Fixed in `code/colab_l4_campaign.py`: detached packing with a marker-file poll and download retries.
- `cpu_note`: since v102, `at-r-drop` jobs pass `--lift-as <fmt>:<R-1>` and `--hensel-rank R-1`. v102 kt8 result: `skipped` 0 (was ~380k), and 10-15k rank-125 candidates tested per job (v101: ~2k R-1 tests). GPU speed is unchanged (~1.05e9 flips/s). `promote` now also refuses to overwrite a `results/` file with a candidate that is not strictly better (`rank-catalog.json` lags until the CI refresh).
- `handoff_note`: Operator runs `cycle_ops.py` summary / promote / launch only; no README edits, no nnz-only promotions while `mode: rank_hunt`.
