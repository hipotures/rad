#!/usr/bin/env bash
# Fetch the external sources used by the 2026-11-27 source-verification run.
# GitHub files are pinned to the commits recorded in input-manifest.json; the
# arXiv API and the Hexagon/mefyi PDFs are not revision-pinned (see manifest).
# Usage: code/fetch_sources.sh <output-dir>   (run from the topic directory)
set -euo pipefail
out=${1:?output directory}
mkdir -p "$out"
raw() { gh api "repos/$1/contents/$2?ref=$3" -H 'Accept: application/vnd.github.raw' > "$out/$4"; }

raw sedoglavic/fmm_digest          fmm_sota.json                                   6d68730033c08a1dd6150d0382315eb8ff726d03 lille-fmm_sota.json
raw dronperminov/FastMatrixMultiplication docs/ranks.md                            f70078cd9d1674cbc9c27e71011d4d6dff771d40 perminov-ranks.md
raw solven-eu/matmulcatalog        docs/comparison/us-vs-fmm-vs-perminov-F2.json   0966ca56abeac4ebb4a76820e144da4862b09252 mmc-compare-F2.json
raw solven-eu/matmulcatalog        docs/comparison/us-vs-fmm-vs-perminov-Z.json    0966ca56abeac4ebb4a76820e144da4862b09252 mmc-compare-Z.json
raw mkauers/matrix-multiplication  456/k08dcabe7aa6634b.mod2.exp                   12c26b29a5458e173813911fb4f2c2865fba841e kauers-456-k08dcabe7aa6634b.mod2.exp
raw mkauers/matrix-multiplication  456/k0e35aeb54b662ba.mod2.exp                   12c26b29a5458e173813911fb4f2c2865fba841e kauers-456-k0e35aeb54b662ba.mod2.exp
raw Yamato-Arai/adap               data/455_73.m                                   fe7b20408a329815c0431115b5d1861f2b564a65 adap-455_73.m

ids=$(paste -sd, "$(dirname "$0")/../fixtures/cited-arxiv-ids.txt")
curl -sS -m 60 "https://export.arxiv.org/api/query?id_list=$ids&max_results=100" -o "$out/arxiv-api.xml"
sha256sum "$out"/* > "$out/SHA256SUMS"
