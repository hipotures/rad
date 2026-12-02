# Rank-24 Octonion Rationalization Probes II: $S_3 \times \langle \tau \rangle$ Conjugation Symmetry, Riemannian Energy Minimization on $M_{S_3}$ with 200-Digit KKT PSLQ over $\mathbb{Q}(\sqrt{3})$, and $\sigma$-Equivariant $\mathbb{F}_9 / \mathbb{F}_{49}$ Flip-Graph

## Objective

Following our earlier rationalization probes ([20261202T1142Z](../20261202T1142Z-octonion-r24-signature-monodromy/report.md) establishing $d_{\text{moduli}} \ge 717$ for generic triality signatures on $M_{S_3}$, [20261202T1206Z](../20261202T1206Z-octonion-r24-zorn-and-char0-probes/report.md), and [20261202T1230Z](../20261202T1230Z-octonion-r24-pool-subscheme-and-zorn-r21/report.md) proving the Zorn rank-21 null-cone obstruction and ruling out $k \le 8$ subscheme rewrites), we test three remaining concrete hypotheses for locating a rational ($\mathbb{Q}$) or quadratic ($\mathbb{Q}(\sqrt{3})$ / $\mathbb{Q}(\sqrt{d})$) rank-24 octonion multiplication scheme:

1. **Order-12 symmetry $S_3 \times \langle \tau \rangle$ ([oct_tau_and_norm.rs](../../../code/oct_tau_and_norm.rs) `tau-sweep` & `tau-deep`)**: Impose the exact octonion conjugation anti-automorphism $\tau(u \otimes v \otimes w) = \bar{v} \otimes \bar{u} \otimes \bar{w}$, which commutes with all of $G_2$ (and $S_3$) without cyclically permuting all three modes.
2. **Riemannian norm & energy minimization on $M_{S_3}$ + 200-digit KKT PSLQ over $\mathbb{Q}(\sqrt{3})$ ([oct_tau_and_norm.rs](../../../code/oct_tau_and_norm.rs) `norm-min`, [oct_polish_minima_pslq.py](../../../code/oct_polish_minima_pslq.py))**: Descend directly along the smooth 20D manifold $M_{S_3}$ (keeping $\|F_{512}(z)\|_\infty < 10^{-11}$) to minimize $\|T_{HHH}^{(6)}\|_F^2$ (currently $\approx 19.0$ at $x^*$), the $\mathrm{Spin}(8) \times \text{scale}$-invariant total term energy $E_{\text{tot}} = \sum_{r=1}^{24} \|u_r\|_2^2 \|v_r\|_2^2 \|w_r\|_2^2$ (currently $\approx 6449$ at $x^*$), and equal/zero-signature strata; then polish exact stationary points via the $181 \times 181$ KKT system to 200 decimal digits and run gauge-free PSLQ over $\mathbb{Q}$, $\mathbb{Q}(\sqrt{3})$, $\mathbb{Q}(\sqrt{2})$, $\mathbb{Q}(\sqrt{5})$, and general degree $\le 12$.
3. **$\sigma$-equivariant flip-graph over $\mathbb{F}_9 = \mathbb{F}_3(i)$ and $\mathbb{F}_{49} = \mathbb{F}_7(i)$ ([oct_f9_flip.rs](../../../code/oct_f9_flip.rs))**: Search exact $\sigma$-invariant decompositions ($s$ real terms + $p$ conjugate pairs) targeting Gaussian descent rank $r_G = s + 3p \le 24$, with automatic exact mod-$p^2$ Hensel liftability checks (both fixed-support and full-support).

---

## Measured Results & Exact Structural Findings

### 1. Order-12 Conjugation Symmetry $S_3 \times \langle \tau \rangle$

- **Exact orbit reduction**: Verified $\tau_{12}(u\otimes v\otimes w) = \bar{v}\otimes\bar{u}\otimes\bar{w}$ (and triality mates $\tau_{13}, \tau_{23}$) have `0 / 512` errors on $T_{\mathbb{O}}$. Under $S_3 \times \langle \tau_{12} \rangle$, the 512 Brent equations partition into **`44` active orbits** (sizes `{12: 22, 6: 16, 3: 2, 2: 2, 1: 2}`) and `30` sign-canceling orbits — cutting the 88 $S_3$ equations exactly in half.
- **Exact classification of $\tau$-stable real rank-1 orbits**: If $\tau(a \otimes b \otimes c) = a \otimes b \otimes c$ over $\mathbb{R}$, then $\bar{b} = \alpha a, \bar{a} = \beta b, \bar{c} = \gamma c$ with $\alpha\beta\gamma = 1$. Conjugating $\bar{b} = \alpha a$ gives $b = \alpha \bar{a} = \alpha\beta b$, forcing $\alpha\beta = 1$ and $\gamma = +1$ unconditionally. Identically, for $P_2 \tau$, $(P_2\circ\mathrm{conj})^2 = I$ forces $P_2\bar{c} = +c$. Hence every $\tau$-stable `Fix2` or `Orb6` is either `id+` ($v=\bar{u}, w \in \mathbb{R} e_0$), `P2+` ($v = P_2\bar{u}, w \in \operatorname{Fix}(P_2\circ\mathrm{conj})$, dimension 3 in $H$ and 5 in $\mathbb{O}$), or a swapped pair.
- **Exhaustive 25-configuration sweep** (20 even-orbit `3*Fix2 + 3*Orb6` combinations + 5 odd-orbit `Fix1`/`Fix3` variants $\times$ 200 starts $\times$ 1,200 LM iters = `5,000` runs in `24.19 s`, 12 threads; log: [tau_sweep.log](results/tau_sweep.log)):
  - **Every ansatz verified symbolically** to `< 1e-11` for both $S_3$ and $\tau$ equivariance prior to LM.
  - **`0 / 5,000` exact bounded solutions**.
  - `24 / 25` configurations hit hard residual walls (`best_res = 0.442–1.844`, `full512 = 0.234–1.000`).
- **Deep box-scaling diagnostic on the unique near-zero configuration `f2p2_f2pair_o6p2_o6pair`** (`56` vars, `50` geom, `44` eqs; `300` starts $\times$ `3,000` LM iters per box = `1,500` runs; log: [tau_deep.log](results/tau_deep.log)):

| Box limit $B$ | Exact hits (`<1e-9`) | `best_res` | `full512` max err | `max|x|` | $E_{\text{tot}}$ | Diagnosis |
| ---: | ---: | ---: | ---: | ---: | ---: | --- |
| `3.0` | `0 / 300` | `5.497e-2` | `1.882e-2` | `3.000` | `2.50e4` | Pinned on box wall |
| `6.0` | `0 / 300` | `3.159e-3` | `9.991e-4` | `6.000` | `3.41e6` | Border-rank escape |
| `15.0` | `0 / 300` | `2.983e-4` | `9.422e-5` | `15.000` | `3.71e8` | Border-rank escape |
| `50.0` | `0 / 300` | `2.419e-4` | `7.565e-5` | `22.668` | `5.58e8` | Border-rank escape |
| `500.0` | `0 / 300` | `1.553e-4` | `5.236e-5` | `55.293` | `1.42e9` | Border-rank escape |

  **Conclusion (Path 2)**: `f2p2_f2pair_o6p2_o6pair` exhibits a textbook border-rank escape ($E_{\text{tot}}$ diverging past $10^9$ while residual stalls above $10^{-4}$). Across all 25 $S_3 \times \langle \tau \rangle$ shapes (`6,500` LM runs total), we find zero exact bounded rank-24 solutions.

---

### 2. Riemannian Norm/Energy Continuation on $M_{S_3}$ & 200-Digit KKT PSLQ over $\mathbb{Q}(\sqrt{3})$

Starting from $x^*$ (`E_tot = 6448.96`, `HHH_norm = 18.993`) plus `20` freshly harvested random smooth points on $M_{S_3}$ (`160` LM starts, `full512 < 1e-11`), we ran `90` Riemannian projected-gradient + minimum-norm Gauss–Newton retraction trajectories directly on $M_{S_3}$ (rebalancing all 6 generator scalings at each step; log: [norm_min.log](results/norm_min.log), candidates: [norm_min_candidates.json](results/norm_min_candidates.json)):

1. **Minimizing $\|T_{HHH}^{(6)}\|_F^2$ alone (`hhh`, 21 runs)**:
   - All 8 top trajectories converged toward a **border-rank asymptote near $\|T_{HHH}^{(6)}\|_F^2 \approx 22.00$** ($\|T_{HHH}^{(6)}\|_F \approx 4.690$ vs `4.0` for $T_{\mathbb{O}}|_{HHH}$), where the signature sums decouple to $2\sum s_{\text{Fix}} \to 16$ and $6\sum s_{\text{Orb}} \to 48$, while $E_{\text{tot}}$ blows up to **`4.18e5`–`3.13e7`**. Thus minimizing only the $HHH$ block pushes solutions to infinity rather than to a cleaner bounded point.
2. **Minimizing total $\mathrm{Spin}(8) \times \text{scale}$-invariant energy $E_{\text{tot}} = \sum_{r=1}^{24} \|u_r\|^2 \|v_r\|^2 \|w_r\|^2$ (`etot`, 21 runs)**:
   - Because $E_{\text{tot}}$ is coercive and fully symmetry-invariant, trajectories converged sharply in `< 90` steps to **reproducible, isolated canonical local minima on the 5D moduli space $\mathcal{M}_{S_3}$**:
     - **Global-lowest basin (`E_tot = 432.3481...`, `HHH = 7.2516`)** — **`14.9x` lower energy and `2.62x` lower $HHH$ norm than $x^*$** — reached identically (up to orbit relabeling) from **3 independent starts** (`rand_81`, `rand_131`, `rand_133`), with signatures `[2.07471, 2.83033, 3.21211 | 2.13392, 2.31839, 3.50864]`.
     - **Second canonical basin (`E_tot = 730.9455...`, `HHH = 8.2203`)** — reached identically from **2 independent starts** (`rand_1`, `rand_112`).
     - **Third basin (`E_tot = 1726.6352...`, `HHH = 19.2525`)** (`rand_120`); $x^*$ itself descended to a separate local minimum `E_tot = 1867.0793`, `HHH = 9.4902`.
3. **Exact 200-Digit KKT Polishing & Gauge-Free PSLQ** ([oct_polish_minima_pslq.py](../../../code/oct_polish_minima_pslq.py), log: [pslq_minima.log](results/pslq_minima.log)):
   - Solved the exact `181 x 181` Lagrange-multiplier KKT polynomial system ($F(z) = 0$, $\nabla_{\text{free}} E_{\text{tot}} + J_F^T \lambda = 0$) in 200-digit `mpmath` Newton for the top three canonical minima.
   - Tested **`22` strictly $\mathrm{Spin}(8) \times \text{scale}$-invariant quantities** per minimum (`E_tot`, 6 `sig_orb`, 6 `norm_sig2`, 9 `cos2_Fix`) with PSLQ over $\mathbb{Q}$, $\mathbb{Q}(\sqrt{3})$, $\mathbb{Q}(\sqrt{2})$, $\mathbb{Q}(\sqrt{5})$ (`tol = 1e-120`, `maxcoeff = 1e10`) AND general minimal polynomials of degree $\le 12$ (`tol = 1e-110`, `maxcoeff = 1e8`):

| Canonical KKT Minimum | KKT Residual | $E_{\text{tot}}$ (18 digits) | PSLQ hits ($\mathbb{Q}, \mathbb{Q}(\sqrt{3}), \mathbb{Q}(\sqrt{2}), \mathbb{Q}(\sqrt{5}), \deg \le 12$) |
| --- | ---: | ---: | ---: |
| `kkt_etot_min_432` | `1.09e-197` | `432.34813580027706` | **`0 / 22`** |
| `kkt_etot_min_731` | `3.68e-197` | `730.94546260193850` | **`0 / 22`** |
| `kkt_etot_min_1727` | `3.18e-197` | `1726.6351953193931` | **`0 / 22`** |

   - **Basis-independence implication**: Because all 22 tested quantities are exact rational invariants of $\mathrm{Spin}(8) \times (\mathbb{R}^\times)^{12}$ (independent of any choice of $T^3 = C_{\mathrm{Spin}(8)}(S_3)$ angle or isotypic basis), **`0 / 66` hits mathematically rules out $\mathbb{Q}$, $\mathbb{Q}(\sqrt{3})$, $\mathbb{Q}(\sqrt{2})$, $\mathbb{Q}(\sqrt{5})$, and any degree-$\le 12$ small-height algebraic representation** for all three canonical minimal-energy points on $M_{S_3}$.
   - Straight-line real homotopies from the low-energy / `eqsig` / `zerosig0` points toward 6 symmetric rational signature targets (`(8/3)^6`, `(2,2,4|2,2,4)`, `(3,3,2|2,3,3)`, `(0,2,6|2,2,4)`, `(0,3,5|2,2,4)`, `(2,3,3|2,2,4)`) all encountered real folds before reaching the targets.

---

### 3. $\sigma$-Equivariant Flip-Graph over $\mathbb{F}_9 = \mathbb{F}_3(i)$ and $\mathbb{F}_{49} = \mathbb{F}_7(i)$

Implemented a 12-thread Rust $\sigma$-equivariant $\mathbb{F}_{p^2}$ flip-graph with canonical `u64`/`u128` vector keys (`~4M` exact flips/s) covering all 7 exact $\sigma$-equivariant move types (`R-R`, `R-R -> Pair`, `Pair -> R-R`, `R-Pair`, `Pair-Pair`, `Intra-Pair SL2(sigma)`, `Plus`) and all 4 reductions (`R+R->R`, `Pair->R`, `R+Pair->R`, `Pair+Pair->Pair`), self-tested `500/500` exact against $T_{\mathbb{O}} \bmod p$.

- **Positive control (Hensel verifier)**: On our true char-0 $\mathbb{Z}[1/2]$ rank-25 seed (`octonion_r25_z12_nnz291.txt`), the exact mod-$p^2$ Hensel solver immediately passes **`fixed_p2 = true, full_p2 = true, Jrk = 504`** at both $p = 3$ (`null = 3/25`) and $p = 7$ (`null = 0/25`).
- **Search from characteristic-0 seeds only (`octonion_r25_z12_nnz291` + `naive_64`)**:
  - Over $\mathbb{F}_9$ (`232,907,224` steps, 60 s): `best_r_C = 25, best_r_G = 25`, **`0`** hits with $r_G \le 24$.
  - Over $\mathbb{F}_{49}$ (`241,702,797 + 115,055,918 = 356,758,715` steps, 90 s total; [f49_flip.log](results/f49_flip.log)): `best_r_C = 25, best_r_G = 25`, **`0`** hits with $r_G \le 24$.
- **Search over $\mathbb{F}_9$ including the $\mathbb{F}_3$ rank-21 seed `oct_r21_37369e2b83aa36d0.scheme.txt`** (`208,951,957` steps, 45 s; [f9_flip.log](results/f9_flip.log)): reached `75,425,385` states with $r_G = s + 3p \le 24$, testing `4,000` unique deduplicated states:

| $(s, p)$ | $r_{\mathbb{C}} = s+2p$ | $r_G = s+3p$ | Unique tested | `fixed_p2` (fixed support) | `full_p2` (unconstrained) | `non_all_null` |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| `(21, 0)` | 21 | 21 | 1 | **0** | 1 | 0 |
| `(22, 0)` | 22 | 22 | 3,352 | **0** | 3,352 | 15 |
| `(23, 0)` | 23 | 23 | 157 | **0** | 157 | 0 |
| `(20, 1)` | 22 | 23 | 246 | **0** | 246 | 1 |
| `(24, 0)` | 24 | 24 | 229 | **0** | 229 | 0 |
| `(21, 1)` | 23 | 24 | 13 | **0** | 13 | 0 |
| `(18, 2)` | 22 | 24 | 2 | **0** | 2 | 0 |
| **Total** | — | $\le 24$ | **4,000** | **`0 / 4,000`** | `4,000 / 4,000` | `16 / 4,000` (`0.4%`) |

- **Exact Number-Theoretic Explanation of the $\mathbb{F}_{p^2}$ Split Basin Trap**:
  - Over **every** $p$-adic field $\mathbb{Q}_p$, the octonion norm form $\sum_{k=0}^7 x_k^2$ is **isotropic** (e.g., $-2 \equiv 1 \pmod 3$ is a square in $\mathbb{Q}_3$, giving $1^2 + 1^2 + (\sqrt{-2})^2 = 0$; for $p = 7$, $1^2 + 2^2 + 3^2 = 14 \equiv 0 \pmod 7$ lifts by Hensel's lemma to a zero in $\mathbb{Z}_7^3$).
  - Consequently, $\mathbb{O} \otimes \mathbb{Q}_p \cong \mathbb{O}_s(\mathbb{Q}_p)$ is **already split over $\mathbb{Q}_p$** for every prime $p$, so rank-21..24 $\mathbb{F}_p$ / $\mathbb{F}_{p^2}$ schemes from the split basin lift unconstrainedly (`4,000/4,000`) into **irrational $p$-adic split-octonion decompositions** (which cannot reconstruct to $\mathbb{Q}$ or $\mathbb{Q}(i)$ because $\mathbb{O}_{\mathbb{R}}$ is anisotropic!), while **`0 / 4,000`** survive fixed-support mod-9 lifting and `99.6%` (`3,984/4,000`) have every term on the mod-3 null cone.

---

## Overall Conclusion & Limitations

Across all four rationalization campaigns now completed (`20261202T1142Z`, `20261202T1206Z`, `20261202T1230Z`, and this run `20261202T2214Z`), every low-hanging algebraic, symmetry, conjugate-descent, subscheme-rewrite, and finite-field-lifting route to $R_{\mathbb{Q}}(\mathbb{O}) \le 24$ has produced decisive negative evidence:

1. **$M_{S_3}$**: Generic triality-signature degree $d_{\text{moduli}} \ge 717$; 7 clean rational signatures near $x^*$ give `0` PSLQ hits ($\deg \le 12$); all 25 order-12 $S_3 \times \langle \tau \rangle$ sub-ansätze give `0 / 6,500` bounded solutions (border-rank escape on `f2p2_f2pair_o6p2_o6pair`); the three canonical minimal-energy KKT points on $M_{S_3}$ (`E_tot = 432.35, 730.95, 1726.64`, up to `14.9x` cleaner than $x^*$) polish to `1e-197` and give `0 / 66` gauge-free PSLQ hits over $\mathbb{Q}, \mathbb{Q}(\sqrt{3}), \mathbb{Q}(\sqrt{2}), \mathbb{Q}(\sqrt{5})$, and $\deg \le 12$.
2. **Zorn / $\mathbb{Q}(i)$ Galois descent**: Exact Null-Cone Theorem proves $\mathrm{Spin}(8, \mathbb{C}) \cdot S_{21}$ contains zero $\sigma$-invariant points; continuous LM on $(15,3),(18,2),(21,1)$ gives `0 / 144` seeded and `0 / 200` $S_3$ hits; discrete $\sigma$-equivariant $\mathbb{F}_9/\mathbb{F}_{49}$ flip-graphs (`798.6M` flips total) give `0` descents from char-0 seeds and `0 / 4,000` fixed-support mod-9 lifts from the $\mathbb{F}_3$ rank-21 basin (explaining the obstruction via $\mathbb{O}_{\mathbb{Q}_p} \cong \mathbb{O}_s(\mathbb{Q}_p)$).
3. **Char-0 $\mathbb{Z}[1/2]$ rank-25 rewriting**: `333.5M` exact $\mathbb{Z}[1/2]$ flips across `218` pooled rank-25 schemes + exhaustive $k = 6, 7$ and targeted $k = 8$ Koszul $K_1$ subscheme rewriting (`791` tested survivors) give `0` rank-24 reductions.

**Limitations**: None of these experiments proves $R_{\mathbb{Q}}(\mathbb{O}) = 25$; a rational or higher-degree algebraic point on $M_{82}$ (or on an unvisited component/stratum of $M_{S_3}$ or $M_{P_3}$, or via $k \ge 9$ non-dyadic rewriting) remains logically possible. However, the combined evidence strongly supports **keeping $R_{\mathbb{R}}(\mathbb{O}) \le 24$ (Krawczyk-certified) and $R_{\mathbb{Z}[1/2]}(\mathbb{O}) \le 25$ (exact rational)** as the clean, publication-grade state of the art, while noting that our new canonical `E_tot = 432.35` point on $M_{S_3}$ is nearly `15x` better-conditioned in energy (`HHH = 7.25` vs `18.99`) than $x^*$ if a tighter real Krawczyk certificate is ever desired.

---

## Reproduction

```bash
# 1. Build & run S3 x <tau> sweep + deep box diagnostic + M_{S3} Riemannian minimization
rustc -C opt-level=3 -C target-cpu=native code/oct_tau_and_norm.rs -o work/builds/oct_tau_and_norm
work/builds/oct_tau_and_norm tau-sweep --threads 12 --starts 200 --iters 1200 \
  --out runs/20261202T2214Z-octonion-r24-tau-and-norm/results/tau_hits.json
work/builds/oct_tau_and_norm tau-deep --threads 12 --starts 300 --iters 3000
work/builds/oct_tau_and_norm norm-min --threads 12 --rand-seeds 160 --steps 2000 \
  --out runs/20261202T2214Z-octonion-r24-tau-and-norm/results/norm_min_candidates.json

# 2. 200-digit KKT polishing + PSLQ over Q, Q(sqrt(3)), Q(sqrt(2)), Q(sqrt(5)), deg <= 12
work/envs/rat24/bin/python code/oct_polish_minima_pslq.py

# 3. Build & run sigma-equivariant F_9 and F_49 flip-graph + mod-p^2 Hensel check
rustc -C opt-level=3 -C target-cpu=native code/oct_f9_flip.rs -o work/builds/oct_f9_flip
work/builds/oct_f9_flip --p 3 --threads 12 --secs 45 --max-pairs 4 \
  --seed-r21 runs/20261129T0840Z-gpu-f3-octonion/results/oct_r21_37369e2b83aa36d0.scheme.txt \
  --out runs/20261202T2214Z-octonion-r24-tau-and-norm/results/f9_liftable.json
work/builds/oct_f9_flip --p 7 --threads 12 --secs 30 --max-pairs 4 \
  --out runs/20261202T2214Z-octonion-r24-tau-and-norm/results/f49_liftable.json
```
