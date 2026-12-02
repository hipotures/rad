# Run 20261202T1858Z — SOTA audit, block/peeling baselines and `structured-mm-catalog` v1.0.0 snapshot

**Goal.** Prepare the first frozen, independently verified publication snapshot `v1.0.0` of the catalog
*Structured Matrix Multiplication Schemes Catalog (n = 4..10)* (package name `structured-mm-catalog`).
Before any cell is called an improvement, (1) audit the state of the art, (2) compute, without any scheme of
ours, the best rank reachable from published results by block and peeling constructions, and (3) verify every
file of the snapshot with two independent exact verifiers. The run used no GPU, published nothing outside this
repository, and created no new repository.

Inputs, commands and versions: [`protocol.json`](protocol.json). SOTA audit: [`sota-report.md`](sota-report.md).
Full comparison table: [`results/comparison.md`](results/comparison.md) (also `.csv` and `.json`).

## 1. State of the art (summary of [`sota-report.md`](sota-report.md))

* **Explicit structured schemes by others:** only the ISSAC '26 files (`khoruzhii/flip-cpd` `data/schemes_paper`,
  `n = 2..5`). The repository has had no new commit since 2025-11-27. No explicit scheme for `n >= 6` by anyone else is known.
* **Announced without files:** flip-cpd PR #1 (2026-11-25; open, unchanged, no scheme files):
  `ut6` 50, `uu6` 51, `st6` 63, `wt6` 77, `sw5` 61, `ww5` 67, `ss5` 58 (F3), `wt5` 40. All characteristic-0
  claims except `wt5` are above our values.
* **No 2026 paper with new structured schemes found.** This covers the 7 papers citing arXiv:2511.10786 and the
  2026 general-format catalogs. The general table `<a,b,c>` with `a, b, c <= 10` (Lille `a804c277` = Perminov Q
  for all 165 formats; Perminov Z `c5b36d2c`) is in [`../../catalog/general_mm_ranks.json`](../../catalog/general_mm_ranks.json).

## 2. Block and peeling baselines (`code/compute_baselines.py`)

For each of the 19 formats and each `n = 1..10`, and separately over Q and over Z, the script computes the
smallest rank it can build **without any scheme of ours**. Candidates:

1. the published ISSAC '26 value (`n <= 5`; over Q the minimum of the Z and Q columns, over Z the Z column);
2. the naive bound: the number of non-zero tensor fibres, minimized over the three mode pairs;
3. relaxation to general multiplication, `R(<n,n,n>)` (153/249/336/486/651 over Q for `n = 6..10`);
4. the exact isomorphisms `uu ≅ ut` and `ug ≅ gt`;
5. every 2×2 block split `n = a + b` with `1 <= a <= n-1`. The splits `a = 1` and `a = n-1` are the peeling
   `(n-1) + 1`; the splits 3+3, 4+3, 4+4, 5+4 and 5+5 are included. The product decomposes into block products
   `A_ij B'_jk -> C_ik`. Each block product has a type:
   * general `<p,q,r>`, bounded by the general-format table;
   * structured × general `XG(x,m,r)`, bounded by the ISSAC format `xg` at size `m`, column splits, row-block
     splits, and explicit matrix–vector constructions;
   * a structured pair, i.e. an ISSAC format at a smaller size (using transposition and index-reversal
     equivalences, for example `su ≅ us`, `lu ≅ ul`);
   * a triangular-output piece: `triu(X Z^T) ≅ XG(u,m,q)`, or `ut`/`uu`/`st`/`kt`/`wt` at a smaller size.

   Groups of block products may also be bounded as a whole: a common left or right block with concatenated
   general partners, a complete block grid relaxed to `<p,q,r>` or to `triu(X Z^T)`, or a shared set of naive
   products. An example of the last case is `triu(p q^T)` and `p^T q` in peeling: the diagonal products are
   counted once. The best partition into groups is found exhaustively. Sub-sizes use the baselines recursively.

Matrix–vector bases (explicit, exact): `u`, `s`, `w` give `T_m = m(m+1)/2` over Z; `k` gives
`(m-1)(m+2)/2` over `Z[1/2]` (the count attributed to AlphaTensor) and `min(m(m-1), T_m)` over Z.

**Self-test (`--self-test`, passed).** All matrix–vector constructions were checked exactly for `m = 1..10` over
both rings. For all 855 `(format, n, split)` cases with `n <= 10`, the block products sum exactly to the
parent tensor. Each block product also matches its assigned type in nnz, mode supports and coefficient
profile. The baselines reproduce independently derived values from the 2026-11-29 audit: `ut6 = uu6 = 53`,
`st6` 71 (Q) / 75 (Z), `wt6` 76 / 80, `kt6` 59 (skew matrix–vector product 14) / 60.

Output: [`../../catalog/structured_baselines.json`](../../catalog/structured_baselines.json). It holds 190 entries
(19 formats × `n = 1..10`), each with value and construction over Q and Z.

## 3. Results: catalog vs best known / block baseline (77 cells, `n = 4..10`)

The counts include the `gt4` cell added by the follow-up run
[`20261202T1932Z-structured-iso-twins`](../20261202T1932Z-structured-iso-twins/report.md).
Before that run there were 76 cells, with 3 ties over Q and 3 over Z.

| | below baseline | equal | above | no integer scheme |
|---|---:|---:|---:|---:|
| over Q (best scheme over any ring vs rational baseline) | **71** | 4 | 2 | — |
| over Z (best integer scheme vs integer baseline) | **65** | 4 | 0 | 8 |
| below over Q **and** over Z | **62** | | | |

At `n >= 6`, 66 of 67 cells are strictly below the rational baseline. The exception is `ul8`.

**Answer 1 — cells that strictly beat all known results and block baselines:**
* **71 cells over Q.** These are 66 cells at `n >= 6` (all except `ul8`) and the 5 ISSAC improvements at `n = 5`:
  `uw5` 53, `ss5` 58, `sw5` 60, `ww5` 66, `kk5` 45.
* **65 cells over Z.** These include the integer-only improvements `sw4` 33 (published Z 35), `wt5` 41
  (published Z 44) and `ul8` 170 (integer baseline 171).
* **62 cells strictly below over both rings.**
* Every cell with a characteristic-0 announced claim is below the claim, except `wt5`.

**Answer 2 — cells equal to or weaker than a simple block split or a published value (candidates before v1.0.0):**

| Cell | Ours | Baseline (Q / Z) | Construction that ties or wins | Note |
|---|---|---|---|---|
| `ul8` | 170 `Z_T` | **170** / 171 | 4+4 split: `ul4 + ul4 + 2·XG(u,4,4) + R(<4,4,4>) = 27+27+34+34+48` | equal over Q; integer rank is 1 below Z baseline (`<4,4,4>` = 49 over Z) |
| `uu10`, `ut10` | 189 `Q` (lcm-den 3·5·7·11·13·17·37·137) / 190 `Z_T` | 190 / **190** | 5+5 split: `uu5 + uu5 + 2·ug5 = 32+32+63+63` | integer scheme only matches the block baseline; the rational one is 1 below |
| `ug4`, `gt4` | 34 `Z_T` | **34** / **34** | published ISSAC '26 | equal (not new); `gt4` is the exact twin of `ug4` |
| `st5` | 35 `Z[1/2]` | **35** / 39 | published ISSAC '26 (Q) | equal (not new); no integer scheme of ours (published Z is 39) |
| `wt5` | 41 `Z_T` | **40** / 44 | published ISSAC '26 (Q) | above over Q by 1; below over Z by 3 |
| `sw4` | 33 `Z_T` | **31** / 35 | published ISSAC '26 (Q) | above over Q by 2; below over Z by 2 |

Thin margins (−1 against the baseline) that are worth strengthening first:
* over Q: `ug7`/`gt7` (165 vs 166 from a 3+4 split), `uu10`/`ut10` (189 vs 190), `uw5`, `ss5`;
* over Z: `ul8`, `uw5`, `ug6`/`gt6` (108 vs 109).

**Self-composition check.** The same engine was re-run with our own schemes, at every size, added as
building blocks. The question is whether a block or peeling composition of our schemes beats one of our direct
records. It does not for any cell at `n >= 6`. At `n <= 5` the only lower values are the published ISSAC Q ranks
for `wt5` (40) and `sw4` (31), which are not in our results directories.

**Isomorphic pairs (`uu ≅ ut`, `ug ≅ gt`).**

Both isomorphisms swap modes A and C. There are no signs and the index maps are identical (checked on the
tensors for `n = 1..8`). The first export had three asymmetries:
* `ug4` had no `gt4` twin;
* `ug6`/`gt6` (rank 106, Q) had nnz 1547 / 1575;
* `uu7`/`ut7` (rank 74) had nnz 801 / 912.

Run [`20261202T1932Z-structured-iso-twins`](../20261202T1932Z-structured-iso-twins/report.md) added exact twins.
Every pair is now identical in rank, ring, nnz and lcm-denominator for each slot (overall, integer, ternary):
* `ut7` has nnz 801.
* `ug6` and `gt6` use the scheme with lcm-denominator 28672 (nnz 1575), because the catalog ranks smaller
  denominators before nnz. The nnz-1547 scheme has lcm-denominator 200704.

## 4. Snapshot `structured-mm-catalog` v1.0.0 and double verification (Answer 3)

Path (ignored, deterministic up to timestamps): **`work/tmp/structured-mm-catalog-v1.0.0/`**. It contains
77 cells and 102 schemes, each in two formats (`schemes/` in `fmm` format and `schemes_flipcpd/` in the ISSAC
`m1 = (...)(...)` format), 204 files and 4.2 MB in total. Also included: `README.md`, `SCORECARD.md`,
`manifest.json`, `CITATION.cff`, `LICENSE` (MIT plus the flip-cpd MIT notice), `verify.py`,
`issac26_baseline.json` and `baselines/`.

| Check | Command | Result |
|---|---|---|
| exact rational + SHA-256 (Python `fractions`) | `python3 verify.py --manifest manifest.json --workers 1` | **204 / 204 passed** (both formats of every record) |
| exact, independent Rust implementation | `fmm verify-struct <op> <n> <file>` for every file in `schemes/` and `schemes_flipcpd/` | **204 / 204 `mismatches=0`** |
| integrity | `sha256sum -c SHA256SUMS` | **204 / 204 OK** |
| cross-format consistency | rank and nnz of each `fmm`/`flip-cpd` pair vs `manifest.json` | 214 record slots, 0 differences |

Logs (gzip):
* 204-file snapshot (current): [`../../evidence/20261202T1932Z-structured-iso-twins/`](../../evidence/20261202T1932Z-structured-iso-twins/);
* earlier 202-file export from `daa98126e`, before the twins: [`../../evidence/20261202T1858Z-structured-catalog-v1-audit/`](../../evidence/20261202T1858Z-structured-catalog-v1-audit/).
`SHA256SUMS` sha256 `dd47c1a1…bdb01040`. It is stable across re-exports; `manifest.json` also contains the generation time and source commit.
The snapshot was built from `d8ffecc1a`, which includes the Cycle 50 records `ss7` = 152 and `sk8` = 235, plus the three twin files.
The `fmm` binary sha256 is in `protocol.json`. The scan selected 409 candidate files; all passed `fmm verify-struct` before winners were chosen.

## 5. Changes to the tooling

* `code/compute_baselines.py` (new): `import-general`, `baselines [--self-test]`, `compare`.
* `code/build_catalog.py` changes:
  * `--title`, `--baselines` and `--claims` options;
  * `manifest.json` schema 1.1 with per-record `flipcpd_file`/`flipcpd_sha256` and a per-cell `baseline` block;
  * new `SCORECARD.md` section 3, *Best Known / Block Baseline Comparison*;
  * generated `README.md` (format definitions, versioning, live links), `CITATION.cff` and `LICENSE`;
  * nnz and missing-twin notes for isomorphic pairs.
* `catalog/verify.py`: `--manifest` now also verifies the `flip-cpd` twin of every record.
* New data: `catalog/general_mm_ranks.json`, `catalog/structured_baselines.json`, `catalog/announced_claims.json`,
  and `catalog/LICENSE-flip-cpd.txt` (verbatim flip-cpd license at `9eeb17f4`).

## 6. Limitations

* The baseline covers recursive 2×2 block splits with exhaustive grouping of block products. It does not cover
  Kronecker products of structured schemes, 3×3 block schemes with structured blocks, or Strassen-like block
  schemes that keep structure. A smarter construction could tie with some thin-margin cells.
* The general ranks come from catalogs (Lille, Perminov) and were not re-verified here.
* The Lille digest does not record the coefficient field per entry. Perminov's Q column equals it everywhere.
* The literature search is not exhaustive (see `sota-report.md`, Limitations).
* The `fmm` binary was built locally earlier today. Its SHA-256 is recorded; it was not rebuilt for this run.

## 7. Before an external release (not done; needs the user's approval)

* Optional fixes:
  * ~~equalize the isomorphic twins~~ (done in run `20261202T1932Z-structured-iso-twins`);
  * try to push `ul8` below 170 over Q and `uu10`/`ut10` below 190 over Z.
* Check `CITATION.cff`: the author entry was copied from `hipotures/conjectures/CITATION.cff`. `repository-code`
  points to the planned `hipotures/structured-mm-catalog`. The README links `hipotures/rad` and the live catalog, as requested.
* Regenerate the snapshot from the final commit: `python3 code/build_catalog.py --export-dir work/tmp/structured-mm-catalog-v1.0.0 --version v1.0.0 --export-format both --workers 1`.
  Then repeat the three checks of section 4.
