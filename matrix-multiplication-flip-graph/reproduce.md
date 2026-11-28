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

## Runs 20261128T0040Z .. 20261128T0245Z (own F2 GPU engine)

Each run's `protocol.json` names the kernel commit and the exact options. To rebuild a historical
kernel, check out that commit and build into a separate target directory, e.g.
`CARGO_TARGET_DIR=work/builds/cargo-<name> cargo build --release` inside `code/fmm`.

```bash
source code/env.sh
B=$CARGO_TARGET_DIR/release/fmm
# time to <4,4,4>:47, best policy (combo-f1 / stageB-f1), seeds 1-5, 120 s cap
FMM_BIN=$B FMM_CONFIGS='combo-f1|--probes 4 --plus-denom 4 --plateau 1000 --slack 4 --flags 1' \
  code/sweep_policy.sh 4x4x4 47 120 "1 2 3 4 5" work/tmp/sweep-444.jsonl
# <5,5,5> best rank in 300 s, with and without the elite pool
for s in 1 2; do
  $B gpu --start 5x5x5 --walks 4096 --seconds 300 --seed $s --probes 4 --plus-denom 4 --plateau 1000 --slack 4 --flags 1
  $B gpu --start 5x5x5 --walks 4096 --seconds 300 --seed $s --probes 4 --plus-denom 4 --plateau 1000 --slack 4 --flags 1 \
    --pool-delta 2 --pool-every 5
done
```

Every improvement is verified on the host before it is written; the JSON summary is printed on stdout.
Compare with each run's `results/`.

## Run 20261128T0400Z-gpu-zt-kernel (Stage 2: search over {-1,0,1})

```bash
source code/env.sh
code/zt_baselines.sh build                    # ternary_flip_graph @1ab814b3, FlipGraphGPU-int @ca8ac1c0 (+patch)
B=$CARGO_TARGET_DIR/release/fmm               # kernel commit ad342fc7e or later
(cd code/fmm && cargo test --release)         # includes gpu_zt_schemes_are_valid (Strassen 7 over Z)
$B gpu --ring zt --start 3x3x3 --target 23 --seconds 120 --seed 1 --probes 4 --plus-denom 4 --plateau 1000 --slack 4
# policy sweeps (each line of OUT is one JSON summary)
FMM_BIN=$B FMM_CONFIGS='zt-d0-p50k|--ring zt --probes 4 --plus-denom 0 --plateau 50000 --slack 4
zt-d0-p50k-pool|--ring zt --probes 4 --plus-denom 0 --plateau 50000 --slack 4 --pool-delta 2 --pool-every 5' \
  code/sweep_policy.sh 3x4x5 47 120 "1 2" work/tmp/zt-345.jsonl
FMM_BIN=$B FMM_CONFIGS='zt-d0-p50k|--ring zt --probes 4 --plus-denom 0 --plateau 50000 --slack 4' \
  code/sweep_policy.sh 4x4x4 49 120 "1 2 3" work/tmp/zt-444.jsonl
# Perminov baselines on the same machine (8 CPU threads / the GPU)
code/zt_baselines.sh tfg 3 4 5 47 120 8 1 "$PWD/work/raw/tfg-345"
code/zt_baselines.sh tfg 4 4 4 49 300 8 1 "$PWD/work/raw/tfg-444-s1"
code/zt_baselines.sh fggpu 3 4 5 120 1 "$PWD/work/raw/fggpu-int-345"
```

Expected checks: every improvement line ends with `(verified)` (exact integer Brent check);
`fmm verify` reports `over Z (ternary)` for the written schemes. The full config list of each
sweep is in the run's `protocol.json`; compare with its `results/`.

## Run 20261128T0330Z-lift-gap (F2 → Z lifting)

```bash
source code/env.sh; B=$CARGO_TARGET_DIR/release/fmm
D=work/inputs/perminov-fmm-f70078cd; REV=f70078cd9d1674cbc9c27e71011d4d6dff771d40
gh api "repos/dronperminov/FastMatrixMultiplication/git/trees/$REV?recursive=1" --jq '.tree[].path' |
  grep -E '^schemes/(results|known)/.*(4x4x5|4x5x5|4x5x6)_m[0-9]+.*\.json$' | while read -r p; do
  mkdir -p "$D/$(dirname "$p")"; curl -sfL "https://raw.githubusercontent.com/dronperminov/FastMatrixMultiplication/$REV/$p" -o "$D/$p"; done
mkdir -p work/derived/known-zt work/derived/known-zt-f2 work/derived/f2-records
for f in $(find $D -name '*.json' | grep -v addition_reduced_ZT/); do b=$(basename $f .json)
  python3 -I code/import_perminov.py $f work/derived/known-zt/$b.scheme.txt      # skips non-ternary files
  python3 -I code/import_perminov.py --f2 $f work/derived/known-zt-f2/$b.scheme.txt; done
code/fetch_sources.sh work/raw/fetch-20261128   # Kauers 456 and Arai 455_73 F2 records (also other sources)
for k in k08dcabe7aa6634b k0e35aeb54b662ba; do python3 -I code/import_f2.py kauers 4 5 6 \
  work/raw/fetch-20261128/kauers-456-$k.mod2.exp work/derived/f2-records/kauers-456-$k.scheme.txt; done
python3 -I code/import_f2.py triples work/raw/fetch-20261128/adap-455_73.m work/derived/f2-records/adap-455_73.scheme.txt
$B verify work/derived/known-zt/*.scheme.txt
$B lift --budget 4000000 work/derived/known-zt-f2/*.scheme.txt work/derived/f2-records/*.scheme.txt
```

Expected: every known ZT file verifies over Z; all F2 images lift (`"lifted":true`); the three F2
records report `"general_mod4":false`.
