# v2 bounded pilot and F_2 vs Z evaluation

Date: 2026-12-20 UTC. Scope: bounded validation and pilot comparison after fixing the four v1 search defects (target-capped solver, unfrozen unimodular bases in `core`, global dedup + elite pool + longer walks, and split move graphs). No long unattended campaign was launched.

## F_2 vs signed Z inner-loop evaluation (`core 50`)

A controlled 20,000-proposal Python comparison starting from the three seeds (`flat`, `core`, `alt`, with initial `d_A + d_B + d_C` equal to `60`, `61`, `61` respectively) showed:

| Representation | Runtime (Python) | Valid flips | Unique schemes | Min `d_A+d_B+d_C` | Unique with `d<=60` | Unique with `d<=61` |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Signed `Z` (`[-2, 2]`) | 15.02 s | 14,250 | 12,260 | 60 | 13 | 324 |
| Binary `F_2` (bitmask XOR) | 0.58 s | 20,000 | 10,723 | 60 | 106 | 1,205 |

On an additional downhill `F_2` run (200,000 proposals, 8,181 unique schemes), 127/127 checked `d=60` schemes and 100/100 checked `d=61` schemes passed mod-4 consistency with 1–9 free sign bits, and 80/80 checked `d<=60` schemes lifted to exact `Z` decompositions (all 729 integer equations). Based on this 26x inner-loop speedup, 8.2x higher yield at `d<=60`, zero coefficient-blowup rejections, and exact sign-orbit enumeration via `ring51/lift.rs`, `core` mode uses `F_2` flips + `ring51/lift.rs` + deterministic unimodular target-basis solving (`core_solve.rs`).

## Verification

* `cargo test --release --locked --manifest-path code/Cargo.toml`: 6/6 passed in 9.43 s with zero warnings.
* `code/test.sh`:
  * `one-shot`: 5+27 walk restart (2 then 4 threads) matched 32 uninterrupted walks (1 thread) byte-for-byte in both `checkpoint.json` and `dedup.bin`.
  * `core`: 2+2 walk restart (2 then 4 threads) matched 4 uninterrupted walks (1 thread) byte-for-byte in both `checkpoint.json` and `dedup.bin`.
  * Baselines verified by both Rust `frontier verify` and Python `code/check.py` (exact integer Bareiss determinant): `one-shot` = 55 (`[14, 14, 13] + 14`), `core` = 51 (`[11, 13, 13] + 14`).
  * `core 53` hit `cost-52.json` (`[13, 13, 12] + 14`) on walk 0 using a target basis distinct from all seeds and exited immediately with `met=true`.
  * Non-seed unimodular `core` basis certificate passed both `code/check.py` and `frontier verify` and was rejected by `one-shot`.
  * Non-unimodular basis (`|det(B)| != 1`) was rejected by both `code/check.py` and `frontier verify`.
  * `STOP` handling passed without advancing `checkpoint.json`.
  * All 7 generated telemetry experiments passed `/home/user/.local/libexec/machina-visualis/mv-protocol`.

## Bounded v2 pilot vs stopped v1 runs

Commands executed sequentially on isolated directories (`--seed 101`):

* `work/target/release/frontier one-shot 54 work/pilot-v2-one-shot-54 --threads 10 --seed 101 --seconds 45`
* `work/target/release/frontier core 50 work/pilot-v2-core-50 --threads 6 --seed 101 --seconds 45`

| Metric | v1 `one-shot 55` (stopped) | v2 `one-shot 54` (45 s) | v1 `core 50` (stopped) | v2 `core 50` (gen 0, 81 s wall) |
| --- | ---: | ---: | ---: | ---: |
| Walks (steps/walk) | 1,803,488 (128) | 30,880 (1,024) | 92,064 (128) | 32 (1,024) |
| Proposals | 230,846,464 | 31,621,120 | 11,784,192 | 32,768 |
| Accepted | 49,765,741 (21.6%) | 13,741,747 (43.5%) | 2,944,297 (25.0%) | 23,756 (72.5%) |
| Global unique | not tracked | 18,978,693 (1M FIFO cap) | not tracked | 12,565 (`F_2`) |
| Global duplicates | not tracked | 13,901 | not tracked | 13,646 (same-gen overlap) |
| Shears proposed / accepted | 0 / 0 | 3,673,461 / 522,160 (14.2%) | n/a | n/a |
| `F_2` lifts ok / fail / models | n/a | n/a | n/a | 23,121 / 0 / 1,876,574 |
| Exact solver evaluations | 50,066,667 (21.7%) | 114,099 (0.60% of unique) | 8,024,643 | 1,716,126 signed orbits |
| Wasted solves (`> target`) | 161,070 (all cost 56) | 0 | 1,331,092 (costs 51–56) | 0 |
| Min metric | not tracked | `floor = 52` | not tracked | `d_F2 = 60`, `d_Z = 60` |
| Elite pool | none | 128 (10 profiles) | none | 16 (`(20, 20, 20)`) |
| Throughput | ~642 walks/s (4t) | 683 walks/s (~703k prop/s, 10t) | ~128k prop/s | ~21.2k lifted Z models/s (6t) |

## Limitations and notes

1. **FIFO dedup cap:** `dedup.bin` keeps the most recent 1,000,000 canonical 64-bit hashes (8 MB). In fast `one-shot` runs exceeding 1M unique schemes, `global_unique` counts insertions that were not present in the rolling 1M window rather than exact lifetime uniqueness.
2. **Generation boundary latency in `core`:** Because `BATCH_SIZE = 32` is used to preserve exact cross-thread determinism, `core 50` finished generation 0 in ~81 s wall time even with `--seconds 45`. Same-generation overlap lifted 23,121 `F_2` schemes for 12,565 globally unique ones inside generation 0; subsequent generations filter committed hashes before lifting.
3. **High orbit multiplicity in `core`:** Each lifted `F_2` scheme produced an average of 81 signed orbits (1,876,574 total), and 91.4% passed `d_Z <= 63`. Adding a per-scheme orbit priority or reducing `BATCH_SIZE` (e.g., 8 or 16) would shorten checkpoint/stop latency and reduce intra-generation overlap before a long campaign.
4. **Core elite diversity:** After generation 0 all 16 `core` elite slots were filled by `(20, 20, 20)` (`MAX_PER_PROFILE = 16`). Increasing `MAX_LOCAL_ELITES` or accepting diverse `d=60/61` profiles into the elite pool would broaden starting points in longer runs.
5. **No improvement found:** Neither bounded pilot found a circuit at or below target (`one-shot <= 54` or `core <= 50`).
