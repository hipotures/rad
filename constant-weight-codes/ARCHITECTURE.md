# GPU + Rust Exact-Repair Architecture for Constant-Weight Binary Codes $A(n, d, w)$

**Date:** 2026-12-08  
**Status:** Phase-1 Prototype Architecture (Amended & Approved)  
**Location:** `~/DEV/rad/constant-weight-codes/`  
**Language Policy:** Pure **Rust** (`edition = "2024"`, `rustc 1.100.1`, sources in `rs/` because root `.gitignore` ignores `**/src/`) for all host orchestration, exact solvers, online ML, and telemetry; minimal **CUDA C++ (`.cu`)** device kernels compiled via `build.rs` (matching `code/fmm`); **Python 3 stdlib** strictly for small standalone verification and data-acquisition scripts. Zero C/C++ CPU solver dependencies. Candidate records are saved locally for manual verification and never auto-pushed.

---

## 1. Environment, Hardware & Repository Audit

### 1.1 Verified Local Hardware & Safety Snapshot
Checked via `lscpu`, `free -h`, `nvidia-smi`, and `ps` on 2026-12-08:

| Resource | Measured Specification | Notes for Engine Sizing |
|---|---|---|
| **CPU** | AMD Ryzen 9 7950X3D (16 cores, 1 thread/core in KVM) | **128 MiB L3 total** (96 MiB 3D V-Cache on CCD0 + 32 MiB on CCD1; KVM `lscpu` over-reports 256 MiB via per-vCPU L3 summing), `avx512f`, **`avx512_vpopcntdq`**, `bmi2`, `popcnt`. Pinning hot BBMC workers to CCD0 maximizes V-Cache hit rate. |
| **RAM** | 62 GiB total (`61 GiB` available, no swap) | Ample headroom for multi-island pools and candidate-graph arenas. |
| **GPU** | NVIDIA GeForce RTX 4090 (`sm_89`, 128 SMs, 24,564 MiB VRAM) | Driver `615.71.09` / CUDA UMD `13.4`, 480 W cap, **0% util / idle at audit time**. |
| **Toolchains** | `rustc 1.100.1`, `g++ 15.3.0`, `cmake`, `ninja`, `Python 3.14.8` | User-space CUDA `13.4.3` (`nvcc V13.4.92`) is already installed in `~/DEV/rad/matrix-multiplication-flip-graph/work/envs/cuda-13.4.3` (reproducible via `setup_toolchain.sh`, zero `sudo`). |
| **Active Jobs** | None (only interactive CLI/monitoring daemons) | All existing repos in `~/DEV` were treated strictly read-only. |

### 1.2 Audited Computational Math & Search Repositories
From `gh repo list --limit 100` (filtering out games, UI/media apps, infra, and unrelated utilities), the relevant repositories inspected (locally in `~/DEV`, or newly cloned read-only into `~/DEV` for source audit) are:

1. **`hipotures/rad` -> `matrix-multiplication-flip-graph/`** *(local: `~/DEV/rad/matrix-multiplication-flip-graph`)*
   - **Core stack:** Rust (`code/fmm/rs/`) + CUDA (`code/fmm/cuda/walk.cu`) compiled into `libfmmgpu.a` by `code/fmm/build.rs` (`-O3 --std=c++17 -arch=sm_89 -Xptxas -warn-spills`, statically linked against `cudart_static`).
   - **Measured RTX 4090 throughput:** `1.41e9` $\mathbb{F}_2$ flips/s (`4x4x4`, `4096` walks) and `0.86–0.89e9` ternary $\mathbb{Z}_T$ / $\mathbb{F}_3$ flips/s.
   - **Proven GPU engineering patterns:**
     - **Warp-per-walk state layout:** `RegStore` (unrolled register arrays avoiding local-memory spills) and bank-conflict-free `SmemStore` (`warp_base[(s*3+c)*32 + lane]`, maximizing dynamic shared-memory carveout via `cudaSharedmemCarveoutMaxShared`).
     - **Lean in-kernel RNG:** `xorshift64*` for warp-uniform decisions + finalizing-multiply `xorshift32` (`x * 0x9E3779B1u`) per lane, seeded via host `splitmix64`.
     - **Persistent device state & non-spinning host sync:** `cudaDeviceScheduleBlockingSync` + `cudaEventBlockingSync` so the Rust host sleeps cleanly between launches instead of burning CPU cores.
     - **Island elite-pool migration (`copy_walks_kernel`):** Periodically replaces lagging walks within `islands` partitions from local elites while preserving cross-island diversity, plus `kAnchorDrift` and `kBurstPlus` plateau escapes.
     - **Decoupled GPU->CPU async pipeline (`Harvester`):** GPU launches run uninterrupted while a bounded, anti-starvation priority queue feeds background Rust CPU worker threads for exact verification / algebraic lifting.
     - **Independent zero-trust verifier (`catalog/verify.py`):** Pure Python 3 stdlib, zero shared solver code, verifies exact mathematical invariants directly from problem definitions.

2. **`hipotures/tensor-rank-lower-bounds`** *(cloned read-only to `~/DEV/tensor-rank-lower-bounds`)*
   - **Core stack:** Pure Rust (`crates/frontier-orch/`, zero Python runtime, zero ML libraries — only `clap`, `crossbeam-channel`, `libc`, `rand`, `serde`, `sha2`) orchestrating unmodified upstream C/C++ SAT binaries (`kissat 4.0.4`, `cadical 3.1.0`, `drat-trim`, `lrat-check`, `march_cu`, built user-space via `tools/install_sat_tools.sh`).
   - **Measured speedup & actual mechanism:** Closed `kg3_f2_r12` from scratch in **`80.94` CPU-h / `2,060` leaves / `8.66B` conflicts** (`exp-kg3-full-8c-active`) vs. **`270.94` CPU-h / `22,352` leaves / `26.35B` conflicts** in Runs 016–018 (`3.35x` less total CPU vs. the partially-Kissat-upgraded Python baseline; `~4.5–5.5x` vs. classical CaDiCaL + fixed depth-4 `march_cu`, before even enabling the newest native 2-ply factor lookahead cuber).
   - **Critical audit finding — HOW the ~5x speedup is actually achieved:**
     - It does **not** run a neural network inside a SAT solver's CDCL inner loop.
     - Instead, the speedup compounds four orthogonal, ultra-low-overhead layers:
       1. **Native Rust CSR BCP-0 probe (`cnf.rs`):** L1/L2-resident (`~45 KB`) unit propagation taking **`28–41 µs`/leaf**, extracting 8 propagation features + 20 strictly causal tree/sibling features + 17 algebraic features (45 features total, zero completion-time leakage).
       2. **Pure-Rust pre-binned histogram Depth-3 GBDT (`ml.rs`, `FastGbdt`) + Ridge + L2 Logistic:** Fits 3 GBDTs (log-cost regression, tail-timeout classifier, recube classifier) + per-arm Ridge deltas in **`44–82 ms`** on 1 core every 100–250 leaves, with **`~1 µs` inference**.
       3. **Tier-1 Thompson Sampling contextual bandit (`controller.rs`):** Uses a `2–4%` CPU `Explore` worker for paired A/B evaluations (`log(C_anchor / C_arm)`), statistical guardrail demotion/revival, and anchor protection (cutting `kg3` verified CPU by `-20.0%` / `-17.0%` net over identical Rust `controller=off`).
       4. **Adaptive Cube-and-Conquer depth (`depth=2` vs `depth=4`) + native CSR primary-factor lookahead cuber (`factor_lookahead` / `2ply`):** Saves `1.7x–2.7x` CPU on hard splits by preventing exponential leaf blow-up (`2,060` vs `22,352` leaves).
     - **Zero-trust verification:** Kernel `wait4` `rusage` CPU accounting, `--modelalllits=true` + completeness guard against CaDiCaL witness truncation, mandatory `lrat-check` + SHA-256 receipts, and independent Python replay (`verify_target_closure.py`).

3. **Supporting Audited Repositories**
   - **`hipotures/heg-gpu-lab`** *(shallow-cloned read-only to `~/DEV/heg-gpu-lab`)*: Strong benchmark hygiene (parity-first validation, `compute-sanitizer --tool memcheck`, explicit NO-GO gate when host-batched GPU overhead exceeds speedup).
   - **`hipotures/ratpoints-gpu`** *(inspected via `gh api`)*: Clean GPU modular sieve + exact CPU verification architecture (`879.5 Gsite/s` on RTX 2000 Ada, multi-GPU partitioning pattern).
   - **`hipotures/machina-mundi`** *(local `~/DEV/conjectures`)* & **`hipotures/machina-visualis`**: Release/artifact verification and reproducibility standards.
   - **`hipotures/heg`**: Graph conjecture search & mutation policy infrastructure (not directly needed for bitwise CWC).

### 1.3 Component Reuse Matrix for $A(n, d, w)$

| Audited Component | Source | Fit for $A(n, d, w)$ | Action |
|---|---|---|---|
| Rust + `build.rs` -> `nvcc` (`sm_89`) static CUDA bridge | `fmm/build.rs`, `fmm/rs/gpu.rs` | **Direct Reuse** | Copy build pattern & blocking-sync FFI shell. |
| User-space CUDA 13.4.3 installer | `fmm/code/setup_toolchain.sh` | **Direct Reuse** | Point `CUDA_HOME` at existing `cuda-13.4.3` or reuse script. |
| Warp-per-island shared-memory walk + `splitmix`/`xorshift` + `copy_walks_kernel` | `fmm/cuda/walk.cu`, `fmm/rs/main.rs` | **Adapt** | Adapt for Mode B (GPU bit-swap / 1-conflict frontier islands). |
| Decoupled GPU->CPU async bounded queue (`Harvester`) | `fmm/rs/main.rs` | **Direct Reuse** | Stream GPU candidate graphs $G_{\text{cand}}$ to 12–14 Rust MaxClique workers. |
| Pure-Rust `FastGbdt`, `RidgeRegressor`, `LogisticL2Classifier` | `frontier-orch/src/ml.rs` | **Direct Reuse** | Reuse verbatim for online Destroy-Cluster scoring (zero deps, `<25 ms` refit). |
| Thompson Sampling bandit + paired Explore + guardrails | `frontier-orch/src/controller.rs` | **Adapt** | Online scheduling over destroy policies ($k$, cluster geometry, island temp). |
| `kissat`/`cadical` + `drat-trim` + `lrat-check` + `march_cu` | `frontier-orch/src/solver.rs`, `cnf.rs` | **Bad Fit for Inner Loop; Good Fit for Orbit/Symmetry Track Only** | Do **not** use for per-hole $G_{\text{cand}}$ MaxClique (10–1000× slower than native Rust bitset BBMC). Reserve optionally for symmetry-compressed orbit MaxSAT/clique or UNSAT upper-bound proofs. |
| Standalone pure-Python zero-trust verifier | `catalog/verify.py` | **Direct Pattern Reuse** | Write <60-line zero-dep `scripts/verify_cwc.py`. |

---

## 2. Back-of-the-Envelope Performance Model

### 2.1 Reference Combinatorics: $A(32, 12, 15)$
- Word width: $n = 32$ (`u32`), constant weight $w = 15$, min distance $d = 12 \iff \operatorname{popcount}(x \land y) \le t_{\max} = w - d/2 = 9$.
- Total universe: $|\Omega| = \binom{32}{15} = 565,722,720$.
- Single-codeword conflict ball ($|x \cap c| \ge 10$):
  $$B(32, 15, 10) = \sum_{r=10}^{15} \binom{15}{r}\binom{17}{15-r} = 22,155,200 \implies p = \frac{B}{|\Omega|} = 0.0391627.$$
- Scalar early-exit checks before rejection against $M_{\text{rem}} \approx 626$ random codewords: $\mathbb{E}[T_1] = 1/p = \mathbf{25.53}$ checks/candidate.
- Code footprint: $646 \times 4\text{ B} = \mathbf{2.58\text{ KiB}}$ (fits trivially in RTX 4090 L1/shared memory, with 100+ KiB to spare per SM).

### 2.2 Critical GPU Microarchitectural Finding: Warp Divergence vs. 16+16 Slack Bucketing
On RTX 4090 (`sm_89`, 128 SMs, ~2.52 GHz sustained boost):
- Bitwise `AND` / `ISETP` runs at `64` ops/SM/cycle, while 32-bit `POPC` (`__popc`) runs at **`16` ops/SM/cycle** (`5.16 T popc/s` theoretical peak; realistic sustained in an unrolled shared-memory loop: **`2.6–3.6 T checks/s`**, i.e., `50–70%` of POPC peak).
- **The Warp-Divergence Trap (`4.00×` slowdown):** In a naive 1-candidate-per-thread kernel, all 32 lanes of a warp share one PC and cannot exit until the *last* surviving lane fails:
  $$\mathbb{E}\!\left[\max_{1 \le i \le 32} T_i\right] = \mathbf{102.09\text{ checks/candidate}} \quad (4.00\times \text{ wasted work over scalar } 25.53!).$$
- **Warp-Cooperative 32-Wide (1 candidate / warp):** All 32 lanes test 32 distinct codewords `code[b..b+31]` against one broadcast candidate $x$, exiting immediately via `__ballot_sync`. Zero divergence; expected batches $= 1 / (1 - (1-p)^{32}) = 1.386 \implies \mathbf{44.35}$ checks/candidate.
- **Recommended Kernel — 16+16 Split Hypergeometric `kill_score` Bucketing (`~10×` faster than naive!):**
  1. Partition every word $x = (x_{\text{hi}}, x_{\text{lo}})$ into lower 16 bits (`n_lo = 16`, weight $w_{\text{lo}}$) and upper $n - 16$ bits (weight $w_{\text{hi}} = w - w_{\text{lo}}$). This single layout works uniformly for every $16 \le n \le 32$ (`1 << (n-16)` upper tiles: `4,096` tiles for $n=28$, `65,536` tiles for $n=32$).
  2. Precompute the compact table of all $2^{16} = 65,536$ 16-bit integers grouped by popcount (`128 KiB` total — **100% resident in RTX 4090's 72 MiB L2 cache**, largest slice $\binom{16}{8} = 12,870$ `u16`s = `25.7 KiB`).
  3. Precompute a constant-memory lookup table `__constant__ uint8_t d_kill_bin[17][17][17]` (`4,913` bytes) from the **exact hypergeometric rejection probability**:
     $$p_{\text{rej}}(w_{\text{lo}}, c_{\text{lo}}, r) = \frac{\sum_{t = r+1}^{\min(w_{\text{lo}}, c_{\text{lo}})} \binom{c_{\text{lo}}}{t}\binom{16 - c_{\text{lo}}}{w_{\text{lo}} - t}}{\binom{16}{w_{\text{lo}}}}.$$
     Entries with $\min(w_{\text{lo}}, c_{\text{lo}}) \le r$ ($p_{\text{rej}} = 0$) map to sentinel `255` (dropped immediately); positive probabilities are quantized into `16` buckets ordered by **descending kill probability** (avoiding the flaw of ordering purely by slack `r_j`, which ignores `popc(c_lo)`).
  4. **Once per tile (amortized over up to 12,870 candidates!):** Threads compute `oh = __popc(x_hi & c_hi[j])`, `r_j = t_max - oh` for all $j < M_{\text{rem}}$ (`65,535 * 626 = 41M` POPCs total = **`0.008 ms`**!).
     - If any `r_j < 0`: **the entire tile is dead** — skip all $\binom{16}{w_{\text{lo}}}$ lower halves immediately.
     - Otherwise look up `bin = d_kill_bin[w_lo][cl][r_j]`; drop `bin == 255` (~27% eliminated) and counting-bucket packed `(r_j << 16) | c_lo` in shared memory by ascending `bin` (descending kill probability).
  5. **Uniform inner loop over $x_{\text{lo}}$:** Test each candidate against the kill-ordered shared-memory array (`__popc(x_lo & c_lo) > r_j`), keeping the hot loop uniform and branch-minimal (skipping a separate `r = 0` fast path in Phase 1 since `r = 0` cannot occur for $w_{\text{hi}} < t_{\max}$).
     - Exact simulation on 626 random words gives **`1.56` scalar / `5.25` warp-32 checks/candidate** (vs. `2.50` / `9.40` for slack-only bucketing, and `25.53` / `102.09` unsorted!). On tightly packed real codes (lower `oh` variance), expect `~8–14` warp-32 checks/candidate.

| GPU Kernel Design ($A(32,12,15)$, $M_{\text{rem}}=626$) | Eff. Checks / Word | Total Gchecks / Sweep | Peak Floor | Realistic RTX 4090 Latency* | Exhaustive Sweeps / Min |
|---|---:|---:|---:|---:|---:|
| Naive 1-cand/thread (`u32`, unsorted) | `102.1` | `57.8` | `11.2 ms` | **`16 – 23 ms`** | `2,600 – 3,750` |
| Warp-coop 32-wide (1 cand/warp, unsorted) | `44.4` | `25.1` | `4.9 ms` | **`7.0 – 10.0 ms`** | `6,000 – 8,600` |
| **16+16 Hypergeometric `kill_score` Bucketed (random / packed est.)** | **`5.3 – 14.0`** | **`3.0 – 7.9`** | **`0.6 – 1.5 ms`** | **`1.2 – 3.2 ms`** | **`18,750 – 50,000`** |

*\*Realistic latency includes tile setup/bucketing (~0.15 ms), L2 read of `1.13 GB` `u16` lower halves (~0.25 ms at ~4.5 TB/s L2 BW), atomic survivor compaction, and tiny host DMA (`< 10 KB`). For $33 \le n \le 64$ (`u64`), an analogous split (`hi` top 16–20 bits + `lo` remaining bits) uses `__popcll` (`8` ops/SM/cycle, ~2× slower per check).*

### 2.3 Low-Conflict Reservoir Mode $R_{\le K}(C)$ (Small & Medium Holes $k \le K$)
For a full 646-word code, the mean number of conflicts per universe word is $\lambda = 646 p = 25.30$. Under the binomial model, the fraction of words in $\binom{32}{15}$ having *at most* $K$ conflicts with $C$ is tiny (`< 0.35%` even at $K = 12$):
- $K \le 4$: `~81` words; $K \le 6$: `~2,029` words; $K \le 8$: `~27,150` words; $K \le 10$: `~226,810` words; $K \le 12$: `~1.30M` words (`0.23%` of 565.7M).
- **Implication:** For holes of size $k \le K$ on the same base code $C$, rescanning all 565.7M words per hole is redundant. A dedicated CUDA **Reservoir Build** pass (`cwc_reservoir_kernel`, reusing the same 16+16 hypergeometric `kill_score` tile structure with early exit at `conflicts > K`) extracts all words in $R_{\le K}(C)$ plus their conflicting codeword indices **once per accepted code $C$**. On the CPU, screening any $k \le K$ hole $H \subset C$ reduces to filtering reservoir entries whose conflict sets are subsets of $H$ — taking **microseconds** per hole and providing exact co-conflict graph features for the destroy policy. Full 16+16 single-hole GPU sweeps are reserved for large holes ($k > K$).

### 2.4 CPU Exact-Repair Latency (Ryzen 9 7950X3D, Pure Rust)
When removing a **clustered** $k$-word hole ($k \in [10, 26]$, e.g., a codeword plus its $k-1$ nearest neighbors at distance 12–14):
- Typical conflict-free candidate graph $G_{\text{cand}}$ has $|V| \approx 40\text{–}800$ vertices (growing sharply for $k > 25$). Compatibility edges connect pairs with $\operatorname{popcount}(u \land v) \le 9$ (graph density in the hole is typically sparse-to-moderate, ~15–45%, because all candidates are packed inside the same vacated region, with clique number $\omega(G_{\text{cand}}) \in \{k, k+1\}$).
- **Pure-Rust Bitset Branch-and-Bound MaxClique (`BBMC`/`MCS`):**
  - Adjacency matrix for $|V| = 1,024$ is `128 KiB` (`16 x u64` words/row) — fits completely in a single core's L2 cache (`1 MiB`/core on Zen 4) and across CCD0's **`96 MiB` 3D V-Cache** (`128 MiB` L3 total across both CCDs). Pinning hot BBMC workers to CCD0 (`cores 0–7`) or sizing up to 12 threads keeps working sets L3-resident.
  - Inner-loop bitset intersection (`a[i] & b[i]`) and `count_ones()` / `trailing_zeros()` compile to single-cycle `AND`/`POPCNT`/`TZCNT` (and optional `std::arch::x86_64::_mm512_popcnt_epi64` via `avx512_vpopcntdq` for 8×`u64` = 512 bits per instruction!).
  - **Estimated latency per hole (1 core):**
    - $|V| \le 250$: **`0.05 – 0.5 ms`**
    - $|V| = 250\text{–}800$: **`0.5 – 8 ms`**
    - $|V| = 800\text{–}2,000$: **`10 – 150 ms`** (capped by a strict node/time budget, e.g., `50 ms` hard cap so outlier large holes never stall the pipeline).
  - **System balance (1 RTX 4090 + 12–14 Rust worker threads):**
    - GPU produces `260 – 550` exhaustive hole graphs/second.
    - 12 Rust worker threads at `~5 ms` mean repair solve **`~2,400` holes/second** (CPU has ~4–8× headroom at moderate $k$, allowing deeper $k \in [18, 28]$ holes where $|V| \sim 500\text{–}1,500$ and CPU + GPU saturate in balance!).
- **Why external SAT (`kissat`/`cadical`) loses here:** Launching a subprocess + writing/parsing DIMACS CNF for a 500-vertex clique takes `10–30 ms` before the first CDCL conflict, and CDCL cannot perform bitset-parallel greedy coloring upper bounds (`U(P)` in Tomita's `MCS`/`BBMC`), making SAT `10–1,000×` slower on unweighted $G_{\text{cand}}$ MaxClique.

---

## 3. Recommended System Architecture

```text
┌────────────────────────────────────────────────────────────────────────────┐
│                   PURE RUST ORCHESTRATOR (`cwc-engine`)                    │
│  Island Pool (diverse M-codes) ◄──► Online ML Destroy Scorer & Bandit      │
│  (ported ml.rs FastGbdt + controller.rs Thompson Sampling, ~1 us infer)    │
└──────────────┬───────────────────────────────────────────▲─────────────────┘
               │ (C, hole H of size k)                     │ (record M+1, or
               ▼                                           │  diverse k<->k
┌──────────────────────────────────────┐                   │  macro-flip, +
│   LAYER 1: CUDA GPU (`cwc_gpu.cu`)   │                   │  graph telemetry)
│  Mode A: 16+16 Tile Slack-Bucketed   │                   │
│    Exhaustive Hole Extractor         │    crossbeam      │
│    (1.8-3.8 ms / 565.7M sweep)       ├─── bounded ───────┤
│  Mode B: Warp-per-Island Bit-Swap &  │    channel        │
│    1-Conflict Frontier Walker        │                   │
│    (fast diversification / seeds)    │                   │
└──────────────────────────────────────┘                   │
                                           ┌───────────────┴─────────────────┐
                                           │ LAYER 2: PURE RUST EXACT REPAIR │
                                           │ 12-14 Worker Threads (7950X3D)  │
                                           │ - Bitset BBMC/MCS MaxClique     │
                                           │   (u64 / AVX-512 VPOPCNTDQ)     │
                                           │ - Exact k+1 search + diverse    │
                                           │   k-clique reservoir (macro-    │
                                           │   flip tunneling)               │
                                           │ - Strict 50ms node/time cap     │
                                           └───────────────┬─────────────────┘
                                                           │ every M+1 record
                                                           ▼
                                           ┌─────────────────────────────────┐
                                           │ LAYER 4: ZERO-TRUST VERIFIER    │
                                           │ 1. Inline Rust pairwise check   │
                                           │ 2. Standalone `verify_cwc.py`   │
                                           │    (pure Python stdlib, SHA256) │
                                           └─────────────────────────────────┘
```

### 3.1 Layer 1: GPU CUDA Engine (`cuda/cwc_gpu.cu`, linked via Rust `build.rs`)
- **Mode A (Primary — Exhaustive Destroy & Repair Candidate Extractor):**
  - Implements the **16+16 Hypergeometric `kill_score` Bucketed** kernel for any $16 \le n \le 32$ (`u32`), plus a future `u64` template for $33 \le n \le 64$.
  - Also includes the **Low-Conflict Reservoir Builder (`cwc_reservoir_kernel`)** extracting $R_{\le K}(C)$ (all words with $\le K$ conflicts + conflicting codeword indices) once per accepted code $C$ for microsecond screening of $k \le K$ holes and co-conflict destroy features.
  - Streams survivors back to host memory cleanly via blocking-sync CUDA calls (double-buffered streams optional in Phase 2).
- **Mode B (Secondary — Warp-per-Island Bit-Swap / Tabu Walker):**
  - Directly adapts `walk.cu`'s persistent warp-per-walk shared-memory architecture (`2.58 KiB`/code fits 4–8 islands per block in shared memory).
  - Each island runs fast weighted-penalty $1$-bit-swap / $2$-bit-swap tabu moves (trying to reduce conflicts of an $(M+1)$-word overpacked code to `0`, or drifting across the $M$-word plateau via $1 \leftrightarrow 1$ flips) and periodically exports diverse plateau codes to seed Mode A.
  - Note: Mode B is **Phase 2** (only added after Mode A + Layer 2 pass the Phase-1 benchmark gates).

### 3.2 Layer 2: CPU Exact Solver (Pure Rust)
- **Primary Solver (`rs/maxclique.rs` — Pure-Rust BBMC/MCS):**
  - Builds the bitset compatibility graph $G_{\text{cand}}$ on the CPU from GPU survivors (for $|V|=500$, $\binom{500}{2} = 125\text{k}$ `u32` `AND+POPC` ops takes **`< 0.08 ms`** in Rust!).
  - Uses Tomita's `MCS` / San Segundo's `BBMC` bitset Branch-and-Bound with:
    - Initial vertex re-ordering by non-increasing degree / coreness (keeping color classes tight).
    - Bitset greedy sequential coloring (`COLOR-SORT`) at every search node to tighten the upper bound $U(P)$ and prune immediately when $|Q| + U(P) \le \text{target}$.
    - **Dual objective & anti-cycling:** Immediately halt and return if a clique of size $\ge k+1$ is found (**new record!**); otherwise collect up to $R$ (e.g. `16`) maximally-disjoint alternative cliques of size $k$ (scoring by Hamming novelty vs. removed hole $H$), rejecting any candidate code whose canonical 64-bit state hash is already in the visited set (`HashSet<u64>`) and tracking cumulative Hamming-set drift `|C \ C_seed|` from the starting seed so basin drift is cleanly separated from 2-cycle oscillation.
- **Optional Mode C (Separate Track — Symmetry / Orbit Constructions):**
  - **Only here** does our audited `frontier-orch` SAT+ML stack (`kissat` / `cadical` + Thompson bandit + `FastGbdt`) pay off directly: when imposing a permutation subgroup $G \le S_n$ (e.g., cyclic $\mathbb{Z}_{32}$, dihedral $D_{32}$, $\mathrm{AGL}(1,32)$, $\mathrm{PSL}(2,31)$), orbits become weighted vertices ($w_i \in \{1, 2, 4, 8, 16, 31, 32\}$) and finding an optimal union of compatible orbits is a **Maximum Weight Clique / Weighted MaxSAT** (or exact ILP/SAT decision at target $M+1$) over `10^3–10^5` structured orbits.
  - Because this track is independent of the GPU Destroy & Repair loop, we keep it cleanly decoupled so it adds zero overhead or complexity to the core engine.

### 3.3 Layer 3: Zero-Overhead ML Layer (Pure Rust, Ported from `frontier-orch`)
- **Where ML Genuinely Pays Off:**
  1. **Online Destroy-Cluster Policy (`FastGbdt` from `ml.rs`):** Not all $k$-word holes are equal. Removing $k$ random spread-out words yields $|V(G_{\text{cand}})| \approx k$ (rigid, zero alternative cliques); removing a poorly chosen tight cluster yields $|V| > 5,000$ (MaxClique timeout). Given ~64 candidate destroy clusters per step, compute ~15 cheap structural features in `< 20 µs`:
     - Cluster size $k$, internal distance-$d$ edge density, mean/min/max pairwise overlap inside $H$, boundary degree (number of distance-$d$ edges from $H$ to $C \setminus H$), bit-column balance entropy of $H$, time since any word in $H$ was touched (tabu recency), and causal parent-cluster history.
     - Train two pure-Rust Depth-3 `FastGbdt` models asynchronously every 500 holes (`< 25 ms` on 1 core): (a) predict $\log(1 + |V(G_{\text{cand}})|)$ to target the **Goldilocks zone** ($|V| \in [120, 900]$), and (b) predict probability of finding a **novel $k$-clique** (high Hamming distance from $H$, strong empirical proxy for tunneling toward $k+1$ openings).
  2. **Macro-Policy Contextual Bandit (`controller.rs` Thompson Sampling):** Allocates GPU time across destroy-arm templates (`k` $\in \{10, 14, 18, 22, 26\}$, geometry: single-word ball vs. 2-word bridge vs. high-degree tension cluster vs. bit-coordinate projection slice), with statistical guardrails preventing collapse onto degenerate zero-novelty arms.
- **Where ML Is Dead Weight (Explicitly Excluded):**
  - Inside the CUDA scan kernel (would destroy `3+ T checks/s` throughput).
  - Inside the sub-millisecond Rust BBMC MaxClique tree (bitset coloring + degree heuristics run in nanoseconds per node).
  - External Python/PyTorch inference servers (IPC latency exceeds the entire GPU sweep!).

### 3.4 Layer 4: Zero-Trust Verification
- **Inline Rust Gate:** Before any $M \to M+1$ record or $k \leftrightarrow k$ macro-flip is accepted into the island pool, an O($k \cdot M$) incremental check + full O($M^2$) check (on new records) verifies exact validity.
- **Standalone Verifier (`scripts/verify_cwc.py`, `< 60` lines, pure Python 3 stdlib):**
  - Parses canonical sorted hex codeword files (compatible with Brouwer's `H` format).
  - Independently asserts: exact count $M$, all words unique (`len(set(words)) == M`), bit-width (`0 <= x < (1 << n)`), exact constant weight (`x.bit_count() == w`), and exact minimum Hamming distance (`(x ^ y).bit_count() >= d`) across all $\binom{M}{2}$ pairs, emitting a JSON receipt with `sha256` hash.

---

## 4. Target Selection: $A(32, 12, 15)$ vs. Softer Open Brouwer Cells

Live bounds scraped directly from Andries Brouwer's table (`https://www.win.tue.nl/~aeb/codes/Andw.html`, 2026-12-08; main tables cover $n \le 32$ for $d \ge 10$, so **every primary Brouwer cell fits in a single `u32`** and has downloadable seed files in `cwc/d12/`):

| Target $A(n,d,w)$ | Live LB | Upper Bound (Brouwer / SDP) | $\binom{n}{w}$ | Est. GPU Sweep | Seed File on TU/e | Assessment & EV |
|---|---:|---:|---:|---:|---|---|
| **`A(32, 12, 15)`** *(Benchmark)* | **646** | `2511` (Johnson) / **`< 674` (SDP)** | `565.7M` | `1.8–3.8 ms` | `a32.12.15.646H` | **High prestige, crowded.** Heavily attacked in late 2026; `< 4.3%` headroom left. Use as primary benchmark + background campaign, not sole target. |
| **`A(32, 12, 13)`** *(Tier-1 EV)* | **441** | `1497` (Johnson) | `347.4M` | **`1.1–2.3 ms`** | `a32.12.13.441H` | **Massive parity anomaly!** Strictly *below* `A(32,12,12)=496` because even-weight algebraic codes miss $w=13$. `1.63×` faster sweep, far less crowded. |
| **`A(28, 12, 13)`** *(Tier-1 Calib+EV)* | **112** | `244` (Johnson) | `37.4M` | **`0.15–0.3 ms`** | `i28.13` (`$EXEC orbit`) | **Parity anomaly** (`< A(28,12,12)=119`), `15×` smaller universe -> `~200k` sweeps/min! Best Day-1 calibration target with genuine record upside. |
| **`A(31, 14, 15)`** *(Tier-1 EV)* | **72** | `183` (Johnson) | `300.5M` | `0.8–1.8 ms` | `i31.15` | **Parity anomaly** (`< A(31,14,14)=75`)! Tiny `288 B` code fits in registers; huge relative gap (`+154%`). |
| **`A(30, 12, 15)`** *(Tier-1 EV)* | **309** | `894` (Johnson) | `155.1M` | **`0.5–1.1 ms`** | `a30.12.15.309H` | `3.65×` smaller universe than $A(32,12,15)$, wide gap (`+189%`), fast hole cycling. |
| **`A(29, 10, 12)`** / **`A(30, 10, 11)`** *(Tier-2 EV)* | `543` / `514` | `3091` / `2924` | `51.9M` / `54.6M` | `0.3–0.6 ms` | `cwc/d10/...` | `10×` smaller universe, massive gaps (`+469%`), high-density $d=10$ packings where large $k \leftrightarrow k$ macro-flips excel. |
| **`33 <= n <= 63`, `w <= 7`** *(Tier-3 `u64`)* | SHP tables | Johnson/SDP | `18M–400M` | `1–6 ms` (`u64`) | SHP / Brouwer | Extended Smith–Hughes–Perkins cells with small weight $w \in \{6, 7\}$ fit `u64` exhaustive sweeps easily; for $n \ge 33, w \ge 10$, $\binom{n}{w} \gg 10^9$ requires Mode B (local walk) or Mode C (orbit MaxSAT). |

*\*Verify exact filename on TU/e `cwc/d14/` when fetching.*

**Strategic Recommendation:**
1. **Benchmark & validate** on `A(28, 12, 13)` (ultra-fast iteration) and `A(32, 12, 15)` (`646` reference seed).
2. **Prioritize record hunting** on the **odd-weight parity anomalies** (`A(32, 12, 13)` `441 -> 442+`, `A(28, 12, 13)` `112 -> 113+`, `A(31, 14, 15)` `72 -> 73+`, `A(30, 12, 15)` `309 -> 310+`) plus `d=10` wide-gap cells — these play directly to our `16+16` GPU exhaustive extractor + Rust BBMC macro-flip strength with much higher expected records per GPU-hour than `A(32, 12, 15)`, while still running dedicated night waves on `A(32, 12, 15)` (`646 -> 647+`).

---

## 5. Minimal Phase-1 Benchmark Plan (< 1 Day, ~6 Hours)

Before scaffolding Mode B (GPU island walker), Layer 3 (online ML), or Mode C (orbit SAT), execute a tight 4-step prototype inside `~/DEV/rad/constant-weight-codes/` to validate the core throughput, reservoir utility, and genuine basin-drift hypotheses on real seeds:

1. **Step 1 — Scaffold, Seeds & Zero-Trust Verifier (~1 h):**
   - Create `Cargo.toml` (`edition = "2024"`, sources in `rs/`), `build.rs` (compiling `cuda/cwc_gpu.cu` with `CUDA_HOME=/home/user/DEV/rad/matrix-multiplication-flip-graph/work/envs/cuda-13.4.3`, `-arch=sm_89`), `scripts/fetch_brouwer.py`, and `scripts/verify_cwc.py`.
   - Support generic seed formats (`$BASE=16` TU/e hex files, `$EXEC orbit` generators expanded to canonical hex, raw hex lists, binary `0/1` strings) and download + verify `a32.12.15.646H`, `a32.12.13.441H`, and `i28.13` (`A(28, 12, 13) = 112`) into `seeds/`.
2. **Step 2 — GPU 16+16 Hypergeometric `kill_score` + Reservoir Kernels & Zero-Trust Parity (~2 h):**
   - Implement `cuda/cwc_gpu.cu` (`cwc_scan_kernel` + `cwc_reservoir_kernel`) and Rust wrapper `rs/gpu.rs`.
   - **Mandatory Zero-Trust Parity Gate:** Verify `100%` bit-exact survivor-set and reservoir agreement against a naive pure-Rust CPU brute-force reference on **both** a full small instance ($n = 20$ or $n = 22$) **and** a random sample of upper-16-bit tiles on real $A(32, 12, 15)$ (`a32.12.15.646H`), plus `compute-sanitizer --tool memcheck` if available.
   - Benchmark raw sweep latency (`ms/sweep`), reservoir build latency & size for $K \in \{8, 10, 12\}$, and survivor counts $|V|$ on `a32.12.15.646H`.
3. **Step 3 — Pure-Rust BBMC Bitset MaxClique + Anti-Cycling D&R Loop (~2 h):**
   - Implement `rs/maxclique.rs` (Tomita/BBMC bitset coloring, verified against brute force on random graphs $|V| \le 24$) with dual output (`>= k+1` halt, else up to 16 maximally-distinct $k$-cliques).
   - Connect GPU extractor + reservoir screener -> Rust worker pool (with visited-state `HashSet<u64>` anti-cycling, cumulative seed drift `|C \ C_seed|`, inline verification, and local candidate record saving).
4. **Step 4 — 15-Minute Validation Run & Go/No-Go Gates (~1 h):**
   - Run Phase-1 benchmarks on `A(28, 12, 13)` (calibration) and `A(32, 12, 15)` (`646` seed), verifying every accepted/final code with `scripts/verify_cwc.py`.
   - **Go/No-Go Criteria to Proceed to Full Engine (Mode B + Online ML):**
     - **Gate 1 (GPU Speed):** Median sweep latency on $A(32, 12, 15)$ $\le 4.0\text{ ms}$ ($\ge 15,000$ exhaustive sweeps/min).
     - **Gate 2 (CPU Balance):** Median pure-Rust BBMC latency $\le 5.0\text{ ms}$ at optimal clustered $k$ (zero GPU starvation).
     - **Gate 3 (Genuine Basin Tunneling):** Visited-state-deduplicated novel $k \leftrightarrow k$ macro-flip rate $\ge 5\%$ with non-trivial cumulative seed drift `|C \ C_seed|` on `a32.12.15.646H`, and `100%` pass rate on `scripts/verify_cwc.py`.

---

*Phase 1 in progress inside `~/DEV/rad/constant-weight-codes/`.*
