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
  494, so `x*` is a critical point. Its kernel has dimension 82, which is an **upper** bound for
  the local dimension of the set of rank-24 decompositions. An earlier version of this report
  and the stage-1–3 message to the user said "≥ 82"; that was wrong. The kernel splits as:
  - 48 from rescalings;
  - 14 from G2;
  - 7 from the S3 family;
  - 13 unexplained directions.

  The first three give a numerical lower bound of 69, so the local dimension lies between 69
  and 82. `analysis.py tangent` reproduces this split in pure Python.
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
- **Local geometry.** The tangent dimension (82), the lower bound 69 and the 13 unexplained
  directions are numerical (float64) results.
- **Recovery.** The authored sources are in hipotures/conjectures, branch `paper8-draft`
  (commit `af6862e`) under `results/octonion-multiplication-rank-24/`: the verifier, the
  analysis script, the Lean module `lean/OctonionMM/OctR24.lean` and its data emitter, and a
  snapshot of the `fmm` generator crate at the certificate commit. Per the project rule there
  is no Python in this repository.

## Stage 4: paper package (draft)

The paper package is on branch `paper8-draft` of hipotures/conjectures, commit `af6862e`, and
has not been merged. There is no tag and no Zenodo release. The branch contains:

- `results/octonion-multiplication-rank-24/`:
  - `paper.tex` and `paper.pdf` (8 pages, category B);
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
