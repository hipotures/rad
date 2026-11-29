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

Five published schemes (`wt` rank 44 over Z, `wt` rank 40 over Q, `st` 35 Q, `ut` 32 Z, `kt` 30 Z; copies in [`published/`](published/)) verify with 0 mismatches under our independently built tensors (`code/verify_struct_zt.py`, parser for the flip-cpd text format added); the same `wt` file checked as `st` fails with 20 mismatches. So `ut`, `st`, `wt`, `kt` mean the same tensors as in the paper, and the n = 5 comparisons below are like for like.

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
| `st6` | 63 | Q (F3 + 3-adic lift) | 126 |
| `wt6` | 68 | Q | 126 |
| `kt6` | 57 | Z (integers) | 90 |

## Limitations

* Web search only (no database access); the ISSAC proceedings text itself was not read, only the arXiv HTML (partly secondhand).
* No literature on n = 6 recursions (e.g. block bounds from n = 3 schemes) was checked; a quick check suggests naive block recursion for `st6` gives far more than 63, but this was not worked out.
* "Published Z" vs our "Z_T": ours is a subset (ternary) of integer coefficients; both are exact over Z.
