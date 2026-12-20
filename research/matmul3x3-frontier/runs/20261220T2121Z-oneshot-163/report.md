# Beam `GL_3(Z)^3` alignment and `one-shot <= 54` search on 163 `(19, 20, 21)` schemes

Date: 2026-12-20 UTC. Scope: lifted all 163 unique `(19, 20, 21)` `F_2` schemes from [found-19-20-21.jsonl](../20261220T2116Z-hunt19-pilot/results/found-19-20-21.jsonl), applied beam `GL_3(Z)^3` de Groote alignment toward `I_9`, and ran a bounded 120-second `one-shot <= 54` search on 16 cores.

## Command

```bash
work/target/release/hunt19 oneshot-163 120 16 401 work/hunt19/oneshot-163 runs/20261220T2116Z-hunt19-pilot/results/found-19-20-21.jsonl
```

## Results

* **Lifting:** `741` unique signed `Z` models from `163` `F_2` schemes.
* **Beam `GL_3(Z)^3` alignment** (36 elementary shears, `[-3, 3]` intermediates, beam width `8`, depth `10`, minimizing `(floor_std, l1_weight)`, returning best `[-2, 2]` state):
  * Runtime: **`0.64 s`** on 16 cores.
  * Aligned `std_floor` histogram: **`{54: 104, 55: 298, 56: 258, 57: 49, 58: 19, 59: 11, 60: 2}`** (`402 / 741 = 54.3%` at `<= 55`; `104` at **`54`**, down from `56..69` unaligned).
* **Bounded 120 s `one-shot <= 54` search** (seeded from top 128 aligned models, 16 cores, `dedup = 1M` FIFO):
  * `walks = 126,656`
  * `proposals = 129,695,744`
  * `shears_accepted = 1,852,153`
  * `evaluated = 93,771` exact `one-shot <= 54` solver calls (~781/s)
  * `best_floor = 54` (`slack = 0` at `target = 54`)
  * `best_oneshot = null` (0 hits `<= 54`).

## Interpretation and next step

* Beam `GL_3(Z)^3` alignment drops a large fraction of the lifted `(19, 20, 21)` family straight to `std_floor = 54` in under one second, but `floor = 54` leaves **zero slack** for `target = 54` (every leg must close purely from `I_9` with 0 helpers).
* To gain nonzero slack on non-`flat` components, the next discriminating experiment should hunt directly for **`std_floor <= 53`** after alignment (either pairing `plus/reduce` `F_2` jumps directly with fast `GL_3(Z)` alignment or using exact sparse `GL_3(Z)^3` unit-basis extraction instead of bounded depth-10 beam search).
