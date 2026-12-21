# Exact Hybrid Pure-`Z` `uk8`/`uk9`/`uk10` and `(5, 4)` Pure-`Z_T` `ul9` World Records

## Summary (4 New World Records, `−36` Ranks Over Prior Best, `−55` vs Prior `Z_T`)

All four schemes are exact over $\mathbb{Z}$ (`denominators=[1]`, `maxden=1`, `lcmden=1`, valid over every commutative ring including $\mathbb{Z}, \mathbb{F}_2, \mathbb{F}_3$).

| Format | Prior Best | New Record | Gain | `nnz` | Ring | `fmm verify-struct` |
| --- | --- | ---: | ---: | ---: | --- | --- |
| **`uk10`** | `375` (`Z`) / `391` (`Z_T`) | **`357`** | **−18** (`−34` vs `Z_T`) | `3759` | `Z` | `denominators=[1] mismatches=0 naive=495 maxden=1 lcmden=1` |
| **`uk9`** | `274` (`Q`) / `276` (`Z`) / `288` (`Z_T`) | **`265`** | **−9** (`−11` vs `Z`, `−23` vs `Z_T`) | `2624` | `Z` | `denominators=[1] mismatches=0 naive=360 maxden=1 lcmden=1` |
| **`uk8`** | `187` (`Q`) / `190` (`Z_T`) / `196` (`Z`) | **`188`** | **−2 vs `Z_T`**, **−8 vs `Z`** | `1743` | `Z` | `denominators=[1] mismatches=0 naive=252 maxden=1 lcmden=1` |
| **`ul9`** | `246` (`Z_T`) / `251` (`Z_T`) | **`240`** | **−6** (`−11` vs `251`) | `2078` | `Z_T` | `denominators=[1] mismatches=0 naive=285 maxden=1 lcmden=1` |

## Constructions

### 1. Pure-`Z` Hybrid Row-Sum + Lower-Staircase Block Cover for `uk_n` (`code/uk_rowsum_hybrid_build.py`)

For `uk_n` ($U_n \cdot K_n$), the upper triangle ($r \le c$) uses the exact pure-$\mathbb{Z}$ row-sum triple theorem (`code/sk_rowsum_theorem.py`):
- `n=10`: `210` terms; `n=9`: `156` terms; `n=8`: `112` terms.

The lower-triangle staircase $\{(r, c, m) : 0 \le c < r \le m < n\}$ (with $C_{r,c} \mathrel{-}= U_{r,m} K_{c,m}$, naively $\binom{n+1}{3} = 165, 120, 84$) is tiled with disjoint exact pure-$\mathbb{Z}_T$ blocks (enforcing $\min M \ge \max R$):
- **`uk10` (`lower = 147`, `−18` vs `165`):** `ug5_r63_zt` on $C_{21}$ ($63$ vs $75$, `−12`) and two `2x3x3_r15_zt` blocks on $\{3,4\}\times\{0,1,2\}\times\{4,5,6\}$ and $\{7,8,9\}$ ($30$ vs $36$, `−6`), giving `total = 357 Z`.
- **`uk9` (`lower = 109`, `−11` vs `120`):** `ug4_r34_rec12_zt` + `10` on $C_{21}$ ($44$ vs $50$, `−6`) and permuted `2x3x5_r25_zt` $\to$ `(2,5,3)` on $\{3,4\}\times\{0,1,2\}\times\{4..8\}$ ($25$ vs $30$, `−5`), giving `total = 265 Z`.
- **`uk8` (`lower = 76`, `−8` vs `84`):** `ug4_r34_rec12_zt` on $C_{21}$ ($34$ vs $40$, `−6`) and two Strassen `2x2x2` blocks on $\{2,3\}\times\{0,1\}\times\{4,5\}$ and $\{6,7\}$ ($14$ vs $16$, `−2`).

### 2. Exact `(5, 4)` Pure-`Z_T` Block Record for `ul9` (`code/ul9_block54_build.py --mm455`)

Lifting `work/tmp/lille_f3/4x5x5.f3.txt` via `fmm lift-f3` recovers an exact pure-$\mathbb{Z}_T$ `<4, 5, 5>` scheme of rank `76` (`fixtures/4x5x5_r76_zt.scheme.txt`, `max_den=1, recon_fails=0`). Applying the cyclic tensor permutation `<4, 5, 5> -> <5, 4, 5>` replaces the `4x4x5_r62_zt + 1x4x5` (`82`) block in `ul9`:

$$47 + 29 + 76 + 44 + 44 = \mathbf{240\ (\mathbb{Z}_T)}.$$

## Supporting Fixtures (`fixtures/`)

All verified exact over $\mathbb{Z}$ (or $\mathbb{Z}[1/2]$ for `4x5x6_r90_z12`):
- `2x3x3_r15_zt.scheme.txt` (`rank=15`, `Z_T`, `fmm walk` + `fmm lift`)
- `2x3x4_r20_zt.scheme.txt` (`rank=20`, `Z_T`, `fmm walk` + `fmm lift`)
- `2x3x5_r25_zt.scheme.txt` (`rank=25`, `Z_T`, `fmm walk` + `fmm lift`)
- `4x4x5_r61_zt.scheme.txt` (`rank=61`, `Z_T`, `fmm lift-f3` on `lille_f3/4x4x5.f3.txt`)
- `4x5x5_r76_zt.scheme.txt` (`rank=76`, `Z_T`, `fmm lift-f3` on `lille_f3/4x5x5.f3.txt`)
- `4x5x6_r90_z12.scheme.txt` (`rank=90`, `Z[1/2]`, `fmm lift-f3` on `lille_f3/4x5x6.f3.txt`)
