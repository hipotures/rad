# Run Report: `20261220T1535Z-model12-ring51` (`i12w219c23fg` Ring-Valid 51-Addition Witness)

## Objective

Determine whether the 3x3x3 rank-23 HKS equivalence class `i12w219c23fg`, classified as `open (F_2 only)` with target leg chain counts `[11, 13, 13]` in `arXiv:2611.12907v1`, admits a ring-valid straight-line program over arbitrary non-commutative rings `R` achieving **51** counted binary additions per recursive step.

## Methodology

1. **Ternary Lifting (`F2 -> Z_T`):** Verified the C-transposed $\mathbb{F}_2$ support from `gsidebottom/logic` (`cf93ec591556faab6d5d651b8ddb3e800184a323`) against `frontier616.list` line 22 (`i12w219c23fg-000`, `0` bit mismatches) and `fmm verify`. Lifted via `fmm lift --hensel --attempts 64` in `0.001 s` (`vars=114, equations=123, dim=11, best_violations=0, exhaustive=true`).
2. **Sign-Model Enumeration (`kissat 4.0.4-1`):** Enumerated ternary $\{0, \pm 1\}$ sign assignments with `kissat`: `2,048` valid `Z_T` models exist in total (`limit=4096`), collapsing under gauge equivalence to `32` distinct gauge orbits. (`fbsloop.py`'s `128`-model batch also covers all `32` gauge orbits.)
3. **Signed Basis + Addition-Chain Search (`fbsloop.py` + `fbsmin`, 8 CPU cores, `1h 41m 10s`):** Searched orbits `0..31` sequentially for `(A <= 11, B <= 13, C <= 13)`.
4. **Basis Conversion Minimization (`--min-basis-at`):** Ran `fbsmin --min-basis-at` on the winning Model 12 legs (`60 s` budget per leg).
5. **Independent Verification & Lean 4 Emission (`code/verify_and_emit_lean.py`):** Independently checked exact $\mathbb{Z}$ Brent equations, unimodular basis determinants, unary negation counts, and symbolic equality in the non-commutative word ring $\mathbb{Z}\langle A, B \rangle$, and emitted `code/Ring51_i12w219c23fg.lean`.

## Results & Measurements

| Orbit / Model | Outcome | Runtime | Details |
|---|---|---|---|
| `0, 1, 3, 4, 6..11` | Rejected | — | $A$ minimum chain adds $\ge 12 > 11$ |
| `2, 5` | Rejected | — | $B$ minimum chain adds $\ge 14 > 13$ (`m2_B.slegs`, `m5_B.slegs` saved) |
| **Model 12** | **RING-VALID (`51` adds)** | **`11.9 s`** | **`A=11` (`0.2 s`), `B=13` (`11.0 s`), `C=13` (`0.7 s`)** |

### Model 12 Details (`CERT-OK`)

- **Leg $A$ (`results/m12_A.slegs`, `results/m12_A_minconv.log`):**
  - `d = 20`, **`chain_adds = 11`** (tier 1 signed, `17,150` unimodular bases checked in `0.2 s`), `det(basis) = -1`.
  - `--min-basis-at 11` (`0.4 s`, `CERT-OK`): **conversion cost `5`** (`6` unit rows + `3` non-unit basis rows).
- **Leg $B$ (`results/m12_B.slegs`, `results/m12_B_minconv.log`):**
  - `d = 20`, **`chain_adds = 13`** (tier 3 signed with `2` helpers in `11.0 s`), `det(basis) = -1`.
  - `--min-basis-at 13` hit the `60 s` timeout (`m12_B_minconv.log` is empty). In the original `m12_B` basis from `run.log`, `2` basis rows are unit rows and `7` are non-unit (`11` naive additions; reducible via shared subexpressions such as `b22 - b32`).
- **Leg $C$ (`results/m12_C.slegs`, `results/m12_C_minconv.log`):**
  - `d = 21`, **`chain_adds = 13`** (tier 2 signed with `1` helper in `0.7 s`), `det(basis) = 1`.
  - `--min-basis-at 13` (`39.3 s`, `CERT-OK`): **conversion cost `3`** (`6` unit rows + `3` non-unit basis rows).
  - Transposed core additions: `13 + (23 - 9) = 27`.
- **Total Counted Recursive Step Additions:** `11 + 13 + 27 = 51`.

### Independent Symbolic & Algebraic Verification

Executed via `python3 code/verify_and_emit_lean.py`:
- `729` Brent equations over $\mathbb{Z}$: **`0` errors** (`8/23` products carry negative outer signs absorbed into the output chain without extra unary operations).
- Core circuit unary negations: **`0`** across all `51` binary `+`/`-` operations (`11 + 13 + 27`).
- Output basis adjoint signs: `[1, 1, 1, 1, 1, 1, -1, 1, 1]`; output conversion expressions `c11..c33` all have **`0` unary negations** (`c11 = z20 - z22`, `c12 = z13`, `c13 = z24`, `c21 = z21`, `c22 = z26`, `c23 = z17`, `c31 = z22`, `c32 = z16 - z13`, `c33 = z17 + z19`).
- Non-commutative word ring $\mathbb{Z}\langle A, B \rangle$: **`PASS` (`9/9` entries exact)**.
- Earlier direct Python test on non-commutative $2 \times 2$ block matrices: exact (`True`).

## Limitations & Open Follow-Ups

1. **Lean 4 Compilation Not Executed Locally:** `code/Ring51_i12w219c23fg.lean` (`279` lines, `101` wires) is structurally complete against Mathlib's `noncomm_ring` tactic, but `lean` / `lake` are not installed on this host, so machine compilation has not yet been run here.
2. **Conversion Cost on $B$ and Remaining Orbits `13..31`:** `m12_B.slegs --min-basis-at 13` timed out at `60 s`, and orbits `13..31` were skipped once Model 12 succeeded. A longer timeout on `m12_B` or sweeping orbits `13..31` could determine whether `i12w219c23fg` matches or beats the table's `56` one-shot record (`51 + 5` conversions).
