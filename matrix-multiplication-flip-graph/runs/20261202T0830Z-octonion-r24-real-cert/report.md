# Certified Real Tensor Rank $R_{\mathbb{R}}(\mathbb{O}) \le 24$ for Octonion Multiplication

## Objective & Headline Result

We establish a rigorous, computer-assisted proof that the real bilinear tensor rank of $8 \times 8 \times 8$ Cayley–Dickson octonion multiplication $T_{\mathbb{O}}$ satisfies

$$R_{\mathbb{R}}(\mathbb{O}) \le 24,$$

improving upon Jain's 2026 bound $R_{\mathbb{R}}(\mathbb{O}) \le 25$ (`arXiv:2608.16649`) and narrowing the real rank interval to $18 \le R_{\mathbb{R}}(\mathbb{O}) \le 24$.

Unlike floating-point numerical fits, our proof is certified by a **53 KB self-contained exact integer certificate** ([`results/oct_r24_s3_krawczyk.cert.txt`](results/oct_r24_s3_krawczyk.cert.txt)) whose verification ([`code/fmm/rs/octlm.rs`](../../code/fmm/rs/octlm.rs), `fmm oct-verify-cert`) uses **100% deterministic symbolic equivariance checks and exact `checked_i128` integer arithmetic** (zero floating-point comparisons, zero randomness).

## Method: $S_3 \subset \mathrm{PSL}(2,7) \subset G_2$ Symmetry Reduction

1. **Exact signed-permutation subgroup $S_3 \subset G_2 = \mathrm{Aut}(\mathbb{O})$**:
   - Order-3 automorphism $P_3(e_i) = s_3[i]\, e_{\pi_3[i]}$ with $\pi_3 = [0,1,4,5,6,7,2,3]$ and $s_3 = [1,1,1,1,1,-1,1,-1]$. Its fixed subspace $\mathrm{Fix}(P_3) = \mathrm{span}(e_0,\, e_1,\, e_2+e_4+e_6,\, e_3+e_5-e_7)$ is a 4-dimensional rational quaternion subalgebra $\mathbb{H} \subset \mathbb{O}$.
   - Order-2 involution $P_2(e_i) = s_2[i]\, e_{\pi_2[i]}$ with $\pi_2 = [0,1,2,3,6,7,4,5]$ and $s_2 = [1,1,-1,-1,-1,1,-1,1]$, satisfying $P_2^2 = I$ and $P_2 P_3 P_2 = P_3^2$.
   - Both $P_3$ and $P_2$ are checked exhaustively on all $64$ basis products of `OCTO_SIGN`.

2. **Exact reduction from $512$ Brent equations to $88$ equations**:
   - Under $S_3$, the $512$ index triples $(a,b,c) \in \{0,\dots,7\}^3$ partition into $120$ orbits:
     - **$32$ sign-canceling orbits** whose stabilizer contains a sign-reversing element ($s_g[a]s_g[b]s_g[c] = -1$), where every $S_3$-equivariant tensor (including $T_{\mathbb{O}}$) vanishes identically.
     - **$88$ active orbits** (matching Burnside/character count $(512 + 2 \cdot 8 + 3 \cdot 0)/6 = 88$).
   - **Ansatz (24 rank-1 terms, 108 variables)**:
     - $3$ $P_2$-pairs in $\mathrm{Fix}(P_3)$ ($6$ terms, $3 \times 12 = 36$ variables),
     - $3$ full $S_3$-orbits of size $6$ ($18$ terms, $3 \times 24 = 72$ variables).
   - `fmm oct-verify-cert` verifies **symbolically** that both $P_3$ and $P_2$ permute the $24$ linear term maps bijectively with triple factor-sign products $+1$, proving that $T(x)$ is strictly $S_3$-equivariant for *every* $x \in \mathbb{R}^{108}$. Hence vanishing on the $88$ active orbit representatives implies all $512$ Brent equations hold identically.

3. **Square $88 \times 88$ reduction & Exact `checked_i128` Krawczyk / Banach Fixed-Point Theorem**:
   - Pinning $12$ scaling gauges to exact $1$ and $8$ geometric coordinates to exact $0$ yields a well-conditioned square cubic polynomial system $F: \mathbb{R}^{88} \to \mathbb{R}^{88}$.
   - Using an exact dyadic rational center $x_0 = p / 2^{26}$ and exact dyadic approximate inverse $Y = q / 2^{16}$, we verify purely in checked exact `i128` integer arithmetic for the Newton-like map $T(x) = x - Y F(x)$ on the closed box $B_\infty(x_0, r)$ with $r = 2^{-22} \approx 2.384 \times 10^{-7}$:
     - Initial residual step: $\eta = \|Y F(x_0)\|_\infty \le 7.431 \times 10^{-9}$,
     - Approximate-inverse defect: $\kappa = \|I - Y J(x_0)\|_\infty \le 2.857 \times 10^{-3}$,
     - Exact triangle-inequality Lipschitz bound on $B_\infty(x_0, r)$: $\omega(r) \ge \sup_{z \in B_\infty(x_0, r)} \|Y(J(z) - J(x_0))\|_\infty$ satisfies $\omega(r) \le 3.236 \times 10^{-2}$,
     - **Strict contraction**: $K = \kappa + \omega(r) \le \mathbf{3.522 \times 10^{-2} < 1}$,
     - **Self-map**: $\eta \le (1 - K) r$ holds with a **$31.0\times$ safety margin**.
   - By Banach's Fixed-Point Theorem, there exists a unique exact $x^* \in B_\infty(x_0, 2^{-22}) \subset \mathbb{R}^{88}$ with $F(x^*) = 0$, proving $R_{\mathbb{R}}(\mathbb{O}) \le 24$.

## Supporting Experiments & Negative Probes

| Solver / Ansatz | Rank | Vars | Eqs | Converged Bounded | Best $\|R_{512}\|_2$ | Notes |
| --- | ---: | ---: | ---: | ---: | ---: | --- |
| `oct-z3` (`6` fixed + `6` $\mathbb{Z}_3$-orbits) | 24 | 216 | 176 | **40 / 200** | `1.23e-14` | Full Jacobian rank `176/176` (`min_chol_diag = 0.168`), 16D smooth real variety |
| `oct-cert-s3` (`3` $P_2$-pairs + `3` $S_3$-orbits) | 24 | 108 | 88 | **7 / 80** | `1.05e-14` | **Certified exact `checked_i128` Krawczyk proof** ($K = 0.0352 < 1$) |
| `oct-z3` (`3` fixed + `7` $\mathbb{Z}_3$-orbits) | 24 | 204 | 176 | 0 / 200 | `5.02e-3` | Negative |
| `oct-z3-opt` ($\kappa$-paired $\mathbb{Z}_3$, `3+3` pairs) | 24 | 108 | 176 | 0 / 80 | `2.94e-3` | Negative |
| `oct-z3` (`5` fixed + `6` $\mathbb{Z}_3$-orbits) | 23 | 204 | 176 | 0 / 200 | `6.08e-3` | Negative |
| `oct-z3` (`2` fixed + `7` $\mathbb{Z}_3$-orbits) | 23 | 192 | 176 | 0 / 200 | `1.27e-2` | Negative |
| `oct-s3-probe` (all 4 $P_2$-parity fixed types, `r=22,23`) | 22–23 | 96–102 | 88 | 0 / 40 each | `8.22e-3` | Negative |

## Limitations & Open Questions

- This proves **$R_{\mathbb{R}}(\mathbb{O}) \le 24$** (existence of an exact real rank-24 decomposition in an explicit $2^{-22}$ box), **not yet $R_{\mathbb{Q}}(\mathbb{O}) \le 24$**. The best explicit rational scheme remains our rank-25 scheme over $\mathbb{Z}[1/2]$ ([`runs/20261129T0855Z-octonion-r25-z12/`](../20261129T0855Z-octonion-r25-z12/report.md)).
- Because the $S_3$ rank-24 locus is an 8-dimensional smooth real variety defined over $\mathbb{Z}$ (16-dimensional in the full $\mathbb{Z}_3$ locus), searching for an explicit rational ($\mathbb{Q}$) or low-degree algebraic point on this variety (or formalizing the `i128` Krawczyk check directly in Lean 4) is an immediate next step.

## Reproduction

```bash
# Build CPU-only verifier (~20s)
CARGO_TARGET_DIR=$PWD/work/builds/fmm-cpu cargo build --manifest-path code/fmm/Cargo.toml --no-default-features --release

# Independently verify the committed exact i128 Krawczyk certificate (<50 ms)
work/builds/fmm-cpu/release/fmm oct-verify-cert runs/20261202T0830Z-octonion-r24-real-cert/results/oct_r24_s3_krawczyk.cert.txt

# Reproduce certificate generation from scratch (~3s)
work/builds/fmm-cpu/release/fmm oct-cert-s3 --out /tmp/oct_r24_test.cert.txt
```
