# Pure-`Z_T` Symmetric/Skew Matrix-Vector & `2 + (n-2)` Block Records

## Mathematical Constructions (`code/zt_sym_block_build.py`)

All coefficients are strictly in `{-1, 0, +1}` (`denominators=[1], maxden=1, lcmden=1`).

1. **Symmetric / Skew-Off-Diag Matrix-Vector (`S_n v`, `W_n v`) in $\frac{n(n+1)}{2}$ pure-`Z_T` mults:**
   - $P_{ij} = X_{ij}(v_i + v_j)$ for $0 \le i < j < n$ ($\binom{n}{2}$ terms), added as $+P_{ij}$ to output $i$ and $s_x P_{ij}$ to output $j$.
   - $D_i = \big(X_{ii} - \sum_{j>i} s_x X_{ij} - \sum_{j<i} X_{ji}\big) v_i$ for $0 \le i < n$ ($n$ terms), added to output $i$.
2. **Skew Matrix-Vector (`K_n v`, zero diagonal) in $\frac{n(n+1)}{2} - 1$ pure-`Z_T` mults:**
   - $P_{ij} = K_{ij}(v_j - v_i)$ for $0 \le i < j < n$, routed to $(+i, +j, -(n-1))$ for $j < n-1$ and $(+i)$ for $j = n-1$.
   - $D_i = \big(\sum_{j>i} K_{ij} - \sum_{j<i} K_{ji}\big) v_i$ for $0 \le i < n-1$ ($n-1$ terms, eliminating $D_{n-1}$ completely), routed to $(+i, -(n-1))$.
   - Applying column-wise yields $\operatorname{rk}_{\mathbb{Z}_T}(\mathrm{kg}_n) \le n \left(\frac{n(n+1)}{2} - 1\right)$.
3. **Exact `2 + (n-2)` pure-`Z_T` block decompositions** for `us`, `uw`, `uk`, and `kk` using verified `rank-catalog.json` `n=7,8` subblocks, exact `2x2` bases (`us2=5`, `uw2=5`, `uk2=3`, `kk2=1`), and the pure-`Z_T` matrix-vector identities above for every rectangular $G \cdot X$ / $X \cdot H$ block.

## Verified Pure-`Z_T` World Records (9 New Records, `-519` Ranks Total!)

| Format | Previous `Z_T` | New Pure `Z_T` | Gain | `nnz` | `fmm verify-struct` |
| --- | ---: | ---: | ---: | ---: | --- |
| **`kg9`** | `473` | **`396`** | **−77** | `2592` | `mismatches=0, maxden=1, lcmden=1` |
| **`kg10`** | `722` | **`540`** | **−182** | `3600` | `mismatches=0, maxden=1, lcmden=1` |
| **`us9`** | `313` | **`299`** | **−14** | `2327` | `mismatches=0, maxden=1, lcmden=1` |
| **`us10`** | `458` | **`401`** | **−57** | `3651` | `mismatches=0, maxden=1, lcmden=1` |
| **`uw9`** | `313` | **`299`** | **−14** | `2265` | `mismatches=0, maxden=1, lcmden=1` |
| **`uw10`** | `458` | **`401`** | **−57** | `3783` | `mismatches=0, maxden=1, lcmden=1` |
| **`uk9`** | `298` | **`288`** | **−10** | `2342` | `mismatches=0, maxden=1, lcmden=1` |
| **`uk10`** | `433` | **`391`** | **−42** | `3588` | `mismatches=0, maxden=1, lcmden=1` |
| **`kk10`** (`Z_T`) | `626` | **`560`** | **−66** | `4579` | `mismatches=0, maxden=1, lcmden=1` (overall best is `Z[1/2]` rank `464`) |

(`kk9_b2_7_zt.scheme.txt` verified `rank=398`, `mismatches=0`, retained in `results/` but did not beat the existing `kk9_r383_zt` record.)
