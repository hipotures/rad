# Run 20261129T0810Z: Octonion (`T_O`, 8x8x8) ZT GPU reconnaissance

Protocol: [`protocol.json`](protocol.json). Verified rank-30 ZT scheme: [`results/oct_r30_77d7c0d5ab1fa2d5.scheme.txt`](results/oct_r30_77d7c0d5ab1fa2d5.scheme.txt).

## Question

1. What does Jain's rank-25 octonion certificate (`arXiv:2608.16649`, `hxrdxkxvxd/octonion-rank`) look like?
2. How far does our existing `Z_T = {-1,0,1}` GPU flip-graph engine (`v9-lean`) descend on the exact Cayley–Dickson octonion multiplication tensor `T_O` (naive rank 64) relative to the classical explicit upper bound of **30** (Cariow–Cariowa) and Jain's certified real upper bound of **25**?

## Reference inspection (`hxrdxkxvxd/octonion-rank`)

* `OctoRank/Oct18Table.lean` defines `e_i * e_j = octoSign[i][j] * e_{i ^ j}` for `0 <= i, j < 8`, checked against Cayley–Dickson doubling and exact norm multiplicativity `N(xy) = N(x)N(y)`. We implemented the identical table as `Format::Octonion` (`oct`) in `code/fmm/rs/scheme.rs` and verified it with the same integer witnesses in `octonion_table_and_scheme`.
* `certs/rank25_cert/A.csv` contains generic double-precision real entries (e.g. `-1.285802e-02`, `6.080200e-02`, ...), consistent with a continuous real optimization solution certified by Krawczyk rather than a sparse integer/ternary scheme.
* Note on F2: reducing `T_O` mod 2 erases all signs (`-1 == +1`), collapsing octonions to the commutative group algebra `F2[Z_2^3]`; therefore F2 flip-graph search is not directly informative for `T_O` over `Z` or `R`.

## Measured results (RTX 4070 Ti, 60 SMs, `v9-lean`, `--flags 9 --walks 2880 --launch-steps 50000`)

| run | start | seconds | plateau | plus-denom | slack | pool | best ZT rank | time to best | flips | misses | flips/s |
|---|---|---:|---:|---:|---:|---|---:|---:|---:|---:|---:|
| smoke | naive (64) | 30 | 50000 | 0 | 4 | off | 35 | 2.47 s | 1.78e10 | 4.87e8 | 0.59e9 |
| sweep A | naive (64) | 20 | 2000 | 0 | 4 | off | 34 | 9.11 s | 1.20e10 | 2.78e8 | 0.59e9 |
| sweep B | naive (64) | 20 | 5000 | 0 | 6 | off | 32 | 15.32 s | 1.22e10 | 2.93e8 | 0.61e9 |
| **sweep C** | naive (64) | 20 | 1000 | 0 | 8 | D2 N5 | **30** | **2.35 s** | 1.12e10 | 1.87e9 | 0.56e9 |
| sweep D | naive (64) | 20 | 500 | 4 | 6 | off | 34 | 15.48 s | 1.28e10 | 2.01e8 | 0.64e9 |
| **push R1** | naive (64) | 60 | 1000 | 0 | 10 | D2 N5 | **30** | **3.05 s** | 1.46e10 | 1.42e10 | 0.24e9 |
| push R2 | naive (64) | 60 | 2000 | 0 | 12 | D3 N10 | 32 | 35.82 s | 3.32e10 | 1.62e9 | 0.55e9 |
| escape E1 | r30 (`77d7c0d5`) | 30 | 200 | 4 | 12 | off | 30 | — | 1.53e10 | 2.27e9 | 0.51e9 |
| escape E2 | r30 (`77d7c0d5`) | 30 | 500 | 0 | 16 | off | 30 | — | 1.65e10 | 2.60e9 | 0.55e9 |

## Interpretation

* **Established:** Direct `Z_T` GPU flip-graph search reliably reaches **rank 30** (exact over `Z`, verified by Brent equations) from the naive rank-64 octonion scheme in **2.3–3.1 seconds** on a single RTX 4070 Ti once `plateau` is lowered to 1000 with `slack >= 8` and elite pooling (`D2 N5`). Two independent seeds (`4` and `10`) produced distinct verified rank-30 schemes (`77d7c0d5ab1fa2d5` and `14695902967e933c`).
* **Established:** Across ~1.45e11 total ZT flips (including 4.14e8 plus transitions in E1 and slack up to 16 in E2), `Z_T` did not descend below 30. At rank 30, miss rates jump sharply (up to 49% in R1) and almost every `plus` is immediately reversed by a reduction.
* **Hypothesis:** Just as with `<4,4,4>` (where `R_{Z_T} = 49` vs `R_{Z[1/2]} = 48`), rank 30 may be a sharp rigidity barrier (or local/global minimum) for strict `Z_T = {-1,0,1}` flips on `T_O`, whereas breaking below 30 (towards Jain's real rank 25) likely requires either:
  1. a larger discrete coefficient alphabet (`{-2,-1,0,1,2}` or `F_3` + 3-adic lifting), or
  2. continuous optimization on GPU (GradALS / Levenberg–Marquardt with `Z[1/2]` / small-rational / algebraic snapping), optionally starting from or regularizing near Jain's rank-25 certificate.

## Limitations

* Total search time was only ~4.5 minutes on RTX 4070 Ti; longer `Z_T` runs or different `pool` / `slack` schedules were not exhaustively tested.
* Only strict `Z_T = {-1,0,1}` was tested here; `F_3`, `{-2..2}`, and continuous GradALS remain untested on `T_O`.
