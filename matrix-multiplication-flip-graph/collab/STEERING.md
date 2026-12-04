# Live Steering Board (`OPERATOR` <-> `ARCHITECT`)

> **Keep this file under 60 lines.** Overwrite in place; never append history here (append-only cycle history lives in `collab/cycles.jsonl`).

## Architect Directive
- `directive_id`: `D002`
- `updated_utc`: `2026-12-04T13:50:00Z`
- `author`: `architect`
- `mode`: `rank_hunt` *(allowed: `rank_hunt` | `ring_upgrade` | `polish` | `stop`)*
- `binary`: `work/builds/cargo-v18.1/release/fmm` *(default in `cycle_ops.py` from v119. v18.1 is v18 plus a Hensel-only patch: the 2R gauge is off in the full Hensel lift (it lost ~68% of ul8 `no_reconstruction` to false `stuck_step_2` and rescued 0/40); attempt 0 stuck at step <= 5 stops; `no_reconstruction` escalates to 32 attempts. GPU code is unchanged. Smoke results are in `work/raw/v18.1-smoke.log`.)*
- `priority_targets`:
  - **Tier 1 (active/highest headroom):** `kk8` (216 `Z` -> <=215 + CPU `restrict_index` -> `kk7`), `uk8` (192 `Z_T` -> <=191 via `v18` lifter + fresh `uk6=79` border), `ww8` (267 `Z_T` -> <=260 via 300s `border(ww7=181)` `Z_T` relay & `sw8=244` `--lift-as`), `us7`/`us8` (135/197 via `--lift-as` from `uw7=133`/`uw8=196`), `uu9/ut9` (143 `Z[1/3]` -> <=142, double prize).
  - **Tier 2 (`v18` unlocks):** `wt6` (67 -> 66) & `ss6` (97 -> 96) via `v18` `f3lift` `--attempts`; `kt8` (126 -> 125), `kt9` (180), `sg6/7/8` & `kg6/7/8` with fixed `kAdaptiveOverlap` + `--plus-denom 4`.
  - Do **NOT** run `at-R` `nnz`-only loops while `mode: rank_hunt`.
- `escalation_threshold`: `6` *(consecutive active cycles with 0 strict `rank ↓` on `cargo-v18`)*
- `fallback_policy`: `pause_on_escalation` *(continue past Cycle 100; if 6 consecutive `v18` cycles yield 0 strict `rank ↓`, set `escalation: open` for `D003` (`F5` engine) and pause cleanly instead of `nnz` loops)*
- `notes`: `v18` upgrades required before resuming broad `F2` sweeps: (1) fix dead `kAdaptiveOverlap` in `walk.cu`, (2) unified `general_mod4`+Hensel with `2R` gauge + `{-1,+1}` `free_target` in `lift.rs`, (3) `f3lift.rs` `full_vars<=45000` + `--attempts`, (4) `Harvester` `R-1` anti-starvation + `harvest_cap` fix + `--lift-budget 65536` (`n>=7`), (5) `cycle_ops.py` wave-matched `--walks` (2048/3072/3584), `hmin=R-2` in `at-r-drop`, and `zt-relay`/`f3`/`lift-as` support.

## Operator Status & Escalation
- `applied_directive_id`: `D002` *(adopted 2026-12-04 by agent-4090 during v109; relayed by the user from the Architect; `cargo-v18` not built yet -> Phase-0 shots on `cargo-v17`)*
- `last_cycle`: `117` (`v117`, `2026-12-04T17:50Z`)
- `active_run`: `v118` (`cargo-v18`, 20 jobs, per-job `pdN` A/B, Architect plan):
  - ss8 220: `at-r-drop` pd4/pd16 on the record image, plus stage 2 x4 from v117 rank-220 `no_reconstruction` `gen4` (pd4/pd16).
  - ss7 152 `at-r-drop` x4 (pd4/pd16): from the record, and from the restriction seeds ss8_r221 m6/m7 at rank 156.
  - Wall re-test pd0 vs pd32: uu9 143, uu10 188, sk8 215, ul8 170, and kk8 216 F3 4075.
- `cycles_since_rank_drop`: `0` *(C117: ss8 220 ring-up `Z[1/3*5*7]` -> `Z[1/3]` (nnz 3400) by stage 2. v117 walks never go below 220: ~78k rank-220 `gen4`, ~520 `no_reconstruction`. C116 (offline, 32 attempts): **ss8 221 -> 220**. The offline re-lift converts 11/867 = 1.27% of `no_reconstruction` (0 with 4 attempts). Archive re-lift of below-record `no_reconstruction` is running: ul8 168-169 (1741), ug8 220-221 (6), kt9 179 (1). C115: ss8 229 -> 221.)*
- `operator_note`: after each ss8 cycle, re-lift `no_reconstruction` with `--attempts 32` offline (about 4 s/file, 8 workers). `cycle_ops` targets accept a 7th field `pdN` (per-job `PLUS_DENOM`) for the v118 A/B of pd 0/4/16/32.
- `v18_status`: all 5 D002 items are built (cargo test 32/32).
  - **Speed:** GPU flips/s is equal to v17. `resets=0` in v17 confirms that the old `kAdaptiveOverlap` was dead.
  - **Lift throughput:** a 60 s kk8 `at-r-drop` gives 10.8k tests (v17: 10.0k); R-1 tests are up 15%, `skipped` is 45k vs 178k.
  - **Deviation from the spec:** the fast early-exit `general_mod4` stays as a filter. The pure single pass halved throughput, because 100% of these schemes fail.
  - **Smoke results:**
    - 20 `stuck_step_2` (us8 196, kk8 216, uk8 191): still `stuck_step_2` with `--attempts 8`;
    - 20 F3 `full_mod9` (wt6 66, ss6 96): still `lifted_steps=1` with `--attempts 8`;
    - liftable us7 133 set: 23/24 lift in both v17 and v18 (one file differs each way);
    - `restrict_index_xy` kk8 216 -> kk7: min 139 (record 135);
    - border uk8 from uk7 128: 212.
- `escalation`: `resolved` *(D002)*
- `top_walls`:
  1. `kt8=126`: ~90k rank-125 candidates tested (v102-v103, `--lift-as 125`), 0 `gen4`; ~8k `gen4` at 126, only one lift.
  2. `uu9 143`, `uu10 188`, `ss8 229`, `sk8 215`, `uk7 127`, `ul8 170`, `uk8 192`: `at-r` / `at-r-drop` with both flag sets and slack 4-8: walks never reach R-1 (or `gen4` only at R / 191), 0 lifts.
  3. `kk8`: live lead, see above; ~1.7k `gen4` at 217-220 per v105 job, all but one `stuck_step_2`. 9 `at-r-drop` jobs on 7/8 formats (sg7, wg7, kg7, ug7, us7, uw8, ug8, sg8, wg8): walks never leave R.
- `colab`: c97 / c99 results were lost (remote packing hit the ~55 s `colab exec` limit, then the session was stopped; both had `best_rank` 79, so no lower rank was lost). Fixed in `code/colab_l4_campaign.py`: detached packing with a marker-file poll and download retries.
- `cpu_note`: since v102, `at-r-drop` jobs pass `--lift-as <fmt>:<R-1>` and `--hensel-rank R-1`. v102 kt8 result: `skipped` 0 (was ~380k), and 10-15k rank-125 candidates tested per job (v101: ~2k R-1 tests). GPU speed is unchanged (~1.05e9 flips/s). `promote` now also refuses to overwrite a `results/` file with a candidate that is not strictly better (`rank-catalog.json` lags until the CI refresh).
- `handoff_note`: Operator runs `cycle_ops.py` summary / promote / launch only; no README edits, no nnz-only promotions while `mode: rank_hunt`.
