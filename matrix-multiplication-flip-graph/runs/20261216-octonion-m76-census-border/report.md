# Complete Octonion Tensor Geometry Campaign: Rigid $M_{76}$ Certification, 516k-Start $D_{24}(T_{\mathbb{O}})(\mathbb{R})$ Component Census, Non-Monomial $\mathrm{Spin}(8)$ Subgroups, and Real Border-Rank $\underline{R}_{\mathbb{R}}(T_{\mathbb{O}}) \le 23$ Attack

**Campaign Window:** `2026-12-16T00:16:46Z` – `2026-12-16T08:34:41Z` (**8.30 hours wall**, **7.87 pure RTX 4090 GPU-hours**, **737,280 GPU starts**)  
**Hardware & Stack:** 16-core CPU + NVIDIA RTX 4090 (24 GB VRAM, `sm_89`, CUDA 13.4.3), **100% pure Rust + CUDA** (`code/oct_r23_spin8/`, zero external Cargo dependencies, zero Python/Julia).  
**Seed Range:** `310000–489999` (disjoint from Agent 1's `M_89` campaign).

---

## Executive Summary

1. **Track 1 — Rigid Zero-Modulus Components $M_{76a}$ & $M_{76b}$ Rigorously Certified:**
   - Implemented a zero-dependency 512-bit fixed-point (`~154` decimal digits) pure-Rust Newton polisher (`rs/mp.rs`, `rs/m76.rs`) and polished both `V4_N1_S123` ($M_{76a}$) and `V4_N1_P2` ($M_{76b}$) to full 512-equation residuals **`10^(-152.62)`** and **`10^(-151.44)`** (`reduced_J_rk = 128/128`).
   - **Rigidity Proven to 150 Digits:** Perturbing a fixed gauge variable by `+1/256` and re-polishing leaves the $\mathrm{Spin}(8) \times (\mathbb{R}^\times)^{48}$-invariants $\lambda_k^2 = \|u_k\|^2\|v_k\|^2\|w_k\|^2$ invariant to `10^(-149.3)` and normalized Gram entries $G_U(i,j)^2$ invariant to `10^(-152.5)` — proving $\dim_{\text{mod}} = 0$ (isolated smooth points modulo $\mathrm{Spin}(8) \times (\mathbb{R}^\times)^{48}$).
   - **Orbit Separation:** $M_{76a}$ and $M_{76b}$ are **distinct** $\mathrm{Spin}(8) \times (\mathbb{R}^\times)^{48}$ orbits ($\max |\Delta \lambda^2| = 10^{2.64}$).
   - **154-Digit Pigeonhole-Safe PSLQ:** Self-tested on $\sqrt{2}$ (deg 2) and $\sqrt{2}+\sqrt{3}$ (deg 4) with a `+30`-digit pigeonhole margin (`res < 10^-120`). Neither $M_{76a}$ nor $M_{76b}$ admits a minimal polynomial of degree $\le 12$ and height $\le 10^{13}$ on $\lambda_k^2$, $\sum \lambda_k^2$, or $G_U^2$.
   - **100% Exact `checked_i128` Krawczyk Contraction Certificates (Zero Floating-Point Trust):** Both certified on the full 128-dimensional reduced square system (which implies `512/512` by exact $V_4$-equivariance):
     - $M_{76a}$ (`m76_s123_krawczyk_cert.txt`): `VERIFIED=true`, $K = 1.547 \times 10^{-3} < 1$, $\eta = 1.820 \times 10^{-9}$, $\rho = 5.960 \times 10^{-8}$.
     - $M_{76b}$ (`m76_p2_krawczyk_cert.txt`): `VERIFIED=true`, $K = 4.437 \times 10^{-3} < 1$, $\eta = 1.861 \times 10^{-9}$, $\rho = 5.960 \times 10^{-8}$.

2. **Track 2A — 516,096-Start $D_{24}(T_{\mathbb{O}})(\mathbb{R})$ Component Census (Waves 1, 2, 3, 8):**
   - Harvested **2,938 exact bounded $R=24$ hits** (`res_linf < 1e-10`, `max_tn < 25`), analyzed in parallel across 16 CPU cores (`11.49x–14.66x` effective parallelism).
   - **Brand-New 11-Modulus Component $M_{87}$ (`J_rk = 489/512`, `kern = 87`, `mod = +11`):** Discovered at ~100% convergence rate on mode-swap involutions `C2_RHO`, `C2_RM1`, `HURW_C2_RHO_MV`, and also hit by `C2_N1` (**2,523 hits**, `best_linf = 6.66e-16`, `min_tn = 2.030`).
   - **Complete 41-Orbit Rigid $M_{76}$ Census:** Across 131,072 deep starts on `V4_N1_S123` + `V4_N1_P2` with triality-invariant clustering, mapped **41 distinct rigid (`mod = 0`) $\mathrm{Spin}(8) \rtimes S_3^{\text{mode}}$ orbits** (lowest norm `min_tn = 2.629`, $\sum \lambda_k^2 = 2993.544$; all tested orbits have PSLQ degree $> 8$).
   - **Near-Miss Resolutions:** Cracked `C4_M1_P2` (`1/32,768` exact hit on $M_{77}$) and `C2_N1` (`1/16,384` exact hit on $M_{87}$); confirmed `HURW_V4_NV_S123` (`|G| = 8`) is `0/32,768`.
   - **Exact 5-Stratum Spectrum:** Every one of the 2,938 exact bounded $R=24$ hits belongs to `{M_76, M_77, M_82, M_87, M_89}` — **zero** hits in `M_78..81`, `M_83..86`, `M_88`, or `M_90+`.
   - **Quantified Symmetry Basin Amplification:** `16,384` unconstrained bounded-norm (`box = 10.0`) $R=24$ starts (`2.11` GPU-hours) produced **`0 / 16,384` hits** (`< 6 \times 10^{-5}` density), versus `>10,000x` hit-rate amplification under order-2 $\mathrm{Spin}(8)$/mode symmetry.

3. **Track 2B — Non-Monomial $\mathrm{Spin}(8)$ Subgroups (Hurwitz / $D_4$ $\mathbb{Z}[1/2]$ Isotopies, $C_5$, $D_5$, $A_4/2T$; Wave 3):**
   - Constructed and verified (`512/512` $T_{\mathbb{O}}$-invariant + exact $G$-equivariant via full-rank Reynolds pivot projection) **15 non-monomial subgroups**, including rational $\mathbb{Z}[1/2]$ Hurwitz Moufang isotopies $M_{u_3}$ (order 3), twisted Hurwitz real involution $N_v = S_{246} M_v$ (order 2, admitting real fixed terms for $R=23$), $A_4 = \langle M_{u_3}, M_{e_1}\rangle$, and real orthogonal $C_5, D_5$.
   - At $R=23$ (`HURW_C2_NV`, 6 ansatze, `24,576` starts): `5/6` classified as `BORDER_RANK_SWAMP` ($\alpha = 0.87..1.56$) and `1/6` `POSITIVE_FLOOR` (`0` exact hits).
   - At $R=24$ (12 ansatze, `86,016` starts): `502` exact hits (`M_87`: 474 on `HURW_C2_RHO_MV`; `M_89`: 27 and `M_82`: 1 on `HURW_C2_MV`).

4. **Track 3 — Direct Exact Real Border-Rank Attack $\underline{R}_{\mathbb{R}}(T_{\mathbb{O}}) \le 23$ & $\le 22$ (Waves 4–7, 9; 221,184 starts):**
   - Built **two independent RTX 4090 border-rank engines**, both calibrated to machine precision (`10^-15..10^-16`) at $\underline{R} = 24$ before running $r=23, 22$:
     - **Engine 3A (`rs/border.rs` + `oct_batch.cu`, `MAX_RANK=64`):** Exact Segre-tangent pairs ($d=1$, border rank 2 per pair) and osculating triples ($d=2$, border rank 3 per triple) with $F^{(0)} = 0$ identically. Calibration passed **3/3** (`linf = 7.77e-16 .. 2.67e-15`, `tn = 2.03 .. 3.72`).
     - **Engine 3B (`cuda/oct_border.cu` + `rs/border_joint.rs`):** Joint degree-1 Laurent-series solver for $(F^{(0)}(x_0) = 0, F^{(1)}(x_0, x_1, x_{\text{reg}}) = T_{\mathbb{O}})$ allowing arbitrary non-pairwise $s$-term cancellations. Calibration passed on `JOINT_V4_M1_S123_BR24_d1_s24` (5/2,048 non-trivial hits: `r0_inf = 3.33e-16`, `r1_inf = 1.11e-15`, `max_x = 1.83`, `x0 = 1.36`).
   - **Negative Result & Gauge-Escape Discovery:** Across **221,184 border-rank starts** (29 equivariant $r=23$ tangent/osculating templates, 4 unconstrained $r=23$ templates with `24,576` total starts across Waves 6 & 9, 12 equivariant $r=22/20$ templates, and 17 joint Laurent systems at $r=23, 22$), **zero** exact bounded real border-rank $\le 23$ decompositions were found.
   - Wave 5 exposed a crucial optimization pitfall in joint Laurent solvers: the scale symmetry $(t x_0, t^{-2} x_1)$ allows $F^{(0)}(t x_0) = t^3 F^{(0)}(x_0) \to 0$ artificially by pushing $x_1$ to the box wall (`max_x = 10.0`, `r1_inf ~ 2e-5`). Enforcing $8\times$ weighting on $F^{(0)}$ and `box = 4.0` in Wave 7 eliminated gauge escape and revealed hard positive floors (`r0_inf = 2.8e-2..5.9e-2`, `r1_inf = 3.1e-1..7.7e-1`) across all 17/17 joint systems.

---

## 1. Track 1: Exact Arithmetic, Orbit Separation & Certification of Rigid $M_{76}$

| Component | Source Ansatz | Red. $J$ Rank | Full-512 Err (512-bit `Fp`) | $\sum_{k=1}^{6} \lambda_k^2$ (30 digits) | PSLQ ($\deg \le 12$, $H \le 10^{13}$) | Exact `checked_i128` Krawczyk |
| :--- | :--- | :---: | :---: | :--- | :---: | :--- |
| **$M_{76a}$** | `V4_N1_S123_R24_6xfree_o4` | `128/128` | `10^(-152.62)` | `1357.389709861760360654646392` | None (`deg > 12` or $H > 10^{13}$) | **VERIFIED** ($K = 1.547 \times 10^{-3}$) |
| **$M_{76b}$** | `V4_N1_P2_R24_6xfree_o4` | `128/128` | `10^(-151.44)` | `2389.023785771811225418049918` | None (`deg > 12` or $H > 10^{13}$) | **VERIFIED** ($K = 4.437 \times 10^{-3}$) |

- **Orbit Comparison ($M_{76a}$ vs $M_{76b}$):** $\max |\lambda_1^2 - \lambda_2^2| = 10^{2.64}$, $\max |G_{U,1}^2 - G_{U,2}^2| = 10^{-0.56}$, $\max |G_{V,1}^2 - G_{V,2}^2| = 10^{-0.67}$.
- **Rigidity Verification:** Perturbing fixed gauge column 4 of $M_{76a}$ by $+1/256$ and re-polishing to `10^-152.7` yields $\max |\Delta \lambda^2| = 10^{-149.3}$ and $\max |\Delta G_U^2| = 10^{-152.5}$.
- **Artifacts:** `results/m76_track1_summary.json`, `results/m76_s123_krawczyk_cert.txt`, `results/m76_p2_krawczyk_cert.txt`.

---

## 2. Track 2: Complete $D_{24}(T_{\mathbb{O}})(\mathbb{R})$ Component Census & Non-Monomial $\mathrm{Spin}(8)$ Sweep

### 2.1 Discovered Smooth Components of $D_{24}(T_{\mathbb{O}})(\mathbb{R})$ (516,096 Total $R=24$ Starts)

| Stratum ID | $J_{\text{rk}} / 512$ | $\dim \ker J$ | Moduli ($\ker - 76$) | Total Exact Hits | Best `res_linf` | Min `max_tn` | Stabilizer Subgroups Observed | Notes |
| :--- | :---: | :---: | :---: | :---: | :---: | :---: | :--- | :--- |
| **$M_{76}$** | 500 | 76 | **0** | 110 | `1.89e-15` | `2.629` | `V4_N1_S123`, `V4_N1_P2` | **41 distinct rigid $\mathrm{Spin}(8)\rtimes S_3^{\text{mode}}$ orbits**; `M_76a`/`M_76b` Krawczyk-certified |
| **$M_{77}$** | 499 | 77 | **+1** | 76 | `1.11e-15` | `2.285` | `V4_M1_S123`, `V4_N1_S123`, `V4_N1_P2`, `C4_M1_P2` | Includes newly cracked `C4_M1_P2` |
| **$M_{82}$** | 494 | 82 | **+6** | 8 | `1.05e-15` | `1.996` | `C2_M1`, `HURW_C2_MV` | Also hit via non-monomial Hurwitz involution |
| **$M_{87}$** | 489 | 87 | **+11** | **2,523** | `6.66e-16` | `2.030` | `C2_RHO`, `C2_RM1`, `HURW_C2_RHO_MV`, `C2_N1` | **NEW component discovered in this campaign**; ~100% mode-swap basin |
| **$M_{89}$** | 487 | 89 | **+13** | 221 | `4.93e-16` | `1.699` | `C2_M1`, `HURW_C2_MV` | Largest positive-moduli smooth component |
| *Unconstrained* | — | — | — | **0 / 16,384** | — | — | `TRIVIAL` (`box = 10.0`, 2.11 GPU-h) | Basin density `< 6e-5` (`>10,000x` symmetry amplification) |

### 2.2 Non-Monomial $\mathrm{Spin}(8)$ Subgroups (Wave 3, 110,592 Starts)

- **15 verified non-monomial groups** (`results/nonmonomial_r23_wave03_nonmonomial.jsonl`, `results/nonmonomial_r24_wave03_nonmonomial.jsonl`):
  - **Rank 23 (`HURW_C2_NV`, 6 ansatze $\times$ 4,096 starts):** 5/6 `BORDER_RANK_SWAMP` (`res_l2 = 6.31e-3..8.85e-3`, $\alpha = 0.87..1.56$ under $B \in \{4, 8, 16, 32\}$), 1/6 `POSITIVE_FLOOR` (`9xfree_5xbal`, `2.53e-2`), 0 exact hits.
  - **Rank 24 (12 ansatze, 86,016 starts):** `HURW_C2_RHO_MV` hit $M_{87}$ (`474` hits, `1.11e-15`); `HURW_C2_MV` hit $M_{89}$ (`27` hits, `6.66e-16`) and $M_{82}$ (`1` hit); all higher-order Hurwitz groups (`HURW_C3_U3`, `HURW_V4_NV_S123`, `HURW_A4_U3_M1`, `HURW_S3_U3_S246`, etc.) returned `0` exact hits (and `HURW_V4_NV_S123` remained `0/32,768` in Wave 8 with `s2_iters = 1000`).

---

## 3. Track 3: Direct Real Border-Rank $\underline{R}_{\mathbb{R}}(T_{\mathbb{O}}) \le 23$ & $\le 22$ Summary

| Wave & Mode | Engine | Templates | Total Starts | Exact Hits | Best Residual (`l2` / `linf`) | GPU Time | Verdict |
| :--- | :--- | :---: | :---: | :---: | :--- | :---: | :--- |
| `wave04_border_cal` ($\underline{R}=24$) | 3A (`oct_batch.cu`) | 3 | 6,144 | **3 / 3** | `linf = 7.77e-16 .. 2.67e-15` | 240.7s | **CALIBRATION PASS** |
| `wave05_joint_cal` ($\underline{R}=24$) | 3B (`oct_border.cu`) | 3 | 6,144 | **1 / 3** (5 hits) | `r0=3.33e-16, r1=1.11e-15` | 169.7s | **CALIBRATION PASS** |
| `wave04_border_r23_sym` ($\underline{R}=23$) | 3A ($d=1, 2$) | 29 | 59,392 | 0 | `C2_N1` `l2=3.35e-3, linf=4.78e-4` | 1,219.9s | `NEAR_BOUNDARY` / `POSITIVE_FLOOR` |
| `wave06_border_r23_unc` ($\underline{R}=23$) | 3A Unconstrained | 4 | 8,192 | 0 | `UNC_19f_2t` `l2=3.22e-3, linf=4.93e-4` | 3,062.0s | `NEAR_BOUNDARY` (`tn=13.7`) |
| `wave09_deep_unc_border_r23` ($\underline{R}=23$) | 3A Unconstrained | 4 | 16,384 | 0 | `UNC_19f_2t` `l2=3.99e-3, linf=5.54e-4` | 6,135.3s | `NEAR_BOUNDARY` (`tn=11.6`) |
| `wave06_border_r22` ($\underline{R}=22, 20$) | 3A Equivariant | 12 | 49,152 | 0 | `C2_M1` `l2=5.58e-2`; `V4` `2.17` | 776.8s | Hard `POSITIVE_FLOOR` |
| `wave05_joint_r23` ($\underline{R}=23$, $w_0=1$) | 3B Joint Laurent | 10 | 20,480 | 0 | `r0~2e-3, r1~2e-5, max_x=10.0` | 1,803.4s | Gauge escape $(t x_0, t^{-2} x_1)$ |
| `wave07_joint_w0_r23` ($\underline{R}=23$, $w_0=8$) | 3B Anti-Escape | 10 | 40,960 | 0 | `r0=2.8e-2..5.0e-2, r1=3.1e-1..7.7e-1` | 2,155.0s | **10/10 Hard `POSITIVE_FLOOR`** |
| `wave07_joint_w0_r22` ($\underline{R}=22$, $w_0=8$) | 3B Anti-Escape | 7 | 14,336 | 0 | `r0=3.6e-2..5.9e-2, r1=4.7e-1..6.1e-1` | 766.7s | **7/7 Hard `POSITIVE_FLOOR`** |

---

## 4. Wave-by-Wave Resource Summary (`waves.jsonl`)

- **Total Wall Time:** `8.30` hours (`2026-12-16T00:16:46Z` – `08:34:41Z`)
- **Total Pure RTX 4090 GPU Time:** `28,321.9 s` (**`7.87` GPU-hours** at `~100%` SM utilization, `340–355 W`, `59–61 °C`, `< 4.6 GB / 24 GB` VRAM)
- **Total GPU Starts:** **`737,280`** (`516,096` Track 2 $R=24$/non-monomial + `221,184` Track 3 border-rank)
- **CPU Effective Parallelism:** `14.66x` (Wave 1) and `11.49x` (Wave 8) on 16 cores via `std::thread::scope`
- **Final System Health:** Disk `59%` (`107 GB` free), Inodes `3%` (`17M` free), RAM `53 GiB` available, GPU idle (`1 MiB`).

---

## 5. Exact Reproduction Commands

```bash
source code/env.sh
CARGO_TARGET_DIR=work/oct-4090/target cargo build --release --manifest-path code/oct_r23_spin8/Cargo.toml

# Track 1: 150-digit polish, orbit separation, 154-digit PSLQ, exact i128 Krawczyk for M_76a & M_76b
work/oct-4090/target/release/oct_r23_spin8 m76-analyze

# Track 2A: R=24 component census (weak-sym, unconstrained, and deep rigid/low-moduli)
work/oct-4090/target/release/oct_r23_spin8 census-r24 weak 4096 310000 wave01_weak 12.0
work/oct-4090/target/release/oct_r23_spin8 census-r24 unconstrained 16384 320000 wave02_unconstrained_16k 10.0
work/oct-4090/target/release/oct_r23_spin8 census-r24 deep 4096 450000 wave08_deep_r24 15.0

# Track 2B: Non-monomial Spin(8) (Hurwitz Z[1/2], C5, D5, A4/2T) at R=23 and R=24
work/oct-4090/target/release/oct_r23_spin8 nonmonomial-sweep 4096 340000 wave03_nonmonomial

# Track 3A & 3B: Exact real border-rank calibration + R_underline=23/22 sweeps
work/oct-4090/target/release/oct_r23_spin8 border-sweep cal 2048 360000 wave04_border_cal
work/oct-4090/target/release/oct_r23_spin8 border-sweep r23_sym 2048 370000 wave04_border_r23_sym
work/oct-4090/target/release/oct_r23_spin8 border-sweep r23_unc 4096 480000 wave09_deep_unc_border_r23
work/oct-4090/target/release/oct_r23_spin8 border-sweep r22 4096 410000 wave06_border_r22
work/oct-4090/target/release/oct_r23_spin8 border-joint cal 2048 380000 wave05_joint_cal
work/oct-4090/target/release/oct_r23_spin8 border-joint r23 4096 420000 wave07_joint_w0_r23
work/oct-4090/target/release/oct_r23_spin8 border-joint r22 2048 430000 wave07_joint_w0_r22
```

---

## 6. Recommended Next Steps

1. **Exact Rational / Low-Denominator Exploration of $M_{87}$ (`mod = +11`):** Like $M_{89}$ (`mod = +13`), $M_{87}$ is a large-modulus smooth component (`+11` moduli) that is *mode-symmetric* (`C2_RHO` / `C2_RM1` invariant!). Testing whether $M_{87}$ admits an even cleaner $\mathbb{Z}[1/2]$ or $\mathbb{Z}$ rational rank-24 octonion scheme (e.g., via $M_{87}$'s 11-dimensional moduli space) is a high-value arithmetic follow-up.
2. **Higher-Degree ($d \ge 3$) or Complex Border-Rank Investigation:** Since all degree-1 and degree-2 real border-rank $\le 23$ templates (both equivariant and unconstrained, `221k` starts) hit positive floors or boundary stalls while `C2_N1`/`HURW_C2_NV` show power-law norm blowup ($\alpha \approx 1.56..1.90$), the remaining open theoretical question is whether $\underline{R}_{\mathbb{R}}(T_{\mathbb{O}}) = 24$ (or requires degree $d \ge 3$ / complex cancellation).
