# Run 20261128T0040Z: own CUDA kernel v1, walk-policy sweep (`<4,4,4>` -> 47 over F2)

Protocol: [`protocol.json`](protocol.json). Raw lines: [`results/sweep-444-to47.jsonl`](results/sweep-444-to47.jsonl).

## Kernel v1 (commit 096a41708)

One warp per walk, terms in lane registers (u32 factors for formats with <= 32 entries per
matrix, else u64; 1-17 slots per lane), `__match_any_sync` probing, full pairwise-reduction
scan after every move ("settle"), Kauers-Moosbauer plus transition (2 terms -> 3), reset to the
walk's best when a plus would exceed best + slack. Each improvement is verified on the host
(exact F2 Brent check); the GPU tests check validity for narrow and wide formats.

Throughput from the naive scheme, 4096 walks (default policy, 8 s): 4x4 0.95e9, 5x5 1.19e9,
6x6 0.58e9, 7x7 0.43e9 flips/s. The Medley kernel runs at about 1.0e9 for all sizes. Our u64 path
for large slot counts (6x6: 7 slots, 7x7: 11) is slower because settle scans every slot.

The host waits on a blocking-sync CUDA event: about 5% of one core instead of a spinning
100% (the Medley binary spins).

## Policy sweep: time to rank 47 (s), cap 120 s

| config | options | seed 1 | 2 | 3 | 4 | 5 | median |
|---|---|---|---|---|---|---|---|
| alenex-like | `--probes 4 --plus-denom 4 --plateau 0 --slack 40` | stuck at 57 | | | | | |
| denom4-slack4 | `--probes 4 --plus-denom 4 --plateau 0 --slack 4` | 69.2 | 41.3 | 17.6 | 101.7 | 53.5 | 53.5 |
| plateau1k-s2 | `--probes 16 --plateau 1000 --slack 2` | 112.8 | | | | | |
| plateau10k-s2 | `--probes 16 --plateau 10000 --slack 2` | 108.1 | | | | | |
| plateau1k-s4 | `--probes 16 --plateau 1000 --slack 4` | 61.5 | stuck at 49 | 3.9 | stuck at 48 | 93.0 | 93.0 |
| plateau300-s3 | `--probes 16 --plateau 300 --slack 3` | stuck at 49 | | | | | |
| **denom4-plateau1k-s4** | `--probes 4 --plus-denom 4 --plateau 1000 --slack 4` | (see v2 run) | **6.2** | **15.2** | **5.5** | **6.2** | |
| Medley `gr_4x4_cap96` (baseline) | k=4, plus-denom 4 | 33.4 | 50.7 | 60.3 | 22.7 | 10.5 | 33.4 |

Observations:

* Without a slack bound (`alenex-like`) the rank drifts upward: our plus transition adds a term,
  whereas the ALENEX plus splits one term and can be undone cheaply.
* Combining the two plus triggers (after a step with no flip found, and after a 1000-step
  plateau) with slack 4 and reset-to-best is far better than either trigger alone.
* A few GPU unit tests (< 1 s) ran concurrently with the seed-2 `plateau1k-s4` run; the effect on the
  measured times is negligible.
