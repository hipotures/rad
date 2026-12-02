# Run 20261202T1932Z: isomorphic twins for the structured catalog

**Question.** Equalize the exact isomorphic pairs `uu ≅ ut` and `ug ≅ gt` before `structured-mm-catalog` v1.0.0,
without any new search. The [v1.0.0 audit](../20261202T1858Z-structured-catalog-v1-audit/report.md) found three
asymmetries:

| Pair | Problem |
|---|---|
| `ug4` / `gt4` | `gt4` missing |
| `ug6` / `gt6` (rank 106, Q) | nnz 1547 / 1575 |
| `uu7` / `ut7` (rank 74) | nnz 801 / 912 |

No GPU was used.

## Method

With the tensor conventions of `catalog/verify.py` and `fmm verify-struct` (0-based, triangular entries packed
by `sym_idx`):

| Format | A | B | C | Range |
|---|---|---|---|---|
| `uu` | `(i,j)` | `(j,k)` | `(i,k)` | `i <= j <= k` |
| `ut = triu(U1 U2^T)` | `(i,k)` | `(j,k)` | `(i,j)` | `i <= j <= k` |
| `ug` | `(i,j)` | `(j,k)` | `(i,k)` | `i <= j` |
| `gt = triu(X Z^T)` | `(i,k)` | `(j,k)` | `(i,j)` | `i <= j` |

Both isomorphisms swap modes A and C. There are no signs and the index maps are identical. This was checked
exactly: `build_tensor(uu|ug, n)` with `(a,b,c) -> (c,b,a)` equals `build_tensor(ut|gt, n)` for `n = 1..8`.

A scheme therefore maps term by term, `a ⊗ b ⊗ c -> c ⊗ b ⊗ a`, and rank, ring, nnz and denominators are
unchanged. The transfer tool is [`code/iso_twin.sh`](../../code/iso_twin.sh), a shell/awk script. It records the
source file in the `# source=` header line and appends `_isotwin` to `# name=`.

## Results

| New file (in `runs/20261129T1003Z-structured-formats-n6/results/`) | From | Rank | Ring | nnz |
|---|---|---:|---|---:|
| `ut7_r74_isotwin_zt.scheme.txt` | `uu7_r74_zt` | 74 | `Z_T` | 801 (was 912) |
| `ug6_r106_isotwin_q.scheme.txt` | `gt6_r106_q` | 106 | `Z[1/2*7]`, lcm-den 28672 | 1575 |
| `gt4_r34_isotwin_zt.scheme.txt` | `ug4_r34_rec12_zt` | 34 | `Z_T` | 350 (new cell; equals ISSAC '26 34) |

**Verification.**
* The three new files and their three sources pass `fmm verify-struct` and `catalog/verify.py`: 12/12 lines
  with `mismatches=0` ([`results/verification.txt`](results/verification.txt)).
* SHA-256 values: [`results/sha256.txt`](results/sha256.txt).

**`ug6` choice.**
* For `ug6` the catalog now selects the `gt6` scheme's twin, not the sparser `ug6_r106_q` (nnz 1547). Both
  exporters rank ring and denominators before nnz, and 28672 < 200704.
* Both cells therefore carry the same scheme: rank 106, `Z[1/2*7]`, nnz 1575.
* A twin of the nnz-1547 scheme would lose that tie-break, so it was not added.

**Catalog after the change.**
* All isomorphic pairs (`uu/ut` for `n = 6..10`, `ug/gt` for `n = 4, 6, 7, 8`) are identical in every slot
  (overall, integer, ternary): rank, ring, nnz and lcm-denominator.
* Snapshot `work/tmp/structured-mm-catalog-v1.0.0`: 77 cells, 102 schemes, 204 files.
  Verification logs: [`../../evidence/20261202T1932Z-structured-iso-twins/`](../../evidence/20261202T1932Z-structured-iso-twins/) (gzip).
* Checks: `verify.py --manifest` passed 204/204, `fmm verify-struct` gave 204/204 with `mismatches=0`, and
  `sha256sum -c` gave 204/204 OK.
* Baseline comparison: Q 71 below / 4 equal / 2 above; Z 65 below / 4 equal / 8 without an integer scheme.
  `gt4` is a tie, like `ug4`.
* ISSAC '26 summary: "5 overall / 4 integer improvements". It counts only strict improvements and still
  excludes the ties `ug4`, `gt4` and `st5`.

## Limitations

* The twins add no new rank information. They only make the catalog symmetric under the exact isomorphisms.
* The live `SCORECARD.md` and `rank-catalog.json` were not edited here. The GitHub Action regenerates them from
  the results directory after the push.
