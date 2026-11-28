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

No variant spills (stack 0).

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
  on average at 300 s (2 seeds). On `<4,4,4>` ZT the seed spread (24-61 s) exceeds the differences;
  seeds 4-10 are queued for v4 vs shared memory.
* Cyclic probe modes: no gain in throughput or in these quality runs.
