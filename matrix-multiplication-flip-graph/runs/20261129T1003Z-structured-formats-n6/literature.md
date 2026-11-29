# Literature check for n = 6 structured products (`ut`, `st`, `wt`; also `kt`, `uu`)

Date of search: 2026-11-29. Question: is any rank known for the n = 6 formats we attacked, and how do our n = 5 numbers compare with the published catalog?

## Sources (primary first)

* Khoruzhii, Gelß, Pokutta, "Faster Algorithms for Structured Matrix Multiplication via Flip Graph Search", arXiv:2511.10786 (v2, 30 Nov 2025), ISSAC '26 pp. 227-236 (DOI 10.1145/3815436.3815455). Abstract: schemes for structured `n x n` products with `2 <= n <= 5`, found over F2/F3 and Hensel-lifted to Z or Q. Their Table 3 gives ranks per format and `n = 2..5`.
* Code and scheme data: https://github.com/khoruzhii/flip-cpd (MIT), commit `9eeb17f4`. `data/schemes_paper/` has 227 text schemes; sizes present: 2x2x2 (26), 3x3x3 (52), 4x4x4 (85), 5x5x5 (62). **No size-6 file exists.**
* Related, not about `ut`/`st`/`wt`: Dumas, Pernet, Sedoglavic, arXiv:2001.04109 and arXiv:2101.01025 (`A A^T` recursion); Rybin et al. "XX^t can be faster", arXiv:2505.09814 (general `X X^T`); Ye, Lim, arXiv:1601.00292 (structured matrix tensor rank). Titles/ids of the last three were relayed from a secondhand summary of the paper's reference list, not read directly.

## What we found for n = 6

* **Nothing.** The paper's stated scope ends at `n = 5`; the fetched text (about 40% verbatim, the rest a model-extracted summary: Table 3 and the reference list are secondhand) contains no `n = 6` result, bound or statement that it was attempted; it mentions that the packed representation limits the implementation to `n <= 8`. Web searches (standard and extended) found no follow-up with `n = 6` structured ranks (a 2026 GPU F2 paper, arXiv:2609.17533, cites it; contents not read).
* Therefore our `n = 6` values are **not in the catalog**. This is absence of evidence from this search, not proof that no one has computed them.

## Cross-check of our tensor definitions (verified, primary data)

Five published schemes (`wt` rank 44 over Z, `wt` rank 40 over Q, `st` 35 Q, `ut` 32 Z, `kt` 30 Z; copies in [`published/`](published/)) verify with 0 mismatches under our independently built tensors (`fmm verify-struct`, parser for the flip-cpd text format added); the same `wt` file checked as `st` fails with 20 mismatches. So `ut`, `st`, `wt`, `kt` mean the same tensors as in the paper, and the n = 5 comparisons below are like for like.

## n = 5 comparison (published ranks read from the scheme file names, which agree with the secondhand Table 3)

| format | published Z | published Q | ours | note |
|---|---:|---:|---|---|
| `ut5` / `uu5` | 32 | 32 | 32 (F2/Z_T) | matched |
| `kt5` | 30 | 30 | 30 (Z_T, verified) | matched |
| `st5` | 39 | 35 | Q 35 (verified); Z_T 40 | Q matched; over Z the published 39 is better than our ternary 40 |
| `wt5` | 44 | 40 | Z_T **42** (verified, [`results/wt5_r42_zt.scheme.txt`](results/wt5_r42_zt.scheme.txt)) | below the published integer rank 44 (30 s direct Z_T run); above their Q rank 40. Whether the paper's "Z" column is intended as an optimum is not stated; treat this as a modest integer-coefficient improvement over the published schemes, pending a check of the paper's definition of the Z column |

## n = 6 numbers we hold (all `n = 6`, none in the catalog)

| format | ours | ring | naive |
|---|---:|---|---:|
| `ut6` | 49 | Z_T (ternary) | 56 |
| `uu6` | 50 | Z_T | 56 |
| `st6` | 56 (was 63) | Q (F3 + 3-adic lift) | 126 |
| `wt6` | 68 | Q | 126 |
| `kt6` | 57 | Z (integers) | 90 |

## Limitations

* Web search only (no database access); the ISSAC proceedings text itself was not read, only the arXiv HTML (partly secondhand).
* No literature on n = 6 recursions (e.g. block bounds from n = 3 schemes) was checked by us; see the external audit below for derived block/peeling baselines (not verified by us).
* "Published Z" vs our "Z_T": ours is a subset (ternary) of integer coefficients; both are exact over Z.

## Prior n = 6 claims in an open flip-cpd pull request (found 2026-11-29)

Neither our search nor the external audit below found this; it was found by listing the flip-cpd forks and issues with `gh`. **khoruzhii/flip-cpd PR #1** (https://github.com/khoruzhii/flip-cpd/pull/1, opened 2026-11-25 by GitHub user `mvanhorn`, open, no comments, fork `mvanhorn/flip-cpd`) fixes four F3/Hensel bugs (F3 hash truncation for modes > 16, projective F3 flips, `--init` warm start, int64 overflow in `compute_tensor` for 3^k with k >= 13) and reports, in the PR description only:

| claim in PR #1 | ours |
|---|---|
| `ut-666` rank 50 over Z | **49** (Z_T) |
| `uu-666` rank 51 over Z | **50** (Z_T) |
| `st-666` rank 63 over Q (max denominator 8) | **56** over Q (63 before the 300 s F3 seeds) |
| `wt-666` rank 77 over Q (k = 22 lifting) | **68** over Q |
| `wt-555` rank 40 over Q, recursion triple (0,2,2) | not compared |
| `sw-555` 61 Q, `ww-555` 67 Q, `ss-555` 58 F3 (59 Z in the catalog) | formats not attacked |

Status: claims only. No scheme files are published (the author offers them in a follow-up commit); the fork has no commits ahead of upstream on `main` (the PR branch carries the code changes). Verification is stated as exact rational arithmetic against textbook matrix multiplication; we have not checked it. The PR does not say whether their `ut`/`st`/`wt` follow the same packed-output tensor definition, but it frames them as extensions of Table 3, so presumably yes.

Consequences for our claims: **our n = 6 values are not the first reported n = 6 values**. `st6` is now 56 over Q, below the claimed 63 (our earlier 63 equalled it). `ut6 = 49`, `uu6 = 50` and `wt6 = 68` are below the PR's claimed values (by 1, 1 and 9). `kt6` and `gt6` are not mentioned there. This PR is the only n = 6 prior art known to us; it is unreviewed and unmerged.

## External prior-art audit (second AI, 2026-11-29)

A deeper literature/licensing audit was produced by another AI assistant from the prompt we wrote ("Prior-Art, Literature, Lower-Bound, and Licensing Audit for Size-6 Structured Matrix Multiplication Tensors", 31-page PDF). The PDF is kept outside Git: `work/inputs/structured-mm-prior-art.pdf`, 1,466,745 bytes, sha256 `f8d235b04f0c30868a910907d4e023a1bcd80f9d193f21760acc11c8cbfc18ae` (not regenerable; the prompt is reproducible but the output is not). Its claims are recorded here by verification status.

### Checked by us against primary data

* The flip-cpd scheme file names (repo commit `9eeb17f4`, listed via the GitHub API) agree with the audit's Table 3 values: `st` Q ranks 4 (Z), 10, 20, 35 and Z ranks 4, 11, 22, 39 for n = 2..5; `wt` Z 4, 11, 22, 44 and Q 40 at n = 5; `kt` 1, 6, 15, 30; `ut` 19, 32 (n = 4, 5); `uu` 19, 32 (n = 4, 5; the audit called `uu5 = 32` unverified, the file `uu-555-rank32-*-z.txt` exists).
* `C(n,3) + n^2 = n(n+1)(n+2)/6 = C(n+2,3)` is an algebraic identity, not a discovered pattern. The observation that the published `st` Q ranks for n = 2..5 equal `C(n+2,3)` (4, 10, 20, 35) is correct.

### Claimed by the audit, not verified by us

* **No n >= 6 base scheme** for `ut`, `uu`, `st`, `wt`, `kt`, `gt` (or `ug`, `ul`, `us`) in any paper, preprint or repository found, including 2026 citing papers (arXiv:2603.02398, 2609.17533, 2606.13408, 2603.07280, khoruzhii/lita). This is contradicted by flip-cpd PR #1 (see the previous section), which the audit did not open (it lists the issue tracker as inaccessible).
* **Meaning of Table 3 columns** (read via a ResearchGate full text of v1 and v2 HTML snippets): `Z` = lowest rank with integer coefficients of arbitrary size, obtained by F2/F3 flip-graph search plus 10 Hensel steps and rational reconstruction; `Q` = rational coefficients, reported only when strictly better than every integer scheme found; all entries are heuristic upper bounds. If correct, our ternary `wt5 = 42` is a strict improvement of the published Z column (44), still above Q (40).
* **st6 and the Solomonik-Demmel 56.** Three different problems: (1) the unsymmetrized bilinear `st` tensor `(A, B) -> triu(AB)` (ours and the paper's); (2) the symmetrized bilinear Jordan product `AB + BA` (Solomonik-Demmel, CMAM 21(1):211-231, 2021, DOI 10.1515/cmam-2019-0075; the audit's own explicit expansion gives 71 products at n = 6); (3) single-input quadratic squaring `A -> triu(A^2)` with `C(n,3) + 2C(n,2) + n = C(n+2,3)` = 56 products at n = 6. Only (3) gives 56, and it is a different computational model: a quadratic algorithm uses commutativity of the entries, so it does not give a bilinear tensor decomposition and cannot be applied recursively to blocks. Our `st6 = 63` (Q) is therefore not beaten by a known bilinear construction, but 56 is a known count for squaring a scalar symmetric 6x6 matrix. Because the published bilinear Q ranks equal `C(n+2,3)` for n <= 5, bilinear `st6 <= 56` is a natural **hypothesis and search target**, not a known result.
* **Derived n = 6 baselines** (the audit's own derivations; its footnote for them is an unresolved URL): 5+1 peeling / block recursion from published n <= 5 schemes gives ut6 53, uu6 53 (55 by blocks), st6 71 (Q) / 75 (Z), wt6 76 (Q) / 80 (Z) (78 from our wt5 = 42), kt6 60, gt6 110 (Z). All are above our ranks. The smallest margin is `kt6` (57 vs 60): the audit notes that a 5x5 skew-symmetric matrix-vector algorithm with <= 12 products would bring peeling to <= 57. AlphaTensor's skew-symmetric matrix-vector count at n = 5 was not checked (Supplementary Information not accessed).
* **Lower bounds:** flattening gives `R > n(n+1)/2` (21 at n = 6) for `ut`, `st`, `wt`, `kt`; Alder-Strassen gives `R(uu_n) >= 2 dim - t = n^2` (36 at n = 6) for the upper-triangular algebra (our `uu` is exactly this algebra multiplication); Bläser's asymptotic improvement could not be evaluated at n = 6. The audit gives self-contained proofs of exact rank 4 for `st2`, `wt2`, `ut2` and rank 6 for `ug2` over any field (not checked by us).
* **Octonions:** Jain, arXiv:2608.16649 (17 Aug 2026) proves `18 <= R_R(T_O) <= 25` with a certified but explicitly non-rational rank-25 point; the audit found no published exact rational rank-25 scheme and no rank <= 24 bound, so our Z[1/2] rank-25 scheme would be the first explicit rational one.
* **Licensing** (general information, US/EU): MIT has a single condition (keep the copyright and permission notice with copies of the licensed files) and no share-alike clause, so it imposes nothing on our own code or on schemes we computed; tensor definitions and numerical decompositions are not copyrightable as such (17 U.S.C. 102(b), Feist; EU Directive 2009/24/EC Art. 1(2), CJEU C-406/10 SAS Institute). Suggested hygiene: keep third-party files unmodified with their notice (as in [`published/`](published/)), optionally a REUSE.toml, or replace the copies with a fetch-and-verify script.

### Quality notes on the audit

* Several sources are post-dated relative to our own knowledge and were not opened by us (e.g. Solomonik and Bläser, arXiv:2610.26563; arXiv:2609.11588; arXiv:2609.18722). One cited ResearchGate item (its ref. 70) is an unvetted preprint with an implausible title; the audit itself marks it unverified.
* The arXiv v2 PDF/HTML and the ISSAC camera-ready text were not accessible to the audit; Table 3 cells for `uu5`, `kt3..5`, `ug`, `gt` came from snippets or file names.

## Follow-up audit, round 2 (second AI, 2026-11-29)

Answers to a follow-up prompt (pasted into the session; no file). Status labels are the audit's own ("read directly" / "snippet only"); nothing below was re-checked by us unless stated.

* **Other n = 6 structured results:** none found besides flip-cpd PR #1 (string searches for `ut-666`, `st-666`, `wt-666`, `kt-666`, `uu-666`, `sw-555`, `ww-555`, `ss-555` gave no mathematical hits; Khoruzhii's 2026 publications/repos, Pokutta's blog, Hugging Face page, Pullagurla's 2026-11-26 integer-rank paper and matmulcatalog references contain no structured n >= 6 schemes). The audit could read only the PR index entry, not the body; the PR body was read by us with `gh` (see above).
* **AlphaTensor skew-symmetric matrix-vector product** (Fawzi et al., Nature 610:47-53, 2022, Fig. 4b; snippet only, Supplementary Information inaccessible): `(n-1)(n+2)/2` multiplications, i.e. **14 at n = 5**. 5+1 peeling from `kt5 = 30` therefore gives `30 + 15 + 14 = 59` for `kt6`; our `kt6 = 57` (Z) is 2 below that.
* **Table 3 of arXiv:2511.10786** (caption and Section 5 quoted from the ResearchGate full text and v2 HTML snippets): Z and Q schemes are obtained by Hensel lifting from F2/F3 schemes; Q is listed only when it dominates all integer schemes; no restriction on integer coefficient size is stated. `wt` n = 5 row is `75, 39, 40, 44, 40` (nnz, F2, F3, Z, Q) in both v1 and v2, so **our ternary `wt5 = 42` is below the published Z value 44**. Additional rows reported (n = 2..5, `nnz, F2, F3, Z, Q`): `uu` 4,-,-,-,- / 10,-,-,-,- / 20,19,19,19,19 / 35,32,32,32,-; `kt` 2,1,1,1,- / 9,6,6,6,- / 24,15,15,15,15 / 50,29,30,30,-; `ug` 6,-,-,-,- / 18,17,17,17,- / 40,34,34,34,- / 75,63,70,63,-; `gt` same as `ug` except n = 5 F3 74. The ISSAC '26 camera-ready table was not accessible. With `ug3 = 17` the 2x2-of-3x3 block baseline for `ut6`/`uu6` is 54 (peeling 53 is still the tighter baseline).
* **Bilinear `C(n+2,3)` for unsymmetrized `st`:** no paper gives such a construction, and the flip-cpd paper does not comment on the 4, 10, 20, 35 pattern. arXiv:2610.26563 (Solomonik and Bläser, "Simultaneous Matrix Multiplication by Tensor Contraction Aggregation", v1 2026-10-19, v2 2026-10-22) exists; it states `n^3/6 + O(n^2)` for `AB + BA` and `C(n+1,2)` for the symmetric matrix-vector product, gives no small-n counts for `AB + BA`, and does not treat `A^2`. The counts 71 (`AB + BA`) and 56 (quadratic `A^2`) at n = 6 in round 1 were the audit's own expansions, not published values. Consequence: **our `st6` = 56 = C(8,3) over Q (2026-11-29) is the best value known to us for the bilinear `st6` tensor** and realizes the C(n+2,3) pattern at n = 6 (upper bound only).
* **Octonions:** Jain, arXiv:2608.16649 v1 (2026-08-17), Theorem 1 `R_R(T_O) >= 18` (Lean 4 formalization at github.com/hxrdxkxvxd/octonion-rank) and a certified non-rational rank-25 point; no later explicit rational rank-25 or rank <= 24 decomposition found (arXiv:2609.11588 v5 cites Jain, no such scheme).
* Not accessible to the audit: PR #1 body, the ISSAC camera-ready PDF and ACM DL, the AlphaTensor Supplementary Information, the full Solomonik-Demmel CMAM paper.

## Other flip-graph methods read for possible use (2026-11-29)

Read by a fetch agent from arXiv HTML (full text), summarized here; not re-checked by us.

* **Moosbauer, Poole, "Flip Graphs with Symmetry and New Matrix Multiplication Schemes", arXiv:2502.04514 v1 (2025-02-06), code github.com/jakobmoosbauer/symmetric-flips.** Search restricted to G-invariant schemes (unions of orbits) for G = C3 (cyclic permutation of the factors) or C3 x Z2 (Z2 = reversing rows and columns). Theorem 4: flips, reductions and plus transitions applied to representatives of two full orbits transform whole orbits. Starting points from "diagonal partitions" of {1..n}. Base field F2, then Hensel lifting of the cyclic Brent equations. Python + C++, 1-6e9 flips per minute. Results: 5x5 rank 93 (minutes on a laptop), 6x6 rank 153 (about 80 CPU hours); 4x4 symmetric search only reached 49 (47 exists without symmetry). When char K divides |G| some schemes may be unreachable. Only matrix multiplication is treated. Our check: the `st` tensor has no C3 symmetry (see report).
* **Arai, Ichikawa, Hukushima, "Adaptive Flip Graph Algorithm for Matrix Multiplication", arXiv:2312.16960 v2 (2024-03-16), code github.com/Yamato-Arai/adap.** "Adaptive" = plus transitions (already in fmm) plus "edge constraints": the walk is restricted to a growing sub-format (2,2,2) -> (n,m,p) with a fixed schedule; helps to start descending from the naive scheme of large formats (5x5x5: without constraints no rank below 125 in 1e8 iterations). Over F2, single CPU thread; (4,5,5) 73 and (5,5,5) 94. No pools, no parameter adaptation; some details (choice of the plus pair) are unspecified. Our bottleneck (no descent below 56 for `st6`) is not the start-up problem this addresses.
