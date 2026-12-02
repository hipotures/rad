# S3 Rank-24 Octonion Triality-Signature Monodromy & 220-Digit Gauge-Free PSLQ

## Objective
Test whether the certified real $S_3$-equivariant rank-24 octonion decomposition $x^*$ ([oct_r24_s3_krawczyk.cert.txt](../../20261202T0830Z-octonion-r24-real-cert/results/oct_r24_s3_krawczyk.cert.txt)) can be rationalized over $\mathbb{Q}$ or $\mathbb{Q}(\sqrt{d})$ by canonicalizing along the 5-dimensional triality-signature map
$$\Phi : \mathcal{M}_{S_3} = V_{S_3} \big/ \big(\mathrm{Spin}(8) \times (\mathbb{C}^\times)^{12} \times (\mathbb{Z}_2^3 \times S_3^3)\big) \longrightarrow \mathbb{C}^5,$$
where $s_r = \langle u_r \cdot v_r, w_r \rangle$ ($2(s_0+s_1+s_2)+6(s_3+s_4+s_5) = 64$) is invariant under the full 28-dimensional $\mathrm{Spin}(8)$ triality autotopy group and orbit scalings.

Specifically, we execute the two discriminating measurements:
1. Measure the generic complex fiber degree $d_{\text{moduli}} = |\Phi^{-1}(s_{\text{base}})|$ via 8-thread complex monodromy in Rust ([oct_monodromy.rs](../../../code/oct_monodromy.rs)).
2. Track $x^*$ to clean rational triality signatures, polish to 220 decimal digits via `mpmath` Newton, and run PSLQ ($\deg \le 12$, `maxcoeff = 1e8`) on 18 strictly $\mathrm{Spin}(8) \times (\mathbb{R}^\times)^{12} \times (\mathbb{Z}_2^3 \times S_3^3)$-invariant Gram and trilinear quantities ([oct_pslq_invariants.py](../../../code/oct_pslq_invariants.py)).

## Verified Preliminary Checks
- **Autotopy algebra & centralizer**: Independently confirmed $\dim \mathfrak{autotopy}(T_{\mathbb{O}}) = 28$ ($\mathfrak{spin}(8)$) and $\dim C_{\mathrm{Spin}(8)}(S_3) = 3$ (abelian torus $T^3$), reducing the 20D tangent space of $V_{S_3}$ at $x^*$ to $12\text{ (scalings)} + 3\ (T^3) + 5\text{ (true moduli)}$.
- **Exact invariance of the orbit fingerprint**: Under a random complex element of the full 28D $\mathrm{Spin}(8, \mathbb{C}) \times (\mathbb{C}^\times)^{24}$ (checked to $\|A^T A - I\|_\infty = 4.46 \times 10^{-16}$, $\|T_{\text{rot}} - T_{\mathbb{O}}\|_\infty = 1.55 \times 10^{-15}$), our 108-entry bilinear Gram power-sum fingerprint changed by at most $3.56 \times 10^{-15}$.
- **214-digit gauge invariance check**: Shifting two $T^3$-transverse gauge coordinates by $\pm 1/100$ at signature $(0, 1, 11/2 \mid 5, 1, 5/2)$ and re-polishing changed all 18 invariants by at most $3.91 \times 10^{-214}$.

## Measured Results

### 1. Complex Monodromy (8 CPU threads, 1000 loops, 146.74 s)
Source log: [monodromy_1000loops.log](results/monodromy_1000loops.log).

- Loops attempted: `1000` (succeeded: `865`, failed: `135`; tracking success rate `86.5%`).
- Raw distinct roots found in $\Phi_L^{-1}(s_{\text{base}})$ (Newton-polished to $< 10^{-12}$): **`749`**.
- **Distinct true moduli orbits** (clustered modulo $\mathrm{Spin}(8, \mathbb{C}) \times (\mathbb{C}^\times)^{12} \times (\mathbb{Z}_2^3 \times S_3^3)$ at relative tolerance $10^{-6}$): **`717`**.
- Gauge-copy collisions observed: `32` raw roots landed on already-discovered moduli orbits (`top orbit multiplicities: [3, 3, 2, 2, ...]`), confirming orbit clustering operates cleanly.
- Saturation status: Still discovering brand-new distinct moduli orbits on >80% of succeeded loops at loop 991 (`last_new = 991`).
- **Established lower bound**:
  $$d_{\text{moduli}} = \deg\big(\Phi : \mathcal{M}_{S_3} \to \mathbb{C}^5\big) \ge 717$$
  (capture-recapture implies $d_{\text{moduli}} \gg 2000$).

### 2. Rational-Signature Continuation & 220-Digit Gauge-Free PSLQ (45.15 s)
Sources: [rational_sig_targets.json](results/rational_sig_targets.json), [pslq_invariants_report.json](results/pslq_invariants_report.json).

Out of 48 clean rational/integer signatures tested by straight-line real homotopy from $x^*$ (0.39 s across 8 Rust threads), 7 converged cleanly on the real branch and were polished to $\sim 10^{-210}$:

| Target | $(s_0, s_1, s_2 \mid s_3, s_4, s_5)$ | Polish residual | Nontrivial PSLQ hits ($\deg \le 12$, `maxcoeff = 1e8`) |
| --- | --- | --- | --- |
| `dr_target_1_0_1_5_5_1` | $(0, 1, 5 \mid 5, 1, 8/3)$ | `3.541e-220` | `0 / 17` |
| `dr_target_2_0_1_5h_5_1` | $(0, 1, 11/2 \mid 5, 1, 5/2)$ | `1.996e-214` | `0 / 17` (`gauge_err = 3.906e-214`) |
| `dr_target_3_0_h_5h_5_1` | $(0, 1/2, 11/2 \mid 5, 1, 8/3)$ | `4.426e-220` | `0 / 17` |
| `int_0_2_5_5_1` | $(0, 2, 5 \mid 5, 1, 7/3)$ | `5.844e-211` | `0 / 17` |
| `int_0_1_6_5_1` | $(0, 1, 6 \mid 5, 1, 7/3)$ | `7.396e-213` | `0 / 17` |
| `int_0_2_4_5_1` | $(0, 2, 4 \mid 5, 1, 8/3)$ | `5.141e-206` | `0 / 17` |
| `grid_0_1_5_5_0` | $(0, 1, 5 \mid 5, 0, 11/3)$ | `3.209e-220` | `0 / 16` |

(The only degree-1 hits reported by the script were the trivial `norm_sig2_orb0 = 0` and `norm_sig2_orb4 = 0` at orbits whose target signature was explicitly set to `0`.)

## Conclusions & Next Step
1. **Decisive negative for generic $S_3$-signature rationalization**: The triality-signature map $\Phi : \mathcal{M}_{S_3} \to \mathbb{C}^5$ has huge generic fiber degree ($d_{\text{moduli}} \ge 717$, far from 1 or 2), and 7 clean rational signatures near $x^*$ show zero nontrivial gauge-free algebraic invariants of degree $\le 12$ and height $\le 10^8$.
2. **Limitations**: This does not prove $\mathcal{M}_{S_3}(\mathbb{Q}) = \emptyset$ (special boundary strata or exceptional rational fibers can still exist in high-degree covers, and 41 of the 48 straight-line real targets crossed a real fold or slice singularity before reaching target). However, it cleanly rules out the low-degree birational/quadratic-cover shortcut on the $x^*$ component of $\mathcal{M}_{S_3}$.
3. **Recommended pivot**: Shift CPU/search effort away from generic $S_3$ coordinate/signature rationalization toward structurally different constructions:
   - **Zorn $\sigma$-equivariant conjugate-pair descent** from $\mathbb{O}_s(\mathbb{Q}(i))$ (rank 21) to $\mathbb{Q}$ (rank 24 via $(s, p) \in \{(15,3), (18,2), (21,1)\}$).
   - **Characteristic-0 flip-graph / non-peelable subscheme rewriting** starting from our 472 explicit rank-25 $\mathbb{Z}[1/2]$ schemes (avoiding the finite-field split-octonion basin).

## Reproduction
```bash
rustc -C opt-level=3 -C target-cpu=native code/oct_monodromy.rs -o work/builds/oct_monodromy
work/builds/oct_monodromy targets --threads 8 --out work/tmp/rational_sig_targets.json
work/builds/oct_monodromy monodromy --threads 8 --loops 1000 --radius 1.5 --max-roots 2048
work/envs/rat24/bin/python code/oct_pslq_invariants.py
```
