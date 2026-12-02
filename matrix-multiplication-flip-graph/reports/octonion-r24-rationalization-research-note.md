# Research Note: Strategies for Rationalizing Rank-24 Octonion Multiplication ($\mathbb{R} \to \mathbb{Q} / \mathbb{Q}(\sqrt{d})$)

## Provenance
- **Source**: External Gemini Deep Research report (*"Strategie przejścia z certyfikowanego rozkładu rzeczywistego do jawnego schematu rangi 24 dla oktonionów nad ciałem wymiernym i rozszerzeniami kwadratowymi"*, Polish PDF, 34 pages, `2,165,997` bytes, generated `2026-12-02` from our 6-file input bundle containing `oct_r24_s3_krawczyk.cert.txt`, `octonion_r25_z12.txt`, `verify_octonion_bounds.py`, and run summaries). The original Polish PDF exceeds the 1 MiB durable-file guardrail and is retained externally (not committed); this note preserves all durable mathematical insights, citations, and verification status in English.
- **Independent Verification & Follow-Up in `rad`**:
  - Triality $\mathrm{Spin}(8)$ (28D) isotropy decomposition and 5/5 signature Jacobian independently verified by Agent 4070 Ti and Agent Opus (`415cbed1e`, `runs/20261202T1100Z-octonion-r24-independent-review/`).
  - Gold Shot #1 executed in `f09c24c07` (`runs/20261202T1142Z-octonion-r24-signature-monodromy/`).
  - Gold Shot #2 and Gold Shot #4 executed in `721550ef6` (`runs/20261202T1206Z-octonion-r24-zorn-and-char0-probes/`).

---

## 1. Key Structural Insights

### 1.1 Hidden 28D $\mathrm{Spin}(8)$ Triality Isotropy Group and 3D Torus $T^3$ *(Independently Verified)*
The multiplication tensor $T_{\mathbb{O}} \in (\mathbb{R}^8)^{\otimes 3}$ is invariant not merely under $\mathrm{Aut}(\mathbb{O}) = G_2$ (14D, where $A=B=C$), but under the full **28-dimensional triality autotopy group** $\mathrm{Spin}(8)$ of triples $(A, B, C) \in \mathrm{SO}(8)^3$ satisfying $A(x)\cdot B(y) = C(xy)$ (plus global scalings $\to 30\text{D}$).

- **Centralizer of $S_3$**: $C_{\mathrm{Spin}(8)}(S_3) = T^3$ is a **3-dimensional abelian torus** (only 1D of which lies in $G_2$). In the $S_3$-irrep decomposition $\mathbb{R}^8 = 1^+ \oplus 1^- \oplus 2^+ \oplus 2^-$, its three generators act as block-diagonal $2\times 2$ rotations with rational angular-velocity ratios (including half-angles across modes).
- **Exact tangent-space decompositions**:
  - **$S_3$ section ($r = 24$, 108 vars, 88 eqs, nullity 20)**: $20 = 12\text{ (scalings)} + 3\ (T^3) + \mathbf{5\text{ (true moduli)}}$.
  - **$\mathbb{Z}_3$ section ($r = 24$, nullity 40)**: $40 = 24\text{ (scalings)} + 10\ (C_{\mathrm{Spin}(8)}(\mathbb{Z}_3)) + \mathbf{6\text{ (true moduli)}}$.
  - **Full unconstrained $r = 24$ space ($512 \times 576$ Jacobian, rank 494, nullity 82)**: $82 = 48\text{ (scalings)} + 28\ (\mathrm{Spin}(8)) + \mathbf{6\text{ (true moduli)}}$ (5 inside $S_3$ + 1 transverse modulus). This fully resolves the "13 unexplained directions" originally noted when factoring only by 14D $G_2$ ($14 + 7 + 13 = 34 = 28 + 6$).
  - **Full $r = 25$ space at `octonion_r25_z12.txt` ($512 \times 600$ Jacobian, rank 505, nullity 95)**: $95 = 50\text{ (scalings)} + 28\ (\mathrm{Spin}(8)) + \mathbf{17\text{ (moduli / extra tangent directions)}}$.
- **Diagnosis of failed `u_no2m` / `u_no2p` cuts**: Because $T^3$ preserves each $2^\pm$ plane internally, zeroing $2^-$ on all three $S_3$ orbits imposes **6** $T^3$-invariant linear constraints on a **5D** moduli space ($5 - 6 = -1$, overdetermined by 1), explaining the residual floor `5.76e-3–8.47e-3` despite bounded coordinates. Similarly, arbitrary coordinate pinning in the standard basis intersects $T^3$ half-angle orbits transversely and introduces artificial algebraic radicals.

### 1.2 Triality Signatures $s_r = \langle u_r \cdot v_r, w_r \rangle$ *(Independently Verified)*
For any rank-1 term $(u_r, v_r, w_r)$ of a decomposition of $T_{\mathbb{O}}$, the scalar
$$s_r = T_{\mathbb{O}}(u_r, v_r, w_r) = \langle u_r \cdot v_r, w_r \rangle$$
is **strictly invariant** under the entire 28D $\mathrm{Spin}(8)$ autotopy group ($\langle (Au_r)(Bv_r), Cw_r \rangle = \langle C(u_r v_r), C w_r \rangle = \langle u_r v_r, w_r \rangle$ since $C \in \mathrm{SO}(8)$) and under term scalings $(\alpha u_r, \beta v_r, \gamma w_r)$ with $\alpha\beta\gamma = 1$. Every decomposition satisfies $\sum_{r=1}^R s_r = \|T_{\mathbb{O}}\|_F^2 = 64$.

- On the $S_3$ section (3 pairs of size 2 + 3 orbits of size 6), the 6 orbit signatures satisfy $2(s_0+s_1+s_2) + 6(s_3+s_4+s_5) = 64$, yielding **5 independent gauge-free invariants** whose Jacobian at $x^*$ has full rank **5/5** ($\sigma_1 \dots \sigma_5 = 2.62, 1.29, 0.68, 0.12, 4.76\times 10^{-2}$ vs $\sigma_6 = 8.07\times 10^{-15}$).
- Necessary condition for rationality on an orbit (analogous to Moran–Schwartz–Yuan 2026, Prop. 3.8): if any $s_r \notin \mathbb{Q}$, the entire 28D $\mathrm{Spin}(8)$ orbit contains no $\mathbb{Q}$-scheme. In `octonion_r25_z12.txt`, all 25 signatures are exact integers in $\{0, 1, 2, 3, 4, 6, 8\}$ summing to $64$ (with $s_{19} = 0$).

### 1.3 Zorn $\sigma$-Equivariant Conjugate-Pair Descent ($\mathbb{O}_s(\mathbb{Q}(i)) \to \mathbb{O}(\mathbb{Q})$)
Via the linear isomorphism $e_k \mapsto i e_k$ ($k = 4, 5, 6, 7$), $\mathbb{O} \otimes_{\mathbb{Q}} \mathbb{Q}(i) \cong \mathbb{O}_s \otimes_{\mathbb{Q}} \mathbb{Q}(i)$ (the split octonions / Zorn vector-matrix algebra). Any complex decomposition of $T_{\mathbb{O}}$ over $\mathbb{Q}(i)$ that is invariant under complex conjugation $\sigma$ — consisting of $s$ rational terms and $p$ conjugate pairs ($r_{\mathbb{C}} = s + 2p$) — immediately descends to an explicit **$\mathbb{Q}$-decomposition of rank $s + 3p = r_{\mathbb{C}} + p$** via Gauss's exact 3-term identity:
$$\operatorname{Re}\big((u^R + i u^I)\otimes(v^R + i v^I)\otimes(w^R + i w^I)\big) = u^R\otimes v^R\otimes(w^R+w^I) - u^I\otimes v^I\otimes(w^R-w^I) - (u^R+u^I)\otimes(v^R+v^I)\otimes w^I.$$
Rank 24 over $\mathbb{Q}$ corresponds to $(s, p) \in \{(15, 3), (18, 2), (21, 1)\}$ (from complex rank $21, 22, 23$).

### 1.4 Diagnosis of `octonion_r25_z12.txt` and the Finite-Field Split-Octonion Trap
- **Block structure**: `octonion_r25_z12.txt` (`295/600` nonzeros) decomposes into Block A (8 Walsh–Hadamard weight-8 vectors in $U$, 4 orthogonal pairs in $W$), Block B (6 weight-8 vectors in $W$, compact core $6\times 5\times 6$), and Block C (11 sparse terms).
- **Local optimality of the 4-flip cluster**: All 4 direct flips (`U: (14,19)`, `V: (6,21), (14,17)`, `W: (6,19)` — independently confirmed in `code/oct_char0_flip.rs`) live inside the 5-term cluster $\{6, 14, 17, 19, 21\}$, whose compact core is $4\times 3\times 4$ with Koszul flattening $K_1$ rank 9 $\implies \underline{R} \ge 4.5 \implies R = 5$ (locally optimal, blocking pure-flip descent without `Plus` or $k = 6\text{–}10$ non-peelable subscheme replacement).
- **Universal finite-field split-octonion trap**: The octonion norm $\sum_{i=0}^7 x_i^2$ is isotropic over **every** finite field $\mathbb{F}_p$ (Chevalley–Warning), so $\mathbb{O} \otimes \mathbb{F}_p \cong \mathbb{O}_s(\mathbb{F}_p)$ for every odd prime $p$. Consequently, naive flip-graph search over $\mathbb{F}_3, \mathbb{F}_5, \mathbb{F}_7$ falls into the non-liftable split-octonion basin ($R \le 21$) unless protected by characteristic-0 search or mod-$p^2$ Hensel/Farkas lift filtering.
- **Border-rank de-degeneration ruled out for single instance**: Bini exactification from degree-$d$ APA multiplies rank by $d+1$ (at least $2\times$, helpful only for high tensor powers, not a single $8\times 8\times 8$ instance).

### 1.5 Theoretical Rationality Obstructions
- Tensor rank over a field $K$ is polynomially equivalent to $\mathrm{ETR}_K$ (Schaefer–Štefankovič 2018; Shitov 2016/2025), with explicit rational tensors exhibiting $R_{\mathbb{R}} < R_{\mathbb{Q}}$.
- Moran–Schwartz–Yuan (ISSAC 2026, `arXiv:2602.13171`) established irreducible irrationality on isotropy orbits for concrete matrix-multiplication schemes (e.g., Smirnov's $\langle 4,4,9; 104\rangle$ over $\mathbb{Q}(\sqrt{2})$ has no rational orbit equivalent; Kaporin's complex $\langle 3,3,3; 23\rangle$ has no real equivalent) and gave a linear-algebraic **Galois descent test** on isotropy orbits.
- Since $\mathrm{Spin}(8)$ and $G_2$ are $\mathbb{Q}$-unirational / satisfy weak approximation (Grothendieck; Kneser–Harder), any rationality obstruction lives entirely in the birational geometry of the quotient moduli space $\mathcal{M}_{S_3}$, not in the gauge group.

---

## 2. Ranked "Gold Shots" & Current Execution Status in `rad`

| # | Method | Target | Status in `rad` |
| --- | --- | --- | --- |
| **#1** | 5D triality-signature homotopy + monodromy fiber degree $d$ + 200-digit PSLQ on gauge-free invariants | $\mathbb{Q} / \mathbb{Q}(\sqrt{d})$ | **EXECUTED (`f09c24c07`) — DECISIVE NEGATIVE**: $d_{\text{moduli}} \ge 717$ (717 distinct orbits in 1000 loops, still >80% new at loop 991); 0/17 nontrivial PSLQ hits ($\deg \le 12$, `maxcoeff=1e8`) at 7 rational signatures polished to $10^{-210}$ (`gauge_err = 3.9e-214`). |
| **#2** | Zorn $\sigma$-equivariant conjugate-pair descent $(15,3), (18,2), (21,1)$ + odd-orbit $S_3$ ansätze | $\mathbb{Q}$ | **PARTIALLY EXECUTED (`721550ef6`)**: 22 $S_3$ conjugate-pair & odd-orbit configs gave `0/200` exact hits (border-rank escape vs `39/200` on `3*Orb6+3*Fix2`); 16 random Gaussian starts on unconstrained `(15,3)/(18,2)/(21,1)` gave `0/16`. **Untested**: seeding from an explicit rank-21 split-octonion $\mathbb{O}_s(\mathbb{Z}[1/2])$ scheme. |
| **#3** | Linear $W$-mode projection (88$\times$36, rank 36/36) + two-phase semantic local search (Palladinos 2026) / SAT+CAS over $\mathbb{F}_p$ with mod-$p^2$ Farkas lift filter | $\mathbb{Z}[1/2] / \mathbb{Q}$ | **NOTE**: CryptoMiniSat over $\mathbb{F}_2$ on the original $S_3$ ansatz is **unnecessary** because Opus proved in 1 line that eq. `(0,0,0)` is $2P - 1 = 0$ (trivially UNSAT over any ring where $2$ is non-invertible). $W$-projected search over $\mathbb{F}_3/\mathbb{F}_5$ or $\mathbb{Z}[1/2]$ remains untested. |
| **#4** | Direct char-0 ($\mathbb{Z}[1/2]$) flip-graph + `Plus` from rank-25 pool + $C_3$-orbit char-0 flip-graph | $\mathbb{Z}[1/2]$ | **SMOKE-TESTED (`721550ef6`)**: 68.15M exact $\mathbb{Z}[1/2]$ flips from single seed `octonion_r25_z12.txt` stayed at rank 25; $C_3$-orbit walk (same-size orbits only) descended `64 -> 54`. **Untested**: harvesting a diverse high-flip rank-25 $\mathbb{Z}[1/2]$ pool + cross-size orbit flips. |
| **#5** | Augmented Lagrangian (Vermeylen–Van Barel) with equality pinning on 16D $\mathbb{Z}_3$ + non-peelable $k=6\text{–}10$ subscheme replacement (Tomar) / EPC $r_{25} \to r_{24}$ + bilinear `msolve` | $\mathbb{Q} / \mathbb{Q}(\sqrt{d})$ | **UNTESTED** (recommended next escalation for non-peelable $k=6\text{–}8$ cores such as Block B `6x5x6`). |

---

## 3. Literature References Cited (With Verification Status)

### Verified Peer-Reviewed / arXiv Primary Sources
- H. Jain (2026), *Bounds on the real tensor rank of octonion multiplication*, `arXiv:2608.16649`.
- Lemley (2026), *Quasilinear multiplication in the Cayley–Dickson tower*, `arXiv:2609.11588`.
- Y. Moran, O. Schwartz, S. Yuan (ISSAC 2026), *Complex to Rational Fast Matrix Multiplication*, `arXiv:2602.13171`.
- J.-G. Dumas, C. Pernet, A. Sedoglavic (2025/2026), *A non-commutative algorithm for multiplying $4\times 4$ matrices using 48 non-complex multiplications*, `arXiv:2506.13242`.
- P. Tichavský (2021), *Characterization of Decomposition of Matrix Multiplication Tensors*, `arXiv:2104.05323`.
- D. J. Bates, J. D. Hauenstein, T. M. McCoy, C. Peterson, A. J. Sommese (2013), *Recovering Exact Results from Inexact Numerical Data in Algebraic Geometry*, Exp. Math. 22(1):38–50.
- P. Breiding, K. Rose, S. Timme (2023), *Certifying zeros of polynomial systems using interval arithmetic*, ACM TOMS 49(1), `arXiv:2011.05000`.
- A.-H. Phan, P. Tichavský, A. Cichocki (2019), *Error Preserving Correction: A Method for CP Decomposition at a Target Error Bound*, IEEE TSP 67(5):1175–1188.
- C. Vermeylen, M. Van Barel (2024/2025), *Stability improvements for fast matrix multiplication*, Numer. Algor. 100:645–683 (`arXiv:2310.02794`); *Generalized cyclic symmetric decompositions*, `arXiv:2404.16699`.
- J. Moosbauer, M. Poole (ISSAC 2025), *Flip Graphs with Symmetry and New Matrix Multiplication Schemes*, `arXiv:2502.04514`.
- C. Ikenmeyer, J. Moosbauer (2025), *Strassen's algorithm via orbit flip graphs*, `arXiv:2503.05467`.
- A. I. Perminov (2025/2026), *Fast Matrix Multiplication via Ternary Meta Flip Graphs*, `arXiv:2511.20317`; *Fast Matrix Multiplication in Small Formats*, `arXiv:2603.02398`.
- Y. Arai, Y. Ichikawa, K. Hukushima (ISSAC 2024), *Adaptive Flip Graph Algorithm for Matrix Multiplication*, `arXiv:2312.16960`.
- K. Khoruzhii, P. Gelß, S. Pokutta (ISSAC 2026), *Faster Algorithms for Structured Matrix Multiplication via Flip Graph Search*, `arXiv:2511.10786`.
- N. Palladinos (2026), *SAT Certificates for the Matrix-Multiplication Challenges over $\mathbb{F}_2$*, `arXiv:2607.29291`.
- I. Dumitriu, O. Holtz, A. Hsu, N. Liskij, Y. Moran, R. Schneider, O. Schwartz, S. Yuan (2026), APA/exactification survey, `arXiv:2610.13905`.
- M. Schaefer, D. Štefankovič (2018), *The Complexity of Tensor Rank*, Theory Comput. Syst. 62(5), `arXiv:1612.04338`; Y. Shitov (2016/2025), `arXiv:1611.01559`, Pacific J. Math. 334(1).
- J. Berthomieu, C. Eder, M. Safey El Din (ISSAC 2021), *msolve*, `arXiv:2104.03572`; J.-C. Faugère, M. Safey El Din, P.-J. Spaenlehauer (2011), *Gröbner bases of bihomogeneous ideals*, JSC 46(4).

### Unrefereed External Preprints / Technical Notes *(Not Yet Independently Verified — Do Not Cite Without Primary Check)*
- A. R. Pullagurla (Nov 2026, `decomposition.ai/assets/papers/g2-cross-product-octonions-paper.pdf` and `integer-rank-nonlift-v2-paper.pdf`): claims $R_{\mathbb{Z}}(T_{\mathbb{O}}) \le 29$, explicit rank-21 split-octonion $\mathbb{O}_s(\mathbb{Z}[1/2])$ Zorn decomposition (implying $R_{\mathbb{Q}(i)}(T_{\mathbb{O}}) \le 21$), 7D cross product $\le 19$ ($\mathbb{R}$) and $\le 17$ ($\mathbb{C}$), and 2-adic Farkas non-liftability lemma.
- T. S. Tomar (2026, `mefyi.com/papers/rank-47-local-optimality/rank-47-local-optimality.pdf`): peeling lemma & non-peelable subscheme replacement.
- C. Sharma (Sep 2026, `knottheory.ai/blogs/matrix-multiplication-3x3-support-138`): support-capped $\mathbb{F}_3$ semantic search with exact linear solve for $W$ and $k$-subset SAT replacement.
- D. T. Foss (Nov 2026, ResearchGate): Peirce-split octonions and $E_6$ Cartan cubic.
