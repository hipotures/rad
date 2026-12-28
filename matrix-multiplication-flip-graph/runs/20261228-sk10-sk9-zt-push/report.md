# RTX 4090 `sk10 < 420` & `sk9 < 312` Ternary ($\mathbb{Z}_T$) Campaign

- **Session:** `sk10-sk9-zt-push-20261228` (`f84892f4-8073-48df-a3be-9e2e3d895bae`, `CLOSED`)
- **Date (UTC):** 2026-12-28
- **Hardware / Queue:** `gpu` (RTX 4090), `a2` queue `gpu0`, profile `gpu-session`, sequential `4 × 1200s`
- **Binary:** `work/builds/cargo-v25/release/fmm` (prebuilt, no recompile)

## Results Summary

| Step | Run ID | Format | Ring | Flags / Walks / Slack | Start → Best | Wall / Kernel (s) | Harvest Unique | Lift Tested | Mod4 / Ternary | Lifted $\mathbb{Z}_T$ | Prior $\mathbb{Z}_T$ | New $\mathbb{Z}_T$ |
|---:|---|---|---|---|---|---:|---:|---:|---|---:|---:|---|
| 1 | `e1030cc4` | `sk10` | `F2` | `199791` / `4096` / `12` | `420 → 418` | `1432.3 / 856.1` | `1,222` | `474` | `470 / 333` | **331** (`15` @ 418, `316` @ 419) | `420` | **`418` (−2)** |
| 2 | `03832532` | `sk9` | `F2` | `199791` / `4096` / `12` | `312 → 310` | `1554.3 / 981.8` | `2,149` | `2,054` | `2,014 / 1,431` | **1,425** (`61` @ 310, `1,364` @ 311) | `312` | **`310` (−2)** |
| 3 | `226cf410` | `sk10` | `ZT` | `314941` / `1024` / `16` | `420 → 420` | `1200.5 / 1200.4` | — | — | — | — | `420` | unchanged (`420`) |
| 4 | `c5fbfcb9` | `sk9` | `ZT` | `314941` / `1024` / `16` | `312 → 312` | `1204.6 / 1204.5` | — | — | — | — | `312` | unchanged (`312`) |

## Promoted & Doubly Verified Winners

Both promoted witnesses were independently verified with the Rust verifier (`fmm verify-struct`) and the zero-dependency Python exact integer evaluator (`code/verify_ternary_records_indep.py`):

- **`runs/20261129T1003Z-structured-formats-n6/results/sk10_r418_zt.scheme.txt`** — sparsest of 15 verified rank-418 $\mathbb{Z}_T$ lifts (`sk10_r418_f1536f2f25c06ed4_zt.scheme.txt`): `op=sk n=10 rank=418 nnz=5413 denominators=[1] maxden=1 lcmden=1 alphabet=[-1, 0, 1] checked_entries=247500 nonzero_targets=900 mismatches=0`.
- **`runs/20261129T1003Z-structured-formats-n6/results/sk9_r310_zt.scheme.txt`** — sparsest of 61 verified rank-310 $\mathbb{Z}_T$ lifts (`sk9_r310_cfce683a97d84a6e_zt.scheme.txt`): `op=sk n=9 rank=310 nnz=3854 denominators=[1] maxden=1 lcmden=1 alphabet=[-1, 0, 1] checked_entries=131220 nonzero_targets=648 mismatches=0`.

## Key Takeaway & Next Step

F2 flip-graph search with live Hensel lifting (`flags=199791`, `4096w`, `slack=12`) decisively outperformed direct $\mathbb{Z}_T$ kTabu (`flags=314941`, `1024w`, `slack=16`) on both targets, yielding 15 verified `sk10=418` and 61 verified `sk9=310` $\mathbb{Z}_T$ lifts in 20 minutes each while direct $\mathbb{Z}_T$ produced 0 drops. Both basins remain actively productive (`748` harvested `sk10` candidates and `95` harvested `sk9` candidates were still queued at wall-clock stop); re-seeding F2 + live Hensel directly from the new `sk10_r418_zt` and `sk9_r310_zt` incumbents (with `--harvest 417` and `--harvest 309`) is the highest-leverage next wave.
