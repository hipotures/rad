# Reproduction Instructions

## Prerequisites

1. **Repository build (`fmm` CLI, CPU-only):**
   From `matrix-multiplication-flip-graph/code/fmm/`:
   ```bash
   cargo build --release --no-default-features --bin fmm
   ```
2. **SAT solver & upstream tools:**
   - `kissat` (`kissat 4.0.4-1` used here) on `PATH`
   - Clone upstream `gsidebottom/logic` at pinned commit `cf93ec591556faab6d5d651b8ddb3e800184a323`:
     ```bash
     git clone https://github.com/gsidebottom/logic /tmp/sidebottom-logic
     git -C /tmp/sidebottom-logic checkout cf93ec591556faab6d5d651b8ddb3e800184a323
     ```
3. **Standalone `fbsmin` binary (if Cargo build of full repo needs minimal dependencies):**
   Compile `/tmp/sidebottom-logic/src/bin/fbsmin.rs` with `rayon = "1"` against `cargo build --release` (built here to `/tmp/fbsmin_pkg/target/release/fbsmin` in `4.63 s`).
4. **Python 3.10+** (standard library only needed for `code/verify_and_emit_lean.py`).

## 1. Verify Retained Fixtures and Run Independent Verification (Seconds)

From `research/i12w219c23fg-ring51/`:

```bash
python3 code/verify_and_emit_lean.py
```

Expected key checks and output:
- `A: det(basis)=-1, chain_adds=11`
- `B: det(basis)=-1, chain_adds=13`
- `C: det(basis)=1, chain_adds=13`
- `sigma negative products: 8/23`
- `Core binary adds: 11 + 13 + 27 = 51 (0 unary negations in core)`
- `Word-ring Z<A,B> check: PASS (9/9 entries exact)`
- Rewrites `code/Ring51_i12w219c23fg.lean` (`279 lines, 101 wires`).

To verify the retained ternary scheme with `fmm verify`:

```bash
../../matrix-multiplication-flip-graph/work/builds/cargo-v25/release/fmm verify \
  --scheme fixtures/i12w219c23fg_zt.scheme.txt
```

## 2. Regenerate the Sign-Model Witness Search (CPU, ~1h 41m on 8 cores)

Using `/tmp/sidebottom-logic/matmul/fbsloop.py` on `fixtures/i12w219c23fg.bits` with leg targets `[11, 13, 13]` (`kissat` limit `4096` finds `128` raw models here / `32` gauge-distinct orbits; full `kissat` exhaustive count is `2048` models / `32` gauge-distinct orbits):

```bash
python3 /tmp/sidebottom-logic/matmul/fbsloop.py \
  --bits fixtures/i12w219c23fg.bits \
  --targets 11 13 13 \
  --jobs 8 \
  --out-dir /tmp/fbs_i12w_repro
```

Model 12 solves in `11.9 s` (`A: 0.2 s`, `B: 11.0 s`, `C: 0.7 s`), producing `m12_{A,B,C}.slegs`.

## 3. Minimize Conversion Costs

```bash
fbsmin runs/20261220T1535Z-model12-ring51/results/m12_A.slegs --min-basis-at 11
fbsmin runs/20261220T1535Z-model12-ring51/results/m12_C.slegs --min-basis-at 13
```

Expected output: `conversion cost 5` (`0.4 s`, `CERT-OK`) for `A` and `conversion cost 3` (`39.3 s`, `CERT-OK`) for `C`. Note that `m12_B.slegs --min-basis-at 13` timed out at `60 s` in the recorded run.

## 4. Optional External Lean 4 Compilation

`lean` / `lake` are not installed on the execution host. Copy `code/Ring51_i12w219c23fg.lean` into a Mathlib-enabled Lean 4 workspace (such as `/tmp/sidebottom-logic`) and run `lake build` to machine-check `Ring51I12w219c23fg.correct` and `Ring51I12w219c23fg.rank23_add51_scheme_eq_mul`.
