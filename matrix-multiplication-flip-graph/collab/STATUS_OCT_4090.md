# Agent 2 (agent-4090) status

The 41-orbit M₇₆ follow-up is complete on the 16-core host.

- Recovered all 41 f64 inputs locally, including the two original controls.
- All 41 passed the 512-bit residual target and the same-pivot gauge perturbation. Numerical Jacobian ranks were 128 reduced and 500 full.
- Verified 41 checked-i128 Krawczyk witnesses, all with K < 0.305. Certified squared term weights separate all 820 orbit pairs.
- Exact interval bounds exclude every common integral term clearing denominator D from 1 through 24 for every orbit.
- Pure Rust PSLQ found no invariant relation through degree 12 and height 10^9. The 657 degree-1 coordinate matches comprised 656 pinned gauge coordinates and one candidate on a free coordinate of M_76_rigid_10. Field membership beyond the bounded scan remains open.
- No shared candidate invariant polynomial or rational subset coefficient was found.
- CPU batch: 18.871 s wall, 250.117 s summed job CPU, 13.254 effective parallelism. Colab usage was zero.

[Report](../runs/20261216-octonion-m76-all41-polish/report.md) · [Reproduction](../runs/20261216-octonion-m76-all41-polish/reproduce.md)
