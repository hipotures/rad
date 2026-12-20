# A 52-addition ring witness for i19w225c4efh

**52 core + 3 conversions = 55 one-shot** with 23 products and zero unary negations. See the [sandwich report](runs/20261220T1726Z-sandwich/report.md), [Lean proof](runs/20261220T1726Z-sandwich/results/Ring52OneShot55Orbit0007.lean) and [explicit program](runs/20261220T1726Z-sandwich/results/Ring52OneShot55Orbit0007.py).

Two diagonal sign-gauge orbits on the same binary support reach **13 + 13 + (12 + 14) = 52** with nine target rows per basis. This gives the upper bound in [Sidebottom v1, open question 1](https://arxiv.org/html/2611.12907v1#S9). The matching binary lower bound is taken from the paper. The four Lean theorems establish correctness over arbitrary rings. Separate exact computations check costs and sign coverage.

- [Report and binary B chain](runs/20261220T1719Z-baseline/report.md)
- [Orbit 3](runs/20261220T1719Z-baseline/results/Ring52Converted0003.lean) and [orbit 7](runs/20261220T1719Z-baseline/results/Ring52Converted0007.lean) with 10 conversion additions, **62 one-shot**, 23 products and zero unary negations.
- [Reproduction](reproduce.md), [input](input-manifest.json), [archived certificates](evidence/20261220T1719Z-baseline)

The 52 + 3 objective is attained by the transformed orbit 7. The two sign orbits need not be inequivalent under larger symmetry groups.
