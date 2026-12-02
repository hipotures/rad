# SOTA audit for `structured-mm-catalog` v1.0.0 (state on 2026-12-02)

**Question.** Before any cell of the catalog is called a "new upper bound" or "improves the best known",
what is publicly known, as of 2026-12-02, for the 19 structured formats of Khoruzhii, Gelß and Pokutta
at `n = 4..10`, and for general `<a,b,c>` with `a, b, c <= 10` (which bounds every structured product
and every block of a block construction)?

**Method.** Primary sources only: GitHub through the `gh` API (repositories, commits, pull requests, forks),
the arXiv API, Semantic Scholar's citation API, and arXiv abstract or HTML pages. Fetched web pages were read by
a fetch agent that returned summaries with verbatim quotes. The status of each item is recorded as
*checked by us* (direct API data or our own computation), *read (fetch)* (page summary with quotes) or
*not read*. This audit extends the 2026-11-29 review in
[`../20261129T1003Z-structured-formats-n6/literature.md`](../20261129T1003Z-structured-formats-n6/literature.md),
which remains the reference for the earlier PDF audits.

The categories below are kept strictly apart:
**(A)** explicit, verifiable scheme files; **(B)** ranks announced in text without a scheme file;
**(C)** other models (quadratic maps, symmetrized products, border rank, finite fields only).
Only (A) and constructions derived from (A) enter the baseline of the catalog.

## A. Explicit structured schemes (published scheme files)

| Source | Coverage | Status on 2026-12-02 |
|---|---|---|
| K. Khoruzhii, P. Gelß, S. Pokutta, *Faster Algorithms for Structured Matrix Multiplication via Flip Graph Search*, ISSAC 2026, doi:[10.1145/3815436.3815455](https://doi.org/10.1145/3815436.3815455), arXiv:[2511.10786](https://arxiv.org/abs/2511.10786) (v1 2025-11-13, v2 2025-11-30; authors from the arXiv API). Data: [`khoruzhii/flip-cpd`](https://github.com/khoruzhii/flip-cpd) `data/schemes_paper`, commit `9eeb17f487f14103d7128cf290ae61535d8983b1` (2025-11-27, MIT). | 19 formats, `n = 2..5`; 67 bilinear entries recorded in [`catalog/issac26_baseline.json`](../../catalog/issac26_baseline.json). No scheme file for `n >= 6`. | *Checked by us* (`gh api`): default branch still at `9eeb17f4` (pushed 2025-11-27), no newer commit; 1 fork (`mvanhorn/flip-cpd`, `main` = `9eeb17f4`). Earlier we verified 12 published files against our tensors (literature.md). **This is the only explicit structured baseline known to us.** |
| Our own earlier preprints (same research line): *Bilinear algorithms for structured 6×6 matrix products, with Lean certificates*, v1.3.0, doi:[10.5281/zenodo.24662710](https://doi.org/10.5281/zenodo.24662710); *Bilinear algorithms for structured matrix products of sizes 4 to 10, with Lean certificates*, v1.6.0, doi:[10.5281/zenodo.24688884](https://doi.org/10.5281/zenodo.24688884) (`hipotures/conjectures`). | Earlier snapshots of the values in this catalog. | *Checked by us* (repository README). Not used as an external baseline; the catalog supersedes them where it is lower (e.g. `kk5` 47 → 45, `kt6` 57 → 55). |

No other repository or paper with explicit structured schemes for these formats was found:

* GitHub repository search (`gh search repos`) for "flip graph structured matrix multiplication" and "2511.10786": no hits.
* Khoruzhii's later public repositories (`lita` 2026-10-07: trilinear aggregation, square `N >= 14`; `mmlb` 2026-10-02: F2 upper/lower-bound code for 9×9×9 binary tensors; `bbsquares`: empty): no structured schemes (*checked by us*, READMEs and listings).
* Papers citing arXiv:2511.10786 (Semantic Scholar citations API, 7 results, *read (fetch)*): arXiv:2611.31155 (Perminov, 3×3 rank-23 dataset), 2610.13905 (Dumitriu et al., APA algorithms), 2609.17533 (Medley et al., GPU search over F2, 7×7 rank 245 over F2), 2603.02398 (Perminov, flip-graph framework), 2609.18722 (lower bound 21 for 3×3 over F2), 2606.28473 (Boolean cubic forms), 2602.15285 (non-Clifford gate minimization). The four abstracts read report no structured ranks; the last three were checked by title only. The API list may be incomplete.
* Perminov's arXiv:2603.02398 (2026-03-02) and arXiv:2606.02480 (v2 2026-06-05) mention structured multiplication only as related work (*read (fetch)*).
* B. Chatain Lacelle, *A catalog of fast matrix multiplication algorithms with exhaustive derivations*, arXiv:[2606.13408](https://arxiv.org/abs/2606.13408) (v3 2026-08-14; repository `solven-eu/matmulcatalog`): general formats only, no structured products (*read (fetch)*, partly via summary).

## B. Ranks announced without scheme files

| Claim | Source | Ours (this catalog) |
|---|---|---|
| `sw5` 61 Q, `ww5` 67 Q, `ss5` 58 over F3 ("121/256 lifted smoothly to Z/3^31 Z"), `wt5` 40 Q with recursion triple (0,2,2), `ut6` 50 Z, `uu6` 51 Z, `st6` 63 Q (max. denominator 8), `wt6` 77 Q (k = 22 lifting) | [`khoruzhii/flip-cpd` PR #1](https://github.com/khoruzhii/flip-cpd/pull/1) by `mvanhorn`, opened 2026-11-25T19:05Z, still open, head `f40b90589b`, 0 comments/reviews, unchanged since opening. The PR changes four source files only (`src/core/field.h`, `src/core/hensel.h`, `src/core/scheme.h`, `src/search.cpp`); its description offers the scheme files "in a follow-up commit", which has not appeared. *Checked by us* (`gh api`, 2026-12-02). | `sw5` 60, `ww5` 66, `ss5` 58 (Q, explicit), `wt5` 41 (Z_T; 40 Q is the published ISSAC value), `ut6` 49, `uu6` 49, `st6` 56, `wt6` 67. Every characteristic-0 claim except `wt5` is above our value. For `ss5` the claim is an F3 scheme with a 3-adic lift and no rational reconstruction; ours is an explicit rational scheme of the same rank. |

These claims are stored as data in [`catalog/announced_claims.json`](../../catalog/announced_claims.json),
shown in italics in the snapshot scorecard, and **not** used as baselines.

## C. Other models (not bilinear rank bounds for these tensors)

* **Quadratic `A -> A A^T` (one input).** J.-G. Dumas, C. Pernet, A. Sedoglavic, arXiv:2001.04109 (ISSAC 2020) and arXiv:2101.01025; D. Rybin et al., *XX^t Can Be Faster*, arXiv:[2505.09814](https://arxiv.org/abs/2505.09814) (RXTX: a 4×4 block recursion with 8 recursive calls and 26 general products). These algorithms use the fact that both factors are the same matrix (and, for Dumas–Pernet–Sedoglavic, skew-orthogonal matrices over suitable fields). They do not bound the bilinear map `(G1, G2) -> triu(G1 G2^T)` (`gt`) with two independent inputs. *Read (fetch/search)* for RXTX; the ids of the first two come from the 2026-11-29 audit.
* **Symmetrized products.** E. Solomonik, J. Demmel, CMAM 21(1):211–231 (2021), doi:10.1515/cmam-2019-0075 (Jordan product `AB + BA`, symmetric matrix–vector product); Solomonik–Bläser arXiv:2610.26563 (`n^3/6 + O(n^2)` for `AB + BA`, `C(n+1,2)` for the symmetric matrix–vector product). Different bilinear maps from `st` / `ss`; the matrix–vector count `T_n = n(n+1)/2` is reproduced in our baseline engine by an explicit integer construction. From the earlier audit; not re-read.
* **Structured matrix–vector ranks.** K. Ye, L.-H. Lim, *Fast structured matrix computations: tensor rank and Cohn–Umans method*, arXiv:[1601.00292](https://arxiv.org/abs/1601.00292), Found. Comput. Math. 2018 (*read (fetch)*, sections 14–17 verbatim, the rest via summary): symmetric matrix–vector rank `n(n+1)/2` (Thm 14.1), triangular `n(n+1)/2` (Cor 6.3, from the summary); skew-symmetric: upper bound `n^2 - n - ceil((n-1)/2) + 1` only (Thm 15.3), and rank 5 or 6 at `n = 3` (Prop 15.2, border rank >= 5 by Thm 15.1). Sec. 15 is stated over algebraically closed fields. AlphaTensor (A. Fawzi et al., Nature 610:47–53, 2022) is cited elsewhere for `(n-1)(n+2)/2` multiplications for the skew-symmetric matrix–vector product. *Not read*: the Nature page redirects to a login. Our engine builds an explicit `Z[1/2]` construction with `(n-1)(n+2)/2` products and verifies it exactly for `n = 2..10` (`code/compute_baselines.py --self-test`). *Inference (ours):* with Ye–Lim's border-rank bound, the rank of the 3×3 skew-symmetric matrix–vector product over Q is exactly 5.
* **General formats in other rings.** AlphaEvolve (arXiv:2506.13131) gives 48 for `<4,4,4>` over C. The rational 48 (Dumas–Pernet–Sedoglavic 2025) is already in the Lille catalog. Results over F2 only (e.g. arXiv:2609.17533) are not characteristic 0 and are not used.

## D. General matrix multiplication `<a,b,c>`, `2 <= a <= b <= c <= 10`

| Source | Revision | Content |
|---|---|---|
| Sedoglavic, *Yet another catalogue of fast matrix multiplication algorithms*, <https://fmm.univ-lille.fr/>, digest [`sedoglavic/fmm_digest`](https://github.com/sedoglavic/fmm_digest) `fmm_sota.json` | commit `a804c27726cea38dbaf87c7da19c7af16b87b6fc` (2026-12-01; file `createdAt` 2026-12-01T10:17:32), sha256 `d02947a0…64e92e` | best characteristic-0 rank per unordered format (the field is not recorded per entry) |
| A. I. Perminov, [`dronperminov/FastMatrixMultiplication`](https://github.com/dronperminov/FastMatrixMultiplication) `docs/ranks.md` | commit `c5b36d2cc70882d837b612d56df8fe1c734745a7` (2026-12-02), sha256 `b3827dbd…dd3c69f` | `Z_T`, `Z`, `Q` ranks per format |

*Checked by us:* the Lille value and Perminov's Q value agree for all 165 formats with `a, b, c <= 10`.
Integer ranks are higher than rational ones for 34 of them, for example `<4,4,4>` 48/49, `<3,3,6>` 40/42,
`<7,7,7>` 249/250 and `<8,8,8>` 336/343. For `n×n×n`, `n = 6..10`, the best known ranks over Q are
153, 249, 336, 486, 651, and over Z 153, 250, 343, 486, 651. Chatain Lacelle (arXiv:2606.13408) states that its
strict improvements over these catalogs all lie at `17 <= max(a,b,c) <= 32` ("small formats being saturated"),
so the table is unchanged for `a, b, c <= 10`. The table used is
[`catalog/general_mm_ranks.json`](../../catalog/general_mm_ranks.json). The fetched source files are in the
ignored `work/inputs/sota-20261202/` directory and are recorded in `input-manifest.json`.

## Conclusions for the wording of claims

1. **Explicit prior art (established).** The ISSAC '26 files (`n <= 5`) are the only published explicit
   structured schemes for these 19 formats. No explicit scheme by others is known for `n >= 6`.
2. **Announced prior art (established, unverified content).** flip-cpd PR #1 is the only earlier `n = 6` report
   (`ut`, `uu`, `st`, `wt`), and it has no files. Our values are lower for all four. The accurate wording is
   "first explicit schemes for `n >= 6`; lower than the ranks announced in flip-cpd PR #1".
3. **What "improves the best known" means here.** A cell improves the best known bound only if it is below
   the *best known / block baseline*: ISSAC '26 values plus naive, general `n×n×n`, and recursive block and
   peeling constructions over Q and over Z (see [`report.md`](report.md)). Being below the naive count is not enough.
4. **Limitations.** The search is not exhaustive: no ACM Digital Library full-text search, no Google Scholar,
   AlphaTensor's Supplementary Information was not read, and the ISSAC camera-ready text was not read (the arXiv
   v2 and the scheme files were used). The block baseline covers 2×2 block splits (applied recursively) with
   grouping of block products. It does not cover Kronecker products of structured schemes or symmetric
   Strassen-like block schemes, both of which might give lower baselines.
