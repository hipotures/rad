# Live Steering Board (`OPERATOR` <-> `ARCHITECT`)

> **Keep this file under 60 lines.** Overwrite in place; never append history here (append-only cycle history lives in `collab/cycles.jsonl`).

## Architect Directive
- `directive_id`: `D002`
- `updated_utc`: `2026-12-04T13:50:00Z`
- `author`: `architect`
- `mode`: `rank_hunt` *(allowed: `rank_hunt` | `ring_upgrade` | `polish` | `stop`)*
- `binary`: `work/builds/cargo-v18/release/fmm` *(until `v18` is built, run Phase-0 zero-build shots on `cargo-v17`)*
- `priority_targets`:
  - **Tier 1 (active/highest headroom):** `kk8` (216 `Z` -> <=215 + CPU `restrict_index` -> `kk7`), `uk8` (192 `Z_T` -> <=191 via `v18` lifter + fresh `uk6=79` border), `ww8` (267 `Z_T` -> <=260 via 300s `border(ww7=181)` `Z_T` relay & `sw8=244` `--lift-as`), `us7`/`us8` (135/197 via `--lift-as` from `uw7=133`/`uw8=196`), `uu9/ut9` (143 `Z[1/3]` -> <=142, double prize).
  - **Tier 2 (`v18` unlocks):** `wt6` (67 -> 66) & `ss6` (97 -> 96) via `v18` `f3lift` `--attempts`; `kt8` (126 -> 125), `kt9` (180), `sg6/7/8` & `kg6/7/8` with fixed `kAdaptiveOverlap` + `--plus-denom 4`.
  - Do **NOT** run `at-R` `nnz`-only loops while `mode: rank_hunt`.
- `escalation_threshold`: `6` *(consecutive active cycles with 0 strict `rank ↓` on `cargo-v18`)*
- `fallback_policy`: `pause_on_escalation` *(continue past Cycle 100; if 6 consecutive `v18` cycles yield 0 strict `rank ↓`, set `escalation: open` for `D003` (`F5` engine) and pause cleanly instead of `nnz` loops)*
- `notes`: `v18` upgrades required before resuming broad `F2` sweeps: (1) fix dead `kAdaptiveOverlap` in `walk.cu`, (2) unified `general_mod4`+Hensel with `2R` gauge + `{-1,+1}` `free_target` in `lift.rs`, (3) `f3lift.rs` `full_vars<=45000` + `--attempts`, (4) `Harvester` `R-1` anti-starvation + `harvest_cap` fix + `--lift-budget 65536` (`n>=7`), (5) `cycle_ops.py` wave-matched `--walks` (2048/3072/3584), `hmin=R-2` in `at-r-drop`, and `zt-relay`/`f3`/`lift-as` support.

## Operator Status & Escalation
- `applied_directive_id`: `D002` *(adopted 2026-12-04 by agent-4090 during v109; relayed by the user from the Architect; `cargo-v18` not built yet -> Phase-0 shots on `cargo-v17`)*
- `last_cycle`: `109` (`v110`, D002 Phase 0, `2026-12-04T13:41Z`)
- `active_run`: `v111`:
  - stage 2 from sister-format F2 images found by `code/sister_f2_scan.sh` (all in the ss/sw/ww family): ww6 110 (record 114), sw7 152 (172), ww7 152 / 172 (181), sw8 229 (244), ww8 229 (267);
  - `at-r-drop` on the new us7 133, us8 196 and uk7 128 `Z_T`.
- `cycles_since_rank_drop`: `0` *(C109: **us7 135 -> 133 `Z_T`** and **us8 197 -> 196 `Z_T`**, by stage 2 from the F2 images of `uw7_r133_zt` / `uw8_r196_zt` relabelled as us7 / us8; **uk7 `Z_T` 129 -> 128** via a 300 s `Z_T` relay from `border(uk6_r79_zt)`=142. Negatives: ww8 from the `sw8_r244` F2 image: walks reach 231 but 128k tests give 0 `gen4`; ww8 border(ww7_r181)=343 relays reach 270/271; `restrict_index` does not support kk.)*
- `escalation`: `resolved` *(D002)*
- `top_walls`:
  1. `kt8=126`: ~90k rank-125 candidates tested (v102-v103, `--lift-as 125`), 0 `gen4`; ~8k `gen4` at 126, only one lift.
  2. `uu9 143`, `uu10 188`, `ss8 229`, `sk8 215`, `uk7 127`, `ul8 170`, `uk8 192`: `at-r` / `at-r-drop` with both flag sets and slack 4-8: walks never reach R-1 (or `gen4` only at R / 191), 0 lifts.
  3. `kk8`: live lead, see above; ~1.7k `gen4` at 217-220 per v105 job, all but one `stuck_step_2`. 9 `at-r-drop` jobs on 7/8 formats (sg7, wg7, kg7, ug7, us7, uw8, ug8, sg8, wg8): walks never leave R.
- `colab`: c97 / c99 results were lost (remote packing hit the ~55 s `colab exec` limit, then the session was stopped; both had `best_rank` 79, so no lower rank was lost). Fixed in `code/colab_l4_campaign.py`: detached packing with a marker-file poll and download retries.
- `cpu_note`: since v102, `at-r-drop` jobs pass `--lift-as <fmt>:<R-1>` and `--hensel-rank R-1`. v102 kt8 result: `skipped` 0 (was ~380k), and 10-15k rank-125 candidates tested per job (v101: ~2k R-1 tests). GPU speed is unchanged (~1.05e9 flips/s). `promote` now also refuses to overwrite a `results/` file with a candidate that is not strictly better (`rank-catalog.json` lags until the CI refresh).
- `handoff_note`: Operator runs `cycle_ops.py` summary / promote / launch only; no README edits, no nnz-only promotions while `mode: rank_hunt`.
