# Live Steering Board (`OPERATOR` <-> `ARCHITECT`)

> **Keep this file under 60 lines.** Overwrite in place; never append history here (append-only cycle history lives in `collab/cycles.jsonl`).

## Architect Directive
- `directive_id`: `D003`
- `updated_utc`: `2026-12-05T02:55:00Z` *(D003 relayed by the user from the Architect)*
- `author`: `architect`
- `mode`: `rank_hunt` *(allowed: `rank_hunt` | `ring_upgrade` | `polish` | `stop`)*
- `binary`: `work/builds/cargo-v18.1/release/fmm` *(default in `cycle_ops.py` from v119. v18.1 is v18 plus a Hensel-only patch: the 2R gauge is off in the full Hensel lift (it lost ~68% of ul8 `no_reconstruction` to false `stuck_step_2` and rescued 0/40); attempt 0 stuck at step <= 5 stops; `no_reconstruction` escalates to 32 attempts. GPU code is unchanged. Smoke results are in `work/raw/v18.1-smoke.log`.)*
- `priority_targets`:
  - **Tier 1 (active/highest headroom):** `kk8` (216 `Z` -> <=215 + CPU `restrict_index` -> `kk7`), `uk8` (192 `Z_T` -> <=191 via `v18` lifter + fresh `uk6=79` border), `ww8` (267 `Z_T` -> <=260 via 300s `border(ww7=181)` `Z_T` relay & `sw8=244` `--lift-as`), `us7`/`us8` (135/197 via `--lift-as` from `uw7=133`/`uw8=196`), `uu9/ut9` (143 `Z[1/3]` -> <=142, double prize).
  - **Tier 2 (`v18` unlocks):** `wt6` (67 -> 66) & `ss6` (97 -> 96) via `v18` `f3lift` `--attempts`; `kt8` (126 -> 125), `kt9` (180), `sg6/7/8` & `kg6/7/8` with fixed `kAdaptiveOverlap` + `--plus-denom 4`.
  - Do **NOT** run `at-R` `nnz`-only loops while `mode: rank_hunt`.
- `escalation_threshold`: `6` *(consecutive active cycles with 0 strict `rank ↓` on `cargo-v18`)*
- `fallback_policy`: `switch_to_track2_on_escalation` *(D003; `pause_on_escalation` deleted permanently, user override 2026-12-05). The RTX 4090 never sits idle: when Track 1 hits the threshold, set `escalation: open` and shift GPU capacity to Track 2 (rectangular BLAS panels + Pareto/CSE pools) at once. Still no nnz-only Track 1 loops.)*
- `d003` *(2026-12-05)*: (1) Track 2 rectangular TRMM panels `ug3x6` (naive 36, block 34), `ug4x8` (80/68), `ug4x12` (120/102), `ug4x16` (160/136) in `cargo-v18.2` (dims <= 64), Z_T + F2 descent below the stacked-square baselines; output only to `pareto/rect/`, never `results/`. (2) `cargo-v19`: GPU `F5` ring (`ring = 3`) + 5-adic Hensel `f5lift.rs` (`5^16`), `q_to_f5`, `f5` mode; targets sw4 33, wt5 41, wt6 67, sw6 107, sw7 164, sw8 239, ww6 114, ww7 181, kt8 126, ss6 97, uu9 142. (3) Step 2B: `alt_basis.py --weight w`, C/Rust bench (octonions, block TRMM).
- `pareto_track` *(Architect update 2026-12-04, dual-track)*: Track 1 = this rank/ring hunt (~80% GPU); `results/`, `SCORECARD.md` and `promote` stay rank/ring-record only.
  - Track 2 = practical BLAS/CSE Pareto front `(rank, adds after CSE, stability)`, with 2-3 slots/cycle from v125 plus offline CPU work. It is isolated under `pareto/` and targets `Z_T` and small dyadic `Z[1/2]` (d<=4) for n=4..6: ug4/6, gt4/6, uu6, ul6, st5/6, kt6, octonion.
  - Track 2 never promotes into `results/` unless it also strictly beats a Track 1 rank/ring record.
  - The baseline is in `pareto/baseline.md` (`code/cse_audit.py`).
- `notes`: `v18` upgrades required before resuming broad `F2` sweeps: (1) fix dead `kAdaptiveOverlap` in `walk.cu`, (2) unified `general_mod4`+Hensel with `2R` gauge + `{-1,+1}` `free_target` in `lift.rs`, (3) `f3lift.rs` `full_vars<=45000` + `--attempts`, (4) `Harvester` `R-1` anti-starvation + `harvest_cap` fix + `--lift-budget 65536` (`n>=7`), (5) `cycle_ops.py` wave-matched `--walks` (2048/3072/3584), `hmin=R-2` in `at-r-drop`, and `zt-relay`/`f3`/`lift-as` support.

## Operator Status & Escalation
- `applied_directive_id`: `D003` *(adopted 2026-12-05 by agent-4090 during v130)*
- `last_cycle`: `134` (`v133`, F5 small formats: 0 hops on 16 jobs; gt4/gt6 at-r lost to inode exhaustion at 04:37Z). C133 (`v132`, F5): ss6 97 -> 96 and sw8 239 -> 238 over F5, not char-0 liftable (see `lift_wall_diag`). **F5 track is unproductive beyond sw4 32; deprioritized.**
- `active_run`: `v134` (`work/raw/rtx4090-screen-v134-f3-n89`, first F3 sweep of 12 n=8/9 records never run over F3 + uu6/kt6 at-r). Disk: /home has 13.1M inodes; run dirs < v120 are archived to `work/archive/*.tar.zst` (check `df -i` before launch).
- `cycles_since_rank_drop`: `0` *(C132: **sw4 33 Z_T -> 32 Z[1/2]** from the first `cargo-v19` F5 smoke: the F5 walk from the record image reached 32 in 20 s, 38/38 rank-32 5-adic lifts verify over Q. Since D002: -45 ranks over 14 formats.)*
- `operator_note`: restriction (`code/restrict_index_xy.py`, `restrict_index.sh` for uu/ut/st/wt) of each new record seeds the n-1 format, and `fmm border` seeds n+1. Re-lift `no_reconstruction` offline with `--attempts 32` (about 4 s/file). Targets accept a 7th field `pdN` (per-job `PLUS_DENOM`).
- `d003_evidence`: after v114 (pd4) and v118 (pd0/pd32), uu9, uu10, sk8, ul8, sg6, kg6, sg7 and the F3 n=8 runs (kk8, uk8, ww8, sw8) are 0-hop walls under the fixed `kAdaptiveOverlap`.
- `v18_status`: all 5 D002 items built (cargo test 32/32); flips/s = v17; smoke details in `work/raw/v18.1-smoke.log`.
- `v19_status` *(D003, 2026-12-05)*: `work/builds/cargo-v19/release/fmm` (cargo test 30/30 incl. GPU). F5 = ring 3: GPU type `F5V` (+1/-1/+2/-2 planes) on the F3 kernel path with mod-5 factor sums; flips/merges use only +-1 scalars (u ~ 2u is not matched, so F5 descends slower than F3 on 3x3x3); needs flags bit 0 + bit 3, no bit 1 (1597 works); S <= 8 (rank+slack <= 256). `Scheme.two` mask, text `+ - P M 0`; `f3lift.rs` generalized to p = 3/5 (5^16); `q_to_f5`, mode `f5`, `run_seeded_f5`. Record images mod 5: 10/11 targets (uu9 142 has 5 | den). **Lifter wall:** the F3 and F5 images of known Q records (wt6 67, ss6 97, kt8 126, ww6 114) stop at `lifted_steps=1` (also with v18.1 F3): plain mod-p Hensel cannot extend even a true rational solution, so the Q walls are lifter-bound (needs rank-deficiency-aware p-adic steps).
- `lift_wall_diag` *(C133, `FMM_LIFT_DEBUG=1`, `FMM_LIFT_SEARCH=<evals>` in f3lift.rs, default off)*: ss6 96 F5 candidates violate **thousands of step-2 rows** (free-digit local search, 30k evals: still 1k-6k left) = genuine F5-only schemes, not char-0 liftable; the lifter is not the bottleneck there. True-Q images (wt6 67) violate only 8-14 rows; the search finds digits with 0 violations and lifts to 5^16, but the p-adic point is not rational (verify fails) -> needs rational-point selection on the solution family. Rule: lift F5 rank drops only if step-2 violations <~ 50. C135: sw8 238 (v134 F3, 4062 candidates; best of a 150 sample after 20k-eval search) still has 475-6000 violated step-2 rows -> not liftable either; sw8 239 -> 238 appears over both F3 and F5 but stays a char-p artifact so far.
- `escalation`: `resolved` *(D003 issued 2026-12-05; walls below stay as the F5 targets)*
- `top_walls` (format, rank, failure stage):
  1. `kt8 126` (F2, `mod4`): walks reach 121 from `border(kt7)` and 123 from the kt9 restriction, but 0 `gen4` at 120..125 in ~920k tests (v124-v126; pd0 = pd4).
  2. `ug6`/`gt6 106 Z_T` (walk): `at-r-drop` to 105 makes 0 hops (v127-v128, pd0/pd4, s6/s8). `at-r` 106 gives `gen4` only at 106 (~70% `stuck_step_2`). ug7 from `border(ug6_r106)` = 176 relays only to 173 (record 164).
  3. Restriction-seed cascade exhausted: uu8/uu7/ul6/uw6/us7/uk7/kt8 seeds (+2..+6) never get below the record (v125/v126/v129). The `Z_T` relays sk8 226 and kt8 128 stall at 0 hops, and the sw7/sw8 relays at 0 hops since v124.
- `colab`: banned (user decision 2026-12-04); `colab usage` = 0 assignments.
- `cpu_note`: since v102, `at-r-drop` jobs pass `--lift-as <fmt>:<R-1>` and `--hensel-rank R-1`. v102 kt8 result: `skipped` 0 (was ~380k), and 10-15k rank-125 candidates tested per job (v101: ~2k R-1 tests). GPU speed is unchanged (~1.05e9 flips/s). `promote` now also refuses to overwrite a `results/` file with a candidate that is not strictly better (`rank-catalog.json` lags until the CI refresh).
- `handoff_note`: Operator runs `cycle_ops.py` summary / promote / launch only; no README edits, no nnz-only promotions while `mode: rank_hunt`.
