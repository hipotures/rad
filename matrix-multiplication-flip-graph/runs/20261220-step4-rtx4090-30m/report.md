# Step 4 RTX 4090 30-Minute Campaign (`step4-rtx4090-30m`)

## Objective

Run a sequential 6 x 300 s (`30 min` total) production campaign on `gpu` (NVIDIA GeForce RTX 4090, 24 GB VRAM, 32 CPU threads) via `a2` (`--queue gpu0 --profile gpu-session --session step4-rtx4090-30m`) using the split-compiled `fmm` release binary built from commit `bd86b9991` (`FMM_CUDA_ARCH=sm_89`):

- **Steps 1–5 (`F5` with `--f3-quad`, `--flags 216939`, `--plateau 20000`)**: probe for rank drops or ring/sparsity upgrades on `kw5` (r53), `ww5` (r61), `ug6` (r102), `ss6` (r95), and `oct` (r25) using the `F5V32` / `F5V64` kernels.
- **Step 6 (`kw5` `F2` multi-start `r53..55`, `--flags 199791`, `--plateau 5000`)**: benchmark and test the fixed `F2` kernel (`80 regs`, `6 blocks/SM`, dynamic plateau stagnation scaling) together with the liftability-prioritized `Harvester` (`16` lift threads).

## Methodology & Configuration

- Binary: built once with `FMM_CUDA_ARCH=sm_89` in `work/builds/cargo-v25/release/fmm` (`6m 06s` parallel CUDA compile).
- Sandbox note: the first submission (`29e0dd48..dca6f1c4`) failed immediately with exit code `127` because the `fmm` binary path lived outside `bwrap`'s `--session-dir`. Hardlinking `bin/fmm` inside each step's `r2/` session directory resolved this cleanly; all 6 `r2` steps exited `0` with live Machina Visualis telemetry (`$MV_SPOOL`) and `.a2/stop` -> `exit 75` handling.
- Parameters: `--walks 4096 --slack 8 --lift-threads 16 --seconds 300 --pool-every 5 --islands 8 --max-mod4-files 200 --max-lifted-files 1000 --harvest-drain 64 --save-best`. Because `fmm gpu` computes CUDA `slots` automatically as `ceil((max_rank + slack + 1) / 32)` (there is no `--slots` CLI flag), `--slack 8` kept `slots <= 4` on every step (`2, 3, 4, 4, 2, 2`) while preserving full `kBigBurst` (`2..8`) burst amplitude.
- Multi-start selection for Step 6: 4 verified odd-denominator `kw5` basins (`kw5_r53_z`, `kw5_r53_q`, `kw5_r54_z`, `kw5_r55_zt`), keeping `max_rank = 55` so `55 + 8 + 1 = 64` fits in `slots = 2` (selecting the 80-register `launch_f2<uint32_t, 2, false>` kernel).

## Measured Results

Raw per-step JSON records are preserved in [`results/summaries.jsonl`](results/summaries.jsonl).

| Step | a2 Run ID | Format | Ring | Start -> Best Search Rank | Wall / Kernel (s) | Throughput (`flips/s`) | Kernel (`regs`, `blk/SM`, `slots`, `waves`) | Resets | Harvest Tested | Lifted (Exact Q/Z) | Best Verified Outcome (`mismatches=0`) |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| 1 | `8f77854d` | `kw5` | `F5` (`F5V32`) | 53 -> 53 | 300.2 / 298.4 | **552.2 M** | 124, 4, 2, 2.00 | 439,444 | 134,807 | 134,806 (`16` `maxden=1`) | `r53 Z`, `nnz=733` (ties baseline `kw5_r53_z`) |
| 2 | `6d75261b` | `ww5` | `F5` (`F5V32`) | 61 -> 61 | 301.4 / 298.8 | **488.8 M** | 124, 4, 3, 2.00 | 385,103 | 182,242 | 182,242 (`100%`) | **`r61 Z[1/2]`, `nnz=604`** (**-3 nnz** vs baseline 607) |
| 3 | `1f076646` | `ug6` | `F5` (`F5V64`) | 102 -> 102 | 307.2 / 299.9 | **168.6 M** | 168, 2, 4, 4.00 | 166,015 | 3,761 | 3,101 | `r102 Q`, best `maxden=8` (`nnz=1789`; baseline `maxden=3`, `nnz=1771`) |
| 4 | `b8f854e3` | `ss6` | `F5` (`F5V64`) | 95 -> 95 | 304.4 / 292.6 | **147.8 M** | 168, 2, 4, 4.00 | 107,978 | 10,087 | 8,671 | **`r95 Q`, `maxden=6`, `lcmden=12`, `nnz=1457`** (**-33 nnz** vs baseline 1490) |
| 5 | `e90c013e` | `oct` | `F5` (`F5V32`) | 25 -> 25 | 301.3 / 298.9 | **409.1 M** | 124, 4, 2, 2.00 | 200,915 | 118,536 | 118,434 | `r25 Z[1/2]` `nnz=304` (baseline 291); `Z[1/8]` `nnz=286` |
| 6 | `0595b21c` | `kw5` | `F2` | **53 -> 51** | 300.4 / 114.7 | **1,562.6 M** | **80**, **6**, 2, 1.33 | 418,620 | 403,077 | 25,733 (`7,421` `maxden=1`) | **F2 `r51`** (0/155 mod4 at r51, 0/1206 at r52); **`r53 Z`, `nnz=685`** (**-48 nnz** vs baseline 733) |

### Exact Verification

All saved schemes in `results/` were independently verified after completion:

```text
kw5_r53_z_nnz685.scheme.txt:  op=kw n=5 rank=53 nnz=685  denominators=[1]             mismatches=0 naive=100 maxden=1 lcmden=1
kw5_r51_f2.scheme.txt:        OK rank 51 kw5 over F2
ww5_r61_q_nnz604.scheme.txt:  op=ww n=5 rank=61 nnz=604  denominators=[1, 2]          mismatches=0 naive=125 maxden=2 lcmden=2
ss6_r95_q_nnz1457.scheme.txt: op=ss n=6 rank=95 nnz=1457 denominators=[1, 2, 3, 4, 6] mismatches=0 naive=216 maxden=6 lcmden=12
```

Coefficient histogram for [`results/kw5_r53_z_nnz685.scheme.txt`](results/kw5_r53_z_nnz685.scheme.txt) (`rank=53`, `Z`):
`{+1: 419, -1: 248, +2: 10, -2: 6, +3: 1, -3: 1}` (`18` non-ternary entries vs `58` `+-2` entries in baseline `kw5_r53_z.scheme.txt`).

## Interpretation & Engineering Findings

1. **Fixed `F2` kernel confirmed on RTX 4090**: Step 6 achieved `regs=80`, `blocks_per_sm=6`, and **1.563 billion flips/s** (`179.2B` flips in `114.7 s` kernel time), with `418,620` active resets under `--plateau 5000` (dynamic plateau scaling working as intended) and `harvest_skipped=0` across `403,143` unique harvested schemes (`16` lift threads kept up with the prioritized `Harvester` queue).
2. **`F2` kernel wall-time ratio**: Step 6 spent `114.7 s` in GPU kernels out of `300.4 s` wall time (`38%` GPU duty cycle) because `harvest_every=1` at `1.56B flips/s` caused frequent host-side `fg_get_all` + `Harvester::submit` synchronization (`403k` unique rank-53 schemes). Increasing `--harvest-every` (e.g., `4..8`) or narrowing `--harvest 52` when chasing rank drops will roughly double effective `F2` flips per wall-second.
3. **`F5` throughput vs basin trapping**: `F5V32` sustained `409–552 M flips/s` (`99%` kernel duty cycle) and `F5V64` sustained `148–169 M flips/s`, generating `134k–182k` exact 5-adic lifts on `n=5`/`oct` and `3k–10k` on `n=6`. However, single-basin warm starts at record rank produced zero `F5` rank drops across all 5 targets (`pool_copies=0` because no walk dropped below the start rank).
4. **Liftability gap on `kw5` `F2`**: Step 6 reached verified `F2` rank `51` (`155` unique schemes tested at r51) and `52` (`1,206` tested at r52), with `0` passing `general_mod4` at either rank, whereas `228,314 / 401,716` (`56.8%`) passed `general_mod4` at rank `53` yielding `25,733` exact lifts (`7,421` over `Z`, including `nnz=685`).

## Limitations & Recommended Next Steps

- No characteristic-0 rank record dropped below the existing frontier (`kw5: 53`, `ww5: 61`, `ug6: 102`, `ss6: 95`, `oct: 25`), though three verified sparsity improvements (`kw5 r53 Z` `733 -> 685`, `ss6 r95 Q` `1490 -> 1457`, `ww5 r61 Z[1/2]` `607 -> 604`) and a verified `kw5` `F2` rank-51 scheme were produced.
- Because `F5` single-basin warm starts remained trapped at their start rank with `pool_copies=0`, next campaigns aiming for char-0 rank drops should combine:
  1. **Multi-basin / naive-start `F5` and `F3` runs** (giving `islands=8` diverse trajectories rather than a single warm-start basin).
  2. **Higher `--harvest-every 4` (or `--harvest 52`) on fast `F2` runs** so the `1.56B flips/s` kernel stays near `90%+` GPU duty cycle instead of spending `62%` of wall time in host harvest transfer, plus `6144` walks (`2.000` waves on 128 SMs) for zero tail-wave loss.
  3. **Targeted `Z_T` / `Z` polishing** from the new `kw5_r53_z_nnz685` scheme (`only 18 non-ternary entries`, `nnz=685`) to test whether `kw5` admits pure-ternary `Z_T` rank `53` or `54` (current `Z_T` catalog record is `55`).
