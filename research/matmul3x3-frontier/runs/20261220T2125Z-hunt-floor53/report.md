# `hunt-floor53`: `F_2` `plus/reduce` paired with beam `GL_3(Z)^3` alignment

Date: 2026-12-20 UTC. Scope: bounded 120-second 16-core experiment pairing Kauers–Moosbauer `plus/reduce` jumps over `F_2` with fast beam `GL_3(Z)^3` de Groote alignment targeting `std_floor <= 53` outside `component(flat)`.

## Command

```bash
work/target/release/hunt19 hunt-floor53 120 16 501 work/hunt19/floor53 runs/20261220T2116Z-hunt19-pilot/results/found-19-20-21.jsonl
```

## Results

* `walks = 1,178,432`, `proposals = 452,517,888`, `plus_jumps = 9,187,048`, `dedup_len = 226,038`.
* Lifted `d_F2 <= 60` schemes: `609` ok / `160` fail.
* Beam-aligned signed `Z` models (`[-3, 3]` intermediates, width `4`, depth `8`): `4,154` total (`4,082` outside `component(flat)`).
* Aligned `std_floor` histogram:
  `{"52": 15, "53": 100, "54": 599, "55": 1319, "56": 1149, "57": 521, "58": 329, "59": 101, "60": 21}`.
* **`floor_le53_outside_flat = 115`**, **`floor_le52_outside_flat = 15`**, **`saved_floor53 = 54`** unique aligned `Z` models in [floor53.jsonl](results/floor53.jsonl).
* **`best_oneshot = null`** (no `one-shot <= 54` hit).

## Independent verification of the 54 saved models

* **729/729 exact integer equations:** **54 / 54 passed**.
* **Exact `F_2` flip-graph components:** the 54 models belong to **7 distinct `F_2` flip-graph components**, all disjoint from `flat`, `core`, and `frontier_ring52`, and **every single one has exact size `10,560`** (with `f2_profile = (20, 20, 20)`). `3` saved models sit at `std_floor = 52` (two in `new_comp[1]`, one in `new_comp[3]`), and `51` sit at `std_floor = 53`.
* **`one-shot` exact leg-cost distribution** (`max_h = 3` per leg, `fuel = 250` in Python replay):
  `[(55, 1), (56, 2), (57, 8), (58, 10), (59, 14), (60, 10), (61, 2), (62, 3)]`.
  Model `idx=7` (`std_floor = 52`) reproduced **`one-shot = 55`** (`[(13, 14), (13, 14), (12, 13)] + 14 = 55`).

## Limitations and observation

* All 7 newly visited `F_2` flip-graph components—plus `flat`, `core`, and `frontier_ring52`—share the exact same size `10,560`. Because `GL_3(F_2)^3` equivalence was **not** tested, these 7 components may be `GL_3(F_2)^3` (or even `GL_3(Z)^3`) images of the same underlying tensor class rather than inequivalent rank-23 algorithms.
* All 54 models were discovered within the first ~10 s; the remaining 110 s continued growing `dedup_len` (`120k → 226k`) without finding a new liftable `d_F2 <= 60` model or `one-shot <= 54`.
* No circuit improving `one-shot <= 54` was found.
