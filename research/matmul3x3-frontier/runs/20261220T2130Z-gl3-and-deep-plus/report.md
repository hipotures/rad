# `GL_3(F_2)^3 × S_3` invariant check and `deep-plus` (rank 25/26 → 23) pilot

Date: 2026-12-20 UTC. Executed in parallel: (1) full-component `GL_3(F_2)^3 × S_3 × transpose` invariant classification across all 16 previously encountered `F_2` flip-graph components, and (2) bounded 120-second 14-core `deep-plus` (`23 → 25/26 → 23`) escape search.

## Part 1 — Full-component `GL_3(F_2)^3 × S_3 × transpose` invariants

Computing exact full-component multisets of sorted `(rank_A, rank_B, rank_C)` term-rank triples and sorted `(d_A, d_B, d_C)` profiles (strictly invariant under `GL_3(F_2)^3 × S_3 × transpose`) collapsed all **16** components into **exactly 2 invariant classes**:

| Invariant class | Component size | Distinct rank signatures | Hash | `d`-profile count | Members |
| --- | ---: | ---: | --- | ---: | --- |
| Class 0 | 10,560 | 10 | `8b9fcd43` | 15 | `flat`, `core`, `frontier_ring52`, and all 7 `floor53` components (`10` total) |
| Class 1 | 13,248 | 38 | `1c905e05` | 24 | all 6 `(19, 20, 21)` components from `found-19-20-21.jsonl` (`6` total) |

Thus the 7 newly discovered `10,560`-node components from `hunt-floor53` share the exact same invariant class as `flat`, `core`, and `frontier_ring52`, whereas the 6 `(19, 20, 21)` components belong to a genuinely distinct `13,248`-node invariant class.

## Part 2 — `deep-plus` (`23 → 25/26 → 23`, 14 cores, 120 s)

Command:

```bash
work/target/release/hunt19 deep-plus 120 14 601 work/hunt19/deep-plus runs/20261220T2116Z-hunt19-pilot/results/found-19-20-21.jsonl
```

* `walks = 80,832`, `attempts = 646,656`, `reduced = 411,433` back to rank 23 (0 drops below rank 23).
* `new_states = 15,452`, **`weird_comp_count = 14,998`** (size `!= 10,560`).
* Observed **26 distinct component-size buckets**:
  `{1: 5, 8: 2, 9: 3, 22: 9, 24: 22, 32: 14, 44: 18, 48: 46, 63: 4, 64: 75, 72: 87, 132: 28, 165: 1, 168: 1, 192: 185, 216: 4, 648: 1, 1024: 3, 1056: 679, 1485: 6, 1536: 48, 2043: 1, 2304: 795, 3072: 36, 10560: 454, 12000+: 12925}`.
* **`d59_count = 0`**, `min_f2_d = 60`, **`best_aligned_floor = 52`** (reached at `t = 40 s` after the 200-entry `discoveries.jsonl` cap had already filled).
* **`core_evals = 59,390`** (`core <= 50`), **`best_core = null`**, **`best_oneshot = null`**.
* First 200 saved discoveries in [discoveries.jsonl](results/discoveries.jsonl): `173` liftable / `27` unliftable (`1` size `216`, `1` size `2304`, `198` size `12000+` capped before `13,248`); `min_z_d = 60` (`55` entries), `best_aligned_floor = 54` (`32` entries).

## Limitations and next step

* The 200-line cap on `discoveries.jsonl` filled within ~2 s before the `aligned_floor = 52` hit at `t = 40 s` and before most rare small-component sizes (`1..3072`) were recorded.
* Raising the BFS cap above `13,248` and saving **only** (a) distinct `comp_size ∉ {10560, 13248}`, (b) `d_F2 <= 59`, or (c) `best_aligned_floor <= 52` would preserve every truly novel class and the `floor = 52` witness cleanly.
* No circuit improving `one-shot <= 54` or `core <= 50` was found.
