# Re-check of 3-adic lifting of the octonion F3 schemes

**Question.** The run [20261129T0840Z-gpu-f3-octonion](../20261129T0840Z-gpu-f3-octonion/report.md)
reported that the F3 schemes of ranks 21 and 23 "fail at 3^2 (mod 9)" under a
"full-variable 3-adic lift", and ranks 22 and 27 at 3^4. The octonion paper
(conjectures, paper 6, commit e6c6fa9) turned this into "the schemes of ranks
21 and 23 have no lift even modulo 9". The tool behind that table was never
committed, so the claim could not be reproduced.

**Method.** New subcommand `fmm lift-oct FILE [STEPS]`
([code/fmm/rs/octlift.rs](../../code/fmm/rs/octlift.rs)). It builds `T_O` by
Cayley–Dickson doubling, takes all `24r` coordinates as unknowns, and at step
`s` solves `J(x mod 3)·δ ≡ −F(x)/3^s (mod 3)` by row reduction. Free variables
are set to 0, and `F(x) ≡ 0 (mod 3^s)` is re-checked on the integer vector at
every step. Step 1 is an exact criterion for the existence of *any* lift
modulo 9. A failure at a later step refutes only this path. Run on the six
schemes of the original table (24 steps).

**Results** ([results/lift-oct.txt](results/lift-oct.txt)).

| scheme | rank | rank(J mod 3) | original report | this check |
|---|---:|---:|---|---|
| oct_r21_37369e2b83aa36d0 | 21 | 433 / 512 | fails at 3^2 | **consistent for 24 steps; integer scheme correct mod 3^25** |
| oct_r22_1963aa44bc6f4033 | 22 | 442 / 512 | fails at 3^4 | lifts mod 9; path stops at step 2 (3^2 → 3^3, 56 inconsistent rows) |
| oct_r23_d1c6dcd8467b14a7 | 23 | 464 / 512 | fails at 3^2 | **consistent for 24 steps; integer scheme correct mod 3^25** |
| oct_r27_27998c418dee4ad9 | 27 | 507 / 512 | fails at 3^4 | lifts mod 9; path stops at step 2 (3 inconsistent rows) |
| oct_r28_e2218a7d863f4828 | 28 | 512 / 512 | lifts to 3^51 | consistent for 24 steps (agrees) |
| oct_r29_b71b7a687fd62c3a | 29 | 512 / 512 | lifts to 3^51 | consistent for 24 steps (agrees) |

**What these results show.**
* *Established:* the rank-21 and rank-23 schemes **do** lift modulo 9; a lifted integer vector
  satisfies all 512 equations modulo 3^25. The "fails at 3^2" entries of the original
  report are wrong for these two schemes. The Jacobian ranks of the original report are reproduced exactly.
* *Established:* every scheme in the table lifts modulo 9. The failure points reported for ranks
  22 and 27 do not match the zero-free-variable path used here; the original path is unknown.
* *Not established:* a lift to `Z_3`. The Jacobian is rank-deficient at ranks 21–27, so Hensel's
  lemma does not apply, and 24 consistent steps are evidence, not proof. Over `Q_3` the norm form
  is isotropic (any form in ≥ 5 variables), so the algebra is split there too.
  A rank-21 decomposition over `Q_3` is therefore plausible. It remains a **hypothesis**.
* *Not established:* a rational lift of any of these schemes.

**Consequences.** Paper 6 was corrected before release (conjectures commit e23087e).
It now states the mod-3^25 measurement and leaves 3-adic/rational lifts open.
The original report carries a pointer to this correction.

**Reproduce.**
```bash
cd code/fmm && cargo build --release --no-default-features
for f in ../../runs/20261130T0252Z-oct-f3-lift-recheck/results/schemes/*.txt; do
  target/release/fmm lift-oct "$f" 24; done
```
Runtime is about 1 s per scheme on one core.

**Next step (optional).** Search the free variables, which form the kernel of `J`, for a
rational point at rank 21. Alternatively, test convergence over `Z_3` by examining
the rank-deficient directions.
