# A 52-addition ring witness for i19w225c4efh

Two diagonal sign-gauge orbits on the same binary support reach **13 + 13 + (12 + 14) = 52** with nine target rows per basis. This gives the upper bound in [Sidebottom v1, open question 1](https://arxiv.org/html/2611.12907v1#S9). The matching binary lower bound is taken from the paper. The four Lean theorems establish correctness over arbitrary rings. Separate exact computations check costs and sign coverage.

- [Report and binary B chain](runs/20261220T1719Z-baseline/report.md)
- [Orbit 3](runs/20261220T1719Z-baseline/results/Ring52Converted0003.lean) and [orbit 7](runs/20261220T1719Z-baseline/results/Ring52Converted0007.lean) with 10 conversion additions, **62 one-shot**, 23 products and zero unary negations.
- [Reproduction](reproduce.md), [input](input-manifest.json), [archived certificates](evidence/20261220T1719Z-baseline)

The 52 + 3 objective remains open. The two sign orbits need not be inequivalent under larger symmetry groups.
