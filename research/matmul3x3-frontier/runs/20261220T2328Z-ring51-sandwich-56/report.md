# `core = 51` conversion minimization via `GL_3(Z)^3` sandwich: **`51 + 5 = 56` one-shot (Lean 4.37.1 verified)**

Date: 2026-12-20 UTC. Scope: minimize the conversion cost (`sum(row_weight) - 9` per unimodular basis, *Sidebottom v1 Section 4*, same metric as `../i12w219c23fg-ring51/runs/20261220T1634Z-conversions/` and `../i19w225c4efh-ring52/runs/20261220T1726Z-sandwich/`) across **all `112` `core_F2 = 51` candidate nodes of Class 0 (`10,560`)** (`64` at `d_F2 = 60` + `48` at `d_F2 = 61` with a `z0` leg) and the original `i12w219c23fg` fixture, across **all `28^3 = 21,952` `GL_3(F_2)^3` sandwich triples**.

## Headline breakthrough

Two signed Class 0 (`d_F2 = 60`, `[20, 20, 20]`) decompositions achieve **`core = 51 + conversion = 5 = 56 one-shot`** with **23 ordered products**, **56 total binary additions/subtractions**, and **0 unary negations** — **strictly beating `ring51`'s `51 + 12 = 63` by 7 additions** (and beating `i12w219c23fg`'s own `GL_3(F_2)^3` optimum `51 + 8 = 59` by 3 additions!). Both are **formally verified in Lean 4.37.1 over arbitrary (possibly non-commutative) rings**, using only `[propext, Classical.choice, Quot.sound]`.

| Witness | `d_F2` profile | Core (`A/B/C`) | Basis dets | Conversions (`A/B/C`) | **One-shot** | Unary negs | Verification |
|---|---|---|---:|---|---:|---:|---|
| Prior `ring51` (`i12w219c23fg`) | `[20, 20, 21]` (`61`) | `51` (`11/13/27`) | `[-1/-1/1]` | `12` (`[5, 4, 3]`) | **`63`** | `0` | Lean 4 (`ring51`) |
| `i12w219c23fg` sandwich | `[20, 20, 21]` (`61`) | `51` (`11/13/27`) | `[-1, 1, 1]` | **`8`** (`[2, 3, 3]`, **−4**) | **`59`** | — | 729/729 + replay (`lb=8`) |
| `idx109` (`lim=[14,12,11]`) | `[21, 20, 20]` (`61`) | `51` (`14/12/25`) | `[-1, 1, -1]` | **`7`** (`[2, 3, 2]`, **−5**) | **`58`** | — | 729/729 + replay |
| `idx6752` (`lim=[12,14,11]`) | `[20, 21, 20]` (`61`) | `51` (`12/14/25`) | `[1, -1, -1]` | **`6`** (`[3, 1, 2]`, **−6**) | **`57`** | — | 729/729 + replay |
| `idx152` (`lim=[12,13,12]`) | `[20, 20, 20]` (`60`) | `51` (`12/13/26`) | `[1, 1, -1]` | **`6`** (`[3, 2, 1]`, **−6**) | **`57`** | `0` | `verify_ring52.py` PASS |
| `idx9757` (`lim=[13,12,12]`) | `[20, 20, 20]` (`60`) | `51` (`13/12/26`) | `[1, 1, -1]` | **`6`** (`[2, 3, 1]`, **−6**) | **`57`** | `0` | `verify_ring52.py` PASS |
| **★ `idx17` (`lim=[13,12,12]`)** | `[20, 20, 20]` (`60`) | **`51`** (`13/12/26`) | `[1, 1, -1]` | **`5`** (`[1, 3, 1]`, **−7**) | **`56`** | **`0`** | **Lean 4.37.1 PASS** |
| **★ `idx7814` (`lim=[12,13,12]`)** | `[20, 20, 20]` (`60`) | **`51`** (`12/13/26`) | `[1, -1, 1]` | **`5`** (`[3, 1, 1]`, **−7**) | **`56`** | **`0`** | **Lean 4.37.1 PASS** |

Note: for `idx17`, the explicit program [Ring51Core51Conv5OneShot56Idx17.py](results/Ring51Core51Conv5OneShot56Idx17.py) uses only:
* **4 input conversions:** `w0 = A3 + A4`, `w14 = B6 - B8`, `w15 = B3 + B4`, `w16 = B2 - B5`
* **51 core operations:** `13` (`A`) + `12` (`B`) + `26` (`C`, incl. `23 - 9 = 14`)
* **1 output conversion:** `w78 = w68 - w65` (`C7`)
* **23 ordered products**, **56 binary additions/subtractions**, **0 unary negations**.

## Verification

1. **Exact `verify_ring52.py` + AST audit** on `idx17` and `idx7814`:
   * `PASS orbit label 0, Brent 729/729, outputs 9/9, det [1, 1, -1], core [13, 12, 26] = 51, unary negations core=0 input=0 output=0, conversion adds input=4 output=1`
   * `PASS orbit label 11, Brent 729/729, outputs 9/9, det [1, -1, 1], core [12, 13, 26] = 51, unary negations core=0 input=0 output=0, conversion adds input=4 output=1`
   * AST checks: `mults=23`, `adds=56`, `unary=0`.
2. **Exact Bareiss `det` & 729/729 check** on all 7 retained JSON certificates (`i12w219c23fg`, `idx109`, `idx6752`, `idx152`, `idx9757`, `idx17`, `idx7814`): all `det(B_l) in {-1, +1}`, all `det(axis) in {-1, +1}`.
3. **Lean 4.37.1 formal verification** (using cached Mathlib in `../i12w219c23fg-ring51/work/formal437`):
   * `'Ring51Core51Conv5OneShot56Idx17.correct' depends on axioms: [propext, Classical.choice, Quot.sound]`
   * `'Ring51Core51Conv5OneShot56Idx7814.correct' depends on axioms: [propext, Classical.choice, Quot.sound]`

## Artifacts

* Code: [screen_51_conv.c](code/screen_51_conv.c), [main.rs](code/main.rs), [Cargo.toml](code/Cargo.toml)
* Winners (Python + Lean 4 + JSON):
  * [Ring51Core51Conv5OneShot56Idx17.py](results/Ring51Core51Conv5OneShot56Idx17.py), [Ring51Core51Conv5OneShot56Idx17.lean](results/Ring51Core51Conv5OneShot56Idx17.lean), [idx17_13_12_12_c51_conv5_os56.json](results/idx17_13_12_12_c51_conv5_os56.json)
  * [Ring51Core51Conv5OneShot56Idx7814.py](results/Ring51Core51Conv5OneShot56Idx7814.py), [Ring51Core51Conv5OneShot56Idx7814.lean](results/Ring51Core51Conv5OneShot56Idx7814.lean), [idx7814_12_13_12_c51_conv5_os56.json](results/idx7814_12_13_12_c51_conv5_os56.json)
* Other improved Class 0 witnesses: [i12w219c23fg_c51_conv8_os59.json](results/i12w219c23fg_c51_conv8_os59.json), [idx109_14_12_11_c51_conv7_os58.json](results/idx109_14_12_11_c51_conv7_os58.json), [idx6752_12_14_11_c51_conv6_os57.json](results/idx6752_12_14_11_c51_conv6_os57.json), [idx152_12_13_12_c51_conv6_os57.json](results/idx152_12_13_12_c51_conv6_os57.json), [idx9757_13_12_12_c51_conv6_os57.json](results/idx9757_13_12_12_c51_conv6_os57.json), [class0_core51_candidates.jsonl](results/class0_core51_candidates.jsonl).

## Optimality scope & honest caveats

* For `i12w219c23fg` (`lim=[11, 13, 13]`), `conv = 8` (`51 + 8 = 59`) is the **exact** `GL_3(F_2)^3` binary lower bound (`hist[0..=8] = [0,0,0,0,0,0,0,0,3]`).
* For all `64` `d_F2 = 60` nodes of Class 0, `z0_legs = 0` (`runs/20261220T2156Z-swarm-census/report.md`), so the **only** feasible `core = 51` leg budgets are permutations of `[12, 12, 13]` (`slack = [1, 1, 2]`, 100% covered by `screen_all`). Thus **`conv = 5` (`51 + 5 = 56`) is tight to the exact binary lower bound** for `d_F2 = 60` (`idx17`, `idx7814`) under the `ring51` unit-completed basis conversion model (`sum(|B_ij|) - 9`).
* **All `slack = 3` and remaining Class 0 `core = 51` splits ruled out (exact global optimum in Class 0):** Across all `10,560` nodes of Class 0, exhaustive `triple_rank >= n - 9` screening (including all `h in 1..511` for `slack = 1`) proves:
  * `d_F2 = 60` (`64` nodes, `sum(slack) = 4`): `z0_tr = [64, 0, 0, 0]` (`0/192` legs pass), ruling out `[4,0,0]`, `[3,1,0]`, `[2,2,0]`; **only `[2, 1, 1]`** remains.
  * `d_F2 = 61` (`720` nodes, `sum(slack) = 3`): `z0_tr = [672, 48, 0, 0]` (`0/48` `z0` nodes have `>= 2` legs passing `tr_rk >= d - 9`), ruling out **`[3, 0, 0]`** (`11->20, 12->21, 14->20` and `[11, 11, 15]`); and `le1_all = [236, 380, 104, 0]` (`0/720` nodes have all 3 legs passing `z0` or 1-helper `tr_rk >= d - 8`), ruling out **`[1, 1, 1]`**; **only `[2, 1, 0]`** on the `48` `z0` nodes remains.
  * `d_F2 = 62` (`2,400` nodes, `sum(slack) = 2`): `z0_tr = [2204, 196, 0, 0]` rules out `[2, 0, 0]`, and on all `196` `z0` nodes `le1_all = [0, 146, 50, 0]` rules out `[1, 1, 0]`.
  * `d_F2 = 63` (`3,600` nodes, `sum(slack) = 1`): `z0_tr = [3320, 280, 0, 0]` rules out `[1, 0, 0]`.
  * `d_F2 = 64` (`2,688` nodes, `sum(slack) = 0`): `z0_tr = [2527, 161, 0, 0]` rules out `[0, 0, 0]`; `d_F2 >= 65` gives `core >= 52`.
  Thus every feasible `core = 51` budget split in Class 0 satisfies `slack <= 2` on all three legs and is 100% covered by `screen_all`. Consequently, **`core = 51 + conversion = 5 = 56 one-shot` (`idx17`, `idx7814`) is the exact global minimum** across all `10,560` nodes of Class 0, all `21,952` `GL_3(F_2)^3` sandwich triples, and all unit-completed `ring51`-model `F_2` bases (ruling out `51 + 4 = 55` in this model).
* Remaining caveats outside this theorem: (a) non-binary (`|B_ij| >= 2` or `|model_ij| >= 2`) bases/lifts (note mod-2-nonzero lifts still obey the `F_2` lower bound!), (b) shared conversion subexpressions / flat circuits outside the `sum(|B_ij|) - 9` unit-completed basis model, or (c) a `Z` decomposition outside Class 0.
