# Certified Real Tensor Rank $R_{\mathbb{R}}(\mathbb{O}) \le 24$ for Octonion Multiplication

## Objective & Headline Result

We establish a rigorous, computer-assisted proof that the real bilinear tensor rank of $8 \times 8 \times 8$ Cayley–Dickson octonion multiplication $T_{\mathbb{O}}$ satisfies

$$R_{\mathbb{R}}(\mathbb{O}) \le 24,$$

improving upon Jain's 2026 bound $R_{\mathbb{R}}(\mathbb{O}) \le 25$ (`arXiv:2608.16649`) and narrowing the real rank interval to $18 \le R_{\mathbb{R}}(\mathbb{O}) \le 24$.

Unlike floating-point numerical fits, our proof is certified by a **53 KB self-contained exact integer certificate** ([`results/oct_r24_s3_krawczyk.cert.txt`](results/oct_r24_s3_krawczyk.cert.txt)) independently verified by **two separate zero-float exact verifiers**:
1. Our Rust `checked_i128` verifier ([`code/fmm/rs/octlm.rs`](../../code/fmm/rs/octlm.rs), `fmm oct-verify-cert`), and
2. A **zero-dependency standalone Python 3 exact-rational (`fractions.Fraction`) verifier** ([`code/verify_octonion_bounds.py`](../../code/verify_octonion_bounds.py)) written from scratch, which independently constructs the Cayley–Dickson octonions, proves unitality, alternativity, and Hurwitz norm-multiplicativity $\|xy\|^2 = \|x\|^2 \|y\|^2$ symbolically on all $8^4$ quartic terms, checks all 512 Brent equations directly as exact multivariate polynomial identities in $\mathbb{Z}[x_0, \dots, x_{107}]$ (no group-theory black box), and verifies both Theorem A ($R_{\mathbb{Z}[1/2]}(\mathbb{O}) \le 25$) and Theorem B ($R_{\mathbb{R}}(\mathbb{O}) \le 24$) in `< 0.1 s`.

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
   - By Banach's Fixed-Point Theorem, there exists a unique exact $x^* \in B_\infty(x_0, 2^{-22}) \subset \mathbb{R}^{88}$ with $T(x^*) = x^*$, i.e. $Y F(x^*) = 0$. Since $\|I - Y J(x_0)\|_\infty = \kappa < 1$, the matrix $Y J(x_0)$ is invertible (by Neumann series), hence $Y$ is invertible and $F(x^*) = 0$, proving $R_{\mathbb{R}}(\mathbb{O}) \le 24$.

## Independent Exact-Rational Python Verification (`code/verify_octonion_bounds.py`)

Running `python3 code/verify_octonion_bounds.py` (standard library only, exact `int` / `fractions.Fraction`, zero floats in any proof step, `< 0.1 s`) independently confirms:

- **Octonion axioms**: constructs $T_{\mathbb{O}}$ via Cayley–Dickson doubling $\mathbb{R} \to \mathbb{C} \to \mathbb{H} \to \mathbb{O}$, proves unitality, alternativity, and exact Hurwitz norm-multiplicativity $\|xy\|^2 = \|x\|^2 \|y\|^2$ on all $8^4$ quartic terms, and recovers the 7 oriented Fano lines `[(1,2,3), (1,4,5), (1,7,6), (2,4,6), (2,5,7), (3,4,7), (3,6,5)]`.
- **Theorem A ($R_{\mathbb{Z}[1/2]}(\mathbb{O}) \le 25$)**: verifies all 512/512 exact Brent equations for [`octonion_r25_z12.txt`](../../runs/20261129T0855Z-octonion-r25-z12/results/octonion_r25_z12.txt) (`max_den=2`, `max_num=2`, `nnz=295`), implying $R_F(\mathbb{O}_F) \le 25$ over every field $F$ with $\mathrm{char}(F) \ne 2$.
- **Symbolic 512 $\to$ 88 reduction (no group-theory black box)**: directly expands all 512 Brent polynomials in $\mathbb{Z}[x_0, \dots, x_{107}]$ and verifies that **96** are identically $0$ and the remaining **416** are each identically equal to $\pm F_i(x)$ for one of the 88 canonical representatives.
- **Theorem B ($R_{\mathbb{R}}(\mathbb{O}) \le 24$)**: independently computes exact rational $\eta = 7.430553 \times 10^{-9}$, $\kappa = 2.856675 \times 10^{-3} < 1$, conservative exact Lipschitz bound $\omega(r) = 2.743549 \times 10^{-2}$ over the entire box $B_\infty(x_0, 2^{-22})$, strict contraction $K = \kappa + \omega(r) = 3.029216 \times 10^{-2} < 1$, and self-map margin $(1-K)r/\eta = 31.11\times$, plus direct full-512 residual $\|F_{512}(x_0)\|_\infty = 1.068390 \times 10^{-7}$.

## Supporting Experiments & Negative Probes

| Solver / Ansatz | Rank | Vars | Eqs | Converged Bounded | Best $\|R_{512}\|_2$ | Notes |
| --- | ---: | ---: | ---: | ---: | ---: | --- |
| `oct-z3` (`6` fixed + `6` $\mathbb{Z}_3$-orbits) | 24 | 216 | 176 | **40 / 200** | `1.23e-14` | Numerical full Jacobian row rank `176/176` (`min_chol_diag = 0.168`, 16D local geometric freedom beyond 24 scaling gauges) |
| `oct-cert-s3` (`3` $P_2$-pairs + `3` $S_3$-orbits) | 24 | 108 | 88 | **7 / 80** | `1.05e-14` | **Certified exact Krawczyk proof** (Rust `i128`: $K = 0.0352$; Python `Fraction`: $K = 0.0303 < 1$) |
| `oct-z3` (`3` fixed + `7` $\mathbb{Z}_3$-orbits) | 24 | 204 | 176 | 0 / 200 | `5.02e-3` | Negative |
| `oct-z3-opt` ($\kappa$-paired $\mathbb{Z}_3$, `3+3` pairs) | 24 | 108 | 176 | 0 / 80 | `2.94e-3` | Negative |
| `oct-z3` (`5` fixed + `6` $\mathbb{Z}_3$-orbits) | 23 | 204 | 176 | 0 / 200 | `6.08e-3` | Negative |
| `oct-z3` (`2` fixed + `7` $\mathbb{Z}_3$-orbits) | 23 | 192 | 176 | 0 / 200 | `1.27e-2` | Negative |
| `oct-s3-probe` (all 4 $P_2$-parity fixed types, `r=22,23`) | 22–23 | 96–102 | 88 | 0 / 40 each | `8.22e-3` | Negative |

## Limitations & Open Questions

- This proves **$R_{\mathbb{R}}(\mathbb{O}) \le 24$** (existence of an exact real rank-24 decomposition in an explicit $2^{-22}$ box), **not yet $R_{\mathbb{Q}}(\mathbb{O}) \le 24$**. The best explicit rational scheme remains our rank-25 scheme over $\mathbb{Z}[1/2]$ ([`runs/20261129T0855Z-octonion-r25-z12/`](../20261129T0855Z-octonion-r25-z12/report.md)), which holds over every field of characteristic $\ne 2$.
- At the certified point $x^*$, the $88 \times 88$ Jacobian of the pinned $S_3$ system is proved nonsingular (by $\kappa + \omega(r) < 1$), so by the Implicit Function Theorem the unpinned $S_3$ rank-24 solution set is locally a smooth 20-dimensional manifold (8 geometric dimensions modulo 12 scaling gauges) in a neighborhood of $x^*$. Whether this locus (or the wider $\mathbb{Z}_3$ locus) contains an explicit rational ($\mathbb{Q}$) or low-degree algebraic point, as well as a full Lean 4 kernel formalization, remains an active next step.

## Reproduction

```bash
# 1. Independent zero-dependency Python exact-rational verification of BOTH Theorem A (25 Z[1/2]) and Theorem B (24 R) (<0.1s)
python3 code/verify_octonion_bounds.py

# 2. Build Rust CPU-only verifier (~20s)
CARGO_TARGET_DIR=$PWD/work/builds/fmm-cpu cargo build --manifest-path code/fmm/Cargo.toml --no-default-features --release

# 3. Independently verify the committed exact i128 Krawczyk certificate in Rust (<50 ms)
work/builds/fmm-cpu/release/fmm oct-verify-cert runs/20261202T0830Z-octonion-r24-real-cert/results/oct_r24_s3_krawczyk.cert.txt

# 4. Reproduce certificate generation from scratch (~3s)
work/builds/fmm-cpu/release/fmm oct-cert-s3 --out /tmp/oct_r24_test.cert.txt
```
