# Pure-`Z` Row-Sum Triple Theorem for `sk_n`, `uk_n`, and `sw_n`

## Theorem (`code/sk_rowsum_theorem.py`)

All coefficients are integers (`denominators=[1], maxden=1, lcmden=1`), valid over every commutative ring $R$ (including $\mathbb{Z}$ and $\mathbb{F}_2$).

For any $n \ge 3$, fix a derangement $\pi(i) = (i+1) \bmod n$, let $r_i(A) = \sum_m A_{im}$, $r_i(B) = \sum_{m \neq i} B_{im}$, $W_r(Z) = \sum_c Z_{rc}$, and $U_{r,a,b}(Z) = W_r(Z) - Z_{ra} - Z_{rb}$.

### 1. Symmetric $\times$ Skew (`sk_n = S_n \cdot K_n`)

1. $2\binom{n}{3}$ triple terms ($0 \le i < j < k < n$, $B_{ijk} = -K_{ij} + K_{ik} - K_{jk}$):
   $$(S_{ij} - S_{ik}) B_{ijk} (U_{i,j,k} - U_{k,i,j}), \qquad (S_{ij} - S_{jk}) B_{ijk} (U_{k,i,j} - U_{j,i,k}).$$
2. $\binom{n}{2}$ pair terms ($0 \le i < j < n$): $S_{ij} B_{\mathrm{pair}}(i,j) \big((W_i - Z_{ij}) - (W_j - Z_{ji})\big)$, cancelling the accumulated $B_{ijk}$ coefficients on $S_{ij}$ minus $K_{ij}$.
3. $n$ row-sum terms: $r_i(S) r_i(K) \to Z_{i,\pi(i)}$.
4. $n(n-2)$ reduced row-sum terms ($j \neq i, \pi(i)$): $(r_i(S) - S_{ij}) K_{ij} \to Z_{ij} - Z_{i,\pi(i)}$.
5. Zero-multiplication output post-shift: $C_{i,\pi(i)} \leftarrow C_{i,\pi(i)} + C_{ii}$ on every term.

$$\operatorname{rk}_{\mathbb{Z}}(\mathrm{sk}_n) \le 2\binom{n}{3} + \binom{n}{2} + n(n-1) = \frac{n(n-1)(2n+5)}{6}.$$

### 2. Upper-Triangular $\times$ Skew (`uk_n = U_n \cdot K_n`)

Restricting the same row-sum construction to the upper triangle $r \le c$ with $W_i(Z) = \sum_{c \ge i} Z_{ic}$ yields $\binom{n}{3} + 2\binom{n}{2}$ pure-$\mathbb{Z}$ terms (with post-shift $C_{i,i+1} \leftarrow C_{i,i+1} + C_{ii}$ for $i < n-1$). Adding the $\binom{n+1}{3}$ direct lower-triangle products $-U_{rm} K_{cm} \to C_{rc}$ ($c < r \le m$) gives the same exact bound:

$$\operatorname{rk}_{\mathbb{Z}}(\mathrm{uk}_n) \le \binom{n}{3} + 2\binom{n}{2} + \binom{n+1}{3} = \frac{n(n-1)(2n+5)}{6}.$$

### 3. Symmetric $\times$ Skew-Off-Diagonal (`sw_n = S_n \cdot W_n`)

Appending the $n^2$ diagonal terms $S_{ij} W_{jj} \to C_{ij}$ to `sk_n` gives $\operatorname{rk}_{\mathbb{Z}}(\mathrm{sw}_n) \le \frac{n(n-1)(2n+5)}{6} + n^2$ (`sw10 <= 475`, beating `496`).

## Verified World Records (7 New Pure-`Z` Records, `−243` Ranks Total)

| Format | Previous Best | New Pure `Z` | Gain | `nnz` | `fmm verify-struct` |
| --- | --- | ---: | ---: | ---: | --- |
| **`sk7`** | `142` (`Z`) | **`133`** (`Z`) | **−9** | `2014` | `denominators=[1] mismatches=0 maxden=1 lcmden=1` |
| **`sk8`** | `215` (`Z[1/3]`) | **`196`** (`Z`) | **−19** | `3358` | `denominators=[1] mismatches=0 maxden=1 lcmden=1` |
| **`sk9`** | `335` (`Z_T`) | **`276`** (`Z`) | **−59** | `5278` | `denominators=[1] mismatches=0 maxden=1 lcmden=1` |
| **`sk10`** | `482` (`Z_T`) | **`375`** (`Z`) | **−107** | `7918` | `denominators=[1] mismatches=0 maxden=1 lcmden=1` |
| **`sw10`** | `496` (`Z_T`) | **`475`** (`Z`) | **−21** | `8218` | `denominators=[1] mismatches=0 maxden=1 lcmden=1` |
| **`uk9`** | `288` (`Z_T`) | **`276`** (`Z`) | **−12** | `2228` | `denominators=[1] mismatches=0 maxden=1 lcmden=1` |
| **`uk10`** | `391` (`Z_T`) | **`375`** (`Z`) | **−16** | `3199` | `denominators=[1] mismatches=0 maxden=1 lcmden=1` |
