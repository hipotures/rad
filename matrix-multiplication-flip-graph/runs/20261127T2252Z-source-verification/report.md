# Source verification run (2026-11-27)

Question: how far can the supplied survey be trusted as a starting point?

Method: pinned fetch of catalog files (`code/fetch_sources.sh`). The survey's 35-row table was
transcribed manually into `fixtures/report-rank-table.csv`, using page renders to read the formula images. It was then
cross-checked against Lille (char 0), Perminov (`Z_T`/Z/Q) and MMC (F2/Z) with `code/crosscheck_tables.py`. arXiv
metadata and abstracts were fetched for all 42 cited arXiv IDs. Two F2 records were checked exactly
mod 2 by stdlib scripts. The first pages of the two non-arXiv preprints were read. The existence and activity of the 21 cited GitHub
repositories were checked with the GitHub API.

## Results (compact files in `results/`)

* `arxiv-metadata.json`: all 42 IDs resolve, and titles match the survey's descriptions.
  `2610.00548` and `2611.00372` are cited as Hexagon Math IDs. On arXiv, those numbers are unrelated papers.
* `rank-table-crosscheck.csv`:
  * The char-0 column agrees with Lille for 35 of 35 formats.
  * The flagged formats are:
    * `3x4x6`, `3x6x6`, `4x4x6`: the survey's Z value is stale (54, 82, 73 exist).
    * `3x4x6`, `3x6x6`, `4x4x6`, `4x6x6`: the survey's F2 value is larger than an existing integer scheme.
    * `4x5x5`, `4x5x6`: the survey's F2 value is below MMC's F2 value. MMC omits F2-only records, and the survey is correct here.
* `scheme-verification.txt`: Kauers `<4,5,6>` mod-2 schemes (2 files) have rank 89 and are valid.
  Arai `<4,5,5>` has rank 73 and is valid over F2.
* `github-repos.txt`: all 21 repositories exist. Most were pushed in Oct–Nov 2026.

Interpretation and the full claim audit: [`../../reports/familiarization.md`](../../reports/familiarization.md).

Limitations: the survey table was transcribed by hand. The non-arXiv PDFs were read only on their first
page. Engine throughput tables and several 2026 claims were not checked. MMC "best" values are
the minimum over its provenance columns at the pinned commit.
