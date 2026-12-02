# Structured Matrix Multiplication Schemes Catalog

Clean, independently verified catalog of exact characteristic-0 bilinear decompositions for the **19 structured $n \times n$ matrix multiplication formats** (matching the ISSAC '26 [`khoruzhii/flip-cpd`](https://github.com/khoruzhii/flip-cpd) convention, commit `9eeb17f4`), extending known upper bounds across $n = 4..10$.

## Files

- [`SCORECARD.md`](SCORECARD.md) — auto-generated overview matrix (19 formats $\times\ n = 4..10$) and detailed per-dimension tables comparing every record against naive counts and ISSAC '26 baselines, with direct links to each verified scheme file.
- [`manifest.json`](manifest.json) — machine-readable index of every winning scheme (`best_overall`, `best_int`, `best_zt`), with exact `rank`, `ring`, `nnz`, `maxden`, `lcmden`, and `sha256`.
- [`issac26_baseline.json`](issac26_baseline.json) — primary-sourced ISSAC '26 baseline extracted from `khoruzhii/flip-cpd/data/schemes_paper` (`9eeb17f487f14103d7128cf290ae61535d8983b1`).
- [`verify.py`](verify.py) — standalone, zero-dependency Python 3 exact rational verifier (standard library only) that reconstructs every tensor from matrix definitions and checks both `fmm` and `flip-cpd` scheme formats.

## Live Index vs. Frozen Release Snapshots

While GPU/CPU searches remain active, [`runs/20261129T1003Z-structured-formats-n6/results/`](../runs/20261129T1003Z-structured-formats-n6/results/) serves as the full historical archive (including intermediate descents), and this directory stores only the auto-generated index (`SCORECARD.md` + `manifest.json`) without duplicating scheme files in Git.

Whenever publishing a frozen version (e.g., `v1.0.0`, `v1.1.0` for Zenodo Concept/Version DOI or a standalone GitHub release), export a clean ISSAC '26-style directory containing only the current winning schemes, `verify.py`, `SCORECARD.md`, `manifest.json`, and `SHA256SUMS`:

```bash
# 1. Refresh the live catalog from tracked results/
python3 code/build_catalog.py

# 2. Independently verify every winning scheme in exact Q arithmetic + SHA-256
python3 catalog/verify.py --manifest catalog/manifest.json

# 3. Export a clean frozen snapshot (optionally also rendering flip-cpd m1=/c1= files)
python3 code/build_catalog.py \
  --export-dir work/tmp/structured-mm-catalog-v1.0.0 \
  --version v1.0.0 \
  --export-format both

# 4. Independently verify the exported snapshot (both fmm and flip-cpd formats)
python3 work/tmp/structured-mm-catalog-v1.0.0/verify.py \
  --manifest work/tmp/structured-mm-catalog-v1.0.0/manifest.json
```
