# Run 20261128T0735Z: remaining kernel review items

Protocol: [`protocol.json`](protocol.json). Raw lines: [`results/`](results/). Baseline build
`cargo-v4` (commit 84f8b168b), candidate `cargo-v5` (commit e287fd197).

## Question

The external review of the kernel (stage A: f572435d9, stage B: d59bade3b) left four items open:
cyclic probe modes, a fast path for pair matches, shared-memory term storage (for wide formats and
as the base for {-1,0,1}), and an allocation-free CPU walker. Do they help, on the same GPU?

## What was implemented

* **Shared-memory term storage** (`--flags` bit 3): the per-lane term array `F t[S][3]` is
  abstracted (`RegStore` / `SmemStore`); `SmemStore` keeps planes `[slot][comp][lane]` per warp in
  dynamic shared memory with the maximum carveout, so a runtime slot index is one load instead of a
  chain of `3*S` selects and lanes never conflict on banks. Full-settle F2 kernels and the ZT kernel.
* **Cyclic probe modes** (`--flags` bit 2): one random mode per step, then `d+1, d+2, ...` on the
  further probes of that step.
* **Pair fast path** (always on): a match class of exactly two lanes picks the partner without
  drawing a random number (`__ffs` instead of `pick`). Same distribution, different RNG stream.
* **Allocation-free CPU walker**: `HashMap<u64, Vec<u32>>` replaced by an open-addressing table
  (linear probing, backward-shift deletion) with intrusive per-term doubly linked lists.

Correctness: `gpu_smem_matches_registers` runs the register and shared-memory kernels with the same
seed and requires identical counters, best ranks and schemes after three launches (4x4x4, 5x5x5,
6x6x6 F2; 4x4x5 ZT; random and cyclic probes). All 15 tests pass.

## Results

### Registers per thread (`cuobjdump`, full-settle kernels; [`results/registers.txt`](results/registers.txt))

| kernel | registers (registers storage) | registers (shared memory) |
|---|---|---|
| F2 u32, S = 3..7 | 55 - 72 | 48 |
| F2 u64, S = 3..7 | 72 - 96 | 56 |
| F2 u64, S = 11 / 17 | 128 / 168 | 64 / 56 |
| ZT, S = 3..7 | 96 - 123 | 80 |

None of the full-settle kernels in this table spills (stack 0). Other register kernels do: full-settle u64 S = 13 (stack 16) and several group or no-settle kernels (stack 8-16); see the file.

### Throughput, 30 s from the naive scheme, seed 1 ([`results/throughput.jsonl`](results/throughput.jsonl))

Flips per second (relative to v4); best rank after 30 s in parentheses.

| format | slots | v4 | v5 (pair fast path) | v5 + smem | v5 + cyclic | v5 + cyclic + smem |
|---|---|---|---|---|---|---|
| `<4,4,4>` F2 | u32 S=3 | 1.30e9 (47) | 0.97x (47) | **1.35x** (47) | 1.06x (47) | **1.45x** (47) |
| `<5,5,5>` F2 | u32 S=5 | 1.07e9 (112) | 1.04x (112) | **1.73x** (108) | 1.03x (113) | **1.74x** (112) |
| `<6,6,6>` F2 | u64 S=7 | 0.71e9 (213) | 1.03x (212) | **2.02x** (212) | 1.03x (213) | **2.01x** (213) |
| `<7,7,7>` F2 | u64 S=11 | 0.48e9 (342) | 1.02x (342) | **1.52x** (342) | 1.02x (342) | **1.53x** (342) |
| `<4,4,5>` ZT | S=3 | 0.86e9 (73) | 1.02x (74) | **1.20x** (74) | 1.02x (73) | **1.21x** (73) |
| `<4,5,6>` ZT | S=4 | 0.70e9 (118) | 1.02x (118) | **1.25x** (118) | 1.03x (118) | **1.26x** (118) |

F2 policy `--probes 4 --plus-denom 4 --plateau 1000 --slack 4`, ZT policy `--probes 4 --plus-denom 0
--plateau 50000 --slack 4`; 4096 walks; runs one at a time on the otherwise idle GPU.

### CPU walker (secondary)

1 thread, 15 s: 1.4-1.9x more flips/s than the HashMap walker in comparable states (5x5x5 1.41x,
6x6x6 1.54x; 4x4x4 seeds 2, 4, 5: 1.5-1.9x). Two 4x4x4 seeds of the new walker descended to rank 49,
where almost every probe misses, so their flips/s are not comparable (misses/s rose instead).
Measured while a GPU harvest used 8 CPU threads (noisy; old and new runs interleaved).

## Interpretation

* Measured: shared-memory storage is the decisive item: 1.35-2.0x on F2 and 1.20-1.25x on ZT,
  also on the smallest format (the review expected registers to win for S <= 3; on this kernel they
  do not). The gain peaks at u64 S = 7 (registers 96 -> 56).
* Measured: the pair fast path alone is within noise (0.97-1.04x), and cyclic probe modes do not
  change throughput (they cost no extra RNG per probe but save little); their effect, if any, is on
  the walk, which the quality runs below test.
* One seed per throughput cell; best ranks after 30 s differ by at most 4 between variants and are
  not evidence of search quality on their own.

## Quality runs

`<5,5,5>` F2, best rank after 300 s ([`results/quality-555-300s.jsonl`](results/quality-555-300s.jsonl)):

| variant | seed 1 | seed 2 | mean |
|---|---|---|---|
| v4 | 105 | 104 | 104.5 |
| v5 + smem | **102** | 104 | **103.0** |
| v5 + cyclic + smem | 104 | 103 | 103.5 |

`<4,4,4>` ZT, time to rank 49 (120 s cap; [`results/quality-zt444-to49.jsonl`](results/quality-zt444-to49.jsonl)):

| variant | seed 1 | seed 2 | seed 3 | median |
|---|---|---|---|---|
| v4 | 37.8 s | 30.5 s | 60.6 s | 37.8 s |
| v5 + smem | 37.0 s | 49.9 s | 25.8 s | 37.0 s |
| v5 + cyclic + smem | 42.3 s | 51.8 s | 24.1 s | 42.3 s |

* Measured: the faster kernel is not worse in either test; on `<5,5,5>` it is 1-1.5 ranks better
  on average at 300 s (2 seeds).

`<4,4,4>` ZT time to 49 over seeds 1-10 (same file):

| variant | median | mean | faster than v4 (paired) |
|---|---|---|---|
| v4 | 42.0 s | 42.2 s | - |
| v5/v6 + smem | **31.0 s** | **32.4 s** | **9 of 10** (sign test p = 0.02) |
| v6 compaction + lean RNG + smem | 36.9 s | 37.1 s | 6 of 10 (3 of 10 against smem alone) |

* Measured: shared memory cuts the median time to 49 by 26% (more than its 20% throughput gain on
  ZT). Compaction + lean RNG add 14% throughput on top but did not shorten the time to target.

Split run, seeds 1-10 each; flips to target show the walk itself, independent of speed:

| variant | median time | mean time | median flips to 49 | faster than v4 | faster than smem |
|---|---|---|---|---|---|
| v4 | 42.0 s | 42.2 s | 37.3e9 | - | 1/10 |
| smem | 31.0 s | 32.4 s | 32.5e9 | 9/10 | - |
| **smem + compaction** | **28.0 s** | **25.2 s** | **30.9e9** | **9/10** | 6/10 |
| smem + lean RNG | 39.6 s | 37.2 s | 43.2e9 | 6/10 | 4/10 |
| smem + compaction + lean RNG | 36.9 s | 37.1 s | 43.3e9 | 6/10 | 3/10 |

* Measured: both lean-RNG builds need about 33% more flips to reach 49; compaction alone needs no
  more flips than smem (30.9e9 vs 32.5e9) and is the fastest variant in wall time.
* Cause (identified in the second review, consistent with the data): with `nl = 2` live slots per
  lane, `(xs32(r) * 2) >> 32` takes only the top bit of a raw xorshift32 output, which is linearly
  correlated with earlier states, so slot choices are correlated. Fix: a finalizing multiply in
  `xs32` (v7); its quality is re-measured below.
* Consequence: the lift-gap queue was switched to the compaction build without lean RNG
  (`cargo-v6-compact`, `--flags 9`).
* **Correction (run 20261128T1015Z-gpu-review2):** with 11 independent variants (110 runs) the
  difference is driven by v6-compact being a low outlier on seeds 1-10; without it the variants do
  not differ significantly (p = 0.10), and the `xs32` multiply did not change lean RNG. The "Cause"
  bullet above is withdrawn; see that run's report.

* Cyclic probe modes: no gain in throughput or in these quality runs.

## Part 2: every remaining item of the review, checked (build v6, commit 52821cdad)

All variants below use shared-memory storage (`--flags 9`) unless stated; one seed, 30 s, naive
start, 4096 walks, same policies as above. Raw: [`results/throughput2.jsonl`](results/throughput2.jsonl),
[`results/throughput3.jsonl`](results/throughput3.jsonl), [`results/walks.jsonl`](results/walks.jsonl),
[`results/groups.jsonl`](results/groups.jsonl), registers in
[`results/registers-v6-variants.txt`](results/registers-v6-variants.txt).

### Throughput of the variants, flips/s relative to v6 (shared memory)

| variant (review item) | `<4,4,4>` | `<5,5,5>` | `<6,6,6>` | `<7,7,7>` | `<4,4,5>` ZT | `<4,5,6>` ZT |
|---|---|---|---|---|---|---|
| v6 (flips/s) | 1.75e9 | 1.83e9 | 1.41e9 | 0.73e9 | 1.02e9 | 0.86e9 |
| 2 warps/block (2) | 1.01 | 0.99 | 1.00 | 1.00 | 1.00 | 1.00 |
| 8 warps/block (2) | 1.02 | 1.03 | 1.00 | 0.99 | 1.01 | 1.01 |
| `__launch_bounds__(128, 12)`, 40 registers (2) | 0.99 | 0.99 | 0.89 | 0.84 | 0.98 | 0.80 |
| lean RNG (6) | 1.08 | 1.07 | 1.04 | 1.02 | 1.05 | 1.05 |
| live-slot compaction (3) | 1.22 | 1.15 | 1.08 | 1.08 | 1.08 | 1.08 |
| **compaction + lean RNG** (vs v6 in the same batch) | 1.29 | 1.25 | 1.14 | 1.12 | 1.14 | 1.14 |
| lane shuffle every 1024 steps (9) | 1.05 | 1.00 | 1.00 | 1.00 | 1.00 | 1.00 |

Compaction + lean RNG against the original v4 kernel (throughput batch 1): 1.74x, 2.15x, 2.26x, 1.68x, 1.36x, 1.41x.

### Walks per launch (review item 2: fit `--walks` to SM waves)

Occupancy from `cudaOccupancyMaxActiveBlocksPerMultiprocessor` (now in the summary JSON): u32
shared-memory kernels hold 10 blocks of 4 warps per SM (48 registers), so one wave is 5,120 walks and
the default 4,096 fills 80%; u64 S = 7 is limited by shared memory (4 blocks, 2,048 walks per wave);
ZT S = 3 by registers (6 blocks, 3,072 walks).

| walks | `<4,4,4>` flips/s (rank) | `<5,5,5>` flips/s (rank) | `<6,6,6>` flips/s | `<4,4,5>` ZT flips/s (rank) |
|---|---|---|---|---|
| 2048 | 1.28e9 (47) | 1.42e9 (109) | 1.39e9 | 0.96e9 (74) |
| 4096 | 1.81e9 (47) | 1.84e9 (111) | 1.41e9 | 1.02e9 (74) |
| 5120 | 2.01e9 (47) | 1.89e9 (112) | 1.30e9 | 1.10e9 (74) |
| 6144 | 2.00e9 (47) | 1.90e9 (113) | 1.42e9 | 1.13e9 (74) |
| 8192 | 2.19e9 (47) | 2.04e9 (114) | 1.43e9 | 1.14e9 (75) |
| 10240 | 2.27e9 (47) | 2.14e9 (115) | 1.44e9 | 1.16e9 (76) |

* Measured: filling the wave (4,096 -> 5,120) gives +11% on `<4,4,4>`; more walks keep adding total
  flips/s (latency hiding), but each walk gets fewer steps in the same time, and the best rank after
  30 s gets worse (`<5,5,5>`: 111 -> 115, ZT: 74 -> 76). The walk count is a trade-off between
  breadth and depth, not a free gain; 4,096 is kept as the default.

### Groups (review item 7)

| `--flags` | `<5,5,5>` flips/s (rank) | `<6,6,6>` | `<7,7,7>` |
|---|---|---|---|
| 1 (settle, no groups; registers) | 1.10e9 (112) | 0.72e9 (212) | 0.49e9 (342) |
| 3, Gaussian elimination | 1.01e9 (114) | 0.66e9 (213) | 0.45e9 (342) |
| 3, parallel subsets (g <= 5) | 1.01e9 (114) | 0.67e9 (213) | 0.45e9 (342) |

* Measured: the subset test gives the same walk as the Gaussian elimination (identical counters on
  5 configurations, up to 7.6e5 group reductions; [`results/group-subsets-identity.jsonl`](results/group-subsets-identity.jsonl))
  and is 0-1.7% faster; groups remain 8-9% slower than settle alone, so they stay off.

### Review checklist

| item | status | evidence |
|---|---|---|
| 1 shared-memory SoA + max carveout | done (v5) | 1.2-2.0x; registers 48-64 for all S |
| 1 hybrid: registers for S <= 3 | refuted | shared memory is faster at S = 3 too (1.35x on `<4,4,4>`, 1.20x ZT) |
| 1 `switch(c)` in register `getc`, u16 packing | not done | superseded: the register path is no longer used for search |
| 2 compile-time flags | done (stage A) | |
| 2 warps per block 2 vs 4, `__launch_bounds__`/maxrreg | measured: no gain | table above; 40 registers spill and lose up to 20% |
| 2 occupancy report, walks fitted to waves | done, measured | trade-off, table above |
| 3 live-slot compaction `0..cnt-1` | done (FMM_COMPACT), **+8-22%** | settle invariant test passes; slot moves tracked for pending settles |
| 4 `st.found` race | fixed (stage A) | |
| 5 settle fast path | done (stage A) | +10-27% then |
| 6 redundant ballot, one-shuffle flip, u32 counters | done (stage A) | |
| 6 pair fast path | done (v5) | within noise alone |
| 6 lean RNG (one draw for x, o, y; xorshift32 lanes) | done (FMM_LEAN_RNG), **+2-8%** | |
| 6 cyclic probe modes | done (flags bit 2) | no throughput or quality gain |
| 6 rare counters in shared memory | not done | registers are 48-64 already; forcing fewer (40) lost throughput |
| 7 skip g = 2 with settle | done | |
| 7 parallel subset test | done (FMM_GROUP_SUBSETS) | identical walk, 0-1.7% faster, groups still lose |
| 8 elite pool | done (stage B) | measured in run 20261128T0245Z |
| 9 `do_plus` empty draws, avoid L1/L2 | done (stage B) | |
| 9 lane shuffle for same-lane pairs | done (flags bit 4) | throughput neutral; quality not separated from noise |
| 9 hybrid plus (ALENEX split on miss) | equivalent to existing moves | the split `(a,b,c) -> (a+a',b,c) + (a',b,c)` is undone at once by full settle (two modes agree); split followed by the flip of `(a',b,c)` with the source `(a',b',c')` is exactly the Kauers-Moosbauer plus `(a+a',b,c) + (a',b+b',c) + (a',b',c+c')`; plus-on-miss (`--plus-denom`) and plus-on-plateau (`--plateau`) combinations were swept in run 20261128T0400Z and the lift-gap F2 sweep |
| host: per-launch events and `new`/`delete` in `fg_step` | measured: negligible | host overhead 0.02-0.07% of wall time |
| host: CPU walker without allocation | done (v5) | 1.4-1.9x (CPU is secondary) |
| host: CPU `find_partner` on the changed mode only | not done | CPU walker is not used for search |
