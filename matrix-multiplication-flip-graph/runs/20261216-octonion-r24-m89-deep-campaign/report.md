# Octonion Rank-24 Arithmetic Optimization & Category-A Lean 4 Campaign (`M_89`)

**Date:** 2026-12-16  
**Agent:** Agent 1 (`agent-cpu`, 16-core CPU-only server, 62 GiB RAM, Rust `1.100.1`, Lean `4.37.0`)  
**Workspace:** `rad/matrix-multiplication-flip-graph`  
**Language Stack:** 100% Rust (`code/oct_r24_arith/`) + Core Lean 4 (zero Python/Julia authored)

---

## 1. Executive Summary & Headline Result

Starting from the baseline rational rank-24 octonion multiplication over **`Z[1/30]`** (`octonion_r24_z30.txt`: `D = 216,000 = 2^6 * 3^3 * 5^3`, `max|U,V| = 39`, `max|D*W| = 15,625`, `nnz = 456`; balanced in the prior round to `max_abs = 150`), we executed an **8.04-hour wall-time / 128.29 CPU-hour** sustained 16-core Rust/Rayon campaign (**overall Effective Parallelism = `15.96 / 16`**, 99.7% core saturation) across the 15-dimensional `<M_{e1}>`-equivariant stratum `M_89` outside `D16(p, q)`.

### New Verified & Formally Certified Record

- **Scheme file:** [`results/octonion_r24_d8_Z1_6_D24.txt`](results/octonion_r24_d8_Z1_6_D24.txt)
- **Arithmetic ring:** **`Z[1/6]`** (**prime `5` completely eliminated**, beating `Z[1/30]`)
- **Cleared denominator:** **`D = lcm_den = 24 = 2^3 * 3`** (**9,000× smaller** than baseline `216,000`)
- **Integer coefficient height:** **`max|U| = 3`, `max|V| = 3`, `max|D*W| = 8`** (`max_abs = 8`, **18.75× smaller** than the balanced `150` and **1,953× smaller** than the original `15,625`)
- **Sparsity:** **`nnz = 338`** (**118 fewer nonzeros** than baseline `456`)
- **Triple Independent Verification:**
  1. Standalone Rust `verify-oct`: `rank=24 exact over Q (512/512 Cayley-Dickson + norm), mismatches=0, nnz=338, max_den=24, lcm_den=24, max_uv=3, max_dw=8`
  2. `code/verify_octonion_q.py`: `OK ... 512/512 Cayley-Dickson + norm, nnz=338, dens=[1, 3, 6, 8, 12, 24]`
  3. `catalog/verify.py oct 8`: `op=oct n=8 rank=24 naive=64 ring=Z[1/2*3] nnz=338 maxden=24 lcmden=24 mismatches=0`
- **Category-A Core Lean 4 Certification (ready for `machina-mundi`):**
  - Proof module: [`lean/OctR24Exact.lean`](lean/OctR24Exact.lean) (zero Mathlib, zero `native_decide`/`sorry`/`axiom`/`extern`/`implemented_by`)
  - Axiom audit: [`lean/AuditOctR24.lean`](lean/AuditOctR24.lean) — all 3 theorems (`oct_r24_int_identity`, `r24Eval_eq_D_mul_octMulR`, `oct_bilinear_rank_le_24`) depend **only** on `[propext, Classical.choice, Quot.sound]`
  - Lean `4.37.0` compilation time: **`2.93s` user** (`3.76s` wall on a loaded host)
  - Round-trip Rust `verify-lean-artifact`: **PASS** (`D = 24 = 2^3 * 3`, `512/512 + norm`, `mismatches = 0`)

| Metric | Original `octonion_r24_z30` | Balanced Prior Record | Wave 3 Record (`D48`) | Wave 4b Record (`D48`) | **Final Record (`D24`, Wave 6a)** |
| :--- | :---: | :---: | :---: | :---: | :---: |
| Ring | `Z[1/30]` | `Z[1/30]` | `Z[1/6]` | `Z[1/6]` | **`Z[1/6]`** |
| Primes inverted | `{2, 3, 5}` | `{2, 3, 5}` | `{2, 3}` | `{2, 3}` | **`{2, 3}`** |
| `D = lcm_den` | `216,000` (`2^6·3^3·5^3`) | `216,000` | `48` (`2^4·3`) | `48` (`2^4·3`) | **`24` (`2^3·3`)** |
| `max|U|, max|V|` | `39, 39` | `150, 150` | `4, 4` | `4, 6` | **`3, 3`** |
| `max|D*W|` | `15,625` | `150` | `8` | `8` | **`8`** |
| `nnz` | `456` | `456` | `354` | `338` | **`338`** |
| Lean 4 build time | — | `2.91s` | `3.01s` | `2.73s` | **`2.93s` user** |

---

## 2. Phase 0: Symbolic Geometry & Local Obstruction Analysis

Detailed in [`phase0_diagnostics.md`](phase0_diagnostics.md), exact symbolic reduction of the `D8` completion locus on `grass_d16_m2` (`Z[1/2]` on slices `0..4`) and `grass_d16_m1` (`Z[1/6]` on slices `0..4`) established:

1. **Exact Hilbert Symbol Obstruction on `grass_d16_m2`, slice normal `n = (0, 1, 1)`:**
   - The `8x8` slice determinant factors as an exact fourth power:
     `det(A(w)) = -(2 - 256 * (a^2 + 4ab + b^2))^4`.
   - Vanishing requires `128 * (a^2 + 4ab + b^2) = 1`, which is a conic with local Hilbert symbol `(3, 2)_3 = -1` (no `Q_3` points, hence **zero rational points** on the `n = (0, 1, 1)` slice).
2. **Complementary High-Dimensional Rank-4 Loci:**
   - `grass_d16_m2` admits continuous rank-4 slice loci of dimension `7` at `n = (0, 0, 1)` and dimension `4` at `n = (2, -1, ±2)`; `grass_d16_m1` admits dimension `8` at `n = (0, 1, 0)` and dimension `5` at `n = (1, 0, -1)`.
3. **Exact `F_3`-Rank Dichotomy Across 657 Ternary `D16` Bases (`audit-d16-f3`):**
   - Across all **655** uniquely harvested `alpha = 1` (`{-1, 0, 1}`) clean `D16` bases plus `grass_d16_m2` and `grass_d16_m1`, we observed a **100% exact 657-for-657 structural dichotomy**:
     - Every `lcm04 = 4` pure `Z[1/2]` base (`122/122`, plus `grass_d16_m2`) has **`rank_{F_3}(M_{0..7}) = 7`** (one linear dependency mod 3).
     - Every `lcm04 = 8` pure `Z[1/2]` base (`446/446`) has **`rank_{F_3}(M_{0..7}) = 8`** (3-unimodular).
     - Every `lcm04 = 12` `Z[1/6]` base (`87/87`, plus `grass_d16_m1`) has **`rank_{F_3}(M_{0..7}) = 7`**.

---

## 3. Structural Findings on `Z[1/2]` vs. `Z[1/6]`

1. **Why `Engine B-D8` broke through:** Locking the `D16` block (`128/192` `(U, V)` entries) to exact ternary `Z[1/2]` bases reduced the nonlinear snapping problem to 100 variables on a 5-dimensional `D8` submanifold (`res < 1e-11`), enabling `2.45M` starts and `425k` converged `D8` completions.
2. **Sharp Contrast Between `lcm04 = 8` (`rank_{F_3} = 8`) and `lcm04 = 4` (`rank_{F_3} = 7`):**
   - **559,135 starts** (`92,984` converged `D8`) strictly on the `193` 3-unimodular `lcm04 = 8` bases (Wave 4a) produced **0 exact rational snaps** (`max_d8_uv_snap = 39/64`).
   - By contrast, the `lcm04 = 4` (`rank_{F_3} = 7`) bases produced **28 independent exact rational 24-term schemes** across **11 distinct `Z[1/2]` `D16` bases** (`#98, #41, #30, #82, #53, #27, #10, #6, #89, #50, #23`, plus `grass_d16_m2` itself):
     - **11 hits** at **`Z[1/6]`, `D = 24 = 2^3 * 3`, `max|U,V| = 3`, `max|D*W| = 8`, `nnz = 338`**
     - **12 hits** at **`Z[1/6]`, `D = 48 = 2^4 * 3`, `max_abs = 8`, `nnz ∈ {338, 346, 354}`**
     - **5 hits** at **`Z[1/30]`, `D = 120 = 2^3 * 3 * 5`, `max_abs = 9`, `nnz = 346`**
3. **Origin of the Single Remaining Factor of `3`:**
   - In both `octonion_r24_d8_Z1_6_D48.txt` and `octonion_r24_d8_Z1_6_D24.txt`, **all four `D8` orbits (orbits 8..11) are already pure `Z[1/2]`** once primitive `gcd = 3` factors are pulled out of `u` or `v`, and **slices `0..4` and `6` are pure `Z[1/2]`** (`w[k][0..4, 6] ∈ {-1/8, 0, 1/8}`).
   - The **sole** factor of `3` appears in `w_{0..7}[5]` and `w_{0..7}[7]` (`1/24, 1/12, 1/6, -5/24`) when solving `M_{0..7} w_{0..7}[s] = T_s - D8_s` against the `rank_{F_3} = 7` `D16` block.
   - Across `28` exact `D8` snaps and `3,876` exact 15D `M_89` manifold snaps (Waves 5a & 7b, including large tangent kicks `0.8..2.2` from `D = 24`), **zero** schemes eliminated prime `3` to reach `Z[1/2]`. Whether a rational `Z[1/2]` point exists elsewhere on `M_89` (e.g., on higher-height `rank_{F_3} = 8` `D16` bases or non-`D16`-split `M_89` branches) remains open; we do **not** claim an unconditional impossibility proof over all of `M_89`, only that the entire ternary `lcm04 = 4` family and local `M_89` basins consistently stabilize at `Z[1/6], D = 24`.

---

## 4. Wave-by-Wave Telemetry (`waves.jsonl`)

| Wave | Engine | Target / Config | Wall (s) | CPU (s) | Eff. Par. | Key Outcome |
| :--- | :--- | :--- | ---: | ---: | ---: | :--- |
| `phase0` | Symbolic geom | `grass_d16_m2`, `m1` | `0.64` | `9.60` | `15.00/16` | Proved `(3,2)_3 = -1` obstruction on `n=(0,1,1)` |
| `wave01a_B_z2` | Engine B (15D) | `Z[1/2]`, `961` trajs | `1,502.03` | `23,974.02` | `15.96/16` | `max_uv_snap = 178/192`, `tot = 262/288` |
| `wave01b_A_a1` | Engine A | `alpha=1`, `5.14B` evals | `975.08` | `15,570.52` | `15.97/16` | Harvested **`286`** clean `D16` (`243` `Z[1/2]`, `43` `Z[1/6]`) |
| `wave01c_C_f5` | Engine C (`F_5`) | `8.18B` `F_5` steps | `900.00` | `14,370.66` | `15.97/16` | `min_fp_err = 32/192`, `0` hits |
| `wave02_screen286` | `screen-d16` | `286` bases | `2.52` | `38.06` | `15.12/16` | **`252/286`** (88.1%) extend continuously to R24 |
| `wave02a_B_z6` | Engine B (15D) | `Z[1/6]`, `1,071` trajs | `1,802.47` | `28,765.55` | `15.96/16` | `max_uv_snap = 89/192` |
| `wave02b_B_z2` | Engine B (15D) | `Z[1/2]`, `846` trajs | `1,502.12` | `23,976.26` | `15.96/16` | `max_uv_snap = 159/192`, `tot = 253/288` |
| `wave02c_C_f3` | Engine C (`F_3`) | `15.66B` `F_3` steps | `900.00` | `14,373.35` | `15.97/16` | `min_fp_err = 16/192`, `0` hits |
| `wave03a_Bd8_z2` | Engine B-D8 | `288` bases, `423.6k` starts | `2,700.08` | `43,116.30` | `15.97/16` | **RECORD:** `Z[1/6], D=48, max_abs=8, nnz=354` (3 hits) |
| `wave03b_A_a2` | Engine A | `alpha=2`, `6.22B` evals | `1,170.07` | `18,686.09` | `15.97/16` | `0` exact `D16` (`alpha=1` vastly superior) |
| `wave04a_Bd8_z2_f3full` | Engine B-D8 | `193` `rank_F3=8`, `559.1k` starts | `3,600.07` | `57,476.81` | `15.97/16` | `0` snaps (`max_d8_uv = 39/64`); `lcm04>=8` barrier |
| `wave04b_Bd8_lcm4_z2` | Engine B-D8 | `51` `lcm04=4`, `188.9k` starts | `1,200.08` | `19,158.69` | `15.97/16` | **RECORD:** `Z[1/6], D=48, max_abs=8, nnz=338` |
| `wave05a_B_z2_from_D48` | Engine B (15D) | `4,000` trajs from `D48` | `2,217.09` | `35,147.20` | `15.85/16` | `3,147` exact snaps (all in `D48, nnz=338` basin) |
| `wave05b_A_a1_harvest` | Engine A | `alpha=1`, `6.22B` evals | `1,170.06` | `18,684.94` | `15.97/16` | Harvested **`369`** more (`655` total, `122` `lcm04=4`) |
| `wave06a_Bd8_merged_lcm4_z2` | Engine B-D8 | `123` `lcm04=4`, `571.1k` starts | `3,600.07` | `57,469.78` | `15.96/16` | **FINAL RECORD:** **`Z[1/6], D=24, max|U,V|=3, nnz=338`** (6 hits) |
| `wave06b_Bd8_merged_lcm4_z6` | Engine B-D8 | `123` `lcm04=4`, `185.6k` starts | `1,200.08` | `19,158.13` | `15.96/16` | `max_d8_uv = 62/64`, `0` snaps (`target=2` superior) |
| `wave07a_Bd8_merged_lcm4_z2` | Engine B-D8 | `123` `lcm04=4`, `524.9k` starts | `3,300.08` | `52,689.73` | `15.97/16` | `16` exact snaps (`5` at `D=24`, `6` at `D=48`, `5` at `D=120`) |
| `wave07b_B_z2_large_kick` | Engine B (15D) | `1,435` trajs, large kick `D24` | `1,202.43` | `19,178.86` | `15.95/16` | `729` exact snaps, `0` beating `D=24, nnz=338` |
| **TOTAL** | **All Engines** | **18 runs across 7 waves** | **`28,944.97s` (`8.04h`)** | **`461,844.55s` (`128.29h`)** | **`15.96 / 16`** | **9,000× `D` reduction, `Z[1/6]` Lean 4 certified** |

---

## 5. Reproduction & Verification Commands

All verification and Lean generation commands run directly from `matrix-multiplication-flip-graph/`:

```bash
# 1. Build the self-contained Rust crate
CARGO_TARGET_DIR="$PWD/work/oct-cpu/cargo-target" \
  cargo build --release --manifest-path code/oct_r24_arith/Cargo.toml

BIN="$PWD/work/oct-cpu/cargo-target/release/oct_r24_arith"
SCH="runs/20261216-octonion-r24-m89-deep-campaign/results/octonion_r24_d8_Z1_6_D24.txt"
LEAN="runs/20261216-octonion-r24-m89-deep-campaign/lean/OctR24Exact.lean"
AUD="runs/20261216-octonion-r24-m89-deep-campaign/lean/AuditOctR24.lean"

# 2. Independent exact Rust verification (512/512 Cayley-Dickson + norm)
"$BIN" verify-oct "$SCH"

# 3. Cross-check with legacy repo verifiers
python3 code/verify_octonion_q.py "$SCH"
python3 catalog/verify.py oct 8 "$SCH"

# 4. Regenerate and round-trip verify the Category-A core Lean 4 proof
"$BIN" gen-lean "$SCH" --out-lean "$LEAN" --out-audit "$AUD"
"$BIN" verify-lean-artifact "$LEAN"

# 5. Compile with core Lean 4 (zero Mathlib) and audit axioms
mkdir -p work/oct-cpu/deep-m89/lean-build
lean -o work/oct-cpu/deep-m89/lean-build/OctR24Exact.olean "$LEAN"
LEAN_PATH=work/oct-cpu/deep-m89/lean-build lean "$AUD"
```

---

## 6. Recommended Next Steps

1. **Immediate `machina-mundi` Integration:** Drop [`lean/OctR24Exact.lean`](lean/OctR24Exact.lean) directly into `machina-mundi/lean/OctonionMM/` to establish `rank(T_O) <= 24` over **`Z[1/6]`** (`D = 24`, `max|U,V| = 3`, `max|W'| = 8`, `nnz = 338`) in `< 3s` with zero Mathlib.
2. **Targeted Investigation of the Remaining Factor of `3`:** Perform a symbolic algebraic study of the `rank_{F_3}(M_{0..7}) = 7` null-vector on base #30 (`octonion_r24_d8_Z1_6_D24.txt`) to determine whether `v_3(D) >= 1` is a provable mod-3 obstruction on the entire `lcm04 = 4` `D16` family, or whether a `GL_8(Z)` / `Spin(8)` gauge change outside `<M_{e1}>` can lift `rank_{F_3}` to 8 while keeping `D8` rational over `Z[1/2]`.
