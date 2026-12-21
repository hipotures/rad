# Night 2 RTX 4090 60-Minute Direct `Z_T` Gap-Closing Campaign (`night2-zt-gaps-60m`)

## Objective

Run a sequential 6 x 600 s (`60 min` total) direct pure-ternary `Z_T` campaign on `gpu` (NVIDIA GeForce RTX 4090, 24 GB VRAM, 128 SMs) via `a2` (`--queue gpu0 --profile gpu-session --session night2-zt-gaps-60m`) using the prebuilt `work/builds/cargo-v25/release/fmm` binary (source commit `bd86b9991`, no recompile, hardlinked into each step's `bin/fmm`), `flags=52797`, `--plateau 2000`, `--harvest-every 4`, exact integer waves on 128 SMs, and live Machina Visualis telemetry (`$MV_SPOOL`).

## Headline Breakthroughs

1. **NEW `st8` `Z_T` RECORD: `173 -> 159` (-14 ranks, `nnz: 2000 -> 1650`, `-17.5%`)**:
   - Closed the `st8` `Z_T` gap from `53` down to **`39`** vs `120 Z[1/2]`, and **-129 (44.8%) below naive `288`**.
   - Every intermediate rank `172..159` was saved and verified with `mismatches=0`, strictly pure ternary `{-1, 0, +1}` (`0: 15,522, +: 814, -: 836`).
   - Promoted to [`runs/20261129T1003Z-structured-formats-n6/results/st8_r159_zt.scheme.txt`](../20261129T1003Z-structured-formats-n6/results/st8_r159_zt.scheme.txt).
2. **FIRST `st10` `Z_T` RECORD IN CATALOG: `rank=351` (`nnz=4162`, pure ternary `{-1, 0, +1}`)**:
   - Closed the **last missing `Z_T` cell** in `rank-catalog.json` (**-199 / 36.2% below naive `550`**).
   - Because `st10 naive` (`550 + slack 8`) exceeds the prebuilt CUDA capacity (`max_slots=14 -> 448` at `wide=1, ring=1`), we constructed an exact `5+5` block pure-ternary start [`st10_r354_block55_zt.scheme.txt`](results/st10_r354_block55_zt.scheme.txt) from verified `st5_r39_zt (x2) + gt5_r63_zt (x2) + sg5_r75_zt (x2)` (`rank=354, nnz=3212, mismatches=0`, fits in `12` slots).
   - RTX 4090 `Z_T` search descended **`354 -> 353 (3.2 s) -> 352 (6.3 s) -> 351 (27.6 s)`**, strictly pure ternary (`0: 53,753, +: 2,126, -: 2,036`).
   - Promoted to [`runs/20261129T1003Z-structured-formats-n6/results/st10_r351_zt.scheme.txt`](../20261129T1003Z-structured-formats-n6/results/st10_r351_zt.scheme.txt).

## Measured Results

Exact per-step JSON summaries are stored in [`results/summaries.jsonl`](results/summaries.jsonl), and run parameters are recorded in [`protocol.json`](protocol.json). Total compute: **1,410.4 B flips** (~1.41 trillion) across 60 minutes at **100.0% GPU duty cycle** across all 6 steps.

| Step | a2 Run ID | Format | Starts (`Z_T`) | Start -> Best `Z_T` | Kernel / Wall (s) | Duty | Throughput (`flips/s`) | Total Flips | Kernel (`regs`, `blk/SM`, `slots`, `waves`) | Pool Copies | Outcome (`mismatches=0`) |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| 1 | `1f6375ee` | `st8` | 1 (`r173`) | **173 -> 159** | 602.1 / 602.3 | 100.0% | 351.0 M | 211.4 B | 217, 2, 6, 4.00 | 10,990 | **NEW `Z_T` RECORD `r159`, `nnz=1650`** (-14 ranks!) |
| 2 | `6fd22982` | `st10` | 1 (`r354` block55) | **354 -> 351** | 601.0 / 601.1 | 100.0% | 133.6 M | 80.3 B | 217, 1, 12, 4.00 | 771 | **FIRST `Z_T` RECORD `r351`, `nnz=4162`** (-199 vs naive `550`) |
| 3 | `428f57f2` | `sk7` | 6 (`r156..162`) | 156 -> 156 | 600.5 / 600.6 | 100.0% | 357.4 M | 214.6 B | 217, 2, 6, 4.00 | 2,047 | Held `r156` (`nnz=1961`) |
| 4 | `ae872922` | `st7` | 3 (`r96..100`) | 100 -> 96 | 600.2 / 600.4 | 100.0% | **686.5 M** | **412.0 B** | 128, 4, 4, 2.00 | 2,731 | Held `r96` (`nnz=928`) |
| 5 | `53ce74a4` | `ss6` | 2 (`r105, 111`) | 105 -> 105 | 600.3 / 600.5 | 100.0% | 365.3 M | 219.3 B | 218, 2, 4, 4.00 | 0 | Held `r105` (`nnz=1371`) |
| 6 | `f1bed0b2` | `sk6` | 5 (`r93..101`) | 100 -> 93 | 600.1 / 600.2 | 100.0% | 454.6 M | 272.8 B | 218, 2, 4, 4.00 | 2,458 | Held `r93` (`nnz=1080`) |

### Descent Timelines

- **`st8` (`1f6375ee`, `173 -> 159`)**: `172 (2.5s)`, `171 (11.8s)`, `170 (42.2s)`, `169 (49.2s)`, `168 (79.6s)`, `167 (96.1s)`, `166 (107.8s)`, `165 (114.8s)`, `164 (124.2s)`, `163 (131.2s)`, `162 (142.9s)`, `161 (168.7s)`, `160 (231.9s)`, **`159 (276.3s)`**.
- **`st10` (`6fd22982`, `354 -> 351`)**: `353 (3.2s)`, `352 (6.3s)`, **`351 (27.6s)`**.

## Exact Verification

```text
runs/20261129T1003Z-structured-formats-n6/results/st8_r159_zt.scheme.txt:  op=st n=8  rank=159 nnz=1650 denominators=[1] mismatches=0 naive=288 maxden=1 lcmden=1
runs/20261129T1003Z-structured-formats-n6/results/st10_r351_zt.scheme.txt: op=st n=10 rank=351 nnz=4162 denominators=[1] mismatches=0 naive=550 maxden=1 lcmden=1
runs/20261221-night2-zt-gaps-60m/results/st10_r354_block55_zt.scheme.txt:  op=st n=10 rank=354 nnz=3212 denominators=[1] mismatches=0 naive=550 maxden=1 lcmden=1
```

All promoted and archived `Z_T` schemes were additionally checked character-by-character to contain strictly `{'0', '+', '-'}`.

## Operational Notes

- Every step ran at `100.0%` GPU duty cycle with `0` OOMs and `0` verification failures.
- Step 6 (`f1bed0b2`) emitted a `TELEMETRY_UNAVAILABLE` alert (`mv_source: error sending request`, `unavailable_secs=301`) even though `machina-visualis doctor` reported `OK` on all checks; both the alert and the subsequent `DONE` wake were acknowledged cleanly via `a2 ack f1bed0b2-d1b3-4f84-b7aa-6e8649e91f70`.
- Raw intermediate schemes (`st8_r172..r160`, `st10_r353..r352`), `stderr.log`, and `verify.log` remain in ignored local storage under `work/a2-sessions/night2-zt-gaps-60m/step*/out/`.

## Recommended Next Steps

- **Push `st8` and `st10` further**: both `st8 r159` and `st10 r351` were found before half the 600 s window elapsed (`276 s` and `28 s`). A follow-up `Z_T` run seeded from `st8_r159_zt` (or multi-basin `r159..r173`) and `st10_r351_zt` / `st10_r354_block55_zt` with wider `--slack` or `kTabu`/restarts is very promising.
- Note that `st10_r354_block55_zt` (`nnz=3212`) is sparser than `st10_r351_zt` (`nnz=4162`); seeding `st10` from both basins can help descend past `351`.
- For `sk7`, `st7`, `ss6`, and `sk6`, direct `Z_T` (`flags=52797`) plateaued at existing catalog ranks (`156`, `96`, `105`, `93`); breaking those walls likely needs `F3`/`F5` lifts or `kTabu`/higher-slack escapes rather than more of the same `Z_T` walk.
