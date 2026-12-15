# Exact Arithmetic Optimization of Rank-24 Octonion Multiplication on $M_{89}$ & Category-A Lean 4 Formal Proof

## 1. Objective & Headline Results

**Primary objective:** Audit the prime denominators of the explicit rational rank-24 Cayley–Dickson octonion multiplication scheme `octonion_r24_z30.txt` ($\mathbb{Z}[1/30]$, $\operatorname{lcm}\operatorname{den} = 216{,}000 = 2^6 \cdot 3^3 \cdot 5^3$) on the $M_{89}$ $\langle M_{e_1} \rangle$-stratum, optimize its arithmetic ring and integer coefficient bounds across 16 CPU cores in Rust/Rayon, and package the cleanest verified scheme as a **Category-A core Lean 4** formal proof ready for `machina-mundi`.

**Key Established Results:**
1. **Exact Congruence Obstruction Theorem on `D16(p, q)` (Phase 1):** On the entire 2-parameter rational family `D16(p, q)` + hyperbola `D8(t)` ($p = a_p/b_p$, $s = pq = a_s/b_s \in \mathbb{Q} \setminus \{0, \pm 1\}$), primitive-integer Orbit 0 weights obey exact closed forms:
   $$|w_{0,0}| = \frac{1}{8 a_p b_p a_s b_s}, \qquad |w_{0,2}| = \frac{1}{2(a_p^2 - b_p^2)(a_s^2 + b_s^2)}, \qquad |w_{0,3}| = \frac{1}{8 a_p b_p (a_s^2 - b_s^2)}.$$
   By Fermat's Little Theorem, $3 \mid a_p b_p (a_p^2 - b_p^2)$ and $5 \mid a_s b_s (a_s^2 - b_s^2)(a_s^2 + b_s^2) = a_s b_s (a_s^4 - b_s^4)$ for **every** coprime pair, and $8 \mid \operatorname{den}(w_{0,0})$. Hence **all three primes $\{2, 3, 5\}$ are algebraically forced** on the entire `D16(p, q)` family; $\mathbb{Z}[1/30]$ is the sharpest possible ring on this locus.
2. **104.2× Coefficient Reduction via Exact Diagonal Valuation Balancing (Phase 2):** Across `7,440` exact rational `(p, q, t, sgn_x)` evaluations in Rust/Rayon (`Effective Parallelism = 15.76/16`), `(p, q, t) = (3, 2/3, 1/2)` (and its 7 symmetry equivalents) achieves the global minimum $\operatorname{lcm}\operatorname{den} = 216{,}000$ on `D16(p, q) + D8(t)`. Exact per-term diagonal valuation balancing (`balance_diagonal_gauge`) preserves $\mathbb{Z}[1/30]$, $D = 216{,}000$, and $\mathrm{nnz} = 456$ while slashing $\max(|U|, |V|, |D \cdot W|)$ from **`15,625` down to `150`** ($\max|U| = 90$, $\max|V| = 150$, $\max|D \cdot W| = 125$).
   - **Promoted verified artifact:** [`results/octonion_r24_z30_balanced.txt`](results/octonion_r24_z30_balanced.txt) (`512/512`, `mismatches=0`, norm-verified by standalone Rust `verify-oct`, `code/verify_octonion_q.py`, and `catalog/verify.py oct 8`).
3. **Category-A Core Lean 4 Formal Proof Compiled & Axiom-Audited (Phase 3):**
   - **Artifact:** [`lean/OctR24Exact.lean`](lean/OctR24Exact.lean) + [`lean/AuditOctR24.lean`](lean/AuditOctR24.lean).
   - **Zero Mathlib**, zero `native_decide`, `sorry`, `axiom`, `extern`, or `implemented_by`.
   - Defines Cayley–Dickson octonion multiplication directly from quaternion doubling, proves the exact 512-entry `Int` identity $216000 \cdot T_{\mathbb{O}} = \sum_{r=0}^{23} u_r \otimes v_r \otimes w'_r$ purely by Lean 4 kernel reduction (`decide`), and proves `oct_bilinear_rank_le_24` over **any commutative ring $R$ in which $216000$ is invertible** (including $\mathbb{Z}[1/30], \mathbb{Q}, \mathbb{R}, \mathbb{C}$).
   - **Compiled with Lean 4.37.0 in `2.910s`**, axiom audit clean (`[propext, Classical.choice, Quot.sound]` only), and independently round-trip verified from Lean source by Rust `verify-lean-artifact`.

---

## 2. Phase 1 — Exact Prime-Factor Audit on $M_{89}$

Per-slice LCM denominators of the baseline `(3, 2/3, 1/2)` scheme:

| Slice | All 24 terms | `D16` block (16 terms) | `D8` block (8 terms) | Origin of primes |
| --- | --- | --- | --- | --- |
| 0, 1 | `48` ($2^4 \cdot 3$) | `48` ($2^4 \cdot 3$) | `1` | $8 a_p b_p a_s b_s = 48$ ($p=3, s=2$) |
| 2, 4 | `80` ($2^4 \cdot 5$) | `80` ($2^4 \cdot 5$) | `1` | $2(a_p^2 - b_p^2)(a_s^2 + b_s^2) = 80$ |
| 3 | `72` ($2^3 \cdot 3^2$) | `72` ($2^3 \cdot 3^2$) | `1` | $8 a_p b_p (a_s^2 - b_s^2) = 72$ |
| 5 | `8640` ($2^6 \cdot 3^3 \cdot 5$) | `720` ($2^4 \cdot 3^2 \cdot 5$) | `8640` ($2^6 \cdot 3^3 \cdot 5$) | `Op6` eigenvalues $7/30, -125/54$ + `Op7` $\pm 25/18$ |
| 6 | `2400` ($2^5 \cdot 3 \cdot 5^2$) | `1200` ($2^4 \cdot 3 \cdot 5^2$) | `32` ($2^5$) | Hyperbola $x = \frac{t^2+1}{2t}, y = \frac{t^2-1}{2t}$ at $t=1/2$ |
| 7 | `6000` ($2^4 \cdot 3 \cdot 5^3$) | `80` ($2^4 \cdot 5$) | `1500` ($2^2 \cdot 3 \cdot 5^3$) | 2D Gauss reduction of `Op7` eigenspaces |

We also discovered that the canonical hyperbola locus $t = \pm (p-1)/(p+1) = \pm 1/r$ makes both $\operatorname{disc}(\mathrm{Op}_7)$ and $\operatorname{disc}(\mathrm{Op}_6)$ exact rational squares for **every** rational $(p, q)$.

---

## 3. Phase 2 — 16-Core Rust/Rayon Arithmetic Optimization

All sweeps were executed in a self-contained Rust crate [`code/oct_r24_arith/`](../../code/oct_r24_arith/) (`cargo build --release`, 16-thread Rayon pool, seeds `200000+`).

### Summary of Measured 16-Core Runs

| Sub-step | Workload | Wall time | Sum CPU time | Effective Parallelism | Key Outcome |
| --- | --- | ---: | ---: | ---: | --- |
| **Step 2a (on-locus)** | `3,168` `(p, q, t, sgn_x)` (`h <= 24`, `rot <= 16`) | `0.733 s` | `11.547 s` | **`15.76 / 16`** | `500` exact 512/512 hits; min $D = 216{,}000$ ($\mathbb{Z}[1/30]$) |
| **Step 2a (off-locus)** | `4,272` general hyperbola `t = u/v` (`u,v <= 12`) | `0.512 s` | — | — | `2` hits (`p=5, q=4/15, t=2, 1/2`), $\mathbb{Z}[1/2730]$, $D=6{,}988{,}800$ |
| **Step 2b (gauge + rot)** | `|a|, |b| <= 50` + diagonal valuation balancing | `< 0.5 s` | — | — | $D = 216{,}000$ unimprovable; **`max_abs`: `15,625 -> 150` (104.2×)** |
| **Step 2c (`grass_d16_m1`)** | `128`-start LM `D8` completion on $\mathbb{Z}[1/6]$ `D16` | `0.233 s` | `3.511 s` | **`15.07 / 16`** | `23/128` exact hits (`res = 2.5e-15`); dyadic rank-4 corners rank-deficient |
| **Step 2c (`grass_d16_m2`)** | `128`-start LM `D8` completion on $\mathbb{Z}[1/2]$ `D16` | `0.221 s` | `3.317 s` | **`15.01 / 16`** | `22/128` exact hits (`res = 2.7e-15`), irrational slice weights |
| **Step 2c ($\mathbb{F}_5$ / $\mathbb{F}_3$)** | `256`-start `<M_{e1}>` 12-orbit good-reduction probe | `0.194 s` / `0.100 s` | `3.013 s` / `1.482 s` | **`15.53 / 16`** / **`14.82 / 16`** | `0/256` exact hits (`min_err = 260/512` mod 5, `180/512` mod 3) |

### Comparison: Baseline vs. Promoted Balanced Scheme

| Metric | Baseline `octonion_r24_z30.txt` | Promoted `octonion_r24_z30_balanced.txt` |
| --- | --- | --- |
| Ring | $\mathbb{Z}[1/30]$ (primes `{2, 3, 5}`) | $\mathbb{Z}[1/30]$ (primes `{2, 3, 5}`) |
| `lcm_den` ($D$) | `216,000` ($2^6 \cdot 3^3 \cdot 5^3$) | `216,000` ($2^6 \cdot 3^3 \cdot 5^3$) |
| `max|U|, max|V|` | `39, 39` | `90, 150` |
| `max|D * W|` | `15,625` | **`125`** |
| `max_abs = max(|U|, |V|, |D*W|)` | `15,625` | **`150` (104.2× smaller)** |
| `nnz` | `456` | `456` |
| Exact 512/512 + Norm Check | PASS (`mismatches = 0`) | PASS (`mismatches = 0`) |

### Step 2c Findings Outside `D16(p, q)`
- **`grass_d16_m1.txt` ($\mathbb{Z}[1/6]$ on slices 0..4, $D_{0..4}=12$) and `grass_d16_m2.txt` ($\mathbb{Z}[1/2]$ on slices 0..4, $D_{0..4}=16$)** prove that the `D16` sub-problem *outside* `D16(p, q)` has no prime-5 or prime-3 obstruction, and both admit 5-modulus continuous `D8` completions (`res ~ 2.5e-15`). On `grass_d16_m1`, the four exact dyadic rank-4 points `(±1/2, 0), (0, ±1/2)` on normals `(0,1,1), (0,1,-1), (1,0,-1)` produce rank-deficient `[M_plus, B_A, B_B]` systems for the third slice, leaving rational `D8` completions on $\mathbb{Z}[1/6]$ / $\mathbb{Z}[1/2]$ `D16` bases an open algebraic question.
- **`M_77` (`s123M1_6o4`, 1 modulus):** Its 6 orbit trilinear signatures sum to `64.00000000` (`[-50.5804, -0.3425, 13.4725, -7.3274, 89.6438, 19.1340]`) with no small-denominator rational match at the discovered point.

---

## 4. Phase 3 — Category-A Lean 4 Formal Proof Status

- **Toolchain:** Lean `4.37.0` / Lake `5.0.0`.
- **Files:**
  - [`lean/OctR24Exact.lean`](lean/OctR24Exact.lean) — self-contained core Lean 4 module (zero Mathlib, zero `native_decide`/`sorry`/`axiom`/`extern`/`implemented_by`).
  - [`lean/AuditOctR24.lean`](lean/AuditOctR24.lean) — axiom audit script.
- **Measured compilation & audit:**
  - `lean -o work/oct-cpu/lean-build/OctR24Exact.olean lean/OctR24Exact.lean` $\to$ **PASS in `2.910s` wall (`3.148s` user)**.
  - `LEAN_PATH=work/oct-cpu/lean-build lean lean/AuditOctR24.lean` $\to$ all three theorems (`oct_r24_int_identity`, `r24Eval_eq_D_mul_octMulR`, `oct_bilinear_rank_le_24`) depend **solely** on `[propext, Classical.choice, Quot.sound]`.
  - `oct_r24_arith verify-lean-artifact lean/OctR24Exact.lean` $\to$ **PASS** (Category-A token check + round-trip parse of `D, U_table, V_table, W_table` + `512/512` `BigRational` Cayley–Dickson & norm verification).

---

## 5. Reproduction Commands

```bash
# Build Rust crate (isolated target dir under work/oct-cpu/)
CARGO_TARGET_DIR="$PWD/work/oct-cpu/cargo-target" cargo build --release --manifest-path code/oct_r24_arith/Cargo.toml
BIN="$PWD/work/oct-cpu/cargo-target/release/oct_r24_arith"

# Reproduce & verify promoted balanced scheme
"$BIN" construct --p 3 --q 2/3 --t 1/2 --balance --out runs/20261216-octonion-r24-m89-arith-lean/results/octonion_r24_z30_balanced.txt
"$BIN" verify-oct runs/20261216-octonion-r24-m89-arith-lean/results/octonion_r24_z30_balanced.txt

# Re-run Phase 1 audit & Step 2a/2b 16-core Rayon sweep
"$BIN" audit-m89
"$BIN" sweep-pqt --max-h 24 --rot 16 --off-locus --out work/oct-cpu/step2a_rayon_results.json

# Regenerate, verify, compile, and axiom-audit Lean 4 Category-A proof
"$BIN" gen-lean runs/20261216-octonion-r24-m89-arith-lean/results/octonion_r24_z30_balanced.txt \
  --out-lean runs/20261216-octonion-r24-m89-arith-lean/lean/OctR24Exact.lean \
  --out-audit runs/20261216-octonion-r24-m89-arith-lean/lean/AuditOctR24.lean
"$BIN" verify-lean-artifact runs/20261216-octonion-r24-m89-arith-lean/lean/OctR24Exact.lean
mkdir -p work/oct-cpu/lean-build
lean -o work/oct-cpu/lean-build/OctR24Exact.olean runs/20261216-octonion-r24-m89-arith-lean/lean/OctR24Exact.lean
LEAN_PATH=work/oct-cpu/lean-build lean runs/20261216-octonion-r24-m89-arith-lean/lean/AuditOctR24.lean
```

---

## 6. Confidence, Limitations & Recommended Next Steps

- **Confidence:** **100% formal certainty** for $R_{\mathbb{Z}[1/30]}(T_{\mathbb{O}}) \le 24$ (kernel-checked in Lean 4.37.0 with standard axioms only, and independently verified in Rust `BigRational`) and **100% mathematical certainty** for the `{2, 3, 5}` congruence obstruction on `D16(p, q)`.
- **Limitations:** Eliminating primes `5` or `3` requires leaving `D16(p, q)`. While `grass_d16_m1` ($\mathbb{Z}[1/6]$) and `grass_d16_m2` ($\mathbb{Z}[1/2]$) prove that `D16` has no prime-5/3 obstruction on slices `0..4`, constructing an exact rational `D8` completion on them (or a general rational point on $M_{89}$ / $M_{77}$ outside `D16(p, q)`) remains open.
- **Recommended next step:** Upstream `lean/OctR24Exact.lean` into `machina-mundi/lean/OctonionMM/` as a Category-A theorem, and (for future arithmetic tightening) derive the exact symbolic conic/quartic rank-4 equations for `grass_d16_m2` ($\mathbb{Z}[1/2]$ `D16`) to search for rational `D8` points over $\mathbb{Z}[1/2]$ or $\mathbb{Z}[1/6]$.
