# The 41 rigid M₇₆ orbits at 512-bit precision

All **41** Wave 08 representatives survived 512-bit polish and certified orbit separation. Every orbit passed the checked-i128 contraction and full equation coverage checks. For every orbit, certified term-weight intervals exclude an integral scaled term tensor at every common integer clearing denominator (1 le D le 24). This rules out matching the M₈₉ (D=24) record in its (U,V,DW) integral format.

Ferguson–Bailey PSLQ found no relation for the sum of squared term weights on any orbit at degree at most 12 and coefficient height at most (10^9). The field result is a bounded numerical search. Rational points at larger height and low-degree fields with higher-height invariants remain possible. No exact rational or number-field reconstruction was triggered, and no Lean artifact was generated.

## Inputs, polish and orbit separation

The 39 follow-up inputs were matched to Wave 08 labels using group, minimum and maximum squared term weight, and the (U)-Gram quadratic trace. The two controls used the originally committed S123 and P2 vectors. The captured inputs cover 30 S123 and 11 P2 representatives. Their [archive](evidence/20261216-all41/representatives.jsonl.gz) retains the source of every row. The [first attempt log](evidence/20261216-all41/first-sweep.log.gz) records a failed gauge re-polish for orbit 6 after pivot reselection. The final run holds the original square pivots fixed and perturbs one pinned gauge coordinate by (2^{-8}) on every orbit.

- All 41 polished roots had full-512 (log_{10}|F|_infty le -147.82). All 41 gauge perturbations had (log_{10}|F|_infty le -145.01), with maximum fingerprint drift below (10^{-133}).
- All reduced Jacobians measured (128/128). All full Jacobians measured (500/512) at the census QR threshold, leaving nullity 76 and reported moduli 0 after subtracting the 48 scaling and 28 Spin(8) directions. The integer contraction certifies isolation and nonsingularity in the pinned reduced slice. The full rank and gauge perturbation are numerical checks.
- The fingerprint uses all 24 sorted (lambda_k^2), the three sorted off-diagonal squared cosine Gram multisets, the sums of (lambda_k^2) and (lambda_k^4), and each Gram spectrum encoded by its first eight power sums. Those power sums determine the spectrum of the (8 	imes 8) frame operator, and hence the spectrum of the (24 	imes 24) cosine Gram up to the extra zero eigenvalues. They include the quadratic and cubic traces. The (10^{-120}) absolute comparison found zero matches, including across all six mode permutations. The smallest maximum-coordinate difference had (log_{10}) distance 7.7563 with ordered modes and 7.5152 allowing permutations.
- The checked integer enclosures of the sorted (lambda_k^2) had at least one pair of disjoint corresponding intervals for each of the 820 pairs. This proves pairwise inequivalence for the certified roots under Spin(8), term rescaling, and mode permutation, independent of the numerical fingerprint tolerance. The count 41 refers to these census representatives.

## PSLQ and conjugacy

The degree-12 power vector contains the coefficients of every lower degree after zero padding. Each scan first checks degree 1, then applies the degree-12 bounded PSLQ search to that vector. A common power-vector normalization avoids overflow and leaves the coefficient height defined on the original invariant. The normalized residual threshold was (10^{-137}), with an additional (10^{-130}) relative cancellation check. The normalization and height give roughly 29 decimal digits between the (H^{-12}) generic coincidence scale and the residual cutoff. This margin and the computed PSLQ norm bound are numerical diagnostics. Known-polynomial controls used the polynomials of (sqrt{2}), (sqrt{2}+sqrt{3}), and (-7/11).

The sweep tested 40,180 labeled values across 15,490 within-orbit distinct inputs, including weights, squared Gram entries in all three modes, quadratic Gram traces, and all 144 coordinates per orbit. Both central weights are recorded for the even-length multiset. The scan found 657 degree-1 coordinate candidates. Of these, 656 were the fixed dyadic gauge coordinates. One free coordinate, `x[35]` of `M_76_rigid_10`, matched `122624*x + 12635 = 0` with normalized log residual `-147.95`. This is a coordinate-level candidate in the chosen slice. The scan found no relation for any tested invariant. All 39,523 other labeled values reached the numerical height bound with zero unresolved values. Coefficients in the [JSONL](results/m76_all41_summary.jsonl) appear in ascending power order.

Neither (sum_k lambda_k^2) nor (operatorname{Tr}(G_U^2)) produced a polynomial candidate on any orbit. There are no shared candidate polynomials or verified Galois groups. For each of these two invariants the run tested all elementary symmetric sums in the 30 S123 values and 11 P2 values after a common dyadic scaling within each subset. All 82 coefficients completed the height-(10^9) rationality scan with zero candidates. Galois closure and the total degree of the V4-fixed scheme remain open. Even a shared invariant polynomial would require a compatible conjugation of the full coordinate data to certify orbit conjugacy.

## Exact contraction and clearing denominators

The verifier symbolically checked that all 512 integer residual polynomials are zero or an active residual up to sign. It then verified all 41 contractions using dyadic centers and inverse matrices, with (6.8261	imes10^{-4} le K le 0.3047351). A separate process loaded and reverified all 41 serialized witnesses. The three lowest historical `min_tn` witnesses are retained in [results](results/) and the remaining witnesses can be regenerated and checked against the JSONL digests. The [verification log](evidence/20261216-all41/verification.log.gz) records the fresh-process check.

An exact residual at a (2^{-36})-grid center inside each certified ball gives the tighter root distance bound (|YF(x)|_infty/(1-K)). Checked integer interval operations bound the squared Frobenius norm (lambda_k^2) of each rank-one term tensor. If a decomposition in the orbit had integer term tensors after multiplication by (D), every interval for (D^2lambda_k^2) would contain an integer. Each orbit and each (D=1,ldots,24) has at least one interval excluding every integer. This obstruction also applies when (D) clears the denominators of the term tensors directly.

## Timing

The CPU-only Rust batch used one flat 16-worker pool with barriers between polish, relation scan, and certification. **18.871 s wall**, **250.117 s summed job thread CPU**, **Effective Parallelism = 13.254**, and **0.047 s certification-stage wall**. Timing covers the worker pool and its inter-stage fingerprint comparison. The archived [run log](evidence/20261216-all41/refined-sweep.log.gz), [protocol](protocol.json), and [reproduction commands](reproduce.md) record the run. Local representative recovery used no GPU execution, no hosted compute, and no D010 work.

## Orbit results

`Min TN` is the minimum recorded maximum term norm for the historical Wave 08 cluster. `weight_sum: above height` means that the squared-term-weight sum reached the numerical PSLQ bound at the specified degree and height.

| Orbit | Group | Min TN | log10 residual | Reduced rank | PSLQ witness | K |
|---|---|---:|---:|---:|---|---:|
| M_76_rigid_1 | V4_N1_S123 | 2.8512 | -152.68 | 128/128 | weight_sum: above height | 1.097197561e-3 |
| M_76_rigid_12 | V4_N1_S123 | 3.6876 | -152.75 | 128/128 | weight_sum: above height | 1.182084918e-2 |
| M_76_rigid_10 | V4_N1_S123 | 2.6288 | -152.78 | 128/128 | weight_sum: above height | 6.826146851e-4 |
| M_76_rigid_11 | V4_N1_S123 | 3.7862 | -149.77 | 128/128 | weight_sum: above height | 6.350019157e-3 |
| M_76_rigid_5 | V4_N1_S123 | 4.1850 | -147.82 | 128/128 | weight_sum: above height | 8.665870127e-3 |
| M_76_rigid_6 | V4_N1_S123 | 3.8483 | -152.60 | 128/128 | weight_sum: above height | 3.047350022e-1 |
| M_76_rigid_9 | V4_N1_S123 | 2.6897 | -152.75 | 128/128 | weight_sum: above height | 4.612585885e-3 |
| M_76_rigid_18 | V4_N1_S123 | 4.3652 | -152.53 | 128/128 | weight_sum: above height | 1.122393307e-2 |
| M_76_rigid_23 | V4_N1_S123 | 2.7230 | -152.75 | 128/128 | weight_sum: above height | 2.651827145e-3 |
| M_76a | V4_N1_S123 | 2.6963 | -152.62 | 128/128 | weight_sum: above height | 1.546510521e-3 |
| M_76_rigid_2 | V4_N1_S123 | 4.1237 | -152.83 | 128/128 | weight_sum: above height | 6.727298990e-3 |
| M_76_rigid_4 | V4_N1_S123 | 4.8180 | -152.09 | 128/128 | weight_sum: above height | 2.830101719e-1 |
| M_76_rigid_8 | V4_N1_S123 | 3.3605 | -152.53 | 128/128 | weight_sum: above height | 9.727098074e-3 |
| M_76_rigid_16 | V4_N1_S123 | 4.2768 | -152.46 | 128/128 | weight_sum: above height | 3.231588028e-2 |
| M_76_rigid_19 | V4_N1_S123 | 4.7287 | -152.48 | 128/128 | weight_sum: above height | 5.806704858e-2 |
| M_76_rigid_22 | V4_N1_S123 | 5.3017 | -152.20 | 128/128 | weight_sum: above height | 8.924566531e-2 |
| M_76_rigid_31 | V4_N1_P2 | 6.4498 | -152.46 | 128/128 | weight_sum: above height | 1.492734686e-1 |
| M_76_rigid_7 | V4_N1_S123 | 2.8119 | -152.60 | 128/128 | weight_sum: above height | 1.108817802e-3 |
| M_76_rigid_15 | V4_N1_S123 | 5.3420 | -152.55 | 128/128 | weight_sum: above height | 2.177541507e-2 |
| M_76_rigid_17 | V4_N1_S123 | 4.1624 | -151.91 | 128/128 | weight_sum: above height | 2.720239738e-2 |
| M_76_rigid_25 | V4_N1_S123 | 2.7397 | -152.75 | 128/128 | weight_sum: above height | 4.660723849e-3 |
| M_76_rigid_3 | V4_N1_S123 | 3.3292 | -152.55 | 128/128 | weight_sum: above height | 2.361286828e-2 |
| M_76_rigid_13 | V4_N1_S123 | 5.0479 | -152.14 | 128/128 | weight_sum: above height | 2.148423135e-2 |
| M_76_rigid_14 | V4_N1_S123 | 4.8852 | -152.41 | 128/128 | weight_sum: above height | 2.411206786e-1 |
| M_76_rigid_20 | V4_N1_S123 | 4.1215 | -152.48 | 128/128 | weight_sum: above height | 8.923161826e-3 |
| M_76_rigid_21 | V4_N1_S123 | 2.7145 | -152.62 | 128/128 | weight_sum: above height | 1.897266297e-3 |
| M_76_rigid_24 | V4_N1_S123 | 6.5801 | -152.50 | 128/128 | weight_sum: above height | 4.165817139e-2 |
| M_76_rigid_26 | V4_N1_S123 | 4.4006 | -152.55 | 128/128 | weight_sum: above height | 2.258355089e-2 |
| M_76_rigid_27 | V4_N1_S123 | 6.8083 | -152.24 | 128/128 | weight_sum: above height | 4.694388942e-2 |
| M_76_rigid_28 | V4_N1_S123 | 3.3068 | -152.62 | 128/128 | weight_sum: above height | 3.737403870e-2 |
| M_76_rigid_29 | V4_N1_S123 | 3.2116 | -152.71 | 128/128 | weight_sum: above height | 8.411417955e-2 |
| M_76_rigid_30 | V4_N1_P2 | 6.4743 | -152.46 | 128/128 | weight_sum: above height | 5.927285949e-2 |
| M_76_rigid_32 | V4_N1_P2 | 3.6635 | -152.78 | 128/128 | weight_sum: above height | 4.986571615e-3 |
| M_76_rigid_33 | V4_N1_P2 | 5.3717 | -152.45 | 128/128 | weight_sum: above height | 6.058601936e-3 |
| M_76_rigid_34 | V4_N1_P2 | 6.4586 | -152.27 | 128/128 | weight_sum: above height | 2.885035077e-1 |
| M_76_rigid_35 | V4_N1_P2 | 3.3361 | -152.68 | 128/128 | weight_sum: above height | 3.846217144e-3 |
| M_76_rigid_36 | V4_N1_P2 | 3.9370 | -152.68 | 128/128 | weight_sum: above height | 5.370255822e-2 |
| M_76_rigid_37 | V4_N1_P2 | 6.8555 | -152.15 | 128/128 | weight_sum: above height | 1.481713368e-1 |
| M_76b | V4_N1_P2 | 3.0572 | -151.44 | 128/128 | weight_sum: above height | 4.437221268e-3 |
| M_76_rigid_38 | V4_N1_P2 | 6.7466 | -152.31 | 128/128 | weight_sum: above height | 5.188483995e-2 |
| M_76_rigid_39 | V4_N1_P2 | 6.8084 | -152.45 | 128/128 | weight_sum: above height | 1.865416055e-1 |
