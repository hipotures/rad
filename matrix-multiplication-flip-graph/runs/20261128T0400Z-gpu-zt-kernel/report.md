# Run 20261128T0400Z: GPU flip-graph search over {-1,0,1} (ZT)

Protocol: [`protocol.json`](protocol.json). Raw lines: [`results/`](results/). Kernel: commit ad342fc7e
(`cuda/walk.cu`, template flag `kZT`). Logs and schemes of the first runs and of the baselines are in
ignored `work/logs/` and `work/raw/` (see protocol).

## Question

Does the warp-per-walk kernel, extended to coefficients in {-1,0,1}, find integer schemes at least as
fast as Perminov's ZT engines on the same machine, and which walk policy suits ZT?

## Method

* ZT factors are packed as `pos | neg << 32` (at most 32 entries per matrix). A flip
  `x += λσ y`, `y -= λ x` is applied only if both results stay ternary; terms are matched on a
  sign-canonical key (lowest nonzero coefficient made +1); merges and the plus transition carry signs.
* Every improvement is verified exactly over Z on the host before it is written.
* Baselines on the same VM: `ternary_flip_graph` @1ab814b3 with 8 OpenMP threads (CPU shared with
  another VM, so at most 8 threads were used), and `FlipGraphGPU` @ca8ac1c0 in its integer mode on the
  RTX 4090.
* Policy sweeps on `<3,4,5>` (naive rank 60, target 47, best known over Z 47), 120 s per run, then a
  confirmation on `<4,4,4>` (target 49), 120 s cap.

## Results

### Validation and first runs (default F2 policy: `--plus-denom 4 --plateau 1000 --slack 4`)

| format | ours (120 s cap) | ternary_flip_graph, 8 threads | FlipGraphGPU int, 120 s |
|---|---|---|---|
| `<3,3,3>` → 23 | 0.13 s | - | - |
| `<4,4,4>` → 49 | 100 s | 116 s (seed 1) | best 61 |
| `<3,4,5>` best in 120 s | 52 | 50 | best 58 |

All schemes written by our engine verify over Z. Our kernel ran at about 0.88e9 flips/s against about
2.6e7 for ternary_flip_graph (about 3.1e9 flips in 120 s), so the same or a worse result came from
about 34 times more flips. Hypothesis: the default F2 policy, which makes a plus transition about once
per 1.1e3 flips, is far too eager over ZT (ternary_flip_graph: once per 5e3..1e5 iterations).

### Policy sweep on `<3,4,5>`, best rank after 120 s

| config | plus-denom | plateau | pool | seed 1 | seed 2 | plus transitions (seed 1) |
|---|---|---|---|---|---|---|
| zt-d4-p1k (F2 default) | 4 | 1k | - | 52 | | 2.1e8 |
| zt-d4-p1k-pool | 4 | 1k | D2 N5 | 49 | | 1.5e8 |
| zt-d64-p10k | 64 | 10k | - | 50 | | 1.7e7 |
| zt-d0-p10k | off | 10k | - | 50 | | 1.0e7 |
| zt-d0-p10k-pool | off | 10k | D2 N5 | 49 | | 1.1e7 |
| **zt-d0-p50k** | off | 50k | - | **48** | | 2.1e6 |
| **zt-d0-p50k-pool** | off | 50k | D2 N5 | **48** | **48** | 2.1e6 |
| zt-d0-p50k-s8 (slack 8) | off | 50k | - | 48 | 50 | 2.1e6 |
| zt-d0-p200k | off | 200k | - | 49 | 49 | 5.2e5 |
| zt-d0-p200k-pool | off | 200k | D2 N5 | 49 | 48 | 5.0e5 |

ternary_flip_graph reached 50 in the same 120 s (seed 1). Throughput is the same for all configs
(0.85-0.93e9 flips/s); only the walk changes.

### `<4,4,4>` → 49 over Z, time to target

| engine | seed 1 | seed 2 | seed 3 | median |
|---|---|---|---|---|
| **ours, zt-d0-p50k** | **37.7 s** | **30.4 s** | **60.6 s** | **37.7 s** |
| ours, zt-d0-p50k-pool | 37.7 s | not in 120 s (50) | not in 120 s (50) | - |
| ours, F2 default policy (first run) | 100 s | | | |
| ternary_flip_graph, 8 threads (300 s cap) | 116 s | not in 300 s (51) | 184.6 s | 184.6 s |

Raw: [`results/sweep-444-to49.jsonl`](results/sweep-444-to49.jsonl); ternary_flip_graph logs
`work/logs/tfg-444*.log`.

## Interpretation

* Measured: over ZT, cutting the plus-transition rate by a factor of 100 (one per ~5e4 flips) moves the
  120 s result on `<3,4,5>` from 52 to 48 on both seeds, two ranks better than ternary_flip_graph on
  8 threads. Plateau 50k is better than 10k and not worse than 200k; slack 8 is not better than 4.
* Measured: on `<4,4,4>` the tuned policy reaches 49 in a median of 38 s (3/3 seeds), against 185 s
  (2/3 seeds within 300 s) for ternary_flip_graph on 8 threads, about 5 times faster on this machine.
* Measured: the elite pool helps when plus transitions are frequent (52 → 49 on `<3,4,5>`), is neutral
  at plateau 50k on `<3,4,5>`, and hurts on `<4,4,4>` (2 of 3 seeds stalled at 50). Likely cause
  (hypothesis): copying elites collapses the diversity that the slow plus schedule needs.
* Inferred: over ZT a plus transition destroys more structure than over F2 (fewer flips are legal,
  since results must stay ternary), so walks need much longer between them to re-reduce.
* FlipGraphGPU in pure-flip integer mode is not competitive (58 and 61 after 120 s); its default
  mode with meta flips wandered to other formats and is not comparable.

## Limitations

* One or two seeds per sweep config; the differences of one rank between neighbouring configs are
  within seed noise. The 4x4 confirmation uses three seeds.
* ternary_flip_graph was limited to 8 threads by the shared CPU; it scales with cores, so this is a
  same-machine comparison, not a per-flip efficiency claim.
* `<3,4,5>` best known over Z is 47; none of the runs reached it in 120 s.

## Next step

Use plateau 50k without pool (`--plus-denom 0 --plateau 50000 --slack 4`) as the ZT default for the
gap formats `<4,4,5>`, `<4,5,5>`, `<4,5,6>`.
