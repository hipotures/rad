# Structured Matrix Multiplication Schemes — Live Scorecard

Exact characteristic-0 bilinear decompositions for the 19 structured $n \times n$ matrix multiplication
formats of Khoruzhii, Gelß, Pokutta (ISSAC '26, [`khoruzhii/flip-cpd`](https://github.com/khoruzhii/flip-cpd),
commit `9eeb17f4`), extended across $n = 4..10$.

- **Generated (UTC):** `2026-12-02T17:39:02Z` (git `ada14e0aa`)
- **Verified candidate files scanned:** `401` (every winning entry independently verified with `mismatches = 0` over $\mathbb{Q}$)
- **Covered `(format, n)` cells:** `76` (`67` cells at $n \ge 6$, outside ISSAC '26's $n \le 5$ scope)
- **Coefficient rings (overall best):** `48` pure ternary $\mathbb{Z}_T = \{-1,0,1\}$, `48` integer $\mathbb{Z}$, `28` rational $\mathbb{Q}$
- **Improvements over ISSAC '26 ($n = 4, 5$):** `5` overall rank improvements; `4` integer ($\mathbb{Z}$) rank improvements

> [!NOTE]
> Isomorphic-pair consistency check (`uu ≅ ut`, `ug ≅ gt`):
> - `ug4` (r=34) present without isomorphic twin `gt4`.

## 1. Format Definitions (19 Structured Types)

Matrix parameterizations ($n \times n$, with $T_n = n(n+1)/2$, $K_n = n(n-1)/2$):
`g` general ($n^2$), `u` upper triangular ($T_n$), `l` lower triangular ($T_n$),
`s` symmetric $A^T=A$ ($T_n$), `w` skew-off-diagonal + free diagonal ($T_n$), `k` skew-symmetric $A^T=-A$ ($K_n$).
Exact characteristic-0 tensor isomorphisms: **`uu ≅ ut`** (mode $0 \leftrightarrow 2$ swap) and **`ug ≅ gt`** (cyclic mode permutation),
giving **17 distinct non-isomorphic tensors** per $n$. Over $\mathbb{F}_2$ (where $-1 = +1$), `ss/sw/ww`, `st/wt`, `us/uw`, and `sg/wg` collapse to the same tensor.

| Code | Group | Bilinear Map | Mode Dims | Notes / Isomorphisms |
|------|-------|--------------|-----------|----------------------|
| `uu` | Upper-triangular / packed XX^T | `U_1 U_2 (upper tri)` | `T_n x T_n x T_n` | uu ≅ ut (mode 0↔2) |
| `ut` | Upper-triangular / packed XX^T | `triu(U_1 U_2^T)` | `T_n x T_n x T_n` | ut ≅ uu (mode 0↔2) |
| `st` | Upper-triangular / packed XX^T | `triu(S_1 S_2^T)` | `T_n x T_n x T_n` | F2-sibling: wt |
| `kt` | Upper-triangular / packed XX^T | `triu(K_1 K_2^T)` | `K_n x K_n x T_n` |  |
| `wt` | Upper-triangular / packed XX^T | `triu(W_1 W_2^T)` | `T_n x T_n x T_n` | F2-sibling: st |
| `ul` | Triangular x structured | `U L` | `T_n x T_n x n^2` |  |
| `us` | Triangular x structured | `U S` | `T_n x T_n x n^2` | F2-sibling: uw |
| `uw` | Triangular x structured | `U W` | `T_n x T_n x n^2` | F2-sibling: us |
| `uk` | Triangular x structured | `U K` | `T_n x K_n x n^2` |  |
| `ug` | With general matrix (BLAS) | `U G (TRMM)` | `T_n x n^2 x n^2` | ug ≅ gt (cyclic) |
| `gt` | With general matrix (BLAS) | `triu(G_1 G_2^T) (SYRK)` | `n^2 x n^2 x T_n` | gt ≅ ug (cyclic) |
| `sg` | With general matrix (BLAS) | `S G (SYMM)` | `T_n x n^2 x n^2` | F2-sibling: wg |
| `wg` | With general matrix (BLAS) | `W G` | `T_n x n^2 x n^2` | F2-sibling: sg |
| `kg` | With general matrix (BLAS) | `K G` | `K_n x n^2 x n^2` |  |
| `ss` | Symmetric / skew pairs | `S_1 S_2` | `T_n x T_n x n^2` | F2-sibling: sw, ww |
| `sw` | Symmetric / skew pairs | `S W` | `T_n x T_n x n^2` | F2-sibling: ss, ww |
| `ww` | Symmetric / skew pairs | `W_1 W_2` | `T_n x T_n x n^2` | F2-sibling: ss, sw |
| `sk` | Symmetric / skew pairs | `S K` | `T_n x K_n x n^2` |  |
| `kk` | Symmetric / skew pairs | `K_1 K_2` | `K_n x K_n x n^2` |  |

## 2. Overview Matrix (19 Formats × $n = 4..10$)

Each cell shows **`best_rank` (`ring`)**, followed by `/ best_int` when an integer/$\mathbb{Z}_T$ scheme exists at a higher rank.
For $n = 4, 5$, `▼Δ` marks a strict improvement over the ISSAC '26 best rank (or `▼Δ_Z` over ISSAC '26 integer rank).

| Format | ISSAC n=4 | ISSAC n=5 | n = 4 | n = 5 | n = 6 | n = 7 | n = 8 | n = 9 | n = 10 |
|---|---:|---:|---|---|---|---|---|---|---|
| **`uu`** | 19 Z | 32 Z | — | — | [**49** `Z_T`](../runs/20261129T1003Z-structured-formats-n6/results/uu6_r49_zt.scheme.txt) | [**74** `Z_T`](../runs/20261129T1003Z-structured-formats-n6/results/uu7_r74_zt.scheme.txt) | [**103** `Q`](../runs/20261129T1003Z-structured-formats-n6/results/uu8_r103_q.scheme.txt) / [104 `Z_T`](../runs/20261129T1003Z-structured-formats-n6/results/uu8_r104_zt.scheme.txt) | [**143** `Q`](../runs/20261129T1003Z-structured-formats-n6/results/uu9_r143_q.scheme.txt) / [144 `Z`](../runs/20261129T1003Z-structured-formats-n6/results/uu9_r144_z.scheme.txt) | [**189** `Q`](../runs/20261129T1003Z-structured-formats-n6/results/uu10_r189_q.scheme.txt) / [190 `Z_T`](../runs/20261129T1003Z-structured-formats-n6/results/uu10_r190_zt.scheme.txt) |
| **`ut`** | 19 Z | 32 Z | — | — | [**49** `Z_T`](../runs/20261129T1003Z-structured-formats-n6/results/ut6_r49_zt.scheme.txt) | [**74** `Z_T`](../runs/20261129T1003Z-structured-formats-n6/results/ut7_r74_zt.scheme.txt) | [**103** `Q`](../runs/20261129T1003Z-structured-formats-n6/results/ut8_r103_q.scheme.txt) / [104 `Z_T`](../runs/20261129T1003Z-structured-formats-n6/results/ut8_r104_zt.scheme.txt) | [**143** `Q`](../runs/20261129T1003Z-structured-formats-n6/results/ut9_r143_q.scheme.txt) / [144 `Z`](../runs/20261129T1003Z-structured-formats-n6/results/ut9_r144_z.scheme.txt) | [**189** `Q`](../runs/20261129T1003Z-structured-formats-n6/results/ut10_r189_q.scheme.txt) / [190 `Z_T`](../runs/20261129T1003Z-structured-formats-n6/results/ut10_r190_zt.scheme.txt) |
| **`st`** | 20 Q / 22 Z | 35 Q / 39 Z | — | [**35** `Z[1/2]`](../runs/20261129T1003Z-structured-formats-n6/results/st5_r35_q.scheme.txt) | [**56** `Z[1/2]`](../runs/20261129T1003Z-structured-formats-n6/results/st6_r56_q.scheme.txt) / [63 `Z_T`](../runs/20261129T1003Z-structured-formats-n6/results/st6_r63_zt.scheme.txt) | [**84** `Z[1/2]`](../runs/20261129T1003Z-structured-formats-n6/results/st7_r84_q.scheme.txt) / [96 `Z_T`](../runs/20261129T1003Z-structured-formats-n6/results/st7_r96_zt.scheme.txt) | [**120** `Z[1/2]`](../runs/20261129T1003Z-structured-formats-n6/results/st8_r120_q.scheme.txt) | [**165** `Z[1/2]`](../runs/20261129T1003Z-structured-formats-n6/results/st9_r165_q.scheme.txt) | [**220** `Z[1/2]`](../runs/20261129T1003Z-structured-formats-n6/results/st10_r220_q.scheme.txt) |
| **`kt`** | 15 Z | 30 Z | — | — | [**55** `Z_T`](../runs/20261129T1003Z-structured-formats-n6/results/kt6_r55_zt.scheme.txt) | [**88** `Z_T`](../runs/20261129T1003Z-structured-formats-n6/results/kt7_r88_zt.scheme.txt) | [**130** `Z_T`](../runs/20261129T1003Z-structured-formats-n6/results/kt8_r130_zt.scheme.txt) | [**182** `Z_T`](../runs/20261129T1003Z-structured-formats-n6/results/kt9_r182_zt.scheme.txt) | [**245** `Z_T`](../runs/20261129T1003Z-structured-formats-n6/results/kt10_r245_zt.scheme.txt) |
| **`wt`** | 22 Z | 40 Q / 44 Z | — | [**41** `Z_T`](../runs/20261129T1003Z-structured-formats-n6/results/wt5_r41_zt.scheme.txt) (▼3 Z) | [**67** `Z[1/2]`](../runs/20261129T1003Z-structured-formats-n6/results/wt6_r67_q.scheme.txt) | [**105** `Z_T`](../runs/20261129T1003Z-structured-formats-n6/results/wt7_r105_zt.scheme.txt) | [**148** `Z_T`](../runs/20261129T1003Z-structured-formats-n6/results/wt8_r148_zt.scheme.txt) | [**201** `Z_T`](../runs/20261129T1003Z-structured-formats-n6/results/wt9_r201_zt.scheme.txt) | [**265** `Z_T`](../runs/20261129T1003Z-structured-formats-n6/results/wt10_r265_zt.scheme.txt) |
| **`ul`** | 27 Z | 47 Z | — | — | [**78** `Z_T`](../runs/20261129T1003Z-structured-formats-n6/results/ul6_r78_zt.scheme.txt) | [**118** `Q`](../runs/20261129T1003Z-structured-formats-n6/results/ul7_r118_q.scheme.txt) / [119 `Z`](../runs/20261129T1003Z-structured-formats-n6/results/ul7_r119_z.scheme.txt) | [**170** `Z_T`](../runs/20261129T1003Z-structured-formats-n6/results/ul8_r170_zt.scheme.txt) | — | — |
| **`us`** | 28 Q / 29 Z | 52 Z | — | — | [**86** `Z_T`](../runs/20261129T1003Z-structured-formats-n6/results/us6_r86_zt.scheme.txt) | [**135** `Z_T`](../runs/20261129T1003Z-structured-formats-n6/results/us7_r135_zt.scheme.txt) | [**197** `Z_T`](../runs/20261129T1003Z-structured-formats-n6/results/us8_r197_zt.scheme.txt) | — | — |
| **`uw`** | 29 Z | 54 Z | — | [**53** `Z_T`](../runs/20261129T1003Z-structured-formats-n6/results/uw5_r53_zt.scheme.txt) (▼1) | [**86** `Z_T`](../runs/20261129T1003Z-structured-formats-n6/results/uw6_r86_zt.scheme.txt) | [**135** `Z_T`](../runs/20261129T1003Z-structured-formats-n6/results/uw7_r135_zt.scheme.txt) | [**199** `Z_T`](../runs/20261129T1003Z-structured-formats-n6/results/uw8_r199_zt.scheme.txt) | — | — |
| **`uk`** | 24 Z | 45 Z | — | — | [**81** `Z_T`](../runs/20261129T1003Z-structured-formats-n6/results/uk6_r81_zt.scheme.txt) | [**127** `Q`](../runs/20261129T1003Z-structured-formats-n6/results/uk7_r127_q.scheme.txt) / [129 `Z_T`](../runs/20261129T1003Z-structured-formats-n6/results/uk7_r129_zt.scheme.txt) | [**192** `Z_T`](../runs/20261129T1003Z-structured-formats-n6/results/uk8_r192_zt.scheme.txt) | — | — |
| **`ug`** | 34 Z | 63 Z | [**34** `Z_T`](../runs/20261129T1003Z-structured-formats-n6/results/ug4_r34_rec12_zt.scheme.txt) | — | [**106** `Q`](../runs/20261129T1003Z-structured-formats-n6/results/ug6_r106_q.scheme.txt) / [108 `Z_T`](../runs/20261129T1003Z-structured-formats-n6/results/ug6_r108_zt.scheme.txt) | [**165** `Z_T`](../runs/20261129T1003Z-structured-formats-n6/results/ug7_r165_zt.scheme.txt) | [**222** `Z_T`](../runs/20261129T1003Z-structured-formats-n6/results/ug8_r222_zt.scheme.txt) | — | — |
| **`gt`** | 34 Z | 63 Z | — | — | [**106** `Q`](../runs/20261129T1003Z-structured-formats-n6/results/gt6_r106_q.scheme.txt) / [108 `Z_T`](../runs/20261129T1003Z-structured-formats-n6/results/gt6_r108_zt.scheme.txt) | [**165** `Z_T`](../runs/20261129T1003Z-structured-formats-n6/results/gt7_r165_zt.scheme.txt) | [**222** `Z_T`](../runs/20261129T1003Z-structured-formats-n6/results/gt8_r222_zt.scheme.txt) | — | — |
| **`sg`** | 40 Z | 75 Z | — | — | [**126** `Z_T`](../runs/20261129T1003Z-structured-formats-n6/results/sg6_r126_zt.scheme.txt) | [**196** `Z_T`](../runs/20261129T1003Z-structured-formats-n6/results/sg7_r196_zt.scheme.txt) | [**288** `Z_T`](../runs/20261129T1003Z-structured-formats-n6/results/sg8_r288_zt.scheme.txt) | — | — |
| **`wg`** | 40 Z | 75 Z | — | — | [**126** `Z_T`](../runs/20261129T1003Z-structured-formats-n6/results/wg6_r126_zt.scheme.txt) | [**196** `Z_T`](../runs/20261129T1003Z-structured-formats-n6/results/wg7_r196_zt.scheme.txt) | [**288** `Z_T`](../runs/20261129T1003Z-structured-formats-n6/results/wg8_r288_zt.scheme.txt) | — | — |
| **`kg`** | 36 Z | 70 Z | — | — | [**120** `Z_T`](../runs/20261129T1003Z-structured-formats-n6/results/kg6_r120_zt.scheme.txt) | [**189** `Z_T`](../runs/20261129T1003Z-structured-formats-n6/results/kg7_r189_zt.scheme.txt) | [**280** `Z_T`](../runs/20261129T1003Z-structured-formats-n6/results/kg8_r280_zt.scheme.txt) | — | — |
| **`ss`** | 30 Q / 32 Z | 59 Z | — | [**58** `Q`](../runs/20261129T1003Z-structured-formats-n6/results/ss5_r58_q.scheme.txt) (▼1) | [**97** `Z[1/2]`](../runs/20261129T1003Z-structured-formats-n6/results/ss6_r97_q.scheme.txt) / [101 `Z`](../runs/20261129T1003Z-structured-formats-n6/results/ss6_r101_z.scheme.txt) | [**154** `Q`](../runs/20261129T1003Z-structured-formats-n6/results/ss7_r154_q.scheme.txt) / [169 `Z`](../runs/20261129T1003Z-structured-formats-n6/results/ss7_r169_z.scheme.txt) | [**230** `Q`](../runs/20261129T1003Z-structured-formats-n6/results/ss8_r230_q.scheme.txt) / [260 `Z_T`](../runs/20261129T1003Z-structured-formats-n6/results/ss8_r260_zt.scheme.txt) | — | — |
| **`sw`** | 31 Q / 35 Z | 64 Z | [**33** `Z_T`](../runs/20261129T1003Z-structured-formats-n6/results/sw4_r33_zt.scheme.txt) (▼2 Z) | [**60** `Z[1/2]`](../runs/20261129T1003Z-structured-formats-n6/results/sw5_r60_q.scheme.txt) (▼4) | [**112** `Z_T`](../runs/20261129T1003Z-structured-formats-n6/results/sw6_r112_zt.scheme.txt) | [**172** `Z_T`](../runs/20261129T1003Z-structured-formats-n6/results/sw7_r172_zt.scheme.txt) | [**248** `Z_T`](../runs/20261129T1003Z-structured-formats-n6/results/sw8_r248_zt.scheme.txt) | — | — |
| **`ww`** | 33 Q / 35 Z | 68 Z | — | [**66** `Q`](../runs/20261129T1003Z-structured-formats-n6/results/ww5_r66_q.scheme.txt) (▼2) | [**114** `Z[1/2]`](../runs/20261129T1003Z-structured-formats-n6/results/ww6_r114_q.scheme.txt) / [115 `Z_T`](../runs/20261129T1003Z-structured-formats-n6/results/ww6_r115_zt.scheme.txt) | [**181** `Z_T`](../runs/20261129T1003Z-structured-formats-n6/results/ww7_r181_zt.scheme.txt) | [**267** `Z_T`](../runs/20261129T1003Z-structured-formats-n6/results/ww8_r267_zt.scheme.txt) | — | — |
| **`sk`** | 24 Q / 26 Z | 50 Z | — | — | [**89** `Q`](../runs/20261129T1003Z-structured-formats-n6/results/sk6_r89_q.scheme.txt) / [93 `Z_T`](../runs/20261129T1003Z-structured-formats-n6/results/sk6_r93_zt.scheme.txt) | [**142** `Q`](../runs/20261129T1003Z-structured-formats-n6/results/sk7_r142_q.scheme.txt) / [156 `Z_T`](../runs/20261129T1003Z-structured-formats-n6/results/sk7_r156_zt.scheme.txt) | [**240** `Z_T`](../runs/20261129T1003Z-structured-formats-n6/results/sk8_r240_zt.scheme.txt) | — | — |
| **`kk`** | 20 Q / 22 Z | 48 Z | — | [**45** `Z_T`](../runs/20261129T1003Z-structured-formats-n6/results/kk5_r45_zt.scheme.txt) (▼3) | [**82** `Z_T`](../runs/20261129T1003Z-structured-formats-n6/results/kk6_r82_zt.scheme.txt) | [**136** `Q`](../runs/20261129T1003Z-structured-formats-n6/results/kk7_r136_q.scheme.txt) / [137 `Z_T`](../runs/20261129T1003Z-structured-formats-n6/results/kk7_r137_zt.scheme.txt) | [**229** `Q`](../runs/20261129T1003Z-structured-formats-n6/results/kk8_r229_q.scheme.txt) / [230 `Z_T`](../runs/20261129T1003Z-structured-formats-n6/results/kk8_r230_zt.scheme.txt) | — | — |

## 3. Detailed Records by Dimension $n$

### $n = 4$ (2 / 19 formats)

| Format | Naive | ISSAC '26 (Best / Z) | Best Overall | Ring | NNZ | Best Integer / Z_T | Ring | NNZ | Δ vs ISSAC |
|---|---:|---:|---:|---|---:|---:|---|---:|---:|
| `ug4` | 40 | [34 Z](https://github.com/khoruzhii/flip-cpd/blob/9eeb17f487f14103d7128cf290ae61535d8983b1/data/schemes_paper/ug-444-rank34-rec-12-0-0-z.txt) | [**34**](../runs/20261129T1003Z-structured-formats-n6/results/ug4_r34_rec12_zt.scheme.txt) | `Z_T` | 350 | [34](../runs/20261129T1003Z-structured-formats-n6/results/ug4_r34_rec12_zt.scheme.txt) | `Z_T` | 350 | 0 |
| `sw4` | 64 | [31 Q](https://github.com/khoruzhii/flip-cpd/blob/9eeb17f487f14103d7128cf290ae61535d8983b1/data/schemes_paper/sw-444-rank31-rec-0-0-0-q.txt) / 35 Z | [**33**](../runs/20261129T1003Z-structured-formats-n6/results/sw4_r33_zt.scheme.txt) | `Z_T` | 351 | [33](../runs/20261129T1003Z-structured-formats-n6/results/sw4_r33_zt.scheme.txt) | `Z_T` | 351 | +2, -2 Z |

### $n = 5$ (7 / 19 formats)

| Format | Naive | ISSAC '26 (Best / Z) | Best Overall | Ring | NNZ | Best Integer / Z_T | Ring | NNZ | Δ vs ISSAC |
|---|---:|---:|---:|---|---:|---:|---|---:|---:|
| `st5` | 75 | [35 Q](https://github.com/khoruzhii/flip-cpd/blob/9eeb17f487f14103d7128cf290ae61535d8983b1/data/schemes_paper/st-555-rank35-rec-0-3-0-q.txt) / 39 Z | [**35**](../runs/20261129T1003Z-structured-formats-n6/results/st5_r35_q.scheme.txt) | `Z[1/2]` | 373 | — | — | — | 0 |
| `wt5` | 75 | [40 Q](https://github.com/khoruzhii/flip-cpd/blob/9eeb17f487f14103d7128cf290ae61535d8983b1/data/schemes_paper/wt-555-rank40-rec-0-1-2-q.txt) / 44 Z | [**41**](../runs/20261129T1003Z-structured-formats-n6/results/wt5_r41_zt.scheme.txt) | `Z_T` | 330 | [41](../runs/20261129T1003Z-structured-formats-n6/results/wt5_r41_zt.scheme.txt) | `Z_T` | 330 | +1, -3 Z |
| `uw5` | 75 | [54 Z](https://github.com/khoruzhii/flip-cpd/blob/9eeb17f487f14103d7128cf290ae61535d8983b1/data/schemes_paper/uw-555-rank54-rec-0-9-0-z.txt) | [**53**](../runs/20261129T1003Z-structured-formats-n6/results/uw5_r53_zt.scheme.txt) | `Z_T` | 461 | [53](../runs/20261129T1003Z-structured-formats-n6/results/uw5_r53_zt.scheme.txt) | `Z_T` | 461 | -1, -1 Z |
| `ss5` | 125 | [59 Z](https://github.com/khoruzhii/flip-cpd/blob/9eeb17f487f14103d7128cf290ae61535d8983b1/data/schemes_paper/ss-555-rank59-rec-0-0-0-z.txt) | [**58**](../runs/20261129T1003Z-structured-formats-n6/results/ss5_r58_q.scheme.txt) | `Z[1/2*5*7*19*31]` | 729 | — | — | — | -1 |
| `sw5` | 125 | [64 Z](https://github.com/khoruzhii/flip-cpd/blob/9eeb17f487f14103d7128cf290ae61535d8983b1/data/schemes_paper/sw-555-rank64-rec-0-0-0-z.txt) | [**60**](../runs/20261129T1003Z-structured-formats-n6/results/sw5_r60_q.scheme.txt) | `Z[1/2]` | 817 | — | — | — | -4 |
| `ww5` | 125 | [68 Z](https://github.com/khoruzhii/flip-cpd/blob/9eeb17f487f14103d7128cf290ae61535d8983b1/data/schemes_paper/ww-555-rank68-rec-0-1-0-z.txt) | [**66**](../runs/20261129T1003Z-structured-formats-n6/results/ww5_r66_q.scheme.txt) | `Z[1/2*7*23*89]` | 707 | — | — | — | -2 |
| `kk5` | 80 | [48 Z](https://github.com/khoruzhii/flip-cpd/blob/9eeb17f487f14103d7128cf290ae61535d8983b1/data/schemes_paper/kk-555-rank48-rec-0-0-0-z.txt) | [**45**](../runs/20261129T1003Z-structured-formats-n6/results/kk5_r45_zt.scheme.txt) | `Z_T` | 493 | [45](../runs/20261129T1003Z-structured-formats-n6/results/kk5_r45_zt.scheme.txt) | `Z_T` | 493 | -3, -3 Z |

### $n = 6$ (19 / 19 formats)

| Format | Naive | Best Overall | Ring | NNZ | Best Integer / Z_T | Ring | NNZ | Savings vs Naive |
|---|---:|---:|---|---:|---:|---|---:|---:|
| `uu6` | 56 | [**49**](../runs/20261129T1003Z-structured-formats-n6/results/uu6_r49_zt.scheme.txt) | `Z_T` | 473 | [49](../runs/20261129T1003Z-structured-formats-n6/results/uu6_r49_zt.scheme.txt) | `Z_T` | 473 | -7 (12.5%) |
| `ut6` | 56 | [**49**](../runs/20261129T1003Z-structured-formats-n6/results/ut6_r49_zt.scheme.txt) | `Z_T` | 473 | [49](../runs/20261129T1003Z-structured-formats-n6/results/ut6_r49_zt.scheme.txt) | `Z_T` | 473 | -7 (12.5%) |
| `st6` | 126 | [**56**](../runs/20261129T1003Z-structured-formats-n6/results/st6_r56_q.scheme.txt) | `Z[1/2]` | 498 | [63](../runs/20261129T1003Z-structured-formats-n6/results/st6_r63_zt.scheme.txt) | `Z_T` | 618 | -70 (55.6%) |
| `kt6` | 90 | [**55**](../runs/20261129T1003Z-structured-formats-n6/results/kt6_r55_zt.scheme.txt) | `Z_T` | 469 | [55](../runs/20261129T1003Z-structured-formats-n6/results/kt6_r55_zt.scheme.txt) | `Z_T` | 469 | -35 (38.9%) |
| `wt6` | 126 | [**67**](../runs/20261129T1003Z-structured-formats-n6/results/wt6_r67_q.scheme.txt) | `Z[1/2]` | 656 | — | — | — | -59 (46.8%) |
| `ul6` | 91 | [**78**](../runs/20261129T1003Z-structured-formats-n6/results/ul6_r78_zt.scheme.txt) | `Z_T` | 727 | [78](../runs/20261129T1003Z-structured-formats-n6/results/ul6_r78_zt.scheme.txt) | `Z_T` | 727 | -13 (14.3%) |
| `us6` | 126 | [**86**](../runs/20261129T1003Z-structured-formats-n6/results/us6_r86_zt.scheme.txt) | `Z_T` | 1101 | [86](../runs/20261129T1003Z-structured-formats-n6/results/us6_r86_zt.scheme.txt) | `Z_T` | 1101 | -40 (31.7%) |
| `uw6` | 126 | [**86**](../runs/20261129T1003Z-structured-formats-n6/results/uw6_r86_zt.scheme.txt) | `Z_T` | 928 | [86](../runs/20261129T1003Z-structured-formats-n6/results/uw6_r86_zt.scheme.txt) | `Z_T` | 928 | -40 (31.7%) |
| `uk6` | 105 | [**81**](../runs/20261129T1003Z-structured-formats-n6/results/uk6_r81_zt.scheme.txt) | `Z_T` | 934 | [81](../runs/20261129T1003Z-structured-formats-n6/results/uk6_r81_zt.scheme.txt) | `Z_T` | 934 | -24 (22.9%) |
| `ug6` | 126 | [**106**](../runs/20261129T1003Z-structured-formats-n6/results/ug6_r106_q.scheme.txt) | `Z[1/2*7]` | 1547 | [108](../runs/20261129T1003Z-structured-formats-n6/results/ug6_r108_zt.scheme.txt) | `Z_T` | 1097 | -20 (15.9%) |
| `gt6` | 126 | [**106**](../runs/20261129T1003Z-structured-formats-n6/results/gt6_r106_q.scheme.txt) | `Z[1/2*7]` | 1575 | [108](../runs/20261129T1003Z-structured-formats-n6/results/gt6_r108_zt.scheme.txt) | `Z_T` | 1097 | -20 (15.9%) |
| `sg6` | 216 | [**126**](../runs/20261129T1003Z-structured-formats-n6/results/sg6_r126_zt.scheme.txt) | `Z_T` | 1506 | [126](../runs/20261129T1003Z-structured-formats-n6/results/sg6_r126_zt.scheme.txt) | `Z_T` | 1506 | -90 (41.7%) |
| `wg6` | 216 | [**126**](../runs/20261129T1003Z-structured-formats-n6/results/wg6_r126_zt.scheme.txt) | `Z_T` | 1468 | [126](../runs/20261129T1003Z-structured-formats-n6/results/wg6_r126_zt.scheme.txt) | `Z_T` | 1468 | -90 (41.7%) |
| `kg6` | 180 | [**120**](../runs/20261129T1003Z-structured-formats-n6/results/kg6_r120_zt.scheme.txt) | `Z_T` | 720 | [120](../runs/20261129T1003Z-structured-formats-n6/results/kg6_r120_zt.scheme.txt) | `Z_T` | 720 | -60 (33.3%) |
| `ss6` | 216 | [**97**](../runs/20261129T1003Z-structured-formats-n6/results/ss6_r97_q.scheme.txt) | `Z[1/2]` | 1334 | [101](../runs/20261129T1003Z-structured-formats-n6/results/ss6_r101_z.scheme.txt) | `Z` | 1686 | -119 (55.1%) |
| `sw6` | 216 | [**112**](../runs/20261129T1003Z-structured-formats-n6/results/sw6_r112_zt.scheme.txt) | `Z_T` | 1284 | [112](../runs/20261129T1003Z-structured-formats-n6/results/sw6_r112_zt.scheme.txt) | `Z_T` | 1284 | -104 (48.1%) |
| `ww6` | 216 | [**114**](../runs/20261129T1003Z-structured-formats-n6/results/ww6_r114_q.scheme.txt) | `Z[1/2]` | 1318 | [115](../runs/20261129T1003Z-structured-formats-n6/results/ww6_r115_zt.scheme.txt) | `Z_T` | 1346 | -102 (47.2%) |
| `sk6` | 180 | [**89**](../runs/20261129T1003Z-structured-formats-n6/results/sk6_r89_q.scheme.txt) | `Z[1/3*5*7*11*13*17]` | 2249 | [93](../runs/20261129T1003Z-structured-formats-n6/results/sk6_r93_zt.scheme.txt) | `Z_T` | 1080 | -91 (50.6%) |
| `kk6` | 150 | [**82**](../runs/20261129T1003Z-structured-formats-n6/results/kk6_r82_zt.scheme.txt) | `Z_T` | 787 | [82](../runs/20261129T1003Z-structured-formats-n6/results/kk6_r82_zt.scheme.txt) | `Z_T` | 787 | -68 (45.3%) |

### $n = 7$ (19 / 19 formats)

| Format | Naive | Best Overall | Ring | NNZ | Best Integer / Z_T | Ring | NNZ | Savings vs Naive |
|---|---:|---:|---|---:|---:|---|---:|---:|
| `uu7` | 84 | [**74**](../runs/20261129T1003Z-structured-formats-n6/results/uu7_r74_zt.scheme.txt) | `Z_T` | 801 | [74](../runs/20261129T1003Z-structured-formats-n6/results/uu7_r74_zt.scheme.txt) | `Z_T` | 801 | -10 (11.9%) |
| `ut7` | 84 | [**74**](../runs/20261129T1003Z-structured-formats-n6/results/ut7_r74_zt.scheme.txt) | `Z_T` | 912 | [74](../runs/20261129T1003Z-structured-formats-n6/results/ut7_r74_zt.scheme.txt) | `Z_T` | 912 | -10 (11.9%) |
| `st7` | 196 | [**84**](../runs/20261129T1003Z-structured-formats-n6/results/st7_r84_q.scheme.txt) | `Z[1/2]` | 798 | [96](../runs/20261129T1003Z-structured-formats-n6/results/st7_r96_zt.scheme.txt) | `Z_T` | 928 | -112 (57.1%) |
| `kt7` | 147 | [**88**](../runs/20261129T1003Z-structured-formats-n6/results/kt7_r88_zt.scheme.txt) | `Z_T` | 833 | [88](../runs/20261129T1003Z-structured-formats-n6/results/kt7_r88_zt.scheme.txt) | `Z_T` | 833 | -59 (40.1%) |
| `wt7` | 196 | [**105**](../runs/20261129T1003Z-structured-formats-n6/results/wt7_r105_zt.scheme.txt) | `Z_T` | 844 | [105](../runs/20261129T1003Z-structured-formats-n6/results/wt7_r105_zt.scheme.txt) | `Z_T` | 844 | -91 (46.4%) |
| `ul7` | 140 | [**118**](../runs/20261129T1003Z-structured-formats-n6/results/ul7_r118_q.scheme.txt) | `Z[1/3]` | 1974 | [119](../runs/20261129T1003Z-structured-formats-n6/results/ul7_r119_z.scheme.txt) | `Z` | 1534 | -22 (15.7%) |
| `us7` | 196 | [**135**](../runs/20261129T1003Z-structured-formats-n6/results/us7_r135_zt.scheme.txt) | `Z_T` | 1888 | [135](../runs/20261129T1003Z-structured-formats-n6/results/us7_r135_zt.scheme.txt) | `Z_T` | 1888 | -61 (31.1%) |
| `uw7` | 196 | [**135**](../runs/20261129T1003Z-structured-formats-n6/results/uw7_r135_zt.scheme.txt) | `Z_T` | 1613 | [135](../runs/20261129T1003Z-structured-formats-n6/results/uw7_r135_zt.scheme.txt) | `Z_T` | 1613 | -61 (31.1%) |
| `uk7` | 168 | [**127**](../runs/20261129T1003Z-structured-formats-n6/results/uk7_r127_q.scheme.txt) | `Z[1/3*5*7]` | 2253 | [129](../runs/20261129T1003Z-structured-formats-n6/results/uk7_r129_zt.scheme.txt) | `Z_T` | 1664 | -41 (24.4%) |
| `ug7` | 196 | [**165**](../runs/20261129T1003Z-structured-formats-n6/results/ug7_r165_zt.scheme.txt) | `Z_T` | 2189 | [165](../runs/20261129T1003Z-structured-formats-n6/results/ug7_r165_zt.scheme.txt) | `Z_T` | 2189 | -31 (15.8%) |
| `gt7` | 196 | [**165**](../runs/20261129T1003Z-structured-formats-n6/results/gt7_r165_zt.scheme.txt) | `Z_T` | 2189 | [165](../runs/20261129T1003Z-structured-formats-n6/results/gt7_r165_zt.scheme.txt) | `Z_T` | 2189 | -31 (15.8%) |
| `sg7` | 343 | [**196**](../runs/20261129T1003Z-structured-formats-n6/results/sg7_r196_zt.scheme.txt) | `Z_T` | 2618 | [196](../runs/20261129T1003Z-structured-formats-n6/results/sg7_r196_zt.scheme.txt) | `Z_T` | 2618 | -147 (42.9%) |
| `wg7` | 343 | [**196**](../runs/20261129T1003Z-structured-formats-n6/results/wg7_r196_zt.scheme.txt) | `Z_T` | 2755 | [196](../runs/20261129T1003Z-structured-formats-n6/results/wg7_r196_zt.scheme.txt) | `Z_T` | 2755 | -147 (42.9%) |
| `kg7` | 294 | [**189**](../runs/20261129T1003Z-structured-formats-n6/results/kg7_r189_zt.scheme.txt) | `Z_T` | 1176 | [189](../runs/20261129T1003Z-structured-formats-n6/results/kg7_r189_zt.scheme.txt) | `Z_T` | 1176 | -105 (35.7%) |
| `ss7` | 343 | [**154**](../runs/20261129T1003Z-structured-formats-n6/results/ss7_r154_q.scheme.txt) | `Z[1/3*5]` | 2683 | [169](../runs/20261129T1003Z-structured-formats-n6/results/ss7_r169_z.scheme.txt) | `Z` | 2627 | -189 (55.1%) |
| `sw7` | 343 | [**172**](../runs/20261129T1003Z-structured-formats-n6/results/sw7_r172_zt.scheme.txt) | `Z_T` | 2144 | [172](../runs/20261129T1003Z-structured-formats-n6/results/sw7_r172_zt.scheme.txt) | `Z_T` | 2144 | -171 (49.9%) |
| `ww7` | 343 | [**181**](../runs/20261129T1003Z-structured-formats-n6/results/ww7_r181_zt.scheme.txt) | `Z_T` | 2467 | [181](../runs/20261129T1003Z-structured-formats-n6/results/ww7_r181_zt.scheme.txt) | `Z_T` | 2467 | -162 (47.2%) |
| `sk7` | 294 | [**142**](../runs/20261129T1003Z-structured-formats-n6/results/sk7_r142_q.scheme.txt) | `Z[1/3]` | 2296 | [156](../runs/20261129T1003Z-structured-formats-n6/results/sk7_r156_zt.scheme.txt) | `Z_T` | 1961 | -152 (51.7%) |
| `kk7` | 252 | [**136**](../runs/20261129T1003Z-structured-formats-n6/results/kk7_r136_q.scheme.txt) | `Z[1/3]` | 2199 | [137](../runs/20261129T1003Z-structured-formats-n6/results/kk7_r137_zt.scheme.txt) | `Z_T` | 1562 | -116 (46.0%) |

### $n = 8$ (19 / 19 formats)

| Format | Naive | Best Overall | Ring | NNZ | Best Integer / Z_T | Ring | NNZ | Savings vs Naive |
|---|---:|---:|---|---:|---:|---|---:|---:|
| `uu8` | 120 | [**103**](../runs/20261129T1003Z-structured-formats-n6/results/uu8_r103_q.scheme.txt) | `Z[1/3]` | 1432 | [104](../runs/20261129T1003Z-structured-formats-n6/results/uu8_r104_zt.scheme.txt) | `Z_T` | 1186 | -17 (14.2%) |
| `ut8` | 120 | [**103**](../runs/20261129T1003Z-structured-formats-n6/results/ut8_r103_q.scheme.txt) | `Z[1/3]` | 1432 | [104](../runs/20261129T1003Z-structured-formats-n6/results/ut8_r104_zt.scheme.txt) | `Z_T` | 1186 | -17 (14.2%) |
| `st8` | 288 | [**120**](../runs/20261129T1003Z-structured-formats-n6/results/st8_r120_q.scheme.txt) | `Z[1/2]` | 1200 | — | — | — | -168 (58.3%) |
| `kt8` | 224 | [**130**](../runs/20261129T1003Z-structured-formats-n6/results/kt8_r130_zt.scheme.txt) | `Z_T` | 1194 | [130](../runs/20261129T1003Z-structured-formats-n6/results/kt8_r130_zt.scheme.txt) | `Z_T` | 1194 | -94 (42.0%) |
| `wt8` | 288 | [**148**](../runs/20261129T1003Z-structured-formats-n6/results/wt8_r148_zt.scheme.txt) | `Z_T` | 1282 | [148](../runs/20261129T1003Z-structured-formats-n6/results/wt8_r148_zt.scheme.txt) | `Z_T` | 1282 | -140 (48.6%) |
| `ul8` | 204 | [**170**](../runs/20261129T1003Z-structured-formats-n6/results/ul8_r170_zt.scheme.txt) | `Z_T` | 1752 | [170](../runs/20261129T1003Z-structured-formats-n6/results/ul8_r170_zt.scheme.txt) | `Z_T` | 1752 | -34 (16.7%) |
| `us8` | 288 | [**197**](../runs/20261129T1003Z-structured-formats-n6/results/us8_r197_zt.scheme.txt) | `Z_T` | 2808 | [197](../runs/20261129T1003Z-structured-formats-n6/results/us8_r197_zt.scheme.txt) | `Z_T` | 2808 | -91 (31.6%) |
| `uw8` | 288 | [**199**](../runs/20261129T1003Z-structured-formats-n6/results/uw8_r199_zt.scheme.txt) | `Z_T` | 2621 | [199](../runs/20261129T1003Z-structured-formats-n6/results/uw8_r199_zt.scheme.txt) | `Z_T` | 2621 | -89 (30.9%) |
| `uk8` | 252 | [**192**](../runs/20261129T1003Z-structured-formats-n6/results/uk8_r192_zt.scheme.txt) | `Z_T` | 2847 | [192](../runs/20261129T1003Z-structured-formats-n6/results/uk8_r192_zt.scheme.txt) | `Z_T` | 2847 | -60 (23.8%) |
| `ug8` | 288 | [**222**](../runs/20261129T1003Z-structured-formats-n6/results/ug8_r222_zt.scheme.txt) | `Z_T` | 4435 | [222](../runs/20261129T1003Z-structured-formats-n6/results/ug8_r222_zt.scheme.txt) | `Z_T` | 4435 | -66 (22.9%) |
| `gt8` | 288 | [**222**](../runs/20261129T1003Z-structured-formats-n6/results/gt8_r222_zt.scheme.txt) | `Z_T` | 4435 | [222](../runs/20261129T1003Z-structured-formats-n6/results/gt8_r222_zt.scheme.txt) | `Z_T` | 4435 | -66 (22.9%) |
| `sg8` | 512 | [**288**](../runs/20261129T1003Z-structured-formats-n6/results/sg8_r288_zt.scheme.txt) | `Z_T` | 1760 | [288](../runs/20261129T1003Z-structured-formats-n6/results/sg8_r288_zt.scheme.txt) | `Z_T` | 1760 | -224 (43.8%) |
| `wg8` | 512 | [**288**](../runs/20261129T1003Z-structured-formats-n6/results/wg8_r288_zt.scheme.txt) | `Z_T` | 1760 | [288](../runs/20261129T1003Z-structured-formats-n6/results/wg8_r288_zt.scheme.txt) | `Z_T` | 1760 | -224 (43.8%) |
| `kg8` | 448 | [**280**](../runs/20261129T1003Z-structured-formats-n6/results/kg8_r280_zt.scheme.txt) | `Z_T` | 1792 | [280](../runs/20261129T1003Z-structured-formats-n6/results/kg8_r280_zt.scheme.txt) | `Z_T` | 1792 | -168 (37.5%) |
| `ss8` | 512 | [**230**](../runs/20261129T1003Z-structured-formats-n6/results/ss8_r230_q.scheme.txt) | `Z[1/3*5]` | 3342 | [260](../runs/20261129T1003Z-structured-formats-n6/results/ss8_r260_zt.scheme.txt) | `Z_T` | 3765 | -282 (55.1%) |
| `sw8` | 512 | [**248**](../runs/20261129T1003Z-structured-formats-n6/results/sw8_r248_zt.scheme.txt) | `Z_T` | 3232 | [248](../runs/20261129T1003Z-structured-formats-n6/results/sw8_r248_zt.scheme.txt) | `Z_T` | 3232 | -264 (51.6%) |
| `ww8` | 512 | [**267**](../runs/20261129T1003Z-structured-formats-n6/results/ww8_r267_zt.scheme.txt) | `Z_T` | 4001 | [267](../runs/20261129T1003Z-structured-formats-n6/results/ww8_r267_zt.scheme.txt) | `Z_T` | 4001 | -245 (47.9%) |
| `sk8` | 448 | [**240**](../runs/20261129T1003Z-structured-formats-n6/results/sk8_r240_zt.scheme.txt) | `Z_T` | 3333 | [240](../runs/20261129T1003Z-structured-formats-n6/results/sk8_r240_zt.scheme.txt) | `Z_T` | 3333 | -208 (46.4%) |
| `kk8` | 392 | [**229**](../runs/20261129T1003Z-structured-formats-n6/results/kk8_r229_q.scheme.txt) | `Z[1/3*5*7*13]` | 3516 | [230](../runs/20261129T1003Z-structured-formats-n6/results/kk8_r230_zt.scheme.txt) | `Z_T` | 3004 | -163 (41.6%) |

### $n = 9$ (5 / 19 formats)

| Format | Naive | Best Overall | Ring | NNZ | Best Integer / Z_T | Ring | NNZ | Savings vs Naive |
|---|---:|---:|---|---:|---:|---|---:|---:|
| `uu9` | 165 | [**143**](../runs/20261129T1003Z-structured-formats-n6/results/uu9_r143_q.scheme.txt) | `Z[1/3*5*7*11]` | 2338 | [144](../runs/20261129T1003Z-structured-formats-n6/results/uu9_r144_z.scheme.txt) | `Z` | 1583 | -22 (13.3%) |
| `ut9` | 165 | [**143**](../runs/20261129T1003Z-structured-formats-n6/results/ut9_r143_q.scheme.txt) | `Z[1/3*5*7*11]` | 2338 | [144](../runs/20261129T1003Z-structured-formats-n6/results/ut9_r144_z.scheme.txt) | `Z` | 1583 | -22 (13.3%) |
| `st9` | 405 | [**165**](../runs/20261129T1003Z-structured-formats-n6/results/st9_r165_q.scheme.txt) | `Z[1/2]` | 1719 | — | — | — | -240 (59.3%) |
| `kt9` | 324 | [**182**](../runs/20261129T1003Z-structured-formats-n6/results/kt9_r182_zt.scheme.txt) | `Z_T` | 1795 | [182](../runs/20261129T1003Z-structured-formats-n6/results/kt9_r182_zt.scheme.txt) | `Z_T` | 1795 | -142 (43.8%) |
| `wt9` | 405 | [**201**](../runs/20261129T1003Z-structured-formats-n6/results/wt9_r201_zt.scheme.txt) | `Z_T` | 1730 | [201](../runs/20261129T1003Z-structured-formats-n6/results/wt9_r201_zt.scheme.txt) | `Z_T` | 1730 | -204 (50.4%) |

### $n = 10$ (5 / 19 formats)

| Format | Naive | Best Overall | Ring | NNZ | Best Integer / Z_T | Ring | NNZ | Savings vs Naive |
|---|---:|---:|---|---:|---:|---|---:|---:|
| `uu10` | 220 | [**189**](../runs/20261129T1003Z-structured-formats-n6/results/uu10_r189_q.scheme.txt) | `Z[1/3*5*7*11*13*17*37*137]` | 3538 | [190](../runs/20261129T1003Z-structured-formats-n6/results/uu10_r190_zt.scheme.txt) | `Z_T` | 1992 | -31 (14.1%) |
| `ut10` | 220 | [**189**](../runs/20261129T1003Z-structured-formats-n6/results/ut10_r189_q.scheme.txt) | `Z[1/3*5*7*11*13*17*37*137]` | 3538 | [190](../runs/20261129T1003Z-structured-formats-n6/results/ut10_r190_zt.scheme.txt) | `Z_T` | 1992 | -31 (14.1%) |
| `st10` | 550 | [**220**](../runs/20261129T1003Z-structured-formats-n6/results/st10_r220_q.scheme.txt) | `Z[1/2]` | 2370 | — | — | — | -330 (60.0%) |
| `kt10` | 450 | [**245**](../runs/20261129T1003Z-structured-formats-n6/results/kt10_r245_zt.scheme.txt) | `Z_T` | 2497 | [245](../runs/20261129T1003Z-structured-formats-n6/results/kt10_r245_zt.scheme.txt) | `Z_T` | 2497 | -205 (45.6%) |
| `wt10` | 550 | [**265**](../runs/20261129T1003Z-structured-formats-n6/results/wt10_r265_zt.scheme.txt) | `Z_T` | 2381 | [265](../runs/20261129T1003Z-structured-formats-n6/results/wt10_r265_zt.scheme.txt) | `Z_T` | 2381 | -285 (51.8%) |

## 4. Verification & Snapshot Export

```bash
# Rebuild manifest.json and SCORECARD.md from tracked results/
python3 code/build_catalog.py

# Independently verify every winning scheme in pure Python (exact Q arithmetic + SHA-256)
python3 catalog/verify.py --manifest catalog/manifest.json

# Export a frozen ISSAC '26-style release snapshot (e.g. for Zenodo v1.0.0)
python3 code/build_catalog.py --export-dir work/tmp/catalog-v1.0.0 --version v1.0.0 --export-format both
```
