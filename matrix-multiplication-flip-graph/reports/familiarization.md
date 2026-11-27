# Familiarization: exact small matrix multiplication ranks via flip graphs

Date: 2026-11-27. Input: the supplied survey
[`docs/Matrix Multiplication Flip-Graph SOTA.md`](../docs/Matrix%20Multiplication%20Flip-Graph%20SOTA.md)
("Late-2026 Engineering Reconnaissance", 43 pages; formulas are embedded images).
Verification evidence: [run 20261127T2252Z-source-verification](../runs/20261127T2252Z-source-verification/report.md).

## 1. The problem in brief

* **Object.** The matrix multiplication tensor `<m,n,p>` (an `m x n` times `n x p`
  product). A *scheme* (bilinear algorithm) of rank `r` writes it as a sum of `r`
  rank-one terms `u_t (x) v_t (x) w_t`. Validity is the system of Brent equations
  (`(mnp)^2` cubic equations). Rank `r` = number of scalar multiplications; applied
  recursively to square `n x n x n` blocks, it gives exponent `3 log r / log(n^3)`
  (Strassen `<2,2,2>:7` gives 2.807).
* **Coefficient domain matters.** Records are tracked separately over
  F2 (characteristic 2), F3, `Z_T = {-1,0,1}`, Z, `Z[1/2]`, Q and algebraic extensions or C.
  Any integer scheme reduces mod 2, so `R_F2 <= R_Z`. A scheme is useful for recursive
  block multiplication over arbitrary rings only if it is non-commutative and has
  coefficients in Z (ideally `Z_T`, which keeps the addition count low).
* **Flip graph (Kauers–Moosbauer, arXiv:2212.01175).** The vertices are schemes. A *flip* takes two
  terms sharing a factor, `a(x)b(x)c + a(x)b'(x)c'`, to `a(x)(b+b')(x)c + a(x)b'(x)(c'-c)`, which keeps the rank.
  A *reduction* removes a term when factors become dependent. A *plus* move (rank+1)
  escapes plateaus. The search is a massive random walk over F2 bitsets, followed by
  **Hensel lifting** (mod 2^k, then rational reconstruction) to Z or Q. Liftability is the usual
  bottleneck: many F2 records never lift (for example, more than 100,000 rank-47 `<4,4,4>` schemes all fail).
* **Later variants.** These include adaptive flips with sub-block constraints (Arai et al. 2023), symmetric
  (orbit) flip graphs (Moosbauer–Poole 2025, which gave `<5,5,5>:93` and `<6,6,6>:153`), the meta flip
  graph with format-changing moves (Kauers–Wood 2025), ternary meta flip graphs working
  directly in `Z_T` (Perminov 2025–26), serendipitous products, and GPU search
  (FlipGraphGPU; Medley et al. 2026, more than 1e9 steps/s on an H200).
* **Lower bounds.** The substitution method, flattenings and SAT/exhaustive search, increasingly
  checked in Lean 4. In 2026, `R_F2(<3,3,3>) = 23` (Tomar), `R_Z(<3,3,3>) >= 22`
  (Rudich–Rousseau) and `R(<3,2,5>) = 25` over any field (Tsyganov et al.) were proved.
* **Secondary objectives.** For a fixed optimal rank, the targets are the number of additions (`<3,3,3>:23`
  standard basis is now 55; with an alternative basis, 51–52), sparsity, ternarity and low-precision (fp8) error.

## 2. What the survey argues

1. Small general square formats are saturated. The survey's `2 <= m <= n <= p <= 6` table is
   the main reference (35 formats, with best F2, `Z_T`, Z and Q/C values plus lower bounds).
2. Engineering: F2 schemes are 1 `uint64` per factor up to 8x8. A whole decomposition fits in
   L1 (<= 16 KB). A GPU warp-matching kernel (`__match_any_sync`) reaches about 1 Gstep/s. The survey
   recommends a hybrid: the GPU runs F2 walks, and the CPU runs `Z_T`/F3 bitplane search plus the lifting pipeline
   (mod-4 filter -> Hensel -> CP-SAT/SAT sign lifting -> trace-invariant checks).
3. Its top-5 targets:
   * (1) the `<4,5,5>` gap, F2 73 vs Z 76;
   * (2) an explicit exact rank-25 octonion multiplication;
   * (3) 6x6 structured products (SYRK, TRMM, symmetric);
   * (4) open intervals in small polynomial multiplication over F2/F3;
   * (5) the single-step gaps `<4,5,6>` (89 vs 90) and `<4,4,5>` (60 vs 61), plus a non-Heule
     `<3,3,3>:23` scheme with fewer than 55 standard-basis additions.

## 3. How far the survey can be trusted (checked 2026-11-27)

The survey is an AI-generated research summary. Its citations mix arXiv papers with
ResearchGate, Scribd, Studocu and Medium copies, and one citation is a literal `unknown_url` (ref. 11).
That reference carries the hardware and L1-layout claims. Checked against primary sources:

| Claim group | Status | Evidence |
|---|---|---|
| 42 cited arXiv IDs exist with the stated titles/authors | **Confirmed** (2 IDs are Hexagon Math, not arXiv) | `arxiv-metadata.json` |
| Char-0 (`Q/C`) column for all 35 formats | **Confirmed** 35/35 vs Lille `fmm_sota.json` @6d68730 | `rank-table-crosscheck.csv` |
| `<4,5,5>` rank 73 over F2 (Arai et al.) | **Confirmed by independent check** of `adap/data/455_73.m` | `scheme-verification.txt` |
| `<4,5,6>` rank 89 over F2 (Kauers–Wood) | **Confirmed by independent check** (2 schemes from `mkauers/matrix-multiplication`) | `scheme-verification.txt` |
| `R_F2(<3,3,3>)=23`, Lean-kernel-checked | Confirmed by abstract (arXiv:2610.11823v3) | abstract |
| `R_Z(<3,3,3>) >= 22` (Lean) | Confirmed by abstract (arXiv:2610.01639) | abstract |
| `R(<3,2,5>)=25`, `R(<3,2,m>) > 24m/5` | Confirmed by abstract (arXiv:2609.22054) | abstract |
| `R_F2(<4,4,4>) >= 35`, `R_F2(<3,3,4>) >= 27`, `R_F2(<3,4,4>) >= 31` | Confirmed (Hexagon Math 2611.00372v1, first page) | PDF |
| Five rank-47 F2 classes locally optimal to depth 18 | Confirmed (mefyi.com PDF, first page) | PDF |
| GPU >1e9 steps/s up to 7x7 on H200; F2 connectivity with flip+plus edges only; `<7,7,7>`:245 over F2 | Confirmed by abstract (arXiv:2609.17533); the abstract says "roughly 380x", not 385x | abstract |
| Octonion `18 <= R_R <= 25`; the 25 is a numerically certified (Krawczyk) existence result | Confirmed by abstract (arXiv:2608.16649) | abstract |
| 62,029 rank-23 `<3,3,3>` schemes with distinct rank patterns | Confirmed by abstract (arXiv:2611.31155) | abstract |
| 55 standard-basis additions; no Heule–Kauers–Seidl class other than the record class reaches 55 | Confirmed by abstracts (2607.28676, 2610.27451) | abstracts |
| 51 alternative-basis additions "by Sidebottom" | **Misattributed priority**: Sidebottom's abstract credits Stapleton & Perminov (arXiv:2609.32388) with the first 51 | abstract |
| Z column `<3,4,6>`=56, `<3,6,6>`=84, `<4,4,6>`=74 | **Stale**: Perminov `docs/ranks.md` @f70078c and MMC give Z (=`Z_T`) 54, 82, 73 | crosscheck CSV |
| Hence the "gaps" `<3,4,6>` 54 vs 56 and `<4,4,6>` 73 vs 74 | **Closed**. `<3,6,6>` narrows to 80 (`Z[1/2]`) vs 82 | crosscheck CSV |
| F2 entries `<3,4,6>`=56, `<3,6,6>`=84, `<4,4,6>`=74, `<4,6,6>`=106 | **Inconsistent** with the survey's own rule `R_F2 <= R_Z` (bounds are 54, 82, 73, 105) | crosscheck CSV |
| `<4,4,8>`: 95 "unverified ring" | Perminov lists it as a **Q** scheme (`Z_T`/Z = 96) | crosscheck CSV |
| Engine table: `Yamato-Arai/adap` is C++; FlipGraphGPU sits inside `ternary_flip_graph` | **Wrong**: `adap` is Mathematica only; FlipGraphGPU is the separate repo `dronperminov/FlipGraphGPU` | GitHub API |
| Consumer-GPU projection: 1.16 G (RTX 4090) / 1.48 G (RTX 5090) steps/s | **Arithmetic does not follow from the stated method**: 8.41 M/SM x 128 x 0.85 = 0.92 G; x 170 x 0.85 = 1.22 G. This is a projection, not a measurement | recomputed |
| Per-engine steps/s tables, "Yang (2026)" corollary lower bounds, Cloudroom 636 rank-48 seeds, SPAA 2026 numbers | **Not verified** in this pass | — |

Conclusion on reliability: the survey's headline research facts and its char-0 table
hold up. The per-ring (F2/Z) columns lag the catalogs and contain internal
inconsistencies. Its engineering numbers and projections are weakly sourced. Use catalogs
(Lille `fmm_sota.json`, Perminov `docs/ranks.md`, MMC per-field JSON, Kauers' repository) as
the authority for current records, not the survey table.

## 4. Corrected picture of the field-separation gaps up to 6x6 (as of 2026-11-27)

| Format | F2 | `Z_T` / Z | Q or `Z[1/2]` | Gap type |
|---|---|---|---|---|
| `<4,5,5>` | **73** (Arai, verified) | 76 | 76 | F2 vs char 0, 3 multiplications |
| `<4,4,4>` | **47** | 49 | 48 (`Z[1/2]`) | F2 vs Z (2); dyadic vs Z (1) |
| `<4,5,6>` | **89** (Kauers–Wood, verified) | 90 | 90 | F2 vs char 0, 1 multiplication |
| `<4,4,5>` | **60** | 61 | 61 | F2 vs char 0, 1 multiplication |
| `<3,6,6>` | <= 82 | 82 | **80** (`Z[1/2]`) | dyadic vs integer, 2 multiplications |
| `<3,3,6>` | 42 | 42 | **40** (`Z[1/2]`, F3) | dyadic vs integer, 2 multiplications |
| `<2,4,5>` | 33 | 33 | **32** (`Z[1/2]`) | dyadic vs integer, 1 multiplication |
| `<3,4,6>`, `<4,4,6>` | — | 54, 73 | 54, 73 | **closed** (the survey is stale) |

## 5. Local resources (checked 2026-11-27)

* AMD Ryzen 9 7950X3D, 16 cores (1 thread per core reported), AVX2 and AVX-512F, 121 GiB RAM.
* `nvcc` (CUDA toolkit) is installed, but `nvidia-smi` could not reach the NVIDIA driver at check
  time. The GPU path is unavailable until that is fixed.
* g++, cargo (Rust) and Lean 4 (elan/lake) are installed.

## 6. Candidate directions (assessment, not yet decided)

Ranked by expected information per unit of effort on this machine:

1. **Baseline first.** Build `dronperminov/ternary_flip_graph` and `khoruzhii/flip-cpd`
   locally and measure steps/s on 16 cores. Time the rediscovery of a known record
   (for example `<4,4,4>:47` over F2 or `<4,5,5>:73` over F2). This replaces the survey's projections
   with measurements and is a prerequisite for every target below.
2. **Structured 6x6 products** (Khoruzhii–Gelß–Pokutta covered n <= 5): high probability of
   producing new records, because nothing is published at n = 6, and small mode dimensions. The value
   is mainly practical (SYRK/TRMM constants).
3. **Single-step lifting gaps** `<4,4,5>` 60->61 and `<4,5,6>` 89->90: the decisive metric is a
   rank-60 or rank-89 Z scheme. These have been attacked by several groups, so the probability of success is low, but the
   payoff is a clean record.
4. **`<4,5,5>` (73 F2 vs 76 Z)**: the survey's top pick. Even 75 over Z or Q would be a record.
   It is the largest gap but also the most contested.
5. **Explicit exact octonion rank-25 decomposition**: a tiny tensor (8x8x8 algebra tensor).
   Turning a Krawczyk-certified numerical solution into an exact algebraic one is a
   well-posed computer-algebra task.
6. Polynomial-multiplication rank intervals (Wang's tables) and `<3,3,3>` addition counts
   are smaller side tracks.
