# Run 20261128T1015Z: second code review and Nsight Compute profile of the GPU kernel

Protocol: [`protocol.json`](protocol.json). Compact results: [`results/`](results/). Full Nsight
Compute reports (25-50 MB each) are in ignored `work/raw/profile-v8/`; they can be regenerated with
`code/profile_ncu.sh` (see protocol).

## Question

Which of the changes proposed by the second review and by the NCU profile of the ZT kernel make
the walk faster without changing it (or without making it worse)? Which flagged gaps are real?

## Review items and outcome

| item | change | outcome |
|---|---|---|
| A: no ZT test with shared memory / compaction | new `gpu_zt_settle_invariant_holds` (ZT, flags 9, 13, 1; checks no zero factor and no mergeable pair, verify over Z) | passes on v7, v7-compact, v7-compact-ztfast, v7-ztfast |
| B: flag combinations silently ignored | ZT with bits 0-1 != 1 is rejected; lane shuffle with shared memory is rejected in `FMM_COMPACT` builds; `--plateau >= 2^32` is rejected; shared memory now also for flags 2, 3 (groups); bit 4 documented | done |
| C: subset groups still carry the Gaussian arrays | `FMM_GROUP_SUBSETS_ONLY` (groups of 6..8 skipped) | registers 128 -> 96 (u64 S=7, registers), 80 -> 56 (u32 S=3); see groups below |
| D: `minBlocks = 12` overshoots; ZT target is 64 registers | `FMM_MINBLOCKS=8` | 64 registers with 48-56 B stack spill, 8 blocks/SM, 1.00 waves on `<4,4,5>`; see throughput |
| E: report inaccuracies | ratios recomputed from the raw files, spill sentence corrected | done (previous run's report) |
| F: lean RNG may degrade the walk (top bit of xorshift32) | split run, finalizing multiply in `xs32`, splitmix64 control, fresh seeds | **not confirmed**: the apparent 33% loss was a reference-outlier artifact; on fresh seeds lean RNG, splitmix64 and xorshift64* walks are equal (see quality section) |
| Opt 1: ZT one-shuffle flip + settle fast path | `FMM_ZT_FAST` | **bit-identical walk, +27-28% ZT throughput** |
| Opt 2: skip empty slots in the scans | `FMM_SKIP_EMPTY` (formerly on in v7) | bit-identical, but **3-16% slower** on F2 (extra branch in the unrolled loop); left off |
| NCU: redundant `yd` shuffle in the ZT fast path | removed (`y[d] = +-x[d]`) | in v8 |
| NCU: MATCH latency, independent work before `m - 1` | `FMM_SPEC_RNG` | see throughput / quality |
| NCU: 1.33 waves | `--walks 3072` / `FMM_MINBLOCKS=8` | see throughput |
| NCU: 80 KB of SASS, cold code inline | not done: the cold paths are lambdas capturing the walk state by reference; a non-inlined call would force that state (registers, live mask, RNG) to local memory in the hot loop. After `FMM_ZT_FAST` `no_instruction` stalls fell from 0.51 to 0.30 cycles per issue | open |

## Bit-identity checks

[`results/identity.jsonl`](results/identity.jsonl), `--seed 3 --launches 6`, all step counters
equal for every pair:

* v6 vs v7, v7 vs v7-ztfast, v7-compact vs v7-compact-ztfast on `<4,4,4>`, `<6,6,6>` F2 and
  `<4,4,5>`, `<4,5,6>` ZT. The ZT fast path is exact.

## Throughput (flips/s, 30 s, seed 1, ratio to v6-compact)

[`results/throughput.jsonl`](results/throughput.jsonl):

| variant | `<4,4,4>` | `<5,5,5>` | `<6,6,6>` | `<7,7,7>` | ZT `<4,4,5>` | ZT `<4,5,6>` |
|---|---|---|---|---|---|---|
| v6-compact | 2.15e9 | 2.11e9 | 1.52e9 | 0.79e9 | 1.10e9 | 0.93e9 |
| v7-compact (empty-slot skip) | 0.97 | 0.92 | 0.89 | 0.84 | 0.98 | 0.97 |
| v7-compact-ztfast | 0.97 | 0.92 | 0.89 | 0.84 | **1.28** | **1.27** |
| v7-compact-ztfast-minb8 | 0.97 | 0.92 | 0.89 | 0.84 | 1.30 | 1.18 |
| v7-compact-lean2 | 1.02 | 1.00 | 0.94 | 0.88 | 1.03 | 1.02 |
| v7-ztfast (no compaction) | 0.80 | 0.80 | 0.81 | 0.80 | 1.16 | 1.16 |

Occupancy: ZT kernels use 80 registers (6 blocks/SM, 1.33 waves at 4096 walks); `minb8` gives
64 registers, 8 blocks/SM on `<4,4,5>` (1.00 waves) and 7 on `<4,5,6>` (1.14). The 48-56 B
spill costs more than the occupancy gains on `<4,5,6>`.

### v8 (empty-slot skip off, `yd` shuffle removed), ratio to v6-compact

[`results/throughput-v8.jsonl`](results/throughput-v8.jsonl), same cases:

| variant | `<4,4,4>` | `<5,5,5>` | `<6,6,6>` | `<7,7,7>` | ZT `<4,4,5>` | ZT `<4,5,6>` |
|---|---|---|---|---|---|---|
| v6-compact | 2.14e9 | 2.10e9 | 1.52e9 | 0.79e9 | 1.10e9 | 0.93e9 |
| **v8-compact-ztfast** | 1.00 | 1.00 | 1.00 | 1.00 | **1.39** | **1.39** |
| v8, 3072 walks (1.00 waves on ZT) | 0.87 | 0.94 | 0.83 | 1.00 | 1.41 | 1.41 |
| v8, 6144 walks | 1.02 | 1.01 | 1.01 | 1.00 | 1.49 | 1.49 |
| v8 + `FMM_MINBLOCKS=8` (64 registers) | 1.00 | 1.00 | 1.00 | 1.00 | 1.41 | 1.25 |
| v8 + `FMM_SPEC_RNG` | 0.97 | 0.99 | 1.00 | 1.01 | 1.40 | 1.39 |

* Measured: with the empty-slot skip off and the `yd` shuffle removed, the ZT fast path gives
  **1.39x** on both ZT formats, and F2 is back at the v6-compact speed.
* Measured: the full-wave walk counts change ZT throughput by +1% (3072) and +7% (6144, at the cost
  of fewer flips per walk; see the earlier walks sweep for the rank trade-off). `minb8` and the
  speculative draw are within noise or worse; none is adopted.

### v9 (+ exact F2 fast path) with lean RNG parts, ratio to v9

[`results/throughput-v9.jsonl`](results/throughput-v9.jsonl), 30 s, seed 1:

| variant | `<4,4,4>` | `<5,5,5>` | `<4,4,5>` | `<4,5,5>` | `<4,5,6>` | ZT `<4,4,5>` | ZT `<4,5,5>` | ZT `<4,5,6>` |
|---|---|---|---|---|---|---|---|---|
| v9 flips/s | 2.21e9 | 2.31e9 | 2.59e9 | 2.39e9 | 2.37e9 | 1.53e9 | 1.36e9 | 1.29e9 |
| v9-lane | 1.04 | 1.04 | 1.05 | 1.05 | 1.05 | 1.03 | 1.03 | 1.03 |
| v9-warp | 1.05 | 1.04 | 1.06 | 1.06 | 1.06 | 1.04 | 1.03 | 1.03 |
| **v9-lean** (both) | 1.04 | 1.09 | **1.11** | **1.11** | **1.11** | **1.08** | **1.07** | **1.07** |

* Measured: lean RNG adds 7-11% on the gap formats; since it does not change walk quality (fresh-seed
  test above), `v9-lean` (`-DFMM_COMPACT -DFMM_ZT_FAST -DFMM_F2_EXACT -DFMM_LEAN_RNG`) is the build
  for the remaining gap runs. Against the v4 kernel of the start of the day this is about 1.9-2.0x on
  ZT (v6-compact was 1.30-1.35x v4 on ZT, then x1.39 and x1.07).

## Groups in shared memory

[`results/groups.jsonl`](results/groups.jsonl), 30 s, ratio to v7 flags 9 (settle only, smem):

| variant | `<5,5,5>` | `<6,6,6>` | `<7,7,7>` | registers (5x5 / 6x6 / 7x7) |
|---|---|---|---|---|
| v7 flags 11 (Gaussian groups, smem) | 0.76 | 0.91 | 0.93 | 72 / 80 / 96 |
| v7 flags 3 (Gaussian groups, registers) | 0.60 | 0.53 | 0.71 | 80 / 128 / 168 |
| v7-subsonly flags 3 (registers) | 0.64 | 0.56 | 0.76 | 64 / 96 / 128 |
| **v7-subsonly flags 11 (smem)** | **0.97** | **0.96** | **0.97** | 48 / 56 / 56 |

* Measured: subset-only groups in shared memory cost 3-4% (no register increase); the best rank after
  30 s is the same as without groups (109 / 212 / 342). Groups remain off by default; there is still
  no evidence of a quality gain.

## Nsight Compute profiles (launch 21 of 50,000 steps, 4096 walks unless stated)

[`results/ncu/summary.md`](results/ncu/summary.md); per-source-line tables `results/ncu/*-lines.md`.
Stall columns are cycles per issued instruction.

| profile | ms | warp inst / step | regs | waves | occupancy th / ach % | issue active % | wait | short scoreboard | no instruction |
|---|---|---|---|---|---|---|---|---|---|
| ZT `<4,4,5>` v6-compact-lean | 185.5 | 690 | 80 | 1.33 | 50 / 38 | 58 | 2.21 | 1.47 | 0.51 |
| ZT `<4,4,5>` v8-compact-ztfast | 142.1 | 525 | 80 | 1.33 | 50 / 38 | 59 | 1.92 | 1.64 | 0.30 |
| ZT same, 3072 walks | 104.3 | 525 | 80 | 1.00 | 50 / 40 | 60 | 1.92 | 1.65 | 0.31 |
| ZT same, minb8 | 140.0 | 532 | 64 | 1.00 | 67 / 49 | 60 | 2.09 | 1.76 | 0.31 |
| ZT same, spec RNG | 140.4 | 526 | 80 | 1.33 | 50 / 38 | 59 | 1.90 | 1.57 | 0.30 |
| ZT `<4,5,6>` v8 | 165.0 | 596 | 80 | 1.33 | 50 / 38 | 57 | 1.91 | 1.87 | 0.29 |
| F2 `<4,4,4>` v8 | 91.0 | 336 | 48 | 0.80 | 83 / 53 | 65 | 2.45 | 2.12 | 0.53 |
| F2 `<5,5,5>` v8 | 99.5 | 388 | 48 | 0.80 | 83 / 51 | 65 | 2.47 | 2.01 | 0.49 |
| F2 `<6,6,6>` v8 | 140.2 | 447 | 56 | 2 | 33 / 32 | 50 | 2.34 | 2.43 | 0.30 |
| F2 `<7,7,7>` v8 | 274.7 | 546 | 56 | 4 | 17 / 16 | 31 | 2.33 | 2.15 | 0.22 |

* Measured: `FMM_ZT_FAST` removes 24% of the instructions per step and 23% of the kernel time on
  ZT `<4,4,5>`, as predicted by the review. Spending per walk step: 3072 walks (1.00 waves) is 2%
  faster per walk-step than 4096; `minb8` 1.5%; spec RNG 1.2%. The tail wave and the MATCH latency
  are real but small effects.
* Measured: the largest single stall site in every profile is still the ballot after
  `__match_any_sync` (11-14% of all stall samples). It consumes the MATCH result.
* Measured: in F2 the full `settle` scan still costs about 77 warp instructions per step on
  `<5,5,5>` (source lines of the settle loop): the F2 fast path runs settle whenever a term agrees
  with x in mode e or with y in mode f, which is common over F2. An exact two-mode test
  (`FMM_F2_EXACT`) is being measured.
* Measured: `<6,6,6>` and `<7,7,7>` F2 are limited by shared memory per block (4 and 2 blocks/SM,
  33% and 17% theoretical occupancy, 31% issue activity on 7x7). The gap formats (`<4,4,5>`,
  `<4,5,5>`, `<4,5,6>`) use u32 factors with S = 2..4 and are not in this regime.

## Exact F2 settle fast path (`FMM_F2_EXACT`)

Bit-identical to v8-compact-ztfast on `<4,4,4>` .. `<7,7,7>` (`--seed 3 --launches 6`,
[`results/identity.jsonl`](results/identity.jsonl)). Throughput, 30 s, seed 1
([`results/throughput-f2x.jsonl`](results/throughput-f2x.jsonl)):

| F2 format | `<4,4,4>` | `<5,5,5>` | `<6,6,6>` | `<7,7,7>` | `<4,4,5>` | `<4,5,5>` | `<4,5,6>` |
|---|---|---|---|---|---|---|---|
| v8-f2x flips/s | 2.21e9 | 2.31e9 | 1.49e9 | 0.77e9 | 2.59e9 | 2.39e9 | 2.37e9 |
| ratio to v8-compact-ztfast | 1.03 | **1.10** | 0.99 | 0.98 | **1.12** | **1.13** | **1.09** |

* Measured: running settle only when a pair really agrees in two modes saves 9-13% on the F2 gap
  formats and on `<5,5,5>`; on the shared-memory-bound `<6,6,6>`, `<7,7,7>` it is neutral.

## Walk quality: lean RNG, RNG order, generator (`<4,4,4>` ZT, flips to 49)

Seeds 1-10, 120 s cap; flips to target measure the walk, independent of kernel speed (fixed
200,000-step launches). Table: [`results/quality-summary-s1-10.md`](results/quality-summary-s1-10.md)
(`code/quality_stats.py`, permutation test of the mean against v6-compact); raw lines in
[`results/quality-zt444-to49.jsonl`](results/quality-zt444-to49.jsonl) and the previous run.

| variant | what changes in the walk | median flips to 49 | mean | p vs v6-compact |
|---|---|---|---|---|
| v4 | - (older kernel, pair draw) | 37.3e9 | 37.4e9 | 0.033 |
| smem (v5/v6) | pair fast path (no draw for y in a pair) | 32.5e9 | 34.2e9 | 0.15 |
| **v6-compact** (= v8/v9 on ZT) | compaction (slot layout) | **30.9e9** | **28.0e9** | - |
| v6-lean, v6-compact-lean | lean RNG | 43.2e9, 43.3e9 | 40.7e9, 43.6e9 | 0.004, 0.005 |
| v7-compact-lean2 | lean RNG with the `xs32` multiply | 45.4e9 | 45.9e9 | < 0.001 |
| v8-compact-ztfast-spec | x drawn before the match | 45.7e9 | 46.0e9 | < 0.001 |
| v9-lane | 32-bit lane RNG only | 37.8e9 | 38.0e9 | 0.014 |
| v9-warp | one warp draw for x, o, y only | 37.3e9 | 36.9e9 | 0.059 |
| v9-sm | splitmix64 generator, baseline order | 43.0e9 | 40.0e9 | 0.046 |
| v9-sm-spec | splitmix64, x drawn before the match | 41.5e9 | 40.2e9 | 0.011 |

* Measured: the `xs32` multiply did not remove the gap between lean RNG and v6-compact, and each
  half of lean RNG alone is also "worse" than v6-compact.
* Measured: with splitmix64 (a strong generator), the baseline draw order is as "bad" as the
  reordered one (40.0e9 vs 40.2e9). A generator defect therefore does not explain the gap.
* Measured: a permutation test of equal means over all 11 independent variants gives p = 0.002,
  but **without v6-compact p = 0.10**, and without v6-compact, spec and lean2 p = 0.58. The pooled
  mean of all 110 runs is 39.2e9 (sd 10.3e9 per run, so 3.3e9 per 10-seed mean).
* Inferred: v6-compact is a low outlier (about -3.4 standard errors from the pooled mean). Using it as
  the reference, after it had already been picked as the best of several variants, made "lean RNG
  is worse" look significant. The earlier conclusion (previous run, "lean RNG needs about 33% more
  flips") and the second review's diagnosis F are not supported once all variants are considered.

Decisive check on fresh seeds 11-30 ([`results/quality-summary-s11-30.md`](results/quality-summary-s11-30.md)):

| variant | seeds | median flips to 49 | mean | p vs v9 |
|---|---|---|---|---|
| v9 (same ZT walk as v6-compact) | 20 | 34.5e9 | 38.6e9 | - |
| v9-sm (splitmix64) | 20 | 39.0e9 | 38.1e9 | 0.89 |
| v9-lane (32-bit lane RNG) | 20 | 37.0e9 | 38.4e9 | 0.97 |

* Measured: on new seeds the v6-compact walk averages 38.6e9 flips, the same as splitmix64 and the
  lean lane RNG. **Its advantage on seeds 1-10 was chance.** Neither the generator, the draw order
  nor lean RNG changes the walk's quality measurably (10-seed means have a standard error of about
  3.3e9 flips; 20-seed about 2.3e9).
* Consequence: lean RNG may be used for its speed. Lesson recorded for later comparisons: compare
  against the pooled distribution or on fresh seeds, never against the best of several 10-seed sets.

## Status

Done for the second review and the NCU profile. Remaining open item: moving cold paths out of
line (see the review table). Gap runs continue on `v9-lean` (run 20261128T0330Z-lift-gap).
