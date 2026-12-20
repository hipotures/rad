# 3-lane `(19, 20, 21)` bounded pilot

Date: 2026-12-20 UTC. Scope: stopped both plateaued v2/v3 runs cleanly via `STOP` and ran a simultaneous 90-second 3-lane pilot (`6 + 5 + 5 = 16` cores) focused on the newly discovered `(19, 20, 21)` `F_2` family from `work/frontier-core-50-3/checkpoint.json`.

## Stopped baseline runs (negative evidence)

| Run | Mode / Target | Final walks | Exact solver evaluations | Best metric | Hits |
| --- | --- | ---: | ---: | --- | ---: |
| `work/frontier-one-shot-54-2` | `one-shot <= 54` (v2, 10t) | 6,020,480 | 45,934,632 | `floor = 52` | 0 |
| `work/frontier-core-50-3` | `core <= 50` (v3, 6t, started stage 1) | 640,000 | 203,829,746 | `d_F2 = 60`, `d_Z = 60` | 0 |

From `work/frontier-core-50-3/checkpoint.json` (`core_elites`): 21 of 96 `(19, 20, 21)` `F_2` schemes passed mod-4 lifting (`free <= 7`, at most 127 upper-bound `Z` orbits total; 13 lifted to `d_Z = 60`, 8 to `d_Z = 61`). Their unaligned initial `std_floor` ranged from `56` to `69`.

## Simultaneous 90 s 3-lane pilot (`hunt19`, 16 cores)

Commands (all executed in parallel, `--seconds 90`):

* Lane A (`6t`, seed `301`): `work/target/release/hunt19 f2-hunt 90 6 301 work/hunt19/lane-a work/hunt19/seeds_19.json`
* Lane B (`5t`, seed `302`): `work/target/release/hunt19 oneshot-19 90 5 302 work/hunt19/lane-b work/hunt19/seeds_19.json`
* Lane C (`5t`, seed `303`): `work/target/release/hunt19 core-deep 90 5 303 work/hunt19/lane-c work/hunt19/seeds_19.json`

| Lane | Threads | Key volume | Discovery / Metric | Exact evals | Hits |
| --- | ---: | --- | --- | ---: | ---: |
| A `f2-hunt` | 6 | 392,576 walks, 201.0M props, 4.89M `plus/reduce`, 171,257 deduped `F_2` | **163 unique liftable `(19, 20, 21)`** (142 strictly new; 85 lift to `d_Z = 60`, 741 `Z` orbits); `d59_unique = 0`, `min_f2_d = 60` | 4,107 (`core <= 50`) | 0 |
| B `oneshot-19` | 5 | 36,800 walks, 37.7M props, 543,187 shears accepted, 1M deduped `Z` | Greedy `GL_3(Z)^3` de Groote alignment dropped `std_floor` from **`56..69` → `54`** | 22,430 (`one-shot <= 54`) | 0 |
| C `core-deep` | 5 | Pass 1: 105 orbits; Pass 2: 523,648 walks, 4,836 `F_2` (`d<=61`) | `new51_unique = 0`, **`two_zero_leg_d60 = 0`** (no `(3, 0, 0)`-eligible candidates found) | 12,502 (`d_Z <= 61`) | 0 |

## Artifacts and takeaways

* Retained durable catalog: [found-19-20-21.jsonl](results/found-19-20-21.jsonl) (163 liftable `(19, 20, 21)` `F_2` schemes, 54,136 bytes, 741 total `Z` orbits).
* **Lane A (`f2-hunt`)** was productive in the first 10 s (finding all 163 unique liftable `(19, 20, 21)` schemes, 142 beyond the initial 21), then plateaued on `p19_liftable` while still steadily increasing `dedup_len` (`119k → 171k`). No `d_F2 <= 59` scheme was found.
* **Lane B (`oneshot-19`)** is the most promising follow-up: simple greedy `GL_3(Z)^3` shears alone reduced unaligned `(19, 20, 21)` `std_floor` from `56..69` down to **`54`** on just the initial 21 seeds. Running Lane B on the expanded **163-scheme** catalog (with `S_3` leg/axis permutations and/or allowing temporary `[-3, 3]` shears during alignment) is the highest-value next experiment.
* **Lane C (`core-deep`)** showed `0` `two_zero_leg_d60` candidates and `0` `cost = 51` witnesses across all 12,502 checked `d_Z <= 61` models, making bounded single-leg 3-helper search low-yield in this neighborhood.
* No circuit improving `one-shot <= 54` or `core <= 50` was found.
