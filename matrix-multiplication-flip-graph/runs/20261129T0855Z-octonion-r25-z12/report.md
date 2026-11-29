# Run 20261129T0855Z: Explicit exact rank-25 octonion multiplication over `Z[1/2]` via GPU F3 search + 3-adic Hensel lifting

Protocol: [`protocol.json`](protocol.json).
Verified explicit rank-25 `Z[1/2]` scheme: [`results/octonion_r25_z12.txt`](results/octonion_r25_z12.txt).
Independent verifier: [`code/verify_octonion_q.py`](../../code/verify_octonion_q.py).

## Main result

Using our new GPU `F3` flip-graph kernel (`--ring f3`) paired with a 12-thread support-preserving 3-adic Hensel lifter (`code/fmm/rs/f3lift.rs`) on a single desktop RTX 4070 Ti, we descended step by step through liftable `F3` schemes (`30 -> 28 -> 27 -> 26 -> 25`) in under 5 minutes total and found **472 explicit exact rational octonion multiplication schemes of rank 25**.

After normalizing the `A` and `B` factors of each rank-1 term to primitive integer vectors, our cleanest rank-25 scheme (`results/octonion_r25_z12.txt`, derived from `oct_r25_d1e398afac8c82ed`) lives in **`Z[1/2]`** with:
* **Rank:** **25** (closes the gap between Cariow–Cariowa's classical explicit bound of **30** and Jain's August 2026 numerically certified real existence bound of **25**, `arXiv:2608.16649`, with an elementary exact dyadic formula).
* **Coefficients:** exclusively the 7 values `{-2, -1, -1/2, 0, 1/2, 1, 2}` (denominators `{1, 2}` only).
* **Sparsity:** `295` nonzeros out of `600` entries (>50% zeros).
* **Independent verification:** `code/verify_octonion_q.py` constructs the Cayley–Dickson octonion multiplication tensor from scratch (`(a,b)(c,d) = (ac - conj(d)b, da + b*conj(c))`) and verifies all `512/512` Brent equations over exact `fractions.Fraction`, plus exact norm multiplicativity `N(xy) = N(x)N(y)`.

## Ladder of GPU F3 + 3-adic lift stages (RTX 4070 Ti, 60 SMs, `v9-lean`, `--walks 2880`)

| stage | start (liftable F3) | seconds | policy | harvest cap | unique tested | supp-mod9 pass | exact Q lifted (by rank) |
|---|---|---:|---|---:|---:|---:|---|
| H1 | ZT r30 (`77d7c0d5`) | 45 | P500 S4, no pool | <= 29 | — | — | **156 at r28**, 38,950 at r29 |
| H2 | ZT r30 (`77d7c0d5`) | 45 | P500 S4, pool D2 N5 | <= 29 | 102,236 | 18,727 | **29 at r28**, 13,287 at r29 (0 at r21..27) |
| U1 | F3 r28 (`47584253`) | 45 | P200 S2, no pool | <= 27 | 0 | 0 | 0 (stayed at 28) |
| **U2** | F3 r28 (`47584253`) | 45 | P500 S3, no pool | <= 27 | 1,239 | 6 | **6 at r27** (6/6 lifted; cleanest in `Z[1/2]`) |
| **V1** | F3 r27 (`c79e7174`) | 60 | P500 S4, no pool | <= 26 | — | — | **18 at r25** + r26 |
| **V2** | F3 r27 (`c79e7174`) | 60 | P1000 S4, no pool | <= 26 | 3,965 | 1,000 | **454 at r25** (454/460 mod9!), 522 at r26 |
| W1 | F3 r25 (`0151f7ee`) | 60 | P500 S4, no pool | <= 24 | 0 | 0 | 0 (46.1e9 flips, stayed at 25) |
| W2 | F3 r25 (`0151f7ee`) | 60 | P1000 S6, no pool | <= 24 | 0 | 0 | 0 (45.6e9 flips, stayed at 25) |

## Interpretation and limitations

* **Why stepping down the liftable ladder worked:** Starting `F3` directly from rank 30 with aggressive elite pooling (`H2`) fell into the non-liftable characteristic-3 split-octonion basin (`r = 21..25`, 0/3,691 lifted). Instead, stepping down one or two ranks at a time **from a verified liftable scheme without pooling** kept the walks inside liftable territory, where support-preserving 3-adic Hensel lifting succeeded on up to **98.7%** (`454/460`) of mod-9-consistent rank-25 schemes.
* **Rank 24 barrier:** Across 91.7e9 `F3` flips (`1.40e8` plus moves, `slack` 4 and 6) starting from one liftable rank-25 scheme (`0151f7ee`), no walk reached rank 24. This is a single-seed/single-start negative result (2 minutes on RTX 4070 Ti), not a proof that `R_Q(T_O) = 25`; wider `slack`, starting from other rank-25 orbits among the 472 found, or continuous optimization over `R` remain open.

## Follow-up control: does plain `F3` + 3-adic lift transfer to matrix-multiplication dyadic gaps?

Three 45 s tests on RTX 4070 Ti (`v9-lean`, `--flags 9 --walks 2880 --plateau 500 --slack 4`):

| format | mode dims | start | best F3 rank | flips | misses | verdict |
|---|---|---|---:|---:|---:|---|
| `<4,4,4>` | `[16, 16, 16]` | Strassen² (49, as F3) | 49 | 5.83e9 | 9.73e9 (62%) | stalled; no 48 |
| `<4,4,5>` | `[16, 20, 20]` | ZT r62 (`804dc0eb`, as F3) | 62 | 2.80e10 | 1.23e9 (4%) | stalled; no 61 |
| `<2,4,5>` | `[8, 20, 10]` | naive (40) | 36 | 3.94e10 | 3.17e8 (0.8%) | stalls above ZT 33 / dyadic 32 |

* **Conclusion:** Plain `F3` flip-graph search has a sharp mode-dimension sweet spot (`d <= ~8–10`, such as octonions `[8, 8, 8]` where `(3^8 - 1)/2 = 3,280`). At `d = 16–20`, `(3^d - 1)/2` reaches `2.15e7–1.74e9`, so dense `F3` vectors rarely collide in two modes for `settle`. Do **not** spend RTX 4090 time on plain `F3` walks for `<4,4,4>` or `<4,4,5>`; use `F3` + 3-adic lifting for small-mode tensors (octonions, small polynomial multiplication, etc.).

