# Reproduction Instructions — Uneven Block Recombination Study

Run directory: `runs/20261214T1359Z-uneven-block-recombination/`
Working directory for all commands: `<repo-root>/matrix-multiplication-flip-graph/`

## Prerequisites

- **OS / Python:** Linux with Python 3.10+ (standard library only — zero third-party Python packages required).
- **Rust / CUDA binary (for Track C & `fmm verify-struct`):** `work/builds/cargo-v24/release/fmm`, built via:
  ```bash
  source code/env.sh && (cd code/fmm && env CARGO_TARGET_DIR="$PWD/../../work/builds/cargo-v24" \
    FMM_NVCC_DEFS="-DFMM_ZT_FAST -DFMM_F2_EXACT -DFMM_LEAN_RNG" cargo build --release)
  ```
- **GPU (for Track C only):** NVIDIA CUDA GPU (tested on GeForce RTX 4090, 24 GiB VRAM; ~480 MiB VRAM used). Tracks A and B and all exact verification run 100% on CPU.

## 1. External Artifacts (Pinned Revisions — Stored in Ignored `work/downloads/uneven_recomb/`)

Fetch the exact pinned external artifacts used in Track A and Track B (general outer/inner schemes):

```bash
mkdir -p work/downloads/uneven_recomb/{orly,perminov/outer,perminov/inner}

# Aviv Orly r01 <10,19,23>:2654 (commit 8fdaf94097014a4a09d933d3b27cc5d7c6c72627)
gh api repos/aviv-stack/matmul-explicit-schemes/contents/r01/orly_2026-10x19x23_m2654.json?ref=8fdaf94097014a4a09d933d3b27cc5d7c6c72627 \
  -H "Accept: application/vnd.github.raw" > work/downloads/uneven_recomb/orly/orly_2026-10x19x23_m2654.json

# Perminov rank table + outer/inner schemes (commit 63ae913dd7e21958346fea2f233c4778991b3981)
PERMINOV_REF=63ae913dd7e21958346fea2f233c4778991b3981
gh api "repos/dronperminov/FastMatrixMultiplication/contents/docs/ranks.md?ref=${PERMINOV_REF}" \
  -H "Accept: application/vnd.github.raw" > work/downloads/uneven_recomb/perminov/ranks.md

for pair in \
  "outer/2x2x2_m7.json:schemes/known/strassen/2x2x2_m7_ZT.json" \
  "outer/2x2x3_m11_ZT.json:results/ZT/2x2x3_m11_ZT.json" \
  "outer/2x3x3_m15_ZT.json:results/ZT/2x3x3_m15_ZT.json" \
  "outer/2x3x4_m20_serbase1.json:results/serendipitous_base/2x3x4_m20_a6efbc09e78186c43e0c21fd0fc3238b_ZT.json" \
  "outer/2x3x4_m20_serbase2.json:results/serendipitous_base/2x3x4_m20_f8bb64362709d49d1305025796e29c19_ZT.json" \
  "outer/2x4x4_m26.json:results/ZT/2x4x4_m26_ZT.json" \
  "outer/3x3x3_m23.json:schemes/known/laderman/3x3x3_m23_ZT.json" \
  "outer/3x3x4_m29_Z.json:schemes/known/alpha_tensor/3x3x4_m29_Z.json" \
  "outer/3x4x4_m38_Z.json:schemes/known/alpha_tensor/3x4x4_m38_Z.json" \
  "inner/5x5x6_m110_ZT.json:results/ZT/5x5x6_m110_ZT.json" \
  "inner/5x5x7_m127_ZT.json:results/ZT/5x5x7_m127_ZT.json" \
  "inner/5x6x6_m130_ZT.json:results/ZT/5x6x6_m130_ZT.json" \
  "inner/5x6x7_m150_ZT.json:results/ZT/5x6x7_m150_ZT.json"; do
  dst="${pair%%:*}"; src="${pair#*:}"
  gh api "repos/dronperminov/FastMatrixMultiplication/contents/${src}?ref=${PERMINOV_REF}" \
    -H "Accept: application/vnd.github.raw" > "work/downloads/uneven_recomb/perminov/${dst}"
done
```

## 2. Track A — General Matrix Multiplication Controls (~60 s CPU)

Verifies Orly `r01` `<10,19,23>:2654` over `Z/Q`, `F2`, `F3`, independently reconstructs `<10,19,23>:2654` from scratch using Perminov `<2,3,4>:20` and four inner `ZT` schemes, reproduces all 8 Orly `r01` bounds, and runs the 11 small-format controls (`5 <= n <= 10`):

```bash
python3 code/uneven_recomb.py track-a
```

Expected check: `results/track_a_controls.json` reports `mismatches=0` over `Q`, `F2`, and `F3` for both the published Orly artifact and the independent reconstruction, and reproduces all 8 Orly `r01` integers (`3100, 3300, 2654, 3075, 3400, 2885, 2918, 3530`).

## 3. Track B — Exhaustive Structured Recombination Sweep (`n = 6..12`, ~10 s CPU)

Evaluates Engines B1 (uneven reverse-blocking), B2 (general outer + Top-Left Transpose Equivariance), and B3 (2-way & 3-way uneven block splits) across all 19 ISSAC '26 families using `rank-catalog.json`:

```bash
python3 code/structured_recomb.py track-b
```

Expected output: `results/track_b_structured.json`.

## 4. Materialize & Independently Double-Verify Explicit Schemes (~30 s CPU)

Materializes the 5 durable uncharted `n=9,10` integer schemes into `runs/20261214T1359Z-uneven-block-recombination/results/schemes/` AND all Track C starting seeds into `work/raw/uneven_recomb_track_c/starts/`, verifying every scheme with BOTH `fmm verify-struct` and `catalog/verify.py`:

```bash
python3 code/materialize_recomb_seeds.py
```

Direct standalone verification of the 5 published `n=9,10` schemes:

```bash
for spec in \
  "ul 9 ul9_r239_recomb_zt.scheme.txt" \
  "ul 10 ul10_r308_recomb_zt.scheme.txt" \
  "ug 9 ug9_r339_recomb_zt.scheme.txt" \
  "ug 10 ug10_r424_recomb_zt.scheme.txt" \
  "gt 10 gt10_r424_recomb_zt.scheme.txt"; do
  set -- $spec
  work/builds/cargo-v24/release/fmm verify-struct "$1" "$2" \
    "runs/20261214T1359Z-uneven-block-recombination/results/schemes/$3"
  python3 catalog/verify.py --type "$1" --n "$2" \
    "runs/20261214T1359Z-uneven-block-recombination/results/schemes/$3"
done
```

Expected check: every file prints `mismatches=0` from `fmm verify-struct` and `OK` (`maxden=1`) from `catalog/verify.py`.

## 5. Track C — Controlled RTX 4090 GPU Flip-Graph Benchmarks

### 5a. Main 78-run controlled benchmark (26 conditions × 3 seeds × 15 s, ~21 min GPU)
```bash
python3 code/run_track_c_bench.py 15
```
Outputs: `results/track_c_runs.jsonl` and `results/track_c_summary.json`.

### 5b. Deep 90 s follow-up benchmark (6 conditions × 1 seed × 90 s, ~9.5 min GPU)
```bash
python3 code/run_track_c_bench.py --deep 90
```
Output: `results/track_c_deep.json`.
