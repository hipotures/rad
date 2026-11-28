# Run 20261128T0010Z: GPU baseline on RTX 4090 and Rust core (Stages 0/1)

Protocol: [`protocol.json`](protocol.json). Reproduction: [`../../reproduce.md`](../../reproduce.md).
Hardware: RTX 4090 (exclusive), Ryzen 9 7950X3D (**shared with another VM running long jobs**;
see the resource constraint in `GOAL.md`).

## What was done

* User-space toolchain: CUDA 13.4.3 from NVIDIA redist (`code/setup_toolchain.sh`, sha256-checked),
  the user's Rust 1.100.1. No sudo, no global configuration changes.
* Built the Medley et al. ALENEX 2027 artifact for `sm_89` plus its baselines at pinned commits
  (`code/alenex_baseline.sh`). FlipGraphGPU needed a one-line `<cstdint>` include under GCC 15.
* Wrote the Rust core `code/fmm`: F2 schemes for any `<m,n,p>` with at most 64 entries per matrix,
  an exact Brent check mod 2, artifact-format I/O, and a reference CPU walker (random-probe flips,
  full reduction after every move, plus transition after a plateau of `L` flips without
  reduction, reset to the walker's best when the rank exceeds best + slack). 5 unit tests:
  validity after thousands of random moves on 2x2x2..4x4x4, rediscovery of Strassen's rank 7,
  and an I/O round trip.

## Results

### E1. Throughput of existing engines on the RTX 4090 (`results/e1-alenex-throughput-4090.csv`)

Steps (flips) per second from the naive start, artifact `scripts/throughput.py`:

| size | Medley GPU (no generalized flips) | Perminov FlipGraphGPU (Z2) | Kauers-Moosbauer, 1 core |
|---|---|---|---|
| 3x3 | 1.04e9 | 1.98e8 | 1.83e7 |
| 4x4 | 1.10e9 | 6.89e7 | 1.07e7 |
| 5x5 | 1.02e9 | 3.20e7 | 6.33e6 |
| 6x6 | 1.02e9 | 9.54e6 | 4.0e6 |
| 7x7 | 0.98e9 | 2.73e6 | 2.67e6 |

* The 4090 matches the paper's H200 figure (about 1.1e9 steps/s). The survey's projection
  (1.16e9) was close for this kernel, although its stated method did not produce that number.
* During the run the GPU drew about 121 W of its 480 W limit at 2790 MHz. The kernel is bound
  by integer/warp throughput, not power, so raising the power limit would not help; only
  clock speed matters.
* The KM single-core figures were measured while the host CPU was shared (see Limitations).

### E2. Verifier agreement

`fmm verify` accepts the artifact's rank-245 `<7,7,7>` scheme, all naive starts (3..8) and the
rank-248 corpus samples. The artifact's own `verify_scheme.py` agrees on rank 245. Both the artifact's
verifier and `fmm verify` accept the schemes produced by `fmm` (after a fix: the writer now
emits an uncommented `shape=` line, as the artifact's parser requires).

### E3. Rust CPU walker throughput (`results/e3-fmm-cpu-bench.jsonl`)

Flips per second per thread from the naive start: 1.01e7 (3x3), 1.04e7 (4x4), 9.8e6 (5x5),
9.2e6 (6x6), 8.6e6 (7x7) on 1 thread. The rate barely depends on the format, unlike the KM code. With 14
threads the total was 1.1-1.3e8 (7.9-9.2e6 per thread). The 14-thread runs exceeded the CPU
budget agreed afterwards (at most 12 threads) and ran on a shared host.

### E4. Time to `<4,4,4>`:47 over F2 from the naive scheme

| engine | seeds | wall time (s) | total steps (approx.) |
|---|---|---|---|
| Medley GPU `gr_4x4_cap96` (k=4, plus-denom 4, 4096 walks) | 1-5 | 33.4, 50.7, 60.3, 22.7, 10.5 (median 33.4) | 1.1e10-6.6e10 (time x ~1.1e9/s) |
| `fmm walk` CPU, 14 threads (probes 16, plateau 1e5, slack 2) | 1-2 | 46.6, 98.6 | 3.9e9, 9.6e9 (counted) |

* `<3,3,3>`:23 is found by `fmm walk` in 2 ms.
* CPU seeds 3-5 were stopped on user request (shared CPU), so the CPU sample has only 2 seeds.
* All produced schemes (`<4,4,4>`:47 and `<3,3,3>`:23) pass both verifiers.

## Interpretation

* **Measured:** on this GPU the Medley kernel is about 9x the 14-thread Rust walker in raw
  steps/s and 5-360x the other public engines, depending on format.
* **Hypothesis (weak evidence, 2 CPU seeds on a shared host):** per step, the CPU walk policy
  (long single walks, plateau-triggered plus transitions, reset to best) reaches rank 47 with
  several times fewer total steps than the GPU's 4096 short concurrent walks. If this holds
  on more seeds and harder targets, a GPU kernel with Medley-level throughput and a better walk
  policy could cut the time to target by a factor of several. This is the cheapest thing to test next.

## Limitations

* The CPU is shared with another VM's long-running jobs, so every CPU timing (KM single core,
  `fmm` 1 and 14 threads) can be perturbed. GPU timings are clean (exclusive GPU), but each GPU run
  also keeps one host core busy (busy-wait: user CPU time equals wall time).
* GPU seeds 1-3 of E4 were transcribed from terminal output; their full logs were not kept.
* Only F2 was tested; nothing here addresses `{-1,0,1}` or lifting yet.

## Next step

Stage 1 proper: write a Rust host (`cudarc` or a thin FFI) plus our own warp-register CUDA kernel,
ring-generic from the start (F2 now, `Z_T` next). Factors of all target formats (`<4,4,5>`,
`<4,5,5>`, `<4,5,6>`) have at most 32 entries, so a ternary factor `(pos, neg)` packs into
one 64-bit `__match_any_sync` key. Compare walk policies on the GPU by steps to target, not
only by steps/s.
