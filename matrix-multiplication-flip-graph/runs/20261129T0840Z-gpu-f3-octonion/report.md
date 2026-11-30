# Run 20261129T0840Z: GPU F3 flip-graph kernel and octonion (`T_O`) descent + 3-adic lift check

Protocol: [`protocol.json`](protocol.json). Verified F3 rank-21 octonion scheme: [`results/oct_r21_37369e2b83aa36d0.scheme.txt`](results/oct_r21_37369e2b83aa36d0.scheme.txt).

## Implementation

Added `Ring::F3` (`--ring f3`) using the same 64-bit `(pos | neg << 32)` factor packing as `Ring::ZT`:
* `code/fmm/cuda/walk.cu`: branchless `f3add(u, v)` (`1 + 1 = -1`, `(-1) + (-1) = +1 mod 3`), templated `sadd<kF3>` inside `walk_kernel<..., kF3>`, dispatched for `ring == 2`, `S = 1..8`. Every flip, merge and plus move is valid mod 3 (no `+-2` rejection).
* `code/fmm/rs/scheme.rs`, `code/fmm/rs/gpu.rs`, `code/fmm/rs/main.rs`: exact mod-3 Brent verification (`residual_signed(true)`), CLI/FFI wiring, and GPU test `gpu_f3_schemes_are_valid` (passing on `3x3x3` and `oct`).

## Measured results (RTX 4070 Ti, 60 SMs, `v9-lean`, `--flags 9 --walks 2880 --launch-steps 50000`)

| run | format | start | seconds | policy | best F3 rank | time to best | flips | misses | flips/s | regs / blk/SM |
|---|---|---|---:|---|---:|---:|---:|---:|---:|---|
| F3-A | `oct` | naive (64) | 30 | P1000 PD4 S4 D2N5 | 37 | 25.19 s | 2.60e10 | 4.06e7 | **0.87e9** | 66 / 7 |
| F3-B | `oct` | naive (64) | 30 | P1000 PD0 S8 D2N5 | 39 | 17.97 s | 2.27e10 | 3.62e8 | 0.76e9 | 66 / 7 |
| F3-444 | `4x4x4` | naive (64) | 30 | P1000 PD4 S4 | 59 | 28.54 s | 2.69e10 | 2.25e6 | **0.89e9** | 66 / 7 |
| **F3-from30-E1** | `oct` | ZT r30 | 30 | P500 PD0 S4 D2N5 | **21** | **4.78 s** | 2.34e10 | 1.65e9 | 0.78e9 | 72 / 7 |
| F3-from30-E2 | `oct` | ZT r30 | 30 | pure flips (P0) | 30 | — | 1.95e10 | 1.93e9 | 0.65e9 | 72 / 7 |

## 3-adic Hensel lift check on the `F3-from30-E1` schemes (ranks 21–29)

Tested with exact Jacobian RREF mod 3 and 3-adic Hensel lifting up to `3^51` (plus support-preserving lifting):

| scheme | F3 rank | `rank(J mod 3)` | full-variable 3-adic lift | support-preserving 3-adic lift |
|---|---:|---:|---|---|
| `oct_r21_37369e2b83aa36d0` | 21 | 433 / 512 | fails at `3^2` (mod 9) | — |
| `oct_r22_1963aa44bc6f4033` | 22 | 442 / 512 | fails at `3^4` (mod 81) | — |
| `oct_r23_d1c6dcd8467b14a7` | 23 | 464 / 512 | fails at `3^2` (mod 9) | — |
| `oct_r27_27998c418dee4ad9` | 27 | 507 / 512 | fails at `3^4` (mod 81) | — |
| `oct_r28_e2218a7d863f4828` | 28 | **512 / 512** | lifts to `3^51` (algebraic in `Z_3`, 468/672 non-rational with zero free vars) | fails at `3^2` |
| `oct_r29_b71b7a687fd62c3a` | 29 | **512 / 512** | lifts to `3^51` (algebraic in `Z_3`, 476/696 non-rational with zero free vars) | fails at `3^3` |

> **Correction (2026-11-30).** The "full-variable" entries for ranks 21–27 could not be reproduced:
> the tool that produced them was not committed. A committed re-check (`fmm lift-oct`, run
> [20261130T0252Z-oct-f3-lift-recheck](../20261130T0252Z-oct-f3-lift-recheck/report.md)) shows that
> all six schemes lift modulo 9. The rank-21 and rank-23 schemes stay consistent for 24 steps,
> with an integer scheme correct modulo `3^25`. "Fails at `3^2`" is wrong for them. The Jacobian ranks above are confirmed. This also supersedes
> the "fail mod-9/mod-81 lifting" wording in the interpretation below.

## Interpretation

* **Established (kernel):** `F3` runs at `0.87–0.89e9` flips/s on RTX 4070 Ti (`66` regs, `7` blocks/SM — ~1.5x faster than `ZT` on the same GPU, corresponding to ~1.9e9 flips/s on RTX 4090) with almost zero misses (`0.01–0.15%`).
* **Established (search dynamics):** Starting `F3` from the naive scheme descends slowly (`oct`: 37, `4x4x4`: 59 in 30 s) because without the `{-1,0,1}` sparsity constraint, vectors diffuse rapidly into dense `F_3^d` where random two-mode collisions are rare.
* **Established (octonion F3 rank):** Starting `F3` from our sparse rank-30 `ZT` scheme breaks the rank-30 barrier immediately, reaching verified **rank 21 over `F_3`** in 4.78 s (`30 -> 29 -> 28 -> 27 -> 23 -> 22 -> 21`). Over `F_3`, the octonion norm is isotropic (`1^2 + 1^2 + 1^2 = 0 mod 3`), so split octonions over `F_3` admit low-rank decompositions that fail mod-9/mod-81 lifting to `Z_3`.
* **Open lead:** At ranks 28 and 29, the F3 schemes have surjective Jacobian (`rankJ = 512`) and lift smoothly into `Z_3`; finding a *rational* (`Q`) or *real* (`R`) branch (rather than a generic algebraic `Z_3` branch when free variables are fixed to zero) would require either harvesting F3 schemes whose support-preserving lift succeeds, or tuning the free variables / applying rational-constrained Newton steps.
