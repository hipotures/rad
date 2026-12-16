# Systematic RTX 4090 `Spin(8) \ G_2` & Mode-Triality Sweep for Rank-23 Octonion Multiplication (and Discovery of Rigid Zero-Modulus Rank-24 Component $M_{76}$)

## 1. Objective & Headline Results

**Primary objective:** Determine whether the $8 \times 8 \times 8$ Cayley–Dickson octonion multiplication tensor $T_{\mathbb{O}}$ admits an exact real rank-23 bilinear decomposition ($R_{\mathbb{R}}(T_{\mathbb{O}}) \le 23$) invariant under a finite subgroup $H \subset \mathrm{Spin}(8) \setminus G_2$ or a mode-coupled triality subgroup $H \subset \mathrm{Spin}(8) \rtimes S_3^{\text{mode}}$, using a custom pure-Rust + CUDA batched Levenberg–Marquardt solver on an NVIDIA RTX 4090 (`sm_89`).

**Headline findings:**
1. **Structural parity obstruction for pure Moufang isotopies (established algebraically):** Any subgroup containing a pure Moufang involution $M_{e_k} = (L_{e_k}, R_{e_k}, B_{e_k})$ without a sign-reversing anti-commuting involution has **no real fixed rank-1 terms** because $L_{e_k}^2 = R_{e_k}^2 = -I$ has no real eigenvectors; hence every real orbit has even size and pure $M_{e_k}$-equivariant real rank is strictly even. In contrast, twisting $M_{e_1}$ by an anti-commuting $G_2$ involution yields real involutions $N_1 = \sigma_{246} M_{e_1} \in \mathrm{Spin}(8) \setminus G_2$ ($N_1^2 = (+I,+I,+I)$ on all three modes) and mode-swapped Moufang involutions $\mathrm{RM}_1 = \rho M_{e_1}$ ($(\rho M_{e_1})^2 = \mathrm{id}$), both admitting odd-rank $R = 23$ decompositions with expected dimension up to $+22$.
2. **Mandatory Calibration at $R = 24$ (PASS):** Our custom Rust + CUDA solver (`code/oct_r23_spin8/`) reliably converged to machine-epsilon bounded-norm solutions on both previously known $\mathrm{Spin}(8) \setminus G_2$ components:
   - $M_{77}$ (`V4_M1_S123`, 6 free orbits of size 4, 2,048 starts, 7.14 s): `res_linf = 7.05e-15`, `max_tn = 4.068`, `J_rk = 499/512`, `kern = 77` (`+1` modulus).
   - $M_{89}$ (`C2_M1`, 12 free orbits of size 2, 1,024 starts, 39.97 s): `res_linf = 6.52e-16`, `max_tn = 1.772`, `J_rk = 487/512`, `kern = 89` (`+13` moduli, **10 bounded exact hits**).
3. **Comprehensive Negative Result at $R = 23$ (`0 / 118,784` starts):** Across all **64 feasible `Spin(8) \ G_2` and mode-triality $R = 23$ ansatze** (spanning 16 odd-rank-capable subgroups of orders 2, 3, 4, 6, and 8; 114,688 parallel GPU LM starts) plus a **4,096-start unconstrained bounded-norm control** (`box = 10`, 1,008.1 s at 100% GPU utilization / 342 W), **zero bounded exact $R = 23$ solutions were found**:
   - **61/64** equivariant ansatze hit hard **`POSITIVE_FLOOR`** barriers (`res_l2` from `1.20e-2` to `6.48`).
   - **3/64** low-residual order-2 ansatze (`C2_N1` and `C2_RN1`, `res_l2 = 5.73e-3 .. 9.84e-3`) were rigorously classified as **`BORDER_RANK_SWAMP`** via norm-capped continuation $B \in \{4, 8, 16, 32\}$ with empirical decay exponents $\alpha \in [1.56, 1.90]$ (`res ~ B^-alpha`).
   - The unconstrained bounded-norm control reached `res_l2 = 3.845e-3`, `res_linf = 6.027e-4` at `max_tn = 12.31` (0 exact hits).
4. **Phase 3 (Branch B) Discovery — New Rigid Zero-Modulus Rank-24 Component $M_{76}$:** Scanning 22 newly enumerated `Spin(8) \ G_2` and mode-triality subgroups at $R = 24$ (2,048 starts each, 85.6 s total) discovered a **brand-new isolated, zero-modulus ($\mathrm{mod} = 0$) smooth $\mathrm{Spin}(8)$-orbit component $M_{76}$** (`J_rk = 500/512`, `kern = 76 = 48 + 28 + 0`), hit independently by two distinct order-4 subgroups:
   - `V4_N1_S123` ($\langle \sigma_{246} M_{e_1}, \sigma_{123} \rangle$, 6 free orbits of size 4): **4/2,048 exact bounded hits**, best `res_linf = 2.44e-15`, `max_tn = 2.70`, `J_rk = 500/512`, `kern = 76`, `mod = 0` (`4.92 s`).
   - `V4_N1_P2` ($\langle \sigma_{246} M_{e_1}, P_2 \rangle$, 6 free orbits of size 4): **3/2,048 exact bounded hits**, best `res_linf = 3.11e-15`, `max_tn = 3.06`, `J_rk = 500/512`, `kern = 76`, `mod = 0` (`5.17 s`).
   - Saved hits: [`results/V4_N1_S123_R24_6xfree_o4_hit.json`](results/V4_N1_S123_R24_6xfree_o4_hit.json) and [`results/V4_N1_P2_R24_6xfree_o4_hit.json`](results/V4_N1_P2_R24_6xfree_o4_hit.json).

---

## 2. Methodology & Hardware Telemetry

- **Pure Rust + CUDA Architecture (`code/oct_r23_spin8/`):** Zero Python, zero Julia, zero external Rust crates. `build.rs` compiles `cuda/oct_batch.cu` via `nvcc -O3 --std=c++17 -arch=sm_89 -lib` and links it statically into the Rust driver.
- **Exact Algebraic Enumeration (`enumerate-subgroups`, 0.67 s):** Constructs $T_{\mathbb{O}}$ directly from Cayley–Dickson doubling, verifies every generator 512/512 exactly over $\mathbb{Z}$, solves all real stabilizer character subspaces over exact $\mathbb{Q}$ (`i128` RREF nullspace), computes exact mode-coupling scaling gauge counts, rejects algebraic contradictions, and verifies 512/512 equivariance on every ansatz. Full manifest: [`ansatz_manifest.json`](ansatz_manifest.json).
- **Two-Stage Batched GPU Solver (`cuda/oct_batch.cu`):**
  - One 128-thread CUDA block per independent start (up to 4,096 parallel starts across the RTX 4090's 128 SMs).
  - **Stage 1 (`f32`):** Damped Levenberg–Marquardt with light L2 regularization (`reg_l2 = 1e-4`), dual normal init scales (`0.7` / `1.12`), and trust-region box rejection (`box = 8.0` for `R=23`, `12.0` for `R=24`).
  - **Stage 2 (`f64`):** Unregularized `f64` damped LM polish on the top 128 survivors (64 for unconstrained control), followed by independent Rust full-512 verification of `res_l2`, `res_linf`, and gauge-balanced `max_term_norm = max_r (||u_r|| ||v_r|| ||w_r||)^{1/3}`.
- **Anti-Swamp Diagnostic:** Whenever an $R = 23$ ansatz reaches `best_res_l2 < 1e-2` without hitting `res_linf < 1e-9`, the solver automatically runs norm-capped continuation across $B \in \{4, 8, 16, 32\}$ (512 starts each) and fits $\log(\text{res}_{l2}) \approx c - \alpha \log B$.
- **Measured Utilization & System Health:**
  - Peak GPU utilization during unconstrained `R=23`: **100% SM util, 67% memory util, 342.5 W, 60°C, 4.5 GB VRAM**.
  - Total GPU time across all phases: **~1,747 s (~29.1 min)** for **166,912 parallel LM starts** (`~95.5 starts/s` overall; up to `~5,400 starts/s` on order-8 subgroups).
  - Post-run host state: Disk `61%` (103 GB free), Inodes `3%` (17M free), RAM `53 GiB` available, GPU idle (`1 MiB`).

---

## 3. Phase 2.1 — Mandatory Calibration at $R = 24$

| Calibration Target | Group | Orbit Split | Eqs | Vars | Starts | `best_res_l2` | `best_res_linf` | `max_tn` | Hits (`<1e-9`) | Full `J_rk` | Kernel / Moduli | GPU Time | Verdict |
| --- | --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- | ---: | :---: |
| `V4_M1_S123_R24_6xfree_o4` ($M_{77}$) | $\langle M_{e_1}, \sigma_{123} \rangle$ | `6xo4` | 128 | 144 | 2,048 | `2.134e-14` | **`7.050e-15`** | `4.068` | 1 | `499/512` | `77` (`+1` mod) | `7.14 s` | **PASS** |
| `C2_M1_R24_12xfree_o2` ($M_{89}$) | $\langle M_{e_1} \rangle$ | `12xo2` | 256 | 288 | 1,024 | `3.482e-15` | **`6.523e-16`** | `1.772` | 10 | `487/512` | `89` (`+13` mod) | `39.97 s` | **PASS** |

---

## 4. Phase 2.2 & 2.3 — Complete Rank-23 Sweep Summary

Per-group best results across all 64 tested `Spin(8) \ G_2` and mode-triality $R = 23$ ansatze plus the unconstrained control (all 65 individual rows are preserved in [`results/sweep_r23_results.jsonl`](results/sweep_r23_results.jsonl)):

| Subgroup (`H`) | `|H|` | Ansatze Tested | `n_eqs` | `n_vars` | Best `exp_dim` | Starts / Ansatz | Best `res_l2` | Best `res_linf` | `max_tn` | `res_l2 * tn^3` | Swamp $\alpha$ | Verdict |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| `C2_N1` ($\langle \sigma_{246} M_{e_1} \rangle$) | 2 | 4 | 256 | 276 | `-4` | 1,024 | `5.73e-3` | `8.67e-4` | `10.83` | `7.28e+0` | **`1.90`** | **`BORDER_RANK_SWAMP`** (1/4; 3 floor) |
| `C2_RN1` ($\langle \rho \sigma_{246} M_{e_1} \rangle$) | 2 | 4 | 264 | 281–283 | `-4` | 1,024 | `9.35e-3` | `1.72e-3` | `8.27` | `5.29e+0` | **`1.62`** | **`BORDER_RANK_SWAMP`** (2/4; 2 floor) |
| `C2_RM1` ($\langle \rho M_{e_1} \rangle$) | 2 | 4 | 232 | 267–273 | `+18` | 1,024 | `3.74e-1` | `5.50e-2` | `12.23` | `6.84e+2` | `—` | `POSITIVE_FLOOR` (4/4) |
| `C2_RHO` ($\langle \rho \rangle$) | 2 | 4 | 232 | 267–273 | `+18` | 1,024 | `3.82e-1` | `5.63e-2` | `11.53` | `5.86e+2` | `—` | `POSITIVE_FLOOR` (4/4) |
| `C3_TAU` ($\langle \tau \rangle$) | 3 | 4 | 176 | 184 | `-2` | 2,048 | `2.14e-1` | `2.50e-2` | `16.94` | `1.04e+3` | `—` | `POSITIVE_FLOOR` (4/4) |
| `V4_N1_P2` ($\langle N_1, P_2 \rangle$) | 4 | 4 | 128 | 138 | `-4` | 2,048 | `2.81e-2` | `3.53e-3` | `9.75` | `2.60e+1` | `—` | `POSITIVE_FLOOR` (4/4) |
| `V4_N1_S123` ($\langle N_1, \sigma_{123} \rangle$) | 4 | 4 | 128 | 138 | `-4` | 2,048 | `6.82e-2` | `1.16e-2` | `7.98` | `3.47e+1` | `—` | `POSITIVE_FLOOR` (4/4) |
| `V4_N1_RM1` ($\langle N_1, \rho M_{e_1} \rangle$) | 4 | 4 | 120 | 142 | `+10` | 2,048 | `2.00e+0` | `3.36e-1` | `11.37` | `2.94e+3` | `—` | `POSITIVE_FLOOR` (4/4) |
| `V4_RM1_S123` ($\langle \rho M_{e_1}, \sigma_{123} \rangle$) | 4 | 4 | 120 | 142 | `+10` | 2,048 | `2.00e+0` | `5.37e-1` | `9.26` | `1.59e+3` | `—` | `POSITIVE_FLOOR` (4/4) |
| `V4_RM1_S246` ($\langle \rho M_{e_1}, \sigma_{246} \rangle$) | 4 | 4 | 120 | 142 | `+10` | 2,048 | `2.00e+0` | `5.63e-1` | `11.30` | `2.89e+3` | `—` | `POSITIVE_FLOOR` (4/4) |
| `S3_MODE` ($\langle \tau, \rho \rangle$) | 6 | 4 | 64 | 89 | `+21` | 2,048 | `4.90e+0` | `7.20e-1` | `4.91` | `5.80e+2` | `—` | `POSITIVE_FLOOR` (4/4) |
| `S3_P3_RM1` ($\langle P_3, \rho M_{e_1} \rangle$) | 6 | 4 | 80 | 119–121 | `+22` | 2,048 | `5.83e+0` | `8.20e-1` | `11.23` | `8.26e+3` | `—` | `POSITIVE_FLOOR` (4/4) |
| `G_P3_N1` ($\langle P_3, N_1 \rangle$) | 6 | 4 | 88 | 126–132 | `+14` | 2,048 | `5.75e+0` | `7.57e-1` | `7.98` | `2.92e+3` | `—` | `POSITIVE_FLOOR` (4/4) |
| `C3_TAU_S123` ($\langle \tau \sigma_{123} \rangle$) | 6 | 4 | 88 | 92 | `+2` | 2,048 | `4.90e+0` | `1.00e+0` | `11.76` | `7.97e+3` | `—` | `POSITIVE_FLOOR` (4/4) |
| `C23_N1_S123_S145` | 8 | 4 | 64 | 69 | `-5` | 2,048 | `1.82e+0` | `5.80e-1` | `7.73` | `8.41e+2` | `—` | `POSITIVE_FLOOR` (4/4) |
| `G_N1_S123_RM1` | 8 | 4 | 64 | 73–74 | `+2` | 2,048 | `2.00e+0` | `5.69e-1` | `10.99` | `2.65e+3` | `—` | `POSITIVE_FLOOR` (4/4) |
| **`UNCONSTRAINED_R23` (Control)** | 1 | 1 | 512 | 552 | `-6` | 4,096 | `3.845e-3` | `6.027e-4` | `12.31` | `7.17e+0` | `—` | `POSITIVE_FLOOR` (`box=10`, 0/4,096) |

**Key interpretation:** Every mode-swapping symmetry (`RHO`, `RM1`, `S3_MODE`, `S3_P3_RM1`) hits a hard geometric floor (`res_l2 >= 0.374` even at `exp_dim = +18 .. +22`), reflecting the skew-symmetric structure of octonion multiplication across modes. Only the non-mode-swapping real `Spin(8) \ G_2` involution `N1 = S246*M1` (and `RN1`) approaches `1e-3`, where norm-capped continuation proves pure border-rank escape (`alpha = 1.56 .. 1.90`), matching the unconstrained `R = 23` floor (`3.845e-3` at `max_tn = 12.31`).

---

## 5. Phase 3 (Branch B) — Secondary `Spin(8)` Rank-24 Stratum Scan & Discovery of $M_{76}$

All 22 newly enumerated `Spin(8) \ G_2` and mode-triality subgroups (`|G| ∈ {3, 4, 6, 8, 12}`) were scanned at $R = 24$ with 2,048 starts each (`s1=300, s2=600, box=12.0`, 85.6 s total; full table in [`results/scan_r24_strata.jsonl`](results/scan_r24_strata.jsonl)):

| Subgroup (`R=24` Ansatz) | `|G|` | Eqs | Vars | `exp_dim` | Best `res_linf` | `max_tn` | Bounded Hits | Full `J_rk` | Kernel | Moduli | Status |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| **`V4_N1_S123_R24_6xfree_o4`** | 4 | 128 | 144 | `+4` | **`2.44e-15`** | **`2.70`** | **4 / 2,048** | **500 / 512** | **76** | **`0`** | **NEW `EXACT_R24` ($M_{76}$)** |
| **`V4_N1_P2_R24_6xfree_o4`** | 4 | 128 | 144 | `+4` | **`3.11e-15`** | **`3.06`** | **3 / 2,048** | **500 / 512** | **76** | **`0`** | **NEW `EXACT_R24` ($M_{76}$)** |
| `C4_M1_P2_R24_6xfree_o4` | 4 | 128 | 144 | `+4` | `1.21e-6` | `4.78` | 0 | — | — | — | `LOW_RES` |
| `V4_N1_N2_R24_6xfree_o4` | 4 | 128 | 144 | `+4` | `2.06e-5` | `10.56` | 0 | — | — | — | `LOW_RES` |
| `V4_M1_S246_R24_6xfree_o4` | 4 | 128 | 144 | `+4` | `3.61e-5` | `8.40` | 0 | — | — | — | `LOW_RES` |
| `C3_TAU_R24` (`8xo1+...`) | 3 | 176 | 192 | `+4` | `1.22e-4` | `9.65` | 0 | — | — | — | `LOW_RES` |
| `V4_M1_M2_R24_6xfree_o4` | 4 | 128 | 144 | `+4` | `3.19e-4` | `17.53` | 0 | — | — | — | `LOW_RES` |
| `C23_N1_S123_S145_R24_3xfree_o8` | 8 | 64 | 72 | `+2` | `7.93e-4` | `15.77` | 0 | — | — | — | `LOW_RES` |
| All other 14 groups (order 4–12) | 4–12 | 48–120 | 48–150 | `0..+28` | `0.35..1.00` | `4.6..17.8` | 0 | — | — | — | `NO_HIT` |

### Significance of the New Rank-24 Component $M_{76}$

We now know **four distinct smooth rank-24 components** of $T_{\mathbb{O}}$:

| Component | Defining Subgroup | Full `J_rk` | Kernel Dim (`48 + 28 + mod`) | Continuous Moduli | Notes |
| --- | --- | ---: | ---: | ---: | --- |
| $M_{82}$ | $S_3 < G_2$ | `494/512` | `82` | `+6` | Krawczyk-certified $\mathbb{R}$; $\mathbb{Q}(\sqrt{3})$ obstruction |
| $M_{89}$ | $\langle M_{e_1} \rangle < \mathrm{Spin}(8)$ | `487/512` | `89` | `+13` | Explicit $\mathbb{Z}[1/30]$ rational scheme (`octonion_r24_z30.txt`) |
| $M_{77}$ | $\langle M_{e_1}, \sigma_{123} \rangle < \mathrm{Spin}(8)$ | `499/512` | `77` | `+1` | 1-parameter family |
| **$M_{76}$ (NEW)** | $\langle \sigma_{246} M_{e_1}, \sigma_{123} \rangle$ & $\langle \sigma_{246} M_{e_1}, P_2 \rangle$ | **`500/512`** | **`76`** | **`0` (RIGID)** | **Isolated single $\mathrm{Spin}(8)$-orbit; low `max_tn = 2.70`; prime target for exact algebraic/rational recovery!** |

---

## 6. Confidence, Limitations & Recommended Next Steps

- **Confidence:**
  - **High confidence** that no tested finite subgroup $H \subset \mathrm{Spin}(8) \setminus G_2$ or $\mathrm{Spin}(8) \rtimes S_3^{\text{mode}}$ (orders 2–8, 64 ansatze) yields a bounded real rank-23 decomposition, and that the apparent `1e-3` valleys under `C2_N1` / `C2_RN1` are border-rank swamps ($\alpha \in [1.56, 1.90]$).
  - **High confidence** (machine-epsilon `res_linf = 2.44e-15`, `max_tn = 2.70`, 7 independent bounded hits across 2 subgroups, exact `J_rk = 500/512`) in the existence of the new rigid zero-modulus rank-24 component $M_{76}$.
- **Limitations:**
  - Negative numerical sweeps do not constitute a proof that $R_{\mathbb{R}}(T_{\mathbb{O}}) > 23$; continuous subgroups or non-signed-permutation rational-orthogonal subgroups of $\mathrm{Spin}(8)$ (e.g. $M_u$ with $u = \frac{1}{2}(-1 + e_1 + e_2 + e_3)$ at $R = 24$) were not yet tested.
  - $M_{76}$ is currently verified to `2.44e-15` in `f64` (not yet Krawczyk-certified in `checked_i128` or algebraically reconstructed over $\mathbb{Q}$ / a quadratic field).
- **Recommended next steps:**
  1. **Algebraically crack $M_{76}$:** Because $M_{76}$ has **zero continuous moduli** (`mod = 0`), gauge-fixing $\mathrm{Spin}(8)$ and scaling yields isolated algebraic numbers! Polish `V4_N1_S123_R24_6xfree_o4_hit.json` to 100 digits and run PSLQ/LLL to determine whether $M_{76}$ is defined over $\mathbb{Q}$ (potentially with tiny dyadic/integer denominators!) or a simple quadratic field $\mathbb{Q}(\sqrt{d})$.
  2. **Test `C4_M1_P2` (`res_linf = 1.21e-6`, `max_tn = 4.78`)** with higher-iteration `f64` polish to check if it converges to another isolated $R = 24$ stratum or is a slow border-rank valley.

---

## 7. Reproduction (Pure Rust + CUDA)

```bash
source code/env.sh
CARGO_TARGET_DIR=$PWD/work/oct-4090/target cargo build --manifest-path code/oct_r23_spin8/Cargo.toml --release

# Phase 1: Exact Spin(8) \ G_2 & mode-triality subgroup enumeration (0.67 s)
work/oct-4090/target/release/oct_r23_spin8 enumerate-subgroups

# Phase 2.1: Mandatory M_77 & M_89 calibration at R=24 (~47 s on RTX 4090)
work/oct-4090/target/release/oct_r23_spin8 calibrate

# Phase 2.2 & 2.3: Complete R=23 sweep + unconstrained control (seeds 300000+)
work/oct-4090/target/release/oct_r23_spin8 sweep-r23 2048 o8
work/oct-4090/target/release/oct_r23_spin8 sweep-r23 2048 o36
work/oct-4090/target/release/oct_r23_spin8 sweep-r23 2048 o4
work/oct-4090/target/release/oct_r23_spin8 sweep-r23 1024 o2
work/oct-4090/target/release/oct_r23_spin8 sweep-r23 4096 ctrl

# Phase 3 (Branch B): Secondary Spin(8) R=24 stratum scan (discovers M_76 in ~85 s)
work/oct-4090/target/release/oct_r23_spin8 scan-r24 2048
```
