# Ring-Valid 51-Addition Witness for Class `i12w219c23fg`

- **Status:** [Full tensor verification](runs/20261220T1624Z-tensor/report.md) passed on Lean 4.37.1 and 4.36.0. Rust orbits 4 and 16 attain 51 core additions with zero unary negations. Independent relation-rank checks exclude the other 30 orbits in the target-basis search.
- **One-shot:** [Conversion audit](runs/20261220T1634Z-conversions/report.md) establishes 5 + 4 + 3 = 12 conversions and 63 total additions for both fixed signed representatives under the unit-completed basis convention.
- **Primary Objective:** Resolve the `open (F_2 only)` status of 3x3x3 rank-23 HKS class `i12w219c23fg` (leg targets `[11, 13, 13]`, core addition count `51`) from `arXiv:2611.12907v1` (Sidebottom, *51 Additions for 3x3 Matrix Multiplication over Arbitrary Rings*).

## Historical model 12 search

Exhaustive ternary lifting over $\mathbb{F}_2 \to \mathbb{Z}_T$ (`fmm lift`) and full `kissat` sign-model enumeration yield **2,048** valid $\{0, \pm 1\}$ sign models, which collapse under gauge equivalence into **32** distinct sign orbits.

Signed basis-plus-chain minimization (`fbsmin`, `fbsloop.py`) tested orbits `0..12` against leg targets `[11, 13, 13]`:
- **Orbits `0..11` failed** (`0, 1, 3, 4, 6..11`: $A \ge 12$; `2, 5`: $B \ge 14$).
- **Model 12 succeeded (`11.9 s`):**
  - **$A$ leg:** `11` counted binary additions ($d=20$, floor-achieving leg; unimodular basis `det = -1`; minimized conversion cost **`5`**)
  - **$B$ leg:** `13` counted binary additions ($d=20$, tier 3 with 2 helpers; unimodular basis `det = -1`; unminimized `m12_B` basis has 2 unit + 7 non-unit rows, `11` naive additions)
  - **$C$ leg (Tellegen transpose):** `13 + (23 - 9) = 27` counted binary additions ($d=21$, tier 2 with 1 helper; unimodular basis `det = 1`; minimized conversion cost **`3`**)
  - **Total core binary additions:** `11 + 13 + 27 = 51` per recursive step, with **0 unary negations** inside the core circuit and **0 unary negations** in all 9 output expressions `c11..c33`.

Independent Python verification ([`verify_and_emit_lean.py`](code/verify_and_emit_lean.py)) confirms `0` errors across all 729 integer Brent equations, exact symbolic identity over the non-commutative word ring $\mathbb{Z}\langle A, B \rangle$ (9/9 matrix entries), and exact $2 \times 2$ block-matrix non-commutative multiplication, emitting the Lean 4 certificate [`Ring51_i12w219c23fg.lean`](code/Ring51_i12w219c23fg.lean) (279 lines, 101 wires).

## Repository Layout

- [Native Rust CPU search](code/ring51/README.md) — build, resume and verify on a CPU server. Historical model 12 maps to Rust orbit 16.
- [Orbit 4 explicit sign audit](runs/20261220T1617Z-signs/report.md) — 51 core binary additions and zero unary negations on the retained local witness.

- [GOAL.md](GOAL.md): Objective, constraints, and completion criteria.
- [input-manifest.json](input-manifest.json): Upstream inputs, pinned revisions, and fixture hashes.
- [reproduce.md](reproduce.md): Ordered build, search, verification, and Lean instructions.
- [code/verify_and_emit_lean.py](code/verify_and_emit_lean.py): Exact $\mathbb{Z}$ / $\mathbb{Z}\langle A, B \rangle$ verifier and Lean 4 emitter.
- [code/Ring51_i12w219c23fg.lean](code/Ring51_i12w219c23fg.lean): Generated Lean 4 proof over `[Ring R]`.
- [fixtures/](fixtures/): Exact $\mathbb{F}_2$ bit support (`i12w219c23fg.bits`) and lifted ternary scheme (`i12w219c23fg_zt.scheme.txt`).
- [runs/20261220T1535Z-model12-ring51/report.md](runs/20261220T1535Z-model12-ring51/report.md): Detailed run report, limitations, and next steps.
