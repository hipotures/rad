# Run 20261128T0130Z: kernel v2 (group reductions), `<4,4,4>` -> 47 over F2

Protocol: [`protocol.json`](protocol.json). Raw lines: [`results/sweep-444-to47.jsonl`](results/sweep-444-to47.jsonl).

## Change

Group reduction: the probe group G (lanes whose probed terms share the mode-d factor,
2 <= |G| <= 8) is tested by Gaussian elimination over F2 for a dependency among the mode-e
(then mode-f) components. With `sum_{i in D} b_i = 0` and k in D, set `c_i += c_k` for i in D\k and drop term k.
`|D| = 2` is the pairwise reduction; `|D| > 2` corresponds to the ALENEX "generalized flips".
The full settle scan became optional (flag bit 0); without it only zero factors are removed after a move.

## Result: time to rank 47 (s), policy `--probes 4 --plus-denom 4 --plateau 1000 --slack 4`, 4096 walks

| variant | seed 1 | 2 | 3 | 4 | 5 | median | flips/s | group reductions |
|---|---|---|---|---|---|---|---|---|
| **f1: settle, no groups** | 12.7 | 6.5 | 16.0 | 5.8 | 6.6 | **6.6** | 1.33e9 | 0 |
| f2: groups only | 16.3 | 35.3 | 12.4 | 37.2 | 21.2 | 21.2 | 1.05e9 | 4.0e8 |
| f3: settle + groups | 29.6 | 11.1 | 17.4 | 13.2 | 9.8 | 13.2 | 0.90e9 | 6.9e6 |
| Medley `gr_4x4_cap96` (run 20261128T0010Z) | 33.4 | 50.7 | 60.3 | 22.7 | 10.5 | 33.4 | ~1.1e9 | (its own) |

* **Measured:** f1 reaches `<4,4,4>`:47 from the naive scheme about 5x faster (median 6.6 s vs
  33.4 s) than the ALENEX kernel on the same RTX 4090. It is faster in 23 of the 25 seed pairs
  (exact one-sided Mann-Whitney p = 4/252, about 0.016).
* **Negative result:** group reductions do not help under this policy. They cost throughput
  (f2 -21%, f3 -33%) and lengthen the time to target. The advantage over the baseline comes from the walk
  policy (two plus triggers, slack bound, reset to best), not from a stronger reduction rule.
* f1 runs the v1 code path with the same RNG stream; its times for seeds 2-5 are about 5% above the v1
  binary's (6.2, 15.2, 5.5, 6.2), consistent with the slightly lower throughput of the larger kernel.

## Limitations

* One format and one target. `<4,4,4>`:47 is easy (seconds); the walk policy may not transfer to
  harder targets or larger formats, where our u64 throughput is lower.
* The Medley baseline was run with its paper settings (k=4, plus-denom 4, 4096 walks) and not tuned.
