# 5-minute `deep-plus` (rank `25/26 → 23`, BFS cap `20,000`) class census

Date: 2026-12-20 UTC. Scope: bounded 300-second 16-core `deep-plus` campaign with raised BFS cap (`20,000`), filtering out both known classes (`10,560`, `13,248`), saving up to 5 liftable reps (and 1 unliftable rep) per novel component size in `classes.jsonl`, all `d_F2 <= 59` in `d59.jsonl`, all `aligned_floor <= 52` in `floor52.jsonl`, and any `core = 51` outside `{10560, 13248}`.

## Command

```bash
work/target/release/hunt19 deep-plus 300 16 701 work/hunt19/deep-plus-5m runs/20261220T2116Z-hunt19-pilot/results/found-19-20-21.jsonl
```

## Summary metrics

* `walks = 290,432`, `attempts = 2,323,456`, **`reduced = 1,474,210`** back to rank 23 (0 drops below rank 23).
* `new_states = 27,464`, `novel_size_count = 8,113` (outside `{10560, 13248}`).
* **0 components exceeded `13,248`** (BFS cap `20,000` never saturated).
* `saved_classes = 179` (`158` liftable, `21` unliftable) across **36 novel component sizes** (`34` liftable sizes + `2` unliftable-only sizes: `3`, `2043`).
* **`saved_d59 = 0`** (`min_f2_d = 60`), **`saved_novel_core51 = 0`**, **`core_evals = 36,408`**, **`best_core = null`**, **`best_oneshot = null`**.
* `saved_floor52 = 3` (all 3 in `comp_size = 10,560`, Class 0, `f2_d = 60`, `min_z_d = 60`).

## Exact invariant classification and size–`d_F2` scaling

Exact full-component `GL_3(F_2)^3 × S_3 × transpose` invariant hashing over all saved liftable novel components with `size <= 3,100` yielded **45 distinct invariant classes** (in addition to `4,096`, `10,560`, and `13,248`), revealing a striking monotonic scaling law between flip-graph component size and minimum `d_F2`:

| Component size range | Minimum `d_F2` observed | Best aligned `std_floor` |
| ---: | ---: | ---: |
| `1` (rigid, incl. Laderman) | 69 | 56 |
| `8–9` | 67 | 61–63 |
| `22–32` | 66 | 59–62 |
| `44–96` | 65 | 58–60 |
| `128–216` | 64 | 58–59 |
| `256–648` | 63 | 56–59 |
| `864–1,536` | 62 | 56–58 |
| `2,304–3,072` | 61 | 55 |
| `4,096` (`[20, 20, 20]`, newly found) | 60 | 55 |
| `10,560` (Class 0: `flat`/`core`/`frontier_ring52`) | 60 | 52 |
| `13,248` (Class 1: `(19, 20, 21)`) | 60 | 54 |

## Recommendation

**Do not launch a long blind `deep-plus` run at rank `25/26`.** Over 1.47M reduced rank-23 schemes produced 0 hits at `d_F2 <= 59`, 0 `novel_core51` witnesses outside `{10560, 13248}`, and 0 components larger than `13,248`. Every component with `size <= 3,072` stayed at `min_d_F2 >= 61`. Meaningful follow-ups are (1) targeted deep search on the newly found liftable **`4,096`-node `d = 60` class** in [classes.jsonl](results/classes.jsonl) (and verifying whether any other `size >= 4,096` class exists), or (2) moving beyond binary `F_2` lifts to genuinely non-binary integer `T_{3,3,3}` decompositions from external catalogs.
