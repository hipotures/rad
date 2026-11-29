# Scaling `<3,3,3>`..`<8,8,8>` over F2: our v9-lean kernel against the ALENEX kernels

Question: how do our kernel and the Medley et al. (ALENEX) kernels compare up to `<8,8,8>`, the largest
size in the ALENEX throughput figure, and why were we slower at `<7,7,7>`? Protocol: [`protocol.json`](protocol.json);
script `code/bench_scaling.sh`. RTX 4090, one job at a time.

## Throughput, 4096 walks, from the naive scheme

ALENEX: benchmark mode (pairwise kernels, no generalized flips; walks restart from naive each launch, so
the measured states stay close to naive). Ours: 30 s, seed 1, `--probes 4 --plus-denom 4 --plateau 1000
--slack 4`; the walk descends, so its states differ (rank after 30 s in brackets). Results:
[`results/throughput-alenex.jsonl`](results/throughput-alenex.jsonl), [`results/throughput-fmm.jsonl`](results/throughput-fmm.jsonl).

| size | ALENEX steps/s | ours, shared memory (flags 9) | ratio | ours, registers (flags 1) | smem/block, blocks/SM (flags 9) |
|---|---|---|---|---|---|
| 3 | 1.04e9 | 3.61e9 (23) | **3.47x** | 2.49e9 | 1.5 KB, 10 |
| 4 | 1.10e9 | 2.37e9 (47) | **2.16x** | 1.41e9 | 4.6 KB, 10 |
| 5 | 1.03e9 | 2.54e9 (105) | **2.47x** | 1.11e9 | 7.7 KB, 10 |
| 6 | 1.03e9 | 1.59e9 (213) | **1.55x** | 0.67e9 | 21.5 KB, 4 |
| 7 | 0.98e9 | 0.79e9 (341) | **0.81x** | 0.45e9 | 33.8 KB, 2 |
| 8 | 0.57e9 | 0.35e9 (512) | **0.60x** | 0.29e9 | 52.2 KB, 1 |

* Measured: we are 1.5-3.5x faster up to `<6,6,6>` and slower at `<7,7,7>` (0.81x) and `<8,8,8>` (0.60x).
  The register-only build is slower than shared memory at every size (128 registers at 7, 168 at 8).

## Best rank after 300 s from the naive scheme (seeds 1, 2)

ALENEX `run_bench.py --tools ours_gf` (paper settings per size, generalized flips on, walks restart each
chunk from a directory that accumulates improvements). Ours as above. Results:
[`results/quality-alenex/`](results/quality-alenex/), [`results/quality-fmm.jsonl`](results/quality-fmm.jsonl).

| size | ALENEX | ours flags 9 | ours flags 1 |
|---|---|---|---|
| 6 (naive 216) | 207, 206 | **205, 204** | - |
| 7 (naive 343) | **336, 339** | 341, 341 | 341, 341 |
| 8 (naive 512) | **510, 511** | 511, 511 | 511, 511 |

* Measured: ours is better at `<6,6,6>` and worse at `<7,7,7>` (by 2-5 ranks); at `<8,8,8>` neither
  descends much in 300 s.

## Nsight Compute, `<7,7,7>` and `<8,8,8>` (one launch of 50,000 steps x 4096 walks)

Ours: launch 21 (after 1e6 steps per walk); ALENEX: launch 4 of benchmark mode (near the naive scheme).
Our 8x8 profiles did not run (the run ended after 17 launches, before the profiled launch 21).
[`results/ncu/summary.md`](results/ncu/summary.md), hot lines [`results/ncu/fmm-7-f9-lines.md`](results/ncu/fmm-7-f9-lines.md).

| profile | kernel ms | warp instructions / step | registers | occupancy theor./achieved % | issue active % |
|---|---|---|---|---|---|
| ours 7, flags 9 | 272.8 | 595 | 56 | 17 / 17 | 34 |
| ours 7, flags 1 | 480.5 | 1669 | 128 | 33 / 28 | 53 |
| ALENEX 7 | 220.4 | 388 | 64 | 21 / 18 | 30 |
| ALENEX 8 | 356.5 | 417 | 64 | 12 / 12 | 20 |

* Measured: occupancy is similar (ALENEX also runs at 12-21%), but we issue 1.53x the instructions per
  step at `<7,7,7>`. The source view attributes 280 of 693 warp instructions per step (and 33% of the
  stall samples) to one line: the exact F2 hit test of the settle fast path (`walk.cu:807`), which scans
  all S slots of every lane after each flip (S = 11 at 7x7, 17 at 8x8). The cost of the full-settle
  invariant grows with the rank; at `<4,4,4>` (S = 3) it is small.

## Walk policy and settle at `<7,7,7>`/`<8,8,8>` (120 s, seed 1)

[`results/policy-777.jsonl`](results/policy-777.jsonl).

| variant | `<7,7,7>` best | flips/s | `<8,8,8>` best | flips/s |
|---|---|---|---|---|
| settle, plateau 1e3, slack 4 (baseline) | 341 | 7.89e8 | - | - |
| settle, plateau 1e3, slack 16 | 342 | 7.60e8 | - | - |
| settle, plateau 1e4, slack 4 / 16 | 341 / 342 | 7.85e8 / 7.62e8 | - / 512 | - / 3.27e8 |
| settle, plateau 1e5, slack 4 / 16 | 342 / 342 | 7.71e8 / 7.51e8 | - / 512 | - / 3.15e8 |
| settle, plateau 1e5, slack 31 | - | - | 512 | 3.22e8 |
| no settle (flags 8), plateau 1e3, slack 4 | 341 | **1.32e9** | - | - |
| no settle, plateau 1e4, slack 16 | 342 | 1.29e9 | 512 | **5.88e8** |
| no settle, plateau 1e5, slack 4 / 31 | 342 | 1.24e9 | 512 | 5.55e8 |

* Measured: plateau and slack do not change the 120 s result at `<7,7,7>` (341-342) or `<8,8,8>` (512).
* Measured: without the settle invariant the kernel runs 1.68x faster at 7 and 8, above the ALENEX rate at
  `<7,7,7>` (1.32e9 vs 0.98e9) and level with it at `<8,8,8>` (5.9e8 vs 5.7e8), but the rank does not improve.
  Inferred: throughput is not what holds our walk back at these sizes.

## Generalized flips at `<7,7,7>` (300 s, seed 1)

ALENEX `run_bench.py --tools ours_nogf --sizes 7` ([`results/quality-alenex-nogf/`](results/quality-alenex-nogf/));
ours [`results/groups-777.jsonl`](results/groups-777.jsonl).

| variant | best rank | flips/s |
|---|---|---|
| ALENEX, generalized flips (seeds 1, 2, from above) | 336, 339 | - |
| ALENEX, pairwise only | **336** | - |
| ours, groups (flags 10) | 341 | 6.79e8 |
| ours, settle + groups (flags 11) | 340 | 7.25e8 |
| ours, no settle (flags 8) | 341 | 1.31e9 |

* Measured: the ALENEX pairwise kernel reaches the same 336, so generalized flips do not explain the gap;
  our group variants gain at most one rank.
* Hypothesis: the ALENEX harness restarts all 4096 walks every 2.7e6 steps from a directory
  into which every improvement is written, so walks inherit the best schemes; ours reload only their own
  best. Test below.

## Elite pool at `<7,7,7>` (300 s, seed 1)

[`results/pool-777.jsonl`](results/pool-777.jsonl). The pool copies, every N launches, an elite scheme
into each walk whose best rank exceeds the global best by more than D.

| variant | best rank | flips/s | pool copies |
|---|---|---|---|
| settle, no pool (above) | 341 | 7.9e8 | 0 |
| settle, pool D=2 N=5 | 341 | 7.86e8 | 0 |
| **settle, pool D=1 N=2** | **338** | 7.81e8 | 8190 |
| no settle, pool D=2 N=5 | 341 | 1.31e9 | 0 |
| ALENEX (restart from improvement directory) | 336, 339 | - | - |

* Measured: with D=2 no walk was ever more than 2 ranks behind, so the pool never acted. With D=1 N=2
  it copied 8190 times and the walk reached 338 instead of 341, within the ALENEX range (336-339).
* Inferred (one seed): sharing good schemes between walks, not throughput or generalized flips, is the
  main reason the ALENEX harness descends further at `<7,7,7>`. Confidence is limited: one seed per
  variant, 300 s.

## Conclusions

* Up to `<6,6,6>` our kernel is 1.5-3.5x faster and walks at least as well (205/204 vs 207/206 at 6).
* At `<7,7,7>`/`<8,8,8>` two separate effects: (1) the full-settle hit test scans all S slots per flip
  and dominates the instruction count (40% at 7x7), giving 0.81x/0.60x of the ALENEX rate; without
  settle we are at 1.35x/1.03x. (2) The descent depends on scheme sharing between walks; an aggressive
  elite pool closes most of the gap.
* Next steps (not run): a settle hit test that does not scan every slot (e.g. a small per-warp hash of
  factor values in shared memory), or settle only below a size threshold; the pool D=1 at more seeds
  and on `<8,8,8>`; check whether the aggressive pool also helps the `<4,5,5>` gap runs, which are
  time-limited.
