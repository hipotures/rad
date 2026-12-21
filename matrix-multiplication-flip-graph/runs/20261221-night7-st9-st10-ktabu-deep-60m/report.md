# Night 7: Deep `st9`/`st10` `kTabu` (`slack=16`, `2 × 1800s`)

## Objective

Run Batch 7 (`night7-st9-st10-ktabu-deep-60m`, `session_id=83a85c4e-4093-4d4e-9b00-879864917469`) on `gpu` (`RTX 4090`, 24564 MiB VRAM, 128 SMs) using the prebuilt `work/builds/cargo-v25/release/fmm` (source commit `bd86b9991`, `FMM_CUDA_ARCH=sm_89`, no recompilation). Both steps ran direct pure-ternary `Z_T` search with `kTabu` (`flags=314941`, `--plateau 3000`, `--harvest-every 4`, `--slack 16`, `2048w = 4.00 waves`, `--plus-denom 0`, `--pool-delta 2`, `--pool-every 5`, `--islands 8`):

1. `step1-st9-ktabu` (`1800s`, `--no-wake`, `--seed 2026122171`, target `< 239`): multi-start from `st9_r239_zt.scheme.txt` (`nnz=1811`) + `st9_r278_block45_proj_zt.scheme.txt` (`nnz=2293`).
2. `step2-st10-ktabu` (`1800s`, wake-enabled, `--seed 2026122172`, target `< 313`): multi-start from `st10_r313_zt.scheme.txt` (`nnz=2516`) + `st10_r354_block55_zt.scheme.txt` (`nnz=3212`).

All four starting files were verified with `fmm verify-struct` (`mismatches=0, maxden=1, lcmden=1`) before queueing.

## Results

Total flips: **245.63 B** (`245,630,964,509`), zero OOMs, zero verification failures, `100.0%` GPU utilization across both steps.

| Step | Run ID | Format | Secs | Slack | Walks / Waves | Slots | Regs / blk/SM | Flips (B) | Flips/s (M) | Start → Best `Z_T` | Best `nnz` | Verified |
| --- | --- | --- | ---: | ---: | --- | ---: | --- | ---: | ---: | --- | ---: | --- |
| 1 | `dc91bb0f` | `st9` | 1805.4 | 16 | `2048w / 4.00` | 10 | `223 / 1` | 129.27 | 71.6 | **`239 → 237`** | **1849** | `mismatches=0, maxden=1` |
| 2 | `b0238e87` | `st10` | 1800.1 | 16 | `2048w / 4.00` | 12 | `223 / 1` | 116.36 | 64.6 | **`313 → 312`** | **2552** | `mismatches=0, maxden=1` |

### Progression Timestamps

- `step1-st9-ktabu`:
  - `5.985s` (`walk 554`): `rank 238` (`st9_r238_8344eb6ed61ee59d.scheme.txt`, `nnz=1854`, verified)
  - `669.868s` (`walk 336`): **`rank 237`** (`st9_r237_576e5d74a5811bf8_best.scheme.txt`, `nnz=1849`, verified & promoted)
- `step2-st10-ktabu`:
  - `44.914s` (`walk 792`): **`rank 312`** — two verified witnesses produced: `st10_r312_3c29823fdfc78109.scheme.txt` (**`nnz=2552`**, promoted as sparsest) and `st10_r312_b42b3e3e52423366_best.scheme.txt` (`nnz=2553`).

## Promoted Records

Both promoted witnesses were checked line-by-line (skipping `#` and `shape=` headers) with strict regex `^(\d+): ([0+-]+) ([0+-]+) ([0+-]+)$` (`bad=0`, chars `['+', '-', '0']`) and verified with `work/builds/cargo-v25/release/fmm verify-struct`:

- **`st9_r237_zt.scheme.txt`** (`op=st n=9 rank=237 nnz=1849 denominators=[1] mismatches=0 naive=405 maxden=1 lcmden=1`, sha256 `40d87a13311eb2f1ba14814b409dc94e0732ac786ee29cd3d8f719357cbf0e13`):
  - `runs/20261221-night7-st9-st10-ktabu-deep-60m/results/st9_r237_zt.scheme.txt`
  - `runs/20261129T1003Z-structured-formats-n6/results/st9_r237_zt.scheme.txt`
- **`st10_r312_zt.scheme.txt`** (`op=st n=10 rank=312 nnz=2552 denominators=[1] mismatches=0 naive=550 maxden=1 lcmden=1`, sha256 `2a9c0962e4aae9026aa3b4bad428229a85467aa6704d684201de513030a3f225`):
  - `runs/20261221-night7-st9-st10-ktabu-deep-60m/results/st10_r312_zt.scheme.txt`
  - `runs/20261129T1003Z-structured-formats-n6/results/st10_r312_zt.scheme.txt`

## Telemetry & Infrastructure Notes

- `a2 ack b0238e87` succeeded after wakeup.
- `machina-visualis status`:
  - `night7-deep-step1-st9-ktabu`: `pending=0 rejected=0 oldest=0s stale=0`
  - `night7-deep-step2-st10-ktabu`: `pending=0 rejected=0 oldest=0s stale=0`
- `step1-st9-ktabu` logged one transient `mv_source: error sending request` (`unavailable_secs=301`) in `.a2/summary.txt`, while `step2-st10-ktabu` had empty `resource_errors={}` and no telemetry outage. All samples delivered cleanly with zero rejections.

## Cumulative `Z_T` Gains (Nights 1–7, 7 Hours)

- **`st8` `Z_T`**: `173 → 152` (`-21` ranks, naive `288`, gap vs `120 Z[1/2]` `= 32`)
- **`st9` `Z_T`**: `302 → 239 → 237` (`-65` ranks total, naive `405`, `nnz=1849`, gap vs `165 Z[1/2]` `= 72`)
- **`st10` `Z_T`**: *(missing)* `→ 354` (exact `5+5` block) `→ 313 → 312` (`-42` from block55, `-238` vs naive `550`, `nnz=2552`, gap vs `220 Z[1/2]` `= 92`)

## Conclusions & Next Steps

1. Deep `kTabu` (`flags=314941`, `slack=16`, `2048w = 4.00 waves`) continues to break both `st9` and `st10` pure-ternary `Z_T` records, with `st9` dropping rapidly (`238` in `6.0s`, `237` in `669.9s`) and `st10` dropping `313 → 312` in just `44.9s`.
2. Notice the remaining ~`1135s` on `st9` and ~`1755s` on `st10` did not produce further rank drops, suggesting diminishing returns from a single basin without fresh perturbation or wider exploration.
3. **Recommended next step**: launch a fresh deep `kTabu` run from `st9_r237_zt` + `st9_r239_zt` (or a fresh `block45` seed) and `st10_r312_zt` + `st10_r313_zt` (with a new seed, or test a slightly higher `slack` if slot-safe / different `plateau`/`pool-delta`).
