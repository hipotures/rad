# Independent review of the R_R(T_O) <= 24 certificate (stages 1-3 of the Paper 8 brief)

Run `20261202T1100Z-octonion-r24-independent-review`. Input: the certificate of run
[`20261202T0830Z-octonion-r24-real-cert`](../20261202T0830Z-octonion-r24-real-cert/report.md),
`results/oct_r24_s3_krawczyk.cert.txt`, sha256
`3eeea66b24b0f4b610c6a97954c4353b9ebee4e765077d6393c3194ec332cac9`.

## Question

Does the certificate prove `R_R(T_O) <= 24` when it is checked by code that does not reuse
`code/fmm/rs/octlm.rs` or `code/verify_octonion_bounds.py`? What is the structure of the
solution? Can the discrete part be checked by the Lean kernel (core Lean, no Mathlib, no
`native_decide`) fast enough for the conjectures CI?

## Outcome

**Stage 1: no error found. The certificate is valid.**
[`results/independent_verifier_output.txt`](results/independent_verifier_output.txt) records
the output of a new exact verifier (Python standard library, `fractions.Fraction`, 1.8 s). It
checks the following:

- The Cayley–Dickson tensor equals a literal transcription of Lean `OctonionMM.Basic.cdMul`.
- A signed permutation maps it to the Baez convention:
  `pi = [0,1,2,4,3,7,5,6]`, `s = [1,1,1,1,1,1,1,-1]`.
- The unit, the xor rule, alternativity and the full Hurwitz identity hold as polynomial
  identities.
- `P3` and `P2` are automorphisms generating a group of order 6.
- Of the 512 Brent polynomials, 96 vanish identically. Each of the other 416 is `±` one of 88
  polynomials, and every monomial is squarefree.
- The exact Krawczyk quantities on the box `|x - x0|_inf <= 2^-22` are:

  | Quantity | Value |
  |---|---|
  | κ | 2.856675e-3 |
  | ω (rigorous mean-value bound) | 2.987755e-2 |
  | K | 3.273423e-2 |
  | η | 7.430553e-9 |
  | margin `(1-K) r / η` | 31.04 |

- No term vanishes on the box.
- The largest Brent residual at `x0` is 1.07e-7.

The ω values from the three implementations differ: 3.236e-2 (Rust), 2.744e-2 (old Python) and
2.988e-2 (here). The Rust bound and the one here are rigorous by construction. The old Python
bound was not re-derived. All three give K < 1 with a large margin.

**Stage 2: structure of the solution.** The outputs are in
[`results/analysis_output.txt`](results/analysis_output.txt),
[`results/pslq_output.txt`](results/pslq_output.txt) and
[`results/fiber_and_parity.txt`](results/fiber_and_parity.txt).

- **Newton polishing.** Newton from `x0` converges quadratically: the residual reaches 0 at 360
  digits after 6 steps, with `|x* - x0| = 7.43e-9 < r`. The point `x*` is written to 60 digits.
- **Algebraicity.** PSLQ ran at 600 digits on all 88 free coordinates. No integer polynomial of
  degree ≤ 12 with coefficient norm < 1.0e36 vanishes at any of them. `x*` is algebraic, because
  it is an isolated nonsingular zero of a ℚ-system, but it has no low-degree description. A
  compact algebraic certificate is therefore not available, and the Lean check uses the dyadic
  Krawczyk data.
- **Representations.** The octonions decompose as `O = 2(1+) + 2(1-) + 2(2)` under `S3`, and
  `dim (O⊗O⊗O)^S3 = 88`. The invariant equations split by block (H = Fix P3, P = H⊥) as
  `HHH 32 + HPP 16 + PHP 16 + PPH 16 + PPP 8`. On HHH, where T_O is the quaternion product:
  - the 6 fixed-space terms have flattening ranks (4,4,4);
  - each orbit has flattening ranks (2,2,2);
  - the fixed terms vanish on HPP, PPH and PPP.
- **Centralizer.** The centralizer of S3 in G2 is 1-dimensional, and it moves `x*`.
- **Local geometry.** The Jacobian of all 24 unrestricted terms (512 × 576) has numerical rank
  494, so `x*` is a critical point. Its kernel has dimension 82, an upper bound for the local
  dimension of the set of rank-24 decompositions. The bound is attained, and the kernel is
  `82 = 48 (rescalings) + 28 (triality algebra) + 6 (moduli)`. See the follow-up section below.

  This claim was revised twice:
  - The stage-1–3 message to the user said "≥ 82", which was wrong.
  - The first correction gave "between 69 and 82": 48 rescalings + 14 G2 + 7 S3 family, plus 13
    unexplained directions.
  - The follow-up section replaces G2 with the full triality algebra and shows that the local
    dimension is exactly 82.
- **No solution unless 2 is a unit.** Exactly, 32 of the 88 representative polynomials have all
  non-constant coefficients even. In 16 of them the constant is ±1, e.g. (0,0,0) reads
  `2P - 1 = 0`. The ansatz therefore has no solution over F2, over ℤ, or over any ring in which 2
  is not a unit. This answers the requested F2 SAT test without a solver.
- **Not run.** The optional F3 SAT test and the u_no2m/u_no2p and Z3-pinning probes were not
  run.
- **Exact check of the parity claim.** The 32 even representatives are exactly the triples in
  {0..3}^3 with an even number of indices in {2,3}. This was checked exactly.

**Stage 3: Lean.** The module `OctonionMM/OctR24.lean` (780 lines in its final form, core Lean v4.36.0) was
built inside a copy of the conjectures `lean/` library. It proves:

- `norm_omul`: the Hurwitz identity over ℤ;
- `S3_relations` and `S3_aut`;
- the 512 → 88 reduction (`reduction`, `decomp_of_F`) for every `Lean.Grind.CommRing`, from
  kernel-checked monomial tables;
- the exact integers κ, ω and η, with `contraction` and `self_map`;
- the headline theorem `OctonionMM.oct_r24_certificate`.

`lake build` builds the module in 48 s with a peak of 2.7 GB. The axiom audit and the
forbidden-construct check pass. Krawczyk's theorem itself, which turns the inequalities into a
real zero, is not formalized, so the result is category B in the Machina Mundi scheme. Timings
and the performance history are in [`results/lean_build.txt`](results/lean_build.txt).

## Confidence and limitations

- **Discrete part.** This part (reduction and integer inequalities) has three checks: the Lean
  kernel, the independent verifier, and agreement with the original Rust/Python numbers.
- **Analytic step.** The step from the inequalities to a real zero (Krawczyk / Banach on the box)
  is a paper proof.
- **Local geometry.** The Lie algebra dimensions (30, 28, 14, 3, 10, 1) are exact over ℚ. The
  ranks at `x*` (494, 76, 81, 176, 82, and the signature ranks 5 and 6) are float64 results with
  pivot gaps ≥ 1e11. The conclusion "local dimension exactly 82" uses only lower bounds on ranks,
  which are open conditions. It could be certified with interval arithmetic, but this was not
  done.
- **Recovery.** The authored sources are in hipotures/conjectures, branch `paper8-draft`
  (commit `af6862e`) under `results/octonion-multiplication-rank-24/`: the verifier, the
  analysis script, the Lean module `lean/OctonionMM/OctR24.lean` and its data emitter, and a
  snapshot of the `fmm` generator crate at the certificate commit. Per the project rule there
  is no Python in this repository.
- **Recovery gap.** The exploratory geometry scripts (`geom.py`, and the numpy Gauss–Newton
  tests `gn*.py`) are only in the server archive `~/work-p8/geom-triality-scripts-20261202.tgz`
  (sha256 `6e7c620c…`). Their outputs are in `results/geometry_exploration.txt`. Everything
  except the Gauss–Newton cross-check is reproduced by `analysis.py` in conjectures.

## Follow-up: the kernel explained by the triality algebra (user request, 2026-12-02)

**Question.** The user proposed that the 13 unexplained kernel directions come from the full
autotopy (triality) symmetry of `T_O`, of dimension 28, rather than from G2 (14). The proposal
was:
- centralizer of S3 in Spin(8) = T³ (dimension 3, only 1 dimension in G2);
- S3 family `20 = 12 + 3 + 5`;
- full kernel `82 = 48 + 28 + 6`, with 5 moduli in S3 and 1 outside;
- the trilinear signatures `s_r = <u_r v_r, w_r>` have rank 5/5 on the S3 family.

**Method.** Two from-scratch implementations, outputs in
[`results/analysis_output.txt`](results/analysis_output.txt) and
[`results/geometry_exploration.txt`](results/geometry_exploration.txt):
- an exploratory script;
- the new `analysis.py` sections `triality` and `tangent` in the conjectures package.

The stabilizer of `T_O` in gl(8)³ is the set of triples with
`(D1⊗1⊗1 + 1⊗D2⊗1 + 1⊗1⊗D3) T_O = 0`. It is computed exactly over ℚ (192 unknowns, 512
equations), together with its skew part, diagonal part and centralizers. Ranks at `x*` use
float64 elimination with complete pivoting, from the 330-digit `x*`.

**Results.** Every number in the proposal is confirmed:

| Quantity | Value |
|---|---|
| stabilizer of T_O in gl(8)³ | 30 = 28 (skew: triality algebra) + 2 (scalars a+b+c=0) |
| projections of the triality algebra to D1, D2, D3 | ranks 28, 28, 28 (isomorphisms onto so(8)) |
| diagonal part | 14 (G2) |
| centralizer of S3 | stabilizer 5, triality algebra 3 (abelian), G2 1 |
| centralizer of P3 alone | triality algebra 10, G2 4 |
| ranks at x*: rescalings / + triality / + S3 family / ker J | 48 / 76 / 81 / 82 |
| S3 family (dim 20) | 12 rescalings + 3 centralizer + 5 moduli |
| signatures | sum 64 (exact to 360 digits); invariant (max \|ds\| 2.4e-15 on symmetries); rank 5 on the S3 family, 6 on ker J; kernel of ds on ker J = the 76 symmetry directions |

**Findings beyond the proposal.**

1. **The sixth modulus has sign type.** As an S3-representation, ker J is
   `20·1+ ⊕ 20·1- ⊕ 21·2`:
   - the trivial part is exactly the S3 family;
   - the 2-dimensional part consists entirely of symmetry directions;
   - the sign part is 19 symmetry directions plus the sixth modulus, which is P3-invariant and
     P2-odd.
2. **The sixth modulus is a true deformation.** On the 216-dimensional space of P3-invariant
   term vectors, J has rank 176, which equals `dim (O⊗O⊗O)^{Z3} = (512 + 2·2³)/3`. The pivots are
   9.6e-3 and then 2.6e-15. By the implicit function theorem, the P3-invariant decompositions
   near `x*` form a smooth manifold of dimension `40 = 24 + 10 + 6` (rescalings, P3-centralizer,
   moduli), tangent to the sixth modulus. Its tangent space and the symmetry directions span all
   82 dimensions of ker J. So the local dimension is exactly 82. This is the same
   176-equation/216-parameter P3 ansatz that converged in 40/200 runs in the earlier searches.
3. **Gauss–Newton cross-check** (numpy, exploratory). The test projects `x* + ε d` back onto
   the solution set for ε from 1e-1 to 1e-3:
   - **d = the sixth modulus:** the projection moves only O(ε²) (moved/ε² ≈ 0.05–0.17) and keeps
     the full ε component along d.
   - **d = an S3 modulus:** identical behaviour.
   - **d = 4 random kernel directions:** identical behaviour.
   - **d = a normal direction (control):** the projection moves back by ≈ 1.5–1.8 ε.
   - **Symmetric variant:** Gauss–Newton restricted to P3-invariant vectors finds exact
     P3-invariant solutions with `|P2 x - x| ≈ 0.30 ε`. The signatures split from 6 to 12
     distinct values.
   - **Earlier second-order test:** `C^T Q(ve) = 9e-16`, the same size as the control.

**Not checked.** The proposal also said that the 6-equation T³-invariant cuts (such as u_no2m)
are overdetermined. The u_no2m ansatz was not run, so this remark was not checked.

**Paper changes.** On conjectures branch `paper8-draft`:
- commit `95b1039` rewrites Section 6.3 and updates the abstract, the P3-ansatz item of
  Section 7, the open questions and `analysis.py`; the paper is now 9 pages;
- commit `7d748bc` updates the page count in the top-level README.

The Lean module and the certificate are unchanged. `analysis.py polish reps blocks triality
jacobian tangent` runs in 17 s and leaves `data/oct_r24_xstar.txt` unchanged. The pdflatex log
has no warnings except microtype's font-expansion note.

**Open attribution question.** The "Use of AI tools" paragraph does not yet credit the source
of the triality interpretation, which came with the user's request. It awaits the user's
decision.

## Stage 4: paper package (draft)

The paper package is on branch `paper8-draft` of hipotures/conjectures, commit `af6862e`, and
has not been merged. There is no tag and no Zenodo release. The branch contains:

- `results/octonion-multiplication-rank-24/`:
  - `paper.tex` and `paper.pdf` (9 pages after the follow-up, category B);
  - `README.md` with the "What is checked, and by what" table;
  - `data/`: the certificate (sha256 `3eeea66b…`) and x* to 60 digits;
  - `verify.py`, with step 7 checking that the Lean module holds this certificate;
  - `analysis.py`;
  - `src/`: the `fmm` crate at the certificate commit plus `emit_lean_data.py`.
- `lean/OctonionMM/OctR24.lean`. It adds `oct_r24_two_unit`, a Lean proof that the ansatz needs
  2 to be a unit, and `BEGIN/END DATA` markers.
- `OctonionMM.lean` and `Audit.lean` entries.
- `scripts/check_forbidden.py`, which now scans all three Lean libraries; it previously scanned
  only ErdosGyarfas.
- A CI step for `verify.py` and `emit_lean_data.py --check`.
- Top-level README catalog, paper and octonion entries, and `assets/.../page1.png`.

The following checks were run on the 4090 server:

- full `lake build` (OctR24 47.6 s);
- `check_axioms.py`: OK, 70 theorems;
- `check_forbidden.py`: OK, 35 files;
- the extract and diff check;
- `verify.py` (1 s) and `emit_lean_data.py --check`;
- `analysis.py`, whose output `data/oct_r24_xstar.txt` was unchanged;
- `pdflatex`: no warnings except microtype's font-expansion note, which Paper 6 also has.

The generator snapshot (`fmm oct-cert-s3`) regenerates the certificate byte for byte, with
matching sha256.

GitHub CI (`verify.yml`, run 46870741243) on `paper8-draft` passed in 9 min 4 s. All 15 steps
succeeded, including the full `lake build`, the axiom audit, the forbidden-construct check over
all three libraries, and the new step that runs `verify.py` and `emit_lean_data.py --check`.

The draft email to Hardik Jain is [`jain-email-draft.md`](jain-email-draft.md). It has not been
sent.

## Next step

The user reviews the PDF and the CI result of `paper8-draft`, then merges. A release and
Zenodo DOI follow only after the user accepts. The Jain email is sent after that.
