# Structured Matrix Multiplication — Publication Catalog Tools

## Live catalog migration

[Machina Visualis](https://github.com/hipotures/machina-visualis/tree/main/data/live-catalog) now owns the [live rank catalog](https://hipotures.github.io/machina-visualis/bilinear/live-catalog.html), its [scorecard](https://github.com/hipotures/machina-visualis/blob/main/data/live-catalog/SCORECARD.md) and the [JSON feed](https://hipotures.github.io/machina-visualis/data/live-catalog/rank-catalog.json).
RaD preserves its own experiment files and independent snapshot tools. The ATS imports moved with the catalog.
The [last RaD feed](https://github.com/hipotures/rad/blob/3457ae09eda2b441170cf40e8d65b0b365592fab/matrix-multiplication-flip-graph/rank-catalog.json)
remains available for reproducing historical work. Older reports describe the publication
workflow in use at the time. Do not regenerate the live files here or add new files to
[`runs/ats-catalog-imports/`](../runs/ats-catalog-imports/README.md).

### Read the catalog locally

Keep an up-to-date checkout of `hipotures/machina-visualis` alongside the RaD
checkout, or set `MACHINA_VISUALIS_ROOT` to its absolute path. From the topic
directory, run this check against an existing checkout.

```bash
catalog="${MACHINA_VISUALIS_ROOT:-../../machina-visualis}/data/live-catalog"
python3 catalog/verify.py --rank-catalog "$catalog/rank-catalog.json" --workers 1
```

`cycle_ops.py`, structured recombination, block construction and the ISSAC CPU
runner use this local JSON. Witness paths resolve from its directory, including
`schemes/` and `../rank-bounds/`. Keep the complete checkout available when running
generated cycle scripts. Record the Machina Visualis commit with a new run to
identify its exact inputs.

### Publish a new structured witness

1. Preserve the verified research result in its source project. A RaD push or
   `code/cycle_ops.py promote` only records experiment results.
2. In `hipotures/machina-visualis`, add a uniquely named
   `data/live-catalog/schemes/<format>_r<rank>_<tag>_<zt|z|q>.scheme.txt` and a matching
   `<format>_r<rank>_<tag>_<zt|z|q>.json` next to it. Include `format`, `rank`, `ring`,
   `repository` and `discovered_utc` with the original provenance.
3. From that repository root run `node scripts/catalog.mjs --write`, then
   `node scripts/catalog.mjs` to check the generated files. Commit the pair
   together with `data/live-catalog/rank-catalog.json` and
   `data/live-catalog/SCORECARD.md`. Push to `main` in Machina Visualis.

## RaD snapshot and verification tools

Standalone verification and frozen-snapshot export tooling for the **19 structured $n \times n$ matrix multiplication formats** (ISSAC '26 [`khoruzhii/flip-cpd`](https://github.com/khoruzhii/flip-cpd) convention, commit `9eeb17f4`).

- **Independent pure-Python exact verifier**: [`verify.py`](verify.py) — zero third-party dependencies (standard library `fractions` only), independently constructs all 19 structured tensors plus `oct` from matrix definitions and checks both `fmm` and `flip-cpd` (`m1 = ... / c1 = ...`) scheme formats.
- **Primary-sourced ISSAC '26 baseline**: [`issac26_baseline.json`](issac26_baseline.json) — 67 bilinear entries extracted from `khoruzhii/flip-cpd/data/schemes_paper` (`9eeb17f487f14103d7128cf290ae61535d8983b1`).
- **Frozen snapshot exporter**: [`../code/build_catalog.py`](../code/build_catalog.py) — exports a clean, self-contained ISSAC '26-style release directory (`v1.0.0`, `v1.1.0`, ...) titled *Structured Matrix Multiplication Schemes Catalog (n = 4..10)* containing only the winning schemes from the selected RaD result directories (in `fmm` and/or `flip-cpd` format, both verified via `manifest.json`), `verify.py`, `SCORECARD.md` (with the best known / block baseline comparison), `manifest.json`, `README.md`, `CITATION.cff`, `LICENSE`, `baselines/` and `SHA256SUMS`, ready for Zenodo / GitHub Releases.
- **Literature-only baselines**: [`../code/compute_baselines.py`](../code/compute_baselines.py) — recursive block/peeling/general-relaxation upper bounds over Q and Z for all 19 formats, `n = 1..10`, built only from published data ([`structured_baselines.json`](structured_baselines.json); `--self-test` checks every construction exactly), plus `compare` against a snapshot manifest.
- **General MM ranks** `<a,b,c>`, `a,b,c <= 10`: [`general_mm_ranks.json`](general_mm_ranks.json) (Lille `fmm_digest` and Perminov `ranks.md`, pinned commits and SHA-256).
- **Announced claims without scheme files** (annotation only, never a baseline): [`announced_claims.json`](announced_claims.json).
- **Isomorphic twins** (`uu ≅ ut`, `ug ≅ gt`, both a swap of modes A and C): [`../code/iso_twin.sh`](../code/iso_twin.sh) derives the exact twin of a scheme file (rank, ring and nnz preserved).
- **Third-party license**: [`LICENSE-flip-cpd.txt`](LICENSE-flip-cpd.txt) (verbatim, `khoruzhii/flip-cpd` at `9eeb17f4`), reproduced in every snapshot `LICENSE`.
- **v1.0.0 audit** (SOTA review, baseline comparison, double verification): [`../runs/20261202T1858Z-structured-catalog-v1-audit/report.md`](../runs/20261202T1858Z-structured-catalog-v1-audit/report.md).

### Why these tools are Python (project decision, 2026-12-02)

All search, lifting and other heavy computation in this topic belongs in the Rust/CUDA engine `code/fmm`.
The catalog and verification tools are a deliberate exception: `verify.py`, `compute_baselines.py` and
`build_catalog.py` are Python 3 using only the standard library, and they must stay dependency-free.
Do not port them to Rust and do not add third-party packages.

- **Independence and reviewer convenience.**
  - A reader of a released snapshot runs `python3 verify.py --manifest manifest.json` with no Rust or CUDA
    toolchain. On one core it checks all 202 scheme files of v1.0.0 (101 schemes in two formats) in about 4 s.
  - It uses exact `fractions` arithmetic, so there is no fixed-width overflow.
  - It is a second verifier, implemented separately from `fmm verify-struct`.
  - The read-only RaD workflow checks changed experimental schemes without a Cargo build.
- **Readable baseline formulas.**
  - `compute_baselines.py` states each block, peeling or relaxation construction and its published inputs
    in plain code, so they can be checked without compiling anything.
  - A full run takes about 2.5 s on one core, including the exact self-tests of all 855 block decompositions.

## Usage

```bash
# Verify any single scheme file independently over Q (no Rust/CUDA build required)
python3 catalog/verify.py kk 6 runs/20261129T1003Z-structured-formats-n6/results/kk6_r82_zt.scheme.txt

# Recompute literature-only baselines (exact self-tests included)
python3 code/compute_baselines.py baselines --self-test --out catalog/structured_baselines.json

# Export a clean frozen release snapshot (e.g. for Zenodo v1.0.0); --workers 1 on the desktop
python3 code/build_catalog.py \
  --export-dir work/tmp/structured-mm-catalog-v1.0.0 \
  --version v1.0.0 \
  --export-format both --workers 1

# Compare the snapshot with the baselines (writes comparison.{md,csv,json})
python3 code/compute_baselines.py compare \
  --manifest work/tmp/structured-mm-catalog-v1.0.0/manifest.json --out-dir <run>/results

# Independently verify every winning scheme + SHA-256 in the exported snapshot
python3 work/tmp/structured-mm-catalog-v1.0.0/verify.py \
  --manifest work/tmp/structured-mm-catalog-v1.0.0/manifest.json
```
