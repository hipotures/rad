# Phase 0 Diagnostics — Symbolic Geometry of the `D8` Completion Locus on $M_{89}$

## 1. Exact Rank-4 Slice Conics & Local Obstruction Analysis

### `grass_d16_m2` (Pure $\mathbb{Z}[1/2]$ on slices `0..4`, $D_{0..4} = 16$)
- For $n = (0, 1, 1)$ ($T_6 + T_7$), the rank-4 locus lies in the 2D subspace $w(a, b) = a[2, 1, 2, 0, 0, -1, 0, 0] + b[0, 0, 0, 1, 2, 0, 8, 1]$ with exact quartic determinant:
  $$\det\bigl((T_6 + T_7) - M_+ w(a, b)\bigr) = -\bigl(2 - 256(a^2 + 4ab + b^2)\bigr)^4.$$
- Setting the quartic factor to zero yields $128(a^2 + 4ab + b^2) = 1$, i.e.
  $$(16a + 32b)^2 - 3(16b)^2 = 2.$$
- **Local Congruence / Hilbert Symbol Obstruction:** Clearing denominators ($U^2 - 3V^2 = 2D^2$ with $\gcd(U, V, D) = 1$) gives $U^2 \equiv 2D^2 \pmod{3}$, forcing $3 \mid U$, $3 \mid D$, and hence $3 \mid V$ — contradiction. The Hilbert symbol is $(3, 2)_3 = -1$, proving **zero rational points** exist on the $n = (0, 1, 1)$ rank-4 conic of `grass_d16_m2`.
- Higher-dimensional rank-4 loci *do* exist on `grass_d16_m2` at $n = (0, 0, 1)$ (affine span dim 7), $n = (2, -1, \pm 2)$ (dim 4), and $n = (2, -1, 1)$ (dim 7), which remain open targets for Engines A, B, and C.

### `grass_d16_m1` ($\mathbb{Z}[1/6]$ on slices `0..4`, $D_{0..4} = 12$)
- For $n = (0, 1, 1)$ and $n = (0, 1, -1)$, the 2D rank-4 hyperbolas are $a^2 + 4ab + b^2 = 1/4$ (which *do* have infinitely many rational points parameterized by $a(t) = (t^2-1)/(2(t^2+4t+1))$, $b(t) = -t(2t+1)/(t^2+4t+1)$).
- However, pairing $n_A = (0, 1, 1)$ with $n_B = (0, 1, -1)$ yields `0 / 1,764` consistent `T_5` linear solves (both planes lie on the same branch). Complementary high-dimensional rank-4 slices exist at $n = (0, 1, 0)$ (dim 8) and $n = (1, 0, -1)$ (dim 5).

## 2. Campaign Calibration (Engines A, B, C)
- **Engine A (Massive 16-Core Exact Rational Grassmannian & Cayley Sieve):** Must search *beyond* fixed `grass_d16_m1` / `grass_d16_m2` by (i) harvesting thousands of new `5`-free and `3`-free `D16` bases (`v_k = ±J4 u_k`) and (ii) sieving billions of rational `SO(3)` Cayley / hyperbola parameters with a zero-allocation `u64` mod-`p` QR bitmask filter (`p ∈ {64, 9, 5, 7, 11, 13, 17}`).
- **Engine B (Deep 15D `M_89` Manifold Lattice-Snapping & Height Descent):** Walks freely across the full 15D moduli space of `<M_{e1}>` (`288` vars, `256` eqs, `J_rk = 239`, `49`-dim kernel) without fixing `D16`, minimizing smooth dyadic (`Phi_2`), 3-smooth (`Phi_6`), and `{2,5}`-smooth (`Phi_10`) arithmetic potentials with progressive rational pinning + exact `512/512` verification.
- **Engine C (`p`-adic Good-Reduction Lifting mod `5` and mod `3`, Split-Octonion Guarded):** Solves the reduced 100-variable `D8` completion equations over $\mathbb{F}_5$ and $\mathbb{F}_3$ on `5`-free / `3`-free `D16` blocks, Hensel-lifts to $5^k$ / $3^k$, rationally reconstructs, and filters strictly against the exact division octonion tensor $T_{\mathbb{O}}$ over $\mathbb{Q}$.
