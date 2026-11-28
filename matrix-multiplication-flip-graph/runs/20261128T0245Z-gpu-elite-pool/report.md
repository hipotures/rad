# Run 20261128T0245Z: elite pool and live-slot probing (stage B)

Protocol: [`protocol.json`](protocol.json). Raw lines: [`results/sweep-555-300s.jsonl`](results/sweep-555-300s.jsonl),
[`results/sweep-444-to47.jsonl`](results/sweep-444-to47.jsonl). Both changes come from an external
code review of the kernel (stage A = changes that do not alter the walk, see commit f572435d9).

## Changes tested

* **Elite pool** (host side, `--pool-delta D --pool-every N`): every N launches, every walk whose
  best rank exceeds the global best by more than D is overwritten (device-to-device copy kernel) with
  the best scheme of a random walk at the global best.
* **Stage B** (kernel): each lane keeps a live-slot mask. Probes sample only occupied slots;
  previously empty slots were sampled too, and at half occupancy about half of the lanes sat out each
  `__match_any_sync`. The plus transition samples only live terms; before, about 10% of the
  plateau-triggered plus transitions found no two live terms in 8 tries and fell back to a reload.
  It also places the new term in a least-loaded lane other than L1/L2, so it can meet x and y in probes.
  One launch on 4x4 cut probe misses from 2.5e6 to 1.3e5 and reloads from 15.6k to 1.0k, at about
  5% lower flips/s.

## `<5,5,5>` over F2: best rank after 300 s from the naive scheme

| variant | seed 1 | seed 2 |
|---|---|---|
| ALENEX `ours_gf` (run 20261128T0200Z) | 106 | 108 |
| stage A, no pool | 107 | 107 |
| stage A, pool D=2 N=5 | 106 | 105 |
| stage A, pool D=1 N=10 | 106 | 106 |
| stage B, no pool | 105 | 104 |
| **stage B, pool D=2 N=5** | **103** | **104** |

## `<4,4,4>` -> 47 (cap 120 s)

Stage B: 5.5, 4.2, 10.5, 7.0, 8.6 s (median 7.0). Stage A f1 (run 20261128T0130Z): 12.7, 6.5, 16.0, 5.8,
6.6 (median 6.6). ALENEX: median 33.4. The medians are the same; stage B has the smaller spread.

## Interpretation

* **Measured:** both changes help on `<5,5,5>`, and their effects add up. Stage B gains 2-3 ranks
  and the pool about 1 more. At 300 s we are 3-4 ranks ahead of the ALENEX kernel on the same GPU
  (2 seeds each, so weak evidence).
* `<4,4,4>`:47 is too easy to separate the variants.

## Next

More seeds and longer horizons on `<5,5,5>` (the record over F2 is 93), the pool parameters, and the
remaining review items (cyclic probe mode, pair fast path, shared memory for wide formats).
