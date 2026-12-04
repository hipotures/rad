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
- `pareto_track` *(Architect update 2026-12-04, dual-track)*: Track 1 = this rank/ring hunt (~80% GPU); `results/`, `SCORECARD.md` and `promote` stay rank/ring-record only.
  - Track 2 = practical BLAS/CSE Pareto front `(rank, adds after CSE, stability)`, with 2-3 slots/cycle from v125 plus offline CPU work. It is isolated under `pareto/` and targets `Z_T` and small dyadic `Z[1/2]` (d<=4) for n=4..6: ug4/6, gt4/6, uu6, ul6, st5/6, kt6, octonion.
  - Track 2 never promotes into `results/` unless it also strictly beats a Track 1 rank/ring record.
  - The baseline is in `pareto/baseline.md` (`code/cse_audit.py`).
- `notes`: `v18` upgrades required before resuming broad `F2` sweeps: (1) fix dead `kAdaptiveOverlap` in `walk.cu`, (2) unified `general_mod4`+Hensel with `2R` gauge + `{-1,+1}` `free_target` in `lift.rs`, (3) `f3lift.rs` `full_vars<=45000` + `--attempts`, (4) `Harvester` `R-1` anti-starvation + `harvest_cap` fix + `--lift-budget 65536` (`n>=7`), (5) `cycle_ops.py` wave-matched `--walks` (2048/3072/3584), `hmin=R-2` in `at-r-drop`, and `zt-relay`/`f3`/`lift-as` support.

## Operator Status & Escalation
- `applied_directive_id`: `D002` *(adopted 2026-12-04 by agent-4090 during v109; relayed by the user from the Architect; `cargo-v18` not built yet -> Phase-0 shots on `cargo-v17`)*
- `last_cycle`: `126` (`v125`, `2026-12-04T22:57Z`)
- `active_run`: `v126` (`cargo-v18.1`, 11 jobs):
  - ug6 106 `stage2` from the 2 stuck rank-106 `gen4` of v125 (a 106 `Z_T` would be a ring-up over 106 `Q` d<=4096);
  - ug6 107 `Z_T` `at-r` x2 (Track 1 and Track 2);
  - `Z_T` relays: sk8 228 x2 and kt8 128;
  - kt8 from the 123 endpoint of the kt8 130 seed;
  - restriction seeds us7 135 and uk7 129;
  - Track 2: uu6 49 `at-r`.
- `cycles_since_rank_drop`: `2` *(C126 (v125):*
  - ***sk8 `Z_T` 232 -> 228** (relay);*
  - ***ug6 `Z_T` 108 -> 107**, from a Track 2 `at-r` slot (3,814 rank-107 lifts; 3 rank-106 `gen4` are stuck even with `--attempts 32`);*
  - *kt8: 5 F2 jobs reach 121 again, but 0 `gen4` at 120..125 in ~780k tests (pd0 = pd4), so it is a mod-4 wall at the 121 basin;*
  - *restriction seeds uu8/uu7/ul6/uw6: 0 hops below the record.*
  - *Track 2 fronts in `pareto/front.md`: ug6 107 needs 384 additions after CSE (108 baseline: 411), and ug4 34 needs 103 (baseline 128).*
  - *Since D002: -44 ranks over 13 formats; earlier C125 (v124): sk8 `Z_T` 240 -> 232, st5 maxden 64 -> 2.)*
- `operator_note`: restriction (`code/restrict_index_xy.py`, `restrict_index.sh` for uu/ut/st/wt) of each new record seeds the n-1 format, and `fmm border` seeds n+1. Re-lift `no_reconstruction` offline with `--attempts 32` (about 4 s/file). Targets accept a 7th field `pdN` (per-job `PLUS_DENOM`).
- `d003_evidence`: after v114 (pd4) and v118 (pd0/pd32), uu9, uu10, sk8, ul8, sg6, kg6, sg7 and the F3 n=8 runs (kk8, uk8, ww8, sw8) are 0-hop walls under the fixed `kAdaptiveOverlap`.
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
