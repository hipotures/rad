# GOAL: Ring-Valid 51-Addition Witness for 3x3x3 Rank-23 Class `i12w219c23fg`

## Objective

Determine whether HKS equivalence class `i12w219c23fg` (rank 23 for `3x3x3` matrix multiplication), listed as `open (F_2 only)` with target leg additions `(11, 13, 13)` in `arXiv:2611.12907v1` (Sidebottom, *51 Additions for 3x3 Matrix Multiplication over Arbitrary Rings*), lifts to a ring-valid straight-line program over an arbitrary non-commutative ring `R` (integers `Z` without division, 51 counted binary additions per recursive step).

## Constraints & Completion Criteria

1. Preserve the exact support of `17x2+52x+4y6+5y4+14y3+z32+2z27__i12w219c23fg_{A,B,C}.legs` / `frontier616.list` (`i12w219c23fg-000`).
2. Find a signed `{0, +1, -1}` model satisfying all 729 integer Brent equations AND unimodular bases (`|det| = 1` over `Z`) with signed chain lengths `(11, 13, 13)` -> `11 + 13 + (13 + 23 - 9) = 51` counted additions per recursive step.
3. Verify independently:
   - exact `Z` Brent equations (`0` mismatches),
   - unimodular basis determinants (`+-1`),
   - 0 unary negations inside the 51-addition core circuit,
   - symbolic equality over the non-commutative word ring `Z<A,B>` across all 9 matrix output cells,
   - conversion cost minimization (`--min-basis-at`) and Lean 4 formalization artifact.
4. Keep computations CPU-only without launching unrelated GPU jobs.
