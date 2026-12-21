# Generalized Alternating-Tower Theorem for `ss`, `ww`, `kk`, `wt`, `kt` (`Z[1/2]`)

## Discovery & Motivation

Structural matrix-rank and exponent analysis of `rank-catalog.json` (after `evening2-pt2-wide2-60m`) exposed an anomalous super-cubic growth exponent on `kk` ($\alpha(8\to 9)=4.44$, $\alpha(9\to 10)=4.66$) and `sk` ($\alpha=3.34\text{--}3.45$), while factor-matrix inspection of `ss10_r430_q` showed a pure algebraic skeleton:
- `rk(A) = {1: 1, 2: 429}`, `rk(B) = {1: 1, 2: 429}`, `rk(C) = {1: 190, 2: 240}`
- `240 = 2 * C(10, 3)` triple-product terms in `Z_T` (`nnz=(2,2,3)`)
- `190 = 2 * 10^2 - 10` alternating prefix/suffix 1D tower terms over `Z[1/2]`

Generalizing that identity to **all** same-symmetry pairs $(s_a = s_b \in \{+1, -1\})$ yields an exact closed-form `Z[1/2]` decomposition implemented in [`code/tower_theorem.py`](../../code/tower_theorem.py).

## Exact Closed-Form Upper Bounds (over `Z[1/2]`, `denominators=[1, 2]`)

1. **Alternating 1D tower (exact middle-index telescoping):** for each $k, j \in \{0,\dots,n-1\}$,
   $$u_{k,j} = A_{j,k} + 2\sum_{t<j} A_{t,k}, \qquad v_{k,j} = B_{k,j} + 2\sum_{s>j} (-1)^{s-j} B_{k,s}$$
   emit to the upper triangle $C_{t,k}$ ($j<k$), diagonal $C_{k,k}$ ($j=k$), or $C_{k,s}$ ($j>k$) with weights in $\{\pm \frac{1}{2}, \pm 1\}$. For full products (`ss`, `ww`, `kk`), add the exact transpose lower tower omitting $j=k$ and dropping diagonal $C_{k,k}$. For `wt`/`kt` (symmetric output), keep only the upper tower.
2. **Triple collapse:** for every $0 \le i < j < k < n$, let $p = (-1)^{k-j-1}$.
   - **Symmetric ($s_a = s_b = +1$, `ss`):** $(p A_{ij} + A_{ik})(-B_{ik} + B_{jk}) \to C_{ij} + p C_{ik} - p C_{jk}$ leaves **zero** extra terms.
   - **Skew / skew-off-diag ($s_a = s_b = -1$, `ww`, `kk`, `wt`, `kt`):** $(p A_{ij} - A_{ik})(B_{ik} + B_{jk}) \to C_{ij} + p C_{ik} - p C_{jk}$ leaves residual $+2 A_{ik} B_{ik}$ on the same output vector, absorbed by **one** pair term per $(i,k)$ with $k-i \ge 2$ — exactly $\binom{n-1}{2}$ terms total.

Resulting exact bounds (verified `mismatches=0` with `fmm verify-struct`):
- $\operatorname{rk}_{\mathbb{Z}[1/2]}(\mathrm{ss}_n) \le 2n^2 - n + 2\binom{n}{3} = \frac{n^3 + 3n^2 - n}{3}$
- $\operatorname{rk}_{\mathbb{Z}[1/2]}(\mathrm{ww}_n) \le 2n^2 - n + 2\binom{n}{3} + \binom{n-1}{2}$
- $\operatorname{rk}_{\mathbb{Z}[1/2]}(\mathrm{kk}_n) \le 2n^2 - n - 2 + 2\binom{n}{3} + \binom{n-1}{2}$ (the two terms $(k=0,j=0)$ and $(k=n-1,j=n-1)$ vanish)
- $\operatorname{rk}_{\mathbb{Z}[1/2]}(\mathrm{wt}_n) \le n^2 + \binom{n}{3} + \binom{n-1}{2}$
- $\operatorname{rk}_{\mathbb{Z}[1/2]}(\mathrm{kt}_n) \le n^2 - 2 + \binom{n}{3} + \binom{n-1}{2}$

## Verified World Records (7 New Records, `-252` Ranks Total!)

| Format | Previous Best | New `Z[1/2]` Record | Gain | `nnz` | `fmm verify-struct` |
| --- | --- | ---: | ---: | ---: | --- |
| **`wt7`** | `104 Z[1/2]` | **`99`** | **−5** | `907` | `mismatches=0, maxden=2, lcmden=2` |
| **`wt8`** | `147 Z` | **`141`** | **−6** | `1366` | `mismatches=0, maxden=2, lcmden=2` |
| **`wt9`** | `201 Z_T` | **`193`** | **−8** | `1959` | `mismatches=0, maxden=2, lcmden=2` |
| **`wt10`** | `265 Z_T` | **`256`** | **−9** | `2702` | `mismatches=0, maxden=2, lcmden=2` |
| **`kk9`** | `383 Z_T` | **`347`** | **−36** | `3511` | `mismatches=0, maxden=2, lcmden=2` |
| **`kk10`** | `626 Z_T` | **`464`** | **−162** | `4902` | `mismatches=0, maxden=2, lcmden=2` |
| **`ww10`** | `492 Z_T` | **`466`** | **−26** | `5122` | `mismatches=0, maxden=2, lcmden=2` |

In addition, `wt6_r66_q.scheme.txt` ties the existing `wt6 = 66 Z[1/2]` record while cutting `nnz` from `686 → 564` (−122, −17.8%).

## Sign-Parity Obstruction for Mixed Symmetry (`sw`, `sk`)

For $s_a = +1, s_b = -1$, the product of the three desired triple signs $(s_a, 1, s_b)$ equals $-1$ (versus $+1$ when $s_a = s_b$), so the single-term rank-1 triple collapse does not directly eliminate all three off-diagonal triple entries modulo $A_{ik} B_{ik}$.

## Next Steps (Enabled by `Z[1/2] ≡ F_3` Reduction)

Because `denominators = [1, 2]` contains no factor of `3`, every tower scheme reduces **losslessly modulo 3** to a valid `F3` seed for `fmm gpu --ring f3 --flags 314941` (`walk_f3_tabu.cu` supports both `wide=1` and `wide=2` `kTabu`). Next GPU campaign (`night9`) should seed `F3` `kTabu` directly from `kk10_r464_q`, `kk9_r347_q`, `ww10_r466_q`, `wt10_r256_q`, `wt9_r193_q`, and `wt8_r141_q` to push strictly below these closed-form bounds (notice `kt` already sits 11–16 ranks below its own tower bound for every $n=6..10$, and `ss` sits 7–12 ranks below for $n=5..8$).
