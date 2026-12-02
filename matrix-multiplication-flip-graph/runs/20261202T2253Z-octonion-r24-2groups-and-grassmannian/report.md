# Explicit Exact Rational Rank-24 Octonion Multiplication over $\mathbb{Z}[1/30] \subset \mathbb{Q}$ via Moufang Involution $M_{e_1} \in \mathrm{Spin}(8)$

## 1. Objective & Headline Result

**Primary objective:** Determine whether the $8 \times 8 \times 8$ Cayley–Dickson octonion multiplication tensor $T_{\mathbb{O}}$ admits an explicit exact bilinear decomposition of rank $24$ over $\mathbb{Q}$, bypassing both the $\mathbb{Q}(\sqrt{3})$ obstruction of the $S_3$ representation and the split-octonion $\mathbb{Q}_p$ trap of finite-field search.

**Established Theorem (constructive, independently double-verified 512/512):**

$$R_{\mathbb{Z}[1/30]}(T_{\mathbb{O}}) \le 24 \qquad \Longrightarrow \qquad R_{\mathbb{Q}}(T_{\mathbb{O}}) \le 24.$$

- **Artifact:** [`results/octonion_r24_z30.txt`](results/octonion_r24_z30.txt) (24 rank-1 terms, `<M_{e1}>`-symmetric with 12 orbits of size 2).
- **Coefficient bounds:**
  - Factor $U$: pure integers, $\max|u_{r,i}| = 39$ (20 of 24 terms have $\max|u| \le 6$).
  - Factor $V$: pure integers, $\max|v_{r,j}| = 39$ (20 of 24 terms have $\max|v| \le 6$).
  - Factor $W$: exact rationals in $\mathbb{Z}[1/30] = \mathbb{Z}[1/2, 1/3, 1/5]$, $\max\operatorname{den}(W) = 1728$, $\operatorname{lcm}\operatorname{den}(W) = 216000 = 2^6 \cdot 3^3 \cdot 5^3$ (5-smooth: primes $2, 3, 5$ only), $\max|\operatorname{num}(W)| = 125$, total $\mathrm{nnz} = 456$.
- **Independent exact verification (zero floating-point trust):**
  - `python3 code/verify_octonion_q.py runs/20261202T2253Z-octonion-r24-2groups-and-grassmannian/results/octonion_r24_z30.txt`
    $\to$ `OK ... rank=24 exact over Q (512/512 Cayley-Dickson + norm), nnz=456`.
  - `python3 catalog/verify.py oct 8 runs/20261202T2253Z-octonion-r24-2groups-and-grassmannian/results/octonion_r24_z30.txt`
    $\to$ `op=oct n=8 rank=24 naive=64 ring=Z[1/2*3*5] nnz=456 maxden=1728 lcmden=216000 mismatches=0`.
- **Zero-dependency deterministic generator:** `python3 code/oct_r24_q_construct.py --p 3 --q 2/3 --t 1/2 --out ...` reproduces `octonion_r24_z30.txt` byte-for-byte using only Python's standard library (`fractions`, `math`).

This strictly improves the best previous explicit rational upper bound ($R_{\mathbb{Z}[1/2]}(T_{\mathbb{O}}) \le 25$, run `20261129T0855Z-octonion-r25-z12`) and upgrades our Krawczyk-certified real existence bound ($R_{\mathbb{R}}(T_{\mathbb{O}}) \le 24$, run `20261202T0830Z-octonion-r24-real-cert`) to an explicit rational algorithm over $\mathbb{Z}[1/30]$.

---

## 2. Discovery of Two New Rank-24 Components ($M_{77}$ and $M_{89}$) via Purely Rational 2-Groups in $\mathrm{Spin}(8)$

All previous real rank-24 experiments sat on the 82-dimensional $S_3$-symmetric component $M_{82}$ (`J_rk = 494/512`, `kernel = 82 = 48 + 28 + 6` moduli), where the 2D irreducible representation of $S_3$ naturally introduces $\sqrt{3}$.

In [`code/oct_2group_sweep.rs`](../../code/oct_2group_sweep.rs) (8 CPU threads, local GPU paused), we replaced $S_3$ with purely integer abelian 2-groups inside $\mathrm{Spin}(8)$:
- $V_4 = \langle \sigma_{123}, \sigma_{145} \rangle < G_2$ ($|G|=4$, 128 orbit equations),
- $C_2^3 = \langle \sigma_{123}, \sigma_{145}, \sigma_{246} \rangle < G_2$ ($|G|=8$, 64 equations),
- Moufang involution $\langle M_{e_1} \rangle = \langle (L_{e_1}, R_{e_1}, B_{e_1}) \rangle < \mathrm{Spin}(8) \setminus G_2$ where $B_{e_1}(x) = e_1 x e_1 = \operatorname{diag}(-1,-1,+1,+1,+1,+1,+1,+1)x$ ($|G|=2$, 256 equations, **zero mod-2 parity obstruction** because $M_{e_1}$ acts freely on $(e_0, e_0, e_0)$ with orbit size 2),
- $\langle M_{e_1}, M_{e_2} \rangle$ ($|G|=4$, 128 equations, zero mod-2 obstruction),
- Mixed products $\langle \sigma_{123}, M_{e_1} \rangle$, $V_4 \times \langle M_{e_1} \rangle$, $C_2^3 \times \langle M_{e_1} \rangle$, $V_4 \times \langle M_{e_1}, M_{e_2} \rangle$.

All 27 orbit configurations were automatically verified for exact $G$-equivariance (`0/512` errors) before Levenberg–Marquardt optimization.

### Measured Sweep Results (`box = 5.0` and `box = 50.0`)

| Configuration | Group | Orbit structure | Starts (`box=5`) | Bounded exact hits | Full 512 residual | Full `512×576` Jacobian rank | Kernel dim (`48 + 28 + moduli`) |
| --- | --- | --- | ---: | ---: | ---: | ---: | --- |
| `s123M1_6o4` | $\langle \sigma_{123}, M_{e_1} \rangle$ | 6 free orbits of size 4 | 160 | **1** | `9.33e-15` | **499** | **77** (`+1` modulus) |
| `M1_12o2` | $\langle M_{e_1} \rangle$ | 12 free orbits of size 2 | 160 | **1** | `1.51e-14` | **487** | **89** (`+13` moduli) |
| `V4_6o4` | $V_4 < G_2$ | 6 free orbits of size 4 | 160 (`box=50`: 160) | 0 | `5.29e-5` (border escape, `E_tot=1.0e7`) | — | — |
| `M1M2_6o4` | $\langle M_{e_1}, M_{e_2} \rangle$ | 6 free orbits of size 4 | 160 (`box=50`: 160) | 0 | `1.39e-4` (border escape, `E_tot=2.3e10`) | — | — |
| `C23_3o8` | $C_2^3 < G_2$ | 3 free orbits of size 8 | 160 (`box=50`: 160) | 0 | `5.02e-4` (border escape, `E_tot=7.7e10`) | — | — |

Both `s123M1_6o4` ($M_{77}$) and `M1_12o2` ($M_{89}$) lie on **brand-new rank-24 components strictly distinct from $M_{82}$**. In particular, $M_{89}$ has 13 continuous moduli (more than double $M_{82}$'s 6) and a 16-dimensional $\mathrm{Spin}(8)$-centralizer acting as $\mathrm{SO}(2) \times \mathrm{SO}(6)$ on mode 3 ($\operatorname{span}(e_0, e_1) \oplus \operatorname{span}(e_2, \dots, e_7)$).

---

## 3. Exact Algebraic Cracking of $M_{89}$ (`M1_12o2`)

Riemannian minimization of the total rank-1 energy $E_{\text{tot}} = \sum_{r=1}^{24} \|u_r\|^2 \|v_r\|^2 \|w_r\|^2$ along `M1_12o2` reduced $E_{\text{tot}}$ by $281\times$ in 39 steps from `88,890.2` down to `316.420647` ([`results/m1_12o2_min_etot.json`](results/m1_12o2_min_etot.json), `full512 = 1.00e-12`). Lifting a canonical $\mathrm{SO}(2) \times \mathrm{SO}(6)$ alignment of $W$ into $C_{\mathrm{Spin}(8)}(\langle M_{e_1} \rangle)$ revealed an extraordinary exact block decomposition $24 = 16 + 8$:

### Step 1: Exact $8 \times 8 \times 5$ Sub-Decomposition `D16(p, q)` via $J_4$

Define the signed-permutation involution $J_4(a, b) = (-b, \bar{a})$ on $\mathbb{O} = \mathbb{H} \oplus \mathbb{H}$. It satisfies two exact identities:
1. $J_4 L_{e_1} = R_{e_1} J_4$ (intertwines the left and right actions of $M_{e_1}$),
2. For every $u = (a, b) \in \mathbb{O}$, the octonion product $u \cdot (J_4 u) = (-2ab, (\|a\|^2 - \|b\|^2) e_0)$ vanishes identically on $e_5, e_6, e_7$.

At the aligned `M1_12o2` point, **8 of the 12 orbits** (16 rank-1 terms, `D16`) satisfy $v_k = \pm J_4 u_k$ identically (`|v_k \cdot J_4 u_k| = 1.000000000000`), have exact rational trilinear signature $s_k = +5$ per orbit ($+5/2$ per term, summing to $40 = 5 \times 8$), and decouple into an **exact 2-parameter rational family `D16(p, q)`** with $r = (p+1)/(p-1)$ and $s = pq$:
- $(a,b,c,d) = (1, p, pq, p^2 q)$ on 6 orbits,
- $(e,f,g,h) = (1, s, r, rs)$ on 2 orbits.

For every generic $(p, q) \in \mathbb{Q}^2$, `D16(p, q)` gives an **exact rational rank-16 decomposition of the first five $8 \times 8$ slices $T_{:,:,0..4}$** of $T_{\mathbb{O}}$.

### Step 2: Rank-4 Slice Splitting and the Unit Hyperbola for `D8`

The remaining **4 orbits** (8 rank-1 terms, `D8`) satisfy $B_{e_1} w_k = w_k$ (hence $w_{k,0} = w_{k,1} = 0$) and after $\mathrm{SO}(6)$ alignment satisfy $w_{k,0..4} = 0$ identically, acting purely on slices $e_5, e_6, e_7$ while `D16` contributes linear combinations $M_+ w^{(16)}_c$ ($c \in \{5, 6, 7\}$) where $M_{+,k} = u_k v_k^T + (L_{e_1} u_k)(R_{e_1} v_k)^T$:

1. **Slice $e_7$:** Subtracting the exact rational vector $w_7^{(16)} = [-w_{2,0}, w_{2,1}, w_{2,2}, -w_{2,3}, 0, 0, 0, 0]$ from $T_{:,:,7}$ produces an **exact rational rank-4 matrix $A_7$** (all 4 nonzero singular values equal; two `<M_{e1}>`-orbits).
2. **Slice $e_6$:** Subtracting $w_6^{(16)}(x, y)$ along the two symmetric monomial directions $S_\pm$ produces an **exact rational rank-4 matrix $A_6$** if and only if $(x, y)$ lies on the **unit hyperbola**
   $$x^2 - y^2 = 1,$$
   rationally parameterized by $x = \frac{t^2+1}{2t}$, $y = \frac{t^2-1}{2t}$ for $t \in \mathbb{Q}^\times$.
3. **Slice $e_5$:** Writing $T_{:,:,5} = M_+ w_5^{(16)} + X_7 + X_6$ with $X_7 \in \operatorname{End}_{M_{e_1}}(\operatorname{col} A_7, \operatorname{row} A_7)$ and $X_6 \in \operatorname{End}_{M_{e_1}}(\operatorname{col} A_6, \operatorname{row} A_6)$ has a **unique exact rational solution** (the $64 \times 24$ matrix $[M_+, B_7, B_6]$ has full rank 24).
4. **Rational splitting condition:** The two induced $4 \times 4$ operators $\mathrm{Op}_7 = X_7 A_7^+$ and $\mathrm{Op}_6 = X_6 A_6^+$ each have quadratic minimal polynomial (each eigenvalue has multiplicity 2, matching the 2D `<M_{e1}>`-invariant eigenspaces):
   - $\operatorname{disc}(\mathrm{Op}_6)$ is **automatically a rational square for every rational $t$**.
   - At $(p, t) = (3, 1/2)$ (equivalently $(p, t) = (2, 1/3)$ under $p \leftrightarrow (p+1)/(p-1)$), $\mathrm{Op}_7$ ALSO splits rationally with exact eigenvalues $\lambda_7 = \pm 25/18$ (and $\mathrm{Op}_6$ has exact rational eigenvalues $7/30$ and $-125/54$ before scaling).
5. **Exact 2D primitive Gauss lattice reduction:** Computing the primitive integer lattice basis of each 2D rational eigenspace $E \cap \mathbb{Z}^8$ and optimizing $(a, b) \in \mathbb{Z}^2$ rotations $u' = au + b L_{e_1} u$ over $q \in \mathbb{Q}$ yields the optimal point $(p, q, t) = (3, 2/3, 1/2)$:
   - `max|U, V| = 39`, `LCM(denoms(W)) = 216000 = 2^6 * 3^3 * 5^3` ($\mathbb{Z}[1/30]$), `nnz = 456`.
   - Exact orbit trilinear signatures: `[5, 5, 5, 5, 5, 5, 5, 5, 29/9, 29/9, 39/8, 913/72]`, sum $= 64$.
   - Full $512 \times 576$ Jacobian rank drops from `487` to **`485`** (`kernel = 91 = 48 + 28 + 15` moduli): our exact rational scheme lies on a 2-codimension singular/extra-symmetric stratum inside $M_{89}$!

### Comparison of Exact Rational Points Found in the `(p, q, t)` Family

| `(p, q, t)` | Exact 512/512 | `max|U, V|` | `nnz` | `LCM(den(W))` | Prime factors of `LCM(den(W))` |
| --- | :---: | ---: | ---: | ---: | --- |
| **`(3, 2/3, 1/2)`** (published) | **PASS** | **39** | 456 | **216,000** | $2^6 \cdot 3^3 \cdot 5^3$ ($\mathbb{Z}[1/30]$) |
| `(2, 3/2, 1/3)` | PASS | 46 | 456 | 576,000 | $2^9 \cdot 3^2 \cdot 5^3$ ($\mathbb{Z}[1/30]$) |
| `(2, 1, 1/3)` | PASS | 108 | 456 | 384,000 | $2^{10} \cdot 3^1 \cdot 5^3$ ($\mathbb{Z}[1/30]$) |
| `(3, 1, 1/2)` | PASS | 108 | 440 | 648,000 | $2^6 \cdot 3^4 \cdot 5^3$ ($\mathbb{Z}[1/30]$) |
| `(3, 1/2, -2)` | PASS | 162 | 456 | 21,902,400 | $2^6 \cdot 3^4 \cdot 5^2 \cdot 13^2$ |

---

## 4. Vector 1: Exact-$\mathbb{R}$ Discrete Grassmannian Search over $\mathbb{Z}$

We also implemented the exact-$\mathbb{R}$ discrete Grassmannian search (eliminating $W$ analytically via $E(U, V) = \|T_{(3)}\|_F^2 - \operatorname{Tr}(B^T G^+ B)$) in [`code/oct_grassmannian_z.rs`](../../code/oct_grassmannian_z.rs) (8 CPU threads, Cholesky-based, `1.4–6.3M` exact evaluations/second):

| Mode | Search space | Alphabet | Time / Evals | Best $E$ | Outcome |
| --- | --- | --- | --- | ---: | --- |
| `d16-j4` | 8 `<M_{e1}>`-orbits, $v_k = \pm J_4 u_k$, slices `0..4` | `{-1,0,1}` | **0.02 s** (`93K` evals) | **`4.44e-11`** (exact 0) | **Exact pure-ternary `D16` over $\mathbb{Z}[1/6]$** (`W[:,0..3]=±1/4`, `W[:,4]=±1/6`!) |
| `d16-j4` | 8 `<M_{e1}>`-orbits, $v_k = \pm J_4 u_k$, slices `0..4` | `{-2..2}` | **1.30 s** (`8.2M` evals) | **`1.88e-11`** (exact 0) | Exact integer `D16` |
| `d8-for-d16` | 4 `<M_{e1}>`-orbits completing ternary `grass_d16_m1` | `{-1,0,1}` / `{-2..2}` | 15 s / 15 s (`45M` each) | `3.74` / `1.53` | Continuous extension exists (`res=2.0e-15`, 5 moduli), but $A_6$ sits at $1/\sqrt{8}$ so no tiny ternary `D8` hit in 15 s |
| `m1-full` | 12 `<M_{e1}>`-orbits on full $T_{\mathbb{O}}$ | `{-1,0,1}` | 15 s (`47.9M` evals) | `14.14` | Negative in 15 s |
| `warm25` | 24 unconstrained pairs from `octonion_r25_z12_nnz291` | `{-1,0,1}` | 15 s (`21.2M` evals) | `15.84` | Negative in 15 s |

Notably, `grass_d16_m1.txt` proves that the $8 \times 8 \times 5$ octonion sub-tensor even has an **exact pure-ternary `{-1, 0, 1}` rank-16 decomposition over $\mathbb{Z}[1/6]$** (`W` entries solely `±1/4` and `±1/6`) that continuously extends to full rank 24 (`res = 2.04e-15`, 5 moduli).

---

## 5. Confidence, Limitations & Recommended Next Steps

- **Confidence:** **100% mathematical certainty** for $R_{\mathbb{Z}[1/30]}(T_{\mathbb{O}}) \le 24$ (zero floating-point trust; verified over exact `fractions.Fraction` by two independent verifiers checking all 512 Cayley–Dickson entries and norm multiplicativity, with byte-for-byte deterministic reproduction from pure Python standard library).
- **Limitations:**
  - The explicit rank-24 scheme uses denominators dividing $216000 = 2^6 \cdot 3^3 \cdot 5^3$ ($\mathbb{Z}[1/30]$) and integer factor entries up to `39`. Whether a pure dyadic ($\mathbb{Z}[1/2]$) or pure integer ($\mathbb{Z}$) rank-24 scheme exists remains open.
  - Whether $R_{\mathbb{Q}}(T_{\mathbb{O}}) \le 23$ or $R_{\mathbb{R}}(T_{\mathbb{O}}) \le 23$ remains open (best known lower bound is $19$).
- **Recommended next steps:**
  1. **Formalize $R_{\mathbb{Q}}(T_{\mathbb{O}}) \le 24$ in Lean 4:** Clearing the common denominator $216000$ turns `octonion_r24_z30.txt` into a pure integer identity $216000 \cdot T_{\mathbb{O}} = \sum_{r=1}^{24} u_r \otimes v_r \otimes \tilde{w}_r$ verifiable in seconds by Lean 4's kernel (`decide` / `native_decide`) — zero Krawczyk / interval arithmetic required.
  2. **Shrink ring & coefficients ($\mathbb{Z}[1/30] \to \mathbb{Z}[1/6]$ or $\mathbb{Z}[1/2]$):** Explore the full 15-modulus tangent space at `octonion_r24_z30.txt` (including its 4 immediate collinear $W$-pairs `(8,20), (9,21), (10,22), (11,23)` in a $\mathbb{Q}$-flip-graph) and test whether any other pure-ternary `d16-j4` solution admits a rational `D8` over $\mathbb{Z}[1/6]$ or $\mathbb{Z}[1/2]$.
  3. **Attack rank 23 over $\mathbb{R}$ and $\mathbb{Q}$:** Apply the exact same `<M_{e1}>` / `J_4` slice-splitting and 2-group machinery at rank 22 and 23 (e.g., `M1_11o2 + 1 fix` or `M1` with $15+8$ or $14+9$ splitting).
  4. **Integrate into catalog / release:** Add `octonion_r24_z30.txt` to the project's live rank catalog (`rank-catalog.json` / `SCORECARD.md`) and upcoming paper/conjectures release.
