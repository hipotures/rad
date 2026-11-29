# Run 20261129T0925Z: Structured 6x6 upper-triangular product (`uu6`) — exact `Z_T` rank 50

Protocol: [`protocol.json`](protocol.json).
Independently verified `uu6` rank-50 `Z_T` scheme (`nnz = 435`): [`results/uu6_r50_zt.scheme.txt`](results/uu6_r50_zt.scheme.txt).

## Question

The ISSAC 2026 structured matrix multiplication catalog (`khoruzhii/flip-cpd`, `arXiv:2511.10786`) covers upper-triangular products `uuN` (`U * V -> W`, dims `n(n+1)/2`, naive rank `n(n+1)(n+2)/6`) only up to `n = 5` (`uu4 = 19`, `uu5 = 32`).
1. Does our GPU engine reproduce `uu5 = 32`?
2. What exact rank over `Z_T = {-1,0,1}` can we reach on uncharted `uu6` (naive rank **56**, recursive `2x2`-block-of-`3x3` bound **54**)?

## Measured results (RTX 4070 Ti, 60 SMs, `v9-lean`, `--flags 9 --walks 2880`)

| format | ring | start | seconds | policy | best rank | time to best | flips/s | outcome |
|---|---|---|---:|---|---:|---:|---:|---|
| `uu5` | F2 | naive (35) | 20 | P1000 PD4 S4 D2N5 | **32** | 0.54 s | 1.57e9 | matches ISSAC 2026 record |
| `uu5` | ZT | naive (35) | 20 | P2000 PD0 S6 D2N5 | **32** | 1.96 s | 0.92e9 | matches ISSAC 2026 record |
| `uu6` | F2 | naive (56) | 30 | P1000 PD4 S4 D2N5 | **50** | 16.27 s | 1.55e9 | passes `general_mod4 = true` |
| `uu6` | ZT | naive (56) | 60 | P5000 PD0 S6 D2N5 | **51** | 11.36 s | 0.87e9 | direct `Z_T` over `Z` |
| `uu6` | F2 + lift | F2 r50 | 30 | P1000 PD4 S4, `--harvest 50` | **50 (`Z_T`)** | 0.29 s | 1.55e9 | **2,978 exact `Z_T` rank-50 lifts** |
| `uu6` | F2 / ZT | r50 | 2×30 | S6 D2N5 | 50 | — | 1.53e9 / 0.86e9 | no 49 in 30 s |

## Verification

* `fmm verify` and an independent Python script checked all `21^3 = 9,261` tensor entries of `results/uu6_r50_zt.scheme.txt` (`uu6_r50_e811d04827a57b6f_zt`, 50 terms, `nnz = 435`, coefficients strictly in `{-1, 0, 1}`) over exact integer arithmetic: `0` mismatches.
* **Result:** Exact `Z_T` rank **50** for `6x6` upper-triangular multiplication (`uu6`), saving 6 multiplications over naive (56) and 4 over the `2x(3x3)` recursive block decomposition (54). Longer runs on RTX 4090 (or adding `ug6` TRMM / `gt6` SYRK) can test whether rank 49 or lower is reachable.
