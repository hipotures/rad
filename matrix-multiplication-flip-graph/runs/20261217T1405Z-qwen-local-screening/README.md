# Campaign `20261217T1405Z-qwen-local-screening`

Short-cycle flip-graph screening on the local **RTX 4070 Ti** (the remote RTX 4090 was not used).
Independent campaign: it does not restart the historical D010 operator loop and does not edit
`collab/DIRECTIVE.md` / `collab/STATUS.md`.

**Status: completed 2026-12-17.** Read [`summary.md`](summary.md) for results and conclusions.

| File | Content |
| --- | --- |
| [`GOAL.md`](GOAL.md) | brief, success criteria, constraints |
| [`protocol.json`](protocol.json) | pinned binary and source, GPU, flag decomposition, all trial parameters, recorded incompatibilities, runtime limitations |
| [`summary.md`](summary.md) | measured results per wave, interpretation, limitations, execution anomalies, next step |
| [`reproduce.md`](reproduce.md) | exact commands, prerequisites, expected checks |
| [`hypothesis_multi_term_transformation.md`](hypothesis_multi_term_transformation.md) | `B' = B M`, `C' = C M^-T` design note: what already exists in the repo, invariants, controlled experiment |
| `results/final_metrics.json` | aggregated Wave 1 policy table, run-to-run reproducibility, Wave 2b paired comparisons and equivariance test |
| `results/wave1_trials_rerun.jsonl`, `results/wave1_trials_first_run.jsonl` | per-trial engine counters |
| `results/wave1_stats_first_run.json` | aggregate of all 12 trials of the first Wave 1 run (its per-trial file was partly lost, see `summary.md` §8) |
| `results/phase0_probe_v25.jsonl` | flag-support probe of policies 9 / 1597 / 132669 |
| `results/policy_choice.json` | deterministic rule and outcome of the Wave 1 -> Wave 2b policy choice |
| `results/binary_equivalence.jsonl` | campaign binary vs isolated rebuild of the newer source commit |
| `results/wave2_transform_stats.json`, `results/wave2_transforms_accepted.jsonl` | exact stabilizer enumeration: counts per group-element class and all accepted ternary endpoints |
| `results/seeds/` | six double-verified rank-preserving transformed seeds (`fmm verify-struct` + `catalog/verify.py`) |
| `code/` | trial runner, probe, Wave 1/2 drivers, transform checker (exact, engine-free), aggregator |

Raw logs, all 2934 enumerated candidates and per-trial output directories live in the ignored
`work/qwen-local-screening/` directory (see `results/wave2_transform_stats.json` for the raw-log
path). Nothing there is required to reproduce the published conclusions.

## Headline results

* No characteristic-zero rank reduction in 40 seeded trials (24 x 30 s + 16 x 45 s) started from catalog
  records — negative result, recorded with verification. ~27.6 min GPU total on the RTX 4070 Ti.
* Policy B/C doubles the reduction rate per flip on `kk5` (47.6k -> 95.8k per 1e9 flips), cuts probe
  misses 5.6x and removes resets; on `ul6` the same policies are ~4-5% worse per flip. Anchor Drift
  adds nothing measurable over B.
* The exact tensor-preserving action `(A,B) -> (A P, P^-1 B)` yields verified alternative ternary
  seeds: 13/30 elementary shears for `uu6`, 4/42 for `ug7`, plus 94 products of two shears.
* Rank-preserving rewrites reduce coefficient sparsity for free: `uu6` nnz 425 -> 394,
  `ug7` 3023 -> 2913 (`mismatches=0` under both verifiers) — Track 2 material, not promoted into the
  rank catalog.
