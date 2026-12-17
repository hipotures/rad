# Design note — multi-term `B' = B M`, `C' = C M^-T` transformations (not implemented in this task)

## Statement

For a set of rank-one terms sharing one factor `a` (the first linear form), write the group contribution as

    T_group = a (x) (B C^T),   B, C in R^{r x n}   (r = number of terms in the group)

For any invertible `M in GL(r)`

    B' = B M,   C' = C M^{-T}

gives `B' C'^T = B M M^{-1} C^T = B C^T`, hence the represented tensor, the rank and the shared
factor `a` are unchanged. The transformation is therefore an exact stabilizer element of the
tensor acting on the *term index* space, complementing the input-space action studied in Wave 2
(`(A,B) -> (A P, P^-1 B)`), which acts on the *matrix coordinate* space.

## Hypothesis under test

A bounded unimodular `M` coupling **three or more** terms can have endpoints whose coefficients
all lie in `{-1,0,1}` even when every path of individual elementary (two-term) shears between the
endpoints passes through non-ternary intermediate schemes. If true, the ternary search space is not
connected by the engine's existing two-term moves, and multi-term moves are a distinct,
unexplored neighbourhood operator.

## What already exists (verified in this campaign)

| Capability | Where | What it does | Gap for this hypothesis |
| --- | --- | --- | --- |
| Two-term column shears with ternarity guard | `code/alt_basis.py` (`col_j += s*col_i` on `U,V`, row ops on `W^T`, `zt_only` guard, `--allow-z` to relax) | term-space shear search, exact over `Z`, `det = +-1` | verifies numerically against a *transformed* tensor rather than against the structured tensor; emits a markdown table only, no scheme file; not restricted to a subset of terms sharing one factor; no multi-term (3+) `M` |
| Signed-permutation tensor symmetries | `fmm struct-symmetry OP N` | enumerates `(sigma, pi, d)` symmetries of `st/ut/wt/uu` style tensors | monomial only, no unipotent `M` |
| Cyclic `S_n` orbit action | `fmm orbit-walk` (`code/fmm/rs/orbit.rs`) | walks over group images of a scheme | group is finite, not `GL(r)` |
| Input-space shear action (this campaign) | `runs/20261217T1405Z-qwen-local-screening/code/wave2_seed_diversify.py` | exact `(A,B) -> (A P, P^-1 B)` with `P` elementary, product of two, or diagonal; engine-verified, ternarity-checked | acts on matrix coordinates, not on the term index space |

So no equivalent of the *restricted, multi-term, endpoint-only* `M` move exists in the engine or in
the earlier helpers; `alt_basis.py` is the nearest neighbour and can be reused for the move
generation and the exact integer arithmetic.

## Evidence collected here (Wave 2a, input-space analogue)

Wave 2a measured exactly this effect for the input-space action on `uu6` and `ug7`
(`results/wave2_transform_stats.json`, `results/wave2_transforms_accepted.jsonl`):

* 94 composed two-element endpoints are accepted (ternary, rank preserved, `mismatches=0`).
* For **2** of them the first applied elementary shear is itself **not** ternary-valid
  (`uu6 (I+1E_24)(I+1E_34)`, 5 violations at the intermediate step;
  `ug7 (I-1E_02)(I+1E_03)`, 5 violations and `nnz` `-50`), i.e. a valid endpoint exists although a
  stepwise valid path is not available in that direction.
* Limitation: the second element of each product was only checked on the *original* scheme, so the
  full intermediate path of every ordered pair is not enumerated; the depth-1/depth-2 comparison is
  therefore a lower bound on the number of path-invalid-but-endpoint-valid transformations.

This is a weak but positive signal for the hypothesis in the input-space analogue; the term-space
version below is the stronger place to test it because a single `M` can couple `r >= 3` terms.

## Proposed implementation (small, isolated, no CUDA change)

1. `code/multi_term_shear.py` (new, offline helper, exact integer arithmetic):
   * Parse a scheme with the existing reader (`code/cse_audit.py:parse_scheme`, already used by
     `code/alt_basis.py`) into `U, V, W^T`.
   * Group terms by identical (or rationally proportional) factor `a` in `U`; only groups of size
     `r >= 3` are candidates.
   * Generate a bounded set of `M in GL(r, Z)`: elementary `I + s E_ij` (`s = +-1`) for all
     `i != j`, all products of two, and 3-cycles `I + E_ij + E_jk + E_ik` variants.
   * Apply `V_g' = V_g M`, `W_g' = W_g M^{-T}` to the group only (the shared factor `a` and all
     other terms untouched), reject immediately if any coefficient leaves `{-1,0,1}`.
   * Deduplicate with a canonical key over terms up to the sign gauge (as in
     `wave2_seed_diversify.canonical_key`).
   * Emit `.scheme.txt` files with `# field=ZT` plus the `M` identity in the name.
2. Verification, both required before a candidate is used:
   * `fmm verify-struct OP N FILE` and `python3 catalog/verify.py OP N FILE` — both `mismatches=0`.
   * Optional exact invariant check independent of the engine, as in
     `code/wave2_transform_check.py` (evaluate the scheme on random structured integer matrices and
     compare with the structured product).

## Invariants that must hold (and how each is checked)

| Invariant | Check |
| --- | --- |
| represented tensor unchanged over `Z` | `verify-struct` + `catalog/verify.py` + exact random-matrix evaluation |
| rank unchanged | term count unchanged (`# rank=` equals number of term lines) |
| coefficient ring | every emitted coefficient in `{-1,0,1}` (`# field=ZT`, no `P/M`, no `/`) |
| integrality/unimodularity of `M` | `det M = +-1` computed with integer fraction-free elimination |
| group restriction | terms outside the selected group are byte-identical to the input scheme |
| no double counting | canonical key up to term permutation and the two-factor sign gauge |

## Recommended controlled experiment

* Formats: `uu6` (rank 49, `nnz` 425) and `ug7` (rank 159, `nnz` 3023) plus one larger wall such as
  `kk8`/`ww8`, because the effect scales with the number of terms sharing a factor.
* Stage 1 (CPU, minutes): enumerate the bounded `M` set, report
  `accepted / ring_rejected / duplicate`, the `nnz` distribution, and for each accepted endpoint
  whether a path of accepted single-shear states exists (path-validity census, unlike Wave 2a this
  should check all intermediates).
* Stage 2 (GPU, one 10-minute wave): paired 45 s trials, original seed versus the accepted
  multi-term endpoint, same seeds and same policy, measuring `reductions/1e9 flips` and final rank.
  Success criterion: either a strictly lower characteristic-zero rank (`mismatches=0`), or a
  reproducible dynamic difference larger than the seed-to-seed spread measured in Wave 2b.
* Stage 3 (only if Stage 1 shows sparsity drops): report `nnz` reduction at fixed rank as a
  Track 2 (BLAS/CSE) Pareto item, not as a rank result.
