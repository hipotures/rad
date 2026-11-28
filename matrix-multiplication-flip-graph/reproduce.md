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

## Run 20261128T0010Z-gpu-baseline-rust-core (Stage 0/1)

Prerequisites: NVIDIA driver with CUDA UMD >= 13.4 (`nvidia-smi`), `g++` (tested 15.3), `curl`,
`git`, `unzip`, Python 3, and either `cargo` on `PATH` or network access for a topic-local rustup.

```bash
code/setup_toolchain.sh                       # CUDA 13.4.3 redist (+ Rust if missing) into work/envs
source code/env.sh                            # CUDA_HOME, PATH, CARGO_TARGET_DIR=work/builds/cargo-target
code/alenex_baseline.sh                       # Medley et al. artifact + pinned baselines, GPU_ARCH=sm_89
code/alenex_baseline.sh throughput 3,4,5,6,7 "$PWD/work/raw/alenex-throughput"   # E1 (~10 min)
(cd code/fmm && cargo test --release && cargo build --release)
B=work/builds/cargo-target/release/fmm
A=work/repos/medley-alenex/ALENEX-artifacts
$B verify $A/scheme/rank245_777.scheme.txt $A/cuda/start_schemes/*/naive_*.scheme.txt   # E2
for t in 1 14; do for n in 3 4 5 6 7; do $B bench --format ${n}x${n}x${n} --threads $t --seconds 5 --seed 11; done; done  # E3
$B walk --start 3x3x3 --target 23 --threads 14 --seconds 60 --seed 1 --out work/raw/w333              # E4
for s in 1 2 3 4 5; do $B walk --start 4x4x4 --target 47 --threads 14 --seconds 300 --seed $s --out work/raw/w444-s$s; done
for s in 1 2 3 4 5; do d=work/tmp/gpu444_s$s; mkdir -p $d; cp $A/cuda/start_schemes/4x4x4/naive_444.scheme.txt $d/
  $A/cuda/gr_4x4_cap96 --scheme-dir $d --capacity 96 --k 4 --plus-denom 4 --walks 4096 --steps 100000000 --target-rank 47 --seed $s; done
```

Expected checks: all 5 `fmm` unit tests pass; every `verify` line is `OK`; every produced scheme
verifies with both `fmm verify` and `$A/scripts/verify_scheme.py`. Throughput and times vary by
hardware and seed; compare with `runs/20261128T0010Z-gpu-baseline-rust-core/results/`.
