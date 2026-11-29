# Run 20261129T0915Z: Octonion rank-24 attack (F3 + 3-adic lift), 16 orbits on RTX 4090 — negative result

Protocol: [`protocol.json`](protocol.json). Script: [`../../code/octonion_r24_attack.sh`](../../code/octonion_r24_attack.sh).
Raw per-start summaries: [`results/summary.jsonl`](results/summary.jsonl); full log: [`results/oct-r24-attack.log`](results/oct-r24-attack.log).
Starts: [`starts/`](starts/) (16 liftable rank-25 `F3` schemes from run 20261129T0855Z).

## Question

Starting from 16 structurally diverse, exactly liftable (over `Z[1/2]`) rank-25 octonion multiplication schemes, does the `F3` flip-graph walk (with `--harvest 24` 3-adic lifting enabled) reach rank 24, which would beat Jain's certified real upper bound of 25 (arXiv:2608.16649)?

## Setup (as executed on `gpu-new`, RTX 4090, 128 SMs, `fmm` build `v9-f3`)

16 starts x 120 s, alternating two escape policies (1.000 wave each):

| policy | starts | walks | plateau | plus-denom | slack | slots |
|---|---|---:|---:|---:|---:|---:|
| T1 | even-indexed (0,2,...,14) | 4096 | 100 | 4 | 6 | 1 |
| T2 | odd-indexed (1,3,...,15) | 3584 | 200 | 2 | 10 | 2 |

`--ring F3 --harvest 24 --lift-threads 12`, seeds 700+index. Server repo was at commit `ba2fc51ba`, clean tree; no other `fmm` process ran during the attack.

## Measured result

* **Best rank in all 16 runs: 25** (never 24). `harvest_unique = 0` for every start, i.e. not a single `F3` scheme of rank <= 24 (liftable or not) was observed, so the lifter had nothing to test.
* Totals over the 16 runs: **3.456e12 flips** (T1 ~1.88e9 flips/s, T2 ~1.76e9 flips/s), **6.0e10 plus moves**, **22.3 million** basin exits (resets).

## Interpretation (not established facts)

* Within this budget (about 32 minutes on one RTX 4090, 16 starts x 120 s each), none of the 16 sampled rank-25 starts connects to a rank-24 `F3` scheme. This is a negative result for the tested starts/policies only; it is **not** evidence that `R_Q(T_O) = 25`.
* Contrast: in run 20261129T0840Z, `F3` descents from a `Z_T` rank-30 start reached rank 21 mod 3, but those ranks were not liftable (split-octonion-type solutions). From the *liftable* rank-25 basins here, no rank <= 24 `F3` scheme was seen at all. Hypothesis (untested): the liftable rank-25 schemes lie in a region of the `F3` flip graph that is separated from the lower-rank, non-liftable `F3` region at these plus/slack settings.

## Limitations

* Only 16 starts (304 distinct weight signatures exist among the 472 lifted rank-25 schemes), 120 s each, two policies.
* `--harvest 24` only sees schemes whose rank is <= 24 *while walking*; a rank-24 solution reachable only through longer excursions (slack > 10) was not tested.

## Suggested next steps

1. Larger slack (12-16) with `--plus-denom 2` on a few starts, longer runs (>= 10 min each), more of the 304 signatures.
2. Check whether any `F3` rank-24 scheme exists at all that is *not* the split-octonion branch (e.g. harvest rank 21-24 `F3` schemes from the earlier descent and test their 3-adic liftability per 3-adic sheet).
