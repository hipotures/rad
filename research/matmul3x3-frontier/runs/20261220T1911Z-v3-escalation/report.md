# v3 stagnation detection and sequential core escalation

Date: 2026-12-20 UTC. Scope: exact diagnosis of the v2 `core 50` stall, implementation of automatic stagnation detection, and sequential 4-stage escalation (`f2_flips -> f2_plus_reduce -> extra_f2_seeds -> z_nonbinary`). The live `one-shot 54` process (`PID 58235`, `work/frontier-one-shot-54-2`) was left untouched.

## Exact `F_2` flip-graph closure of the v2 seeds

A full exact BFS over pure `F_2` flips from `{flat, core, alt}` completed in 0.89 s:

* `core` and `alt` are identical mod 2 (`core == alt`).
* `component(flat)` has exactly **10,560** states (`d<=63`: 6,784; `d>=64`: 3,776).
* `component(core)` (= `alt`) is disjoint from `component(flat)` and also has exactly **10,560** states with the identical `d_F2` histogram `[(60, 64), (61, 720), (62, 2400), (63, 3600), (64, 2688), (65, 960), (66, 128)]`.
* Union size: **21,120**. The stopped v2 `core 50` run (`seed 2`) had `global_unique = 21,120` with `dedup_len = 21,120 / 1,000,000` (zero FIFO evictions) and evaluated `2,004,970` lifted signed `Z` orbits with `0` hits `<= 50`. By pigeonhole, pure `F_2` flips from `{flat, core, alt}` were 100% exhausted.

## Additional verified `F_2` seed components

Saved in `fixtures/extra_f2_seeds.txt` (verified at load time against all 729 `F_2` equations):

* `frontier_ring52` (from `../i19w225c4efh-ring52/fixtures/frontier.bits`): disjoint component of size **10,560** (`d_F2 = 60` seed, identical `d` histogram).
* `laderman_1976` (Laderman 1976, Bull. AMS 82(1):126–128, verified 729/729 exact integer equations): rigid isolated vertex in the pure `F_2` flip graph (`component size = 1`, `d_F2 = 69`), requiring `plus`/`reduce` to move.

## Verification

* `cargo test --release --locked --manifest-path code/Cargo.toml`: **8/8 passed** in 10.48 s (including `plus_f2`, `reduce_f2`, `plus_jump_f2`, `extra_f2_seeds`, domain-separated `hash_z`/`hash_f2`, sequential `CoreStage::next()`, and determinism across stages 1–3).
* `code/test.sh`: passed byte-for-byte `checkpoint.json` and `dedup.bin` determinism checks for both modes, baseline and unimodular/non-unimodular basis checks, `core 53` hit (`cost-52.json`), `STOP`, and `mv-protocol` validation of all 8 telemetry experiments.
* Clean release build (`cargo build --release --locked`) finished with **0 warnings**.

## Bounded 32-walk smoke pilots (6 threads, `target = 50`, isolated `work/pilot-v3-*`)

| Stage | `global_unique` | `global_duplicates` | `plus` (att / red / esc) | `lifted` (ok / fail / models) | `evaluated` | `best_metric` | `elites` |
| --- | ---: | ---: | --- | --- | ---: | ---: | ---: |
| 1 `f2_plus_reduce` | 9,343 | 13,334 | 637 / 505 / 482 | 21,752 / **11** / 1,669,036 | 1,580,758 | `60` (`F_2`/`Z`) | 16 |
| 2 `extra_f2_seeds` | 4,559 | 7,009 | 16,709 / 11,790 / 249 | 11,122 / 0 / 587,184 | 569,448 | `60` (`F_2`/`Z`) | 11 |
| 3 `z_nonbinary` | 20,967 | 67 | n/a | n/a (direct `Z`) | 13,609 | `60` (`Z`) | 51 |

`lifted_fail = 11` in Stage 1 confirms that `plus`/`reduce` escaped the original two components (which had 0 lift failures across 28,918 lifts in v2). No `<= 50` circuit was found in these 32-walk smoke tests.
