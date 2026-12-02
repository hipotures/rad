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

**Attribution (resolved).** The user said the triality interpretation came from a Gemini 4 Neon
Deep Research analysis: the PDF "Racjonalizacja Rozkładu Oktonionów Rangi 24", 34 pages, Polish,
not in Git, sha256 `f03041d9f930297b7033192b67185365784b0661e79159ac687b43eb810dc171`. That document already contains the S3 split 12+3+5 and
the Z3 split 24+10+6. The paper's AI paragraph credits these counts to it. Claude's additions are
the S3-isotypic decomposition of the kernel and the argument that the local dimension is
exactly 82.

## Review of the Deep Research document (2026-12-02)

The document proposes strategies for passing from the certified real point to an explicit
rank-24 scheme over ℚ or ℚ(√d). Its methods are:
- homotopy and monodromy in the space of signatures;
- Galois descent on isotropy orbits;
- augmented-Lagrangian equality pinning;
- W-mode elimination with SAT/CP over F_p;
- bilinear Gröbner bases;
- orbit and characteristic-0 flip graphs;
- non-peelable subscheme rewriting.

**Checked here.** These claims agree with the independent computations:
- the 30/28/14 stabilizer;
- the centralizer of S3 (3) and of Z3 (10);
- the splits 12+3+5 and 24+10+6;
- signature rank 5;
- the statistics of the 88 equations: 20 inhomogeneous and 68 homogeneous, with 1416
  monomials distributed {6:8, 12:24, 18:32, 21:24}, and 36 parameters per factor.

**Not checked.** These claims were not checked:
- the rational half-angle velocities of the torus generators;
- the overdetermination of u_no2m;
- the homotopy runs to rational signatures;
- every claim about the r25 scheme (rank 505 of the 512×600 Jacobian, the 4-flip cluster);
- the literature items other than the one below. The references were not verified, and some
  are unreviewed blog posts or preprints.

**Primary source checked.** A. R. Pullagurla, "Tensor rank of the seven-dimensional cross product
and of the split octonions", preprint dated 25 November 2026, 3 pages,
https://decomposition.ai/assets/papers/g2-cross-product-octonions-paper.pdf (fetched
2026-12-02, sha256 `8c2000d87a5e0de2e1213627f87274dab3b8afff5939e8932209be7ac6799849`). It states:
- Theorem 2: the split octonions have a 21-term decomposition over ℤ[1/2], so R_ℂ(O⊗ℂ) ≤ 21.
- Proposition 3: the integer rank of the octonions is ≤ 29.

The decompositions themselves were not checked here. Consequences for Paper 8:
- Since O⊗K is split whenever the norm form is isotropic over K, R_ℂ(T_O) ≤ 21 and
  R_{ℚ(i)}(T_O) ≤ 21, assuming the preprint is correct.
- The draft's "and for F = ℂ" in Theorem 1.1 was true but weaker than this. The draft's open
  question ("rank 24 over a number field of small degree") was answered trivially by ℚ(i).

Both are fixed on `paper8-draft` (commits `799e17c`, `2e6bc3d`) with these changes:
- Theorem 1.1 is restricted to real fields, followed by a remark on the split case.
- The question now asks for a real number field.
- The introduction cites the integer bound 29.
- The AI credit is corrected.

Commit `799e17c` was pushed with only a rebuilt PDF, because an ssh quoting error prevented the
source upload. Commit `2e6bc3d` carries the edits and says so.

## External review, part 1 (2026-12-02)

The user pasted the first part of an external review of the draft. It was produced with the
reviewer's own Python recomputation; the user did not say which tool. The second part did not
arrive. The user will send the updated version for a fresh analysis.

**The reviewer's recomputations agree with ours.** Among them:
- the Baez isomorphism and the S3 relations;
- the 512 → 88 reduction (32 anti-invariant orbits of size 3; 8·1 + 24·3 + 56·6 = 416) and the
  pinned index sets;
- the three integers of Theorem 4.3, the exponent 2^4, and ω = 2.987755·10⁻² for the merged
  bound;
- ‖x* − x0‖∞ = 7.429·10⁻⁹;
- the 30 = 2 + 28 stabilizer, the centralizers 3 and 10, and the kernel 82 = 48 + 28 + 6 with
  20·1₊ ⊕ 20·1₋ ⊕ 21·2, of which the symmetries are 15·1₊ ⊕ 19·1₋ ⊕ 21·2;
- the signatures and their rank 6 on the kernel;
- the 32 even-coefficient equations of Section 6.4.

The reviewer found no error in Theorems 1.1 or 1.2.

**Points raised, all accepted and fixed in conjectures commit `d42d3df`:**
- Section 3 omitted the constant term −(T_O)_abc. B_abc = D(z)_abc − (T_O)_abc, where D is a
  homogeneous cubic with squarefree monomials.
- Lemma 4.2:
  - the notation x/z/x0 collided; the centre is now ξ = x0, identified with its extension to
    ℝ^108;
  - "one summand per term" was ambiguous; the sum now runs over unmerged monomials and over the
    free parameters of each;
  - the coefficient c and the final triangle-inequality step were missing.
- Theorem 1.2 now says it concerns the 88 equations in all 108 parameters, before any are fixed.
- The Baez indexing is now f0 = 1 and f_i f_{i+1} = f_{i+3} for i ∈ {1,…,7}.
- Section 5 now names J' = 2^52 J(x0), as it does Y'.
- Section 6.3:
  - The pivots belong to the 512×216 Jacobian of Φ restricted to the P3-invariant space.
  - The step from tangent spaces to a manifold is now written out in a new paragraph, "The local
    structure". It strengthens the reviewer's suggestion slightly. G (dimension 76) acting on
    M_P3 (dimension 40), along a 42-dimensional complement of the P3 stabilizer, gives an
    82-dimensional manifold M82 ⊆ Φ⁻¹(T_O). Since 494 Brent equations have independent
    differentials, they cut out an 82-dimensional manifold W ⊇ Φ⁻¹(T_O). So near x* the solution
    set equals W and is a smooth 82-manifold.
  - The argument uses ranks only as lower bounds, so it is open to interval verification. It is
    still numerical, and the paper says so.
- Form:
  - Table 1 is now referenced and its caption sits above it, with added row spacing.
  - The Lean-data row names `emit_lean_data.py --check`.
  - Section 8 gives the repository URL and replaces "steps 1–7" with a reference to Table 1.
  - The S3 characters are written 1₊/1₋ throughout.
  - The Lean build time is 48 s everywhere, including both READMEs.

The PDF now has 10 pages. pdflatex reports no warnings, and `check_forbidden.py` passes.
GitHub CI passed on `d2c578b`, `799e17c`, `2e6bc3d` and `d42d3df`
(runs 46879042028, 46879642588, 46879707262, 46881228043).

## External review, part 2 (2026-12-02)

The user sent the corrected version to the same reviewer. The reviewer found every part-1 point
correctly addressed. They rechecked the "local structure" argument: 76 − 34 = 42, 42 + 40 = 82,
and M82 = Φ⁻¹(T_O) = W near x*. They called the paper ready for publication.

The reviewer listed three optional cosmetic points:
- **`--check` in `\code{}`.** Confirmed: the PDF showed an en dash in two places. Fixed with
  `-{}-check` in conjectures commit `bb2bb48`.
- **The unused label `sec:tensor`.** Removed in the same commit.
- **A possible orphaned period after the URL in reference [10].** Not present: the period is on
  the same line as the URL.

GitHub CI passed on `bb2bb48` (run 46885133211).

## External review, part 3 (2026-12-02)

The user pasted a third review, which did not name its tool. The reviewer had independently
checked:
- the integers of Theorem 4.3 (margin 30.96; 31.04 with the checker's ω);
- the proofs of Theorem 4.1 and Lemma 4.2;
- the orbit counts;
- the isotypic counts of the symmetry directions: rescalings 12·1₊ ⊕ 12·1₋ ⊕ 12·2, triality
  3·1₊ ⊕ 7·1₋ ⊕ 9·2;
- the signatures (sum 64);
- the parity argument;
- the Pullagurla citations.

The reviewer found no mathematical error and raised three main points.

1. **Table 1 omitted the link between the Lean integers and F.** Core Lean has no reals or
   derivatives. That `kappaNum`, `omegaNum`, `etaNum` equal 2^68 κ, 2^68 ω, 2^94 η for the
   Jacobian of F is a paper argument. It rests on formal differentiation in `Jpacked`, the
   base-2^92 unpacking given `packing_ok`, and `Mrow` = 2^52 M_m. Table 1 had listed only
   Theorem 4.1 as unformalized.
   - **Verified here:** the checker's own exact κ and η, from its own derivatives, equal
     `kappaNum`/2^68 and `etaNum`/2^94 exactly. The merged ω·2^68 ≈ 8.82·10^18 is below
     `omegaNum`.
   - **Fixed:** Table 1 has rows for this link and for Lemma 4.2, and Section 5 explains it.
     `verify.py` step 7 now asserts the exact equality.
2. **Print the Lean statement.** Section 5 now prints `oct_r24_certificate` verbatim, with only
   the line breaks changed, and a reading guide. The reviewer's optional unpacking lemma in Lean
   was not done, because the Lean module was left untouched.
3. **Pin the version.** Section 8 names release v1.7.0 and its DOI.

**Minor points, all fixed:**
- Theorem 4.1 is now called a "Krawczyk-type test", with a note that it is a contraction argument
  in norm form (Rump).
- The text describes the checker's sharper ω.
- Pullagurla "gives" the 21-term decomposition; the bound ≤ 21 holds over every field of
  characteristic ≠ 2 over which O splits.
- §6.2 now says the Frobenius norms use an orthonormal basis of H. `analysis.py` uses
  Gram–Schmidt.
- §6.4: over F₂ the 16 equations with constant ±1 read 1 = 0, so at least 16 are always
  unsatisfied.
- §7 gains an explicitly untested hypothesis. Verified here: at three random points, the
  512×576 Jacobian of Φ has rank 512 with smallest singular value 0.03–0.06; at x* the rank is
  494.
- The introduction says why the symmetry matters: an 88×88 square system that the kernel checks
  in 48 s.
- The abstract is shorter: 206 TeX words, down from 271.

**Not changed:**
- "Theorem 1.2" was kept rather than renamed "Proposition"; the reviewer called this a matter
  of taste.
- Jain's certificate size (the reviewer's "512×512") was not verified, so the introduction does
  not mention it.

The fixes are in conjectures commit `4e03cc9`, and CI passed (run 46890122764).

## Release v1.7.0 (2026-12-02)

The user asked for the merge, tag and release. The steps were:
1. Release commit `6eca7bb` on `paper8-draft` set the version in `.zenodo.json` and
   `CITATION.cff` and updated the README catalog, the problem section and the folder README.
   CI passed (run 46890313278).
2. `main` was fast-forwarded to `6eca7bb`; it was already an ancestor.
3. The annotated tag `v1.7.0` was pushed. The earlier tags are lightweight.
4. The GitHub release was published at 2026-12-02T13:29:19Z.
5. Zenodo minted **10.5281/zenodo.24750948**, version 1.7.0, under concept DOI
   10.5281/zenodo.24588312.
6. Commit `85318dc` on main added the DOI to §8 of the paper and to both READMEs, as was done
   for v1.6.0. CI passed (run 46892179968).

**Pre-existing mismatch, not changed:** `results/octonion-multiplication-rank-24/src/Cargo.toml`
declares `license = "MIT"`, while the repository and the Zenodo record are CC0. Paper 7's crate
has the same mismatch.

## Stage 4: paper package (draft)

The paper package is on branch `paper8-draft` of hipotures/conjectures, commit `af6862e`, and
has not been merged. There is no tag and no Zenodo release. The branch contains:

- `results/octonion-multiplication-rank-24/`:
  - `paper.tex` and `paper.pdf` (11 pages in v1.7.0, category B);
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

Paper 8 is released as v1.7.0 (DOI 10.5281/zenodo.24750948). The remaining steps, each to be
done only when the user asks:
- fill the DOI and PDF link into [`jain-email-draft.md`](jain-email-draft.md) and send it;
- decide on the src license mismatch;
- possibly add a Lean unpacking lemma, or a Mathlib formalization of Theorem 4.1 for category A.
