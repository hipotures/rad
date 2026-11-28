# Run 20261128T0200Z: `<5,5,5>` over F2, best rank in 300 s from the naive scheme

| engine | seed 1 | seed 2 |
|---|---|---|
| ALENEX `ours_gf` via its own harness | **106** | 108 |
| `fmm gpu` v2 f1 (`--probes 4 --plus-denom 4 --plateau 1000 --slack 4`) | 107 | 107 |

Improvement times: [`results/alenex-555-events.csv`](results/alenex-555-events.csv),
[`results/fmm-555-s1-events.log`](results/fmm-555-s1-events.log), [`results/fmm-555-s2-events.log`](results/fmm-555-s2-events.log).

* The roughly 5x advantage on `<4,4,4>` -> 47 does not carry over to `<5,5,5>` at 300 s: the two engines are even (2 seeds).
* Likely reason (hypothesis): the ALENEX harness restarts all 4096 walks every chunk (450k steps,
  about 7.6 s) from a directory that accumulates every improvement, which amounts to population
  elitism. Our walks are independent, and a reset only returns a walk to its own best scheme.
  Next experiment: a shared elite pool between launches.
* Known record over F2 for `<5,5,5>` is 93 (symmetric flip graphs); both engines are far from it at 300 s.
