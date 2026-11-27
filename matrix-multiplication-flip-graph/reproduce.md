# Reproduction

Prerequisites: `gh` (authenticated), `curl` and Python 3 (standard library only). Run from the topic
directory. GitHub inputs are pinned by commit in `code/fetch_sources.sh`. The arXiv API
response is not pinned: later abstract versions may differ.

```bash
code/fetch_sources.sh work/raw/fetch-$(date -u +%Y%m%d)
RUN=runs/20261127T2252Z-source-verification
python3 -I code/crosscheck_tables.py work/raw/fetch-<date> fixtures/report-rank-table.csv /dev/stdout
python3 -I code/extract_arxiv.py work/raw/fetch-<date>/arxiv-api.xml work/tmp/arxiv-metadata.json
python3 -I code/verify_kauers_mod2.py 4 5 6 work/raw/fetch-<date>/kauers-456-*.mod2.exp
python3 -I code/verify_mathematica_triples_mod2.py work/raw/fetch-<date>/adap-455_73.m
```

Expected checks:

* The cross-check flags exactly `3x4x6`, `3x6x6`, `4x4x6`, `4x5x5`, `4x5x6` and `4x6x6`
  (compare with `$RUN/results/rank-table-crosscheck.csv`).
* Both Kauers schemes print `rank 89 valid_mod2 True`.
* The Arai scheme prints `format <4,5,5> rank 73 valid_mod2 True`.

Reading the PDF formulas: they are images. The pages were rendered with PyMuPDF installed
into `work/envs/pdf` (`UV_CACHE_DIR=work/.cache/uv uv venv work/envs/pdf && uv pip install -p work/envs/pdf/bin/python pymupdf`).
