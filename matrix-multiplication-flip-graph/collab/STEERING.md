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
- `last_cycle`: `130` (`v129`, `2026-12-05T01:35Z`)
- `active_run`: `v130` (`work/raw/rtx4090-screen-v130-rankhunt-t2b`, 8x120s: kk8 216/uk8 192 at-r-drop pd4, kt7 81 and ug6 106 at-r-drop pd0, ww8 267 Z_T relay; Track 2 at-r pd0 kt6 54/uu6 49/ug4 34). GPU never idle (`fallback_policy: never_idle`).
- `cycles_since_rank_drop`: `0` *(reset by D003; C125-C130 gave only Z_T/ring records: sk8 Z_T 240 -> 226, ug6/gt6 106 Q -> Z_T, ug6 Z_T 108 -> 107, st5 d 64 -> 2. Since D002: -44 ranks over 13 formats.)*
- `operator_note`: restriction (`code/restrict_index_xy.py`, `restrict_index.sh` for uu/ut/st/wt) of each new record seeds the n-1 format, and `fmm border` seeds n+1. Re-lift `no_reconstruction` offline with `--attempts 32` (about 4 s/file). Targets accept a 7th field `pdN` (per-job `PLUS_DENOM`).
- `d003_evidence`: after v114 (pd4) and v118 (pd0/pd32), uu9, uu10, sk8, ul8, sg6, kg6, sg7 and the F3 n=8 runs (kk8, uk8, ww8, sw8) are 0-hop walls under the fixed `kAdaptiveOverlap`.
- `v18_status`: all 5 D002 items built (cargo test 32/32); flips/s = v17; smoke details in `work/raw/v18.1-smoke.log`.
- `escalation`: `resolved` *(D003 issued 2026-12-05; walls below stay as the F5 targets)*
- `top_walls` (format, rank, failure stage):
  1. `kt8 126` (F2, `mod4`): walks reach 121 from `border(kt7)` and 123 from the kt9 restriction, but 0 `gen4` at 120..125 in ~920k tests (v124-v126; pd0 = pd4).
  2. `ug6`/`gt6 106 Z_T` (walk): `at-r-drop` to 105 makes 0 hops (v127-v128, pd0/pd4, s6/s8). `at-r` 106 gives `gen4` only at 106 (~70% `stuck_step_2`). ug7 from `border(ug6_r106)` = 176 relays only to 173 (record 164).
  3. Restriction-seed cascade exhausted: uu8/uu7/ul6/uw6/us7/uk7/kt8 seeds (+2..+6) never get below the record (v125/v126/v129). The `Z_T` relays sk8 226 and kt8 128 stall at 0 hops, and the sw7/sw8 relays at 0 hops since v124.
- `colab`: banned (user decision 2026-12-04); `colab usage` = 0 assignments.
- `cpu_note`: since v102, `at-r-drop` jobs pass `--lift-as <fmt>:<R-1>` and `--hensel-rank R-1`. v102 kt8 result: `skipped` 0 (was ~380k), and 10-15k rank-125 candidates tested per job (v101: ~2k R-1 tests). GPU speed is unchanged (~1.05e9 flips/s). `promote` now also refuses to overwrite a `results/` file with a candidate that is not strictly better (`rank-catalog.json` lags until the CI refresh).
- `handoff_note`: Operator runs `cycle_ops.py` summary / promote / launch only; no README edits, no nnz-only promotions while `mode: rank_hunt`.
