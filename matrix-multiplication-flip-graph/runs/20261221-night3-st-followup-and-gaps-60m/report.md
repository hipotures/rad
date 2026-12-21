# Night 3 RTX 4090 60-Minute `st` Follow-Up & `F3` Gap Campaign (`night3-st-followup-and-gaps-60m`)

## Objective

Run a sequential 6 x 600 s (`60 min` total) campaign on `gpu` (NVIDIA GeForce RTX 4090, 24 GB VRAM, 128 SMs) via `a2` (`--queue gpu0 --profile gpu-session --session night3-st-followup-and-gaps-60m`) using the prebuilt `work/builds/cargo-v25/release/fmm` binary (source commit `bd86b9991`, no recompile, hardlinked into each step's `bin/fmm`), exact integer waves on 128 SMs, `--harvest-every 4`, and live Machina Visualis telemetry (`$MV_SPOOL`):

- Steps 1–3: direct pure-ternary `Z_T` (`flags=52797`, `--plateau 3000`) on `st8`, `st9`, and `st10`.
- Steps 4–6: multi-basin `F3` (`flags=216939`, `--plateau 20000`, `--f3-quad`, `lift-threads=16`) on `st7`, `kk8`, and `sk7` (only `F3=OK` basins; `kk8_r216_q/r217_q/r219_q/r229_q` and `sk7_r142_q/r149_q/r156_q` excluded).

## Headline Breakthroughs

1. **NEW `st8` `Z_T` RECORD: `159 -> 152` (-7 ranks, `-21` cumulative vs Night 2 start `173`; `nnz: 1650 -> 1528`)**:
   - Closed the `st8` `Z_T` gap vs `120 Z[1/2]` from `53 -> 39 ->` **`32`**, and **-136 (47.2%) below naive `288`**.
   - Strictly pure ternary `{'0': 14888, '+': 774, '-': 754}`, `mismatches=0`, `maxden=1`.
   - Promoted to [`runs/20261129T1003Z-structured-formats-n6/results/st8_r152_zt.scheme.txt`](../20261129T1003Z-structured-formats-n6/results/st8_r152_zt.scheme.txt).
2. **NEW `st9` `Z_T` RECORD: `302 -> 245` (-57 ranks, `-18.9%`; `nnz: 4808 -> 2671`, `-44.4%` sparser)**:
   - Closed the largest `Z_T` gap in the catalog vs `165 Z[1/2]` from `137` down to **`80`**, and **-160 (39.5%) below naive `405`**.
   - Exact projection of Night 2's `st10_r354_block55_zt` (dropping index `4`, exact `4+5` block) yielded [`st9_r278_block45_proj_zt.scheme.txt`](results/st9_r278_block45_proj_zt.scheme.txt) (`rank=278, nnz=2293, mismatches=0`, `-24` below `st9_r302_zt`); projection of `st10_r351_zt` (dropping index `9`) yielded `r280` (`nnz=2851`).
   - RTX 4090 `Z_T` search then descended **`278 -> 264 (3.2 s) -> ... -> 245 (429.6 s)`** (**-33 more ranks**), strictly pure ternary `{'0': 30404, '+': 1316, '-': 1355}`, `mismatches=0`, `maxden=1`.
   - Promoted to [`runs/20261129T1003Z-structured-formats-n6/results/st9_r245_zt.scheme.txt`](../20261129T1003Z-structured-formats-n6/results/st9_r245_zt.scheme.txt).

## Measured Results

Exact per-step JSON summaries are stored in [`results/summaries.jsonl`](results/summaries.jsonl), and run parameters are recorded in [`protocol.json`](protocol.json). Total compute: **811.8 B flips** across 60 minutes, `98.0%–100.0%` GPU duty cycle, **0 verification failures** across all `26` saved `Z_T` schemes, `3` final `F3` schemes, and `1,323` saved lifted schemes.

| Step | a2 Run ID | Format | Ring | Starts | Start -> Best | Kernel / Wall (s) | Duty | Throughput (`flips/s`) | Total Flips | Kernel (`regs`, `blk/SM`, `slots`, `waves`) | Pool Copies | Tested / Lifted | Outcome (`mismatches=0`) |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| 1 | `c575f2ce` | `st8` | `Z_T` | 2 (`r159, 173`) | **159 -> 152** | 601.1 / 601.2 | 100.0% | 358.4 M | 215.4 B | 217, 2, 6, 4.00 | 4,079 | — | **NEW `Z_T` RECORD `r152`, `nnz=1528`** (-7 ranks!) |
| 2 | `66769b66` | `st9` | `Z_T` | 3 (`r278, 280, 302`) | **278 -> 245** | 601.6 / 601.7 | 100.0% | 153.2 M | 92.2 B | 217, 1, 10, 4.00 | 8,687 | — | **NEW `Z_T` RECORD `r245`, `nnz=2671`** (-57 vs `r302`!) |
| 3 | `141e6961` | `st10` | `Z_T` | 2 (`r351, r354`) | 351 -> 351 | 602.9 / 603.0 | 100.0% | 134.5 M | 81.1 B | 217, 1, 12, 4.00 | 914 | — | Held `r351` (`nnz=4162`) |
| 4 | `e6ffa14a` | `st7` | `F3` | 5 (`r84..100`) | 84 -> 84 | 607.7 / 608.4 | 99.9% | 7.5 M | 4.5 B | 94, 5, 4, 2.00 | 4,096 | 13,045 / 13,045 | Held `r84` (`3,911` `Z[1/2]`, `0` `Z`/`Z_T`; best `nnz=798`) |
| 5 | `083aae03` | `kk8` | `F3` | 7 (`r216..239`) | 216 -> 216 | 594.7 / 601.7 | 98.8% | 319.7 M | 190.1 B | 124, 2, 8, 2.00 | 1,755 | 7,660 / 7,660 | Held `r216` (`3` `Z`, `30` `Z[1/2]`, `0` `Z_T`; best `Z nnz=3248`) |
| 6 | `256095d5` | `sk7` | `F3` | 7 (`r142..162`) | 142 -> 142 | 590.5 / 602.8 | 98.0% | 386.9 M | 228.5 B | 128, 2, 6, 4.00 | 3,510 | 8,880 / 6,627 | Held `r142` (`1,259` `Z[1/2]`, `0` `Z`/`Z_T`; best `nnz=2318`) |

### Descent Timelines

- **`st8` (`c575f2ce`, `159 -> 152`)**: `158 (16.3s)`, `157 (107.8s)`, `156 (247.5s)`, `155 (268.0s)`, `154 (350.3s)`, `153 (416.5s)`, **`152 (437.0s)`**.
- **`st9` (`66769b66`, `278 -> 245`)**: `264 (3.2s)`, `263 (6.2s)`, `262 (9.3s)`, `259 (15.4s)`, `257 (18.1s)`, `256 (34.3s)`, `254 (58.5s)`, `253 (74.7s)`, `252 (88.1s)`, `251 (165.8s)`, `250 (184.5s)`, `249 (237.9s)`, `248 (251.2s)`, `247 (264.5s)`, `246 (317.9s)`, **`245 (429.6s)`**.

## Exact Verification

```text
runs/20261129T1003Z-structured-formats-n6/results/st8_r152_zt.scheme.txt:               op=st n=8 rank=152 nnz=1528 denominators=[1] mismatches=0 naive=288 maxden=1 lcmden=1
runs/20261129T1003Z-structured-formats-n6/results/st9_r245_zt.scheme.txt:               op=st n=9 rank=245 nnz=2671 denominators=[1] mismatches=0 naive=405 maxden=1 lcmden=1
runs/20261221-night3-st-followup-and-gaps-60m/results/st9_r278_block45_proj_zt.scheme.txt: op=st n=9 rank=278 nnz=2293 denominators=[1] mismatches=0 naive=405 maxden=1 lcmden=1
```

All promoted and archived `Z_T` schemes were verified character-by-character to contain strictly `{'0', '+', '-'}`.

## Observations & Operational Notes

1. **`st7 F3` high-miss anomaly**: Step 4 (`e6ffa14a`, `st7 F3` starting at `r84`) recorded **`misses=51.79 B` vs `flips=4.53 B` (`7.5 M flips/s`, `steps/s=92.7 M`)**, matching the 3.5 s pre-flight probe (`misses=160 M / flips=660 M`). Even though `5120w` hit exact `2.00` waves, the `st7 r84` `F3` neighborhood appears heavily constrained under `flags=216939`.
2. **Telemetry & wakes**: Step 6 (`256095d5`) emitted the same `TELEMETRY_UNAVAILABLE` probe alert (`mv_source: error sending request`) despite `machina-visualis doctor` reporting all `OK`. Both the alert and the `DONE` wake were cleanly acknowledged with `a2 ack 256095d5-8a2a-4ac6-bbd7-97eba17d6c31`.
3. **Raw artifacts**: Intermediate `st8`/`st9` schemes, `lift.jsonl`, `lifted/`, `mod4/`, `stderr.log`, and `verify.log` remain in ignored local storage under `work/a2-sessions/night3-st-followup-and-gaps-60m/step*/out/`.

## Recommended Next Steps

- **Keep pushing `st8` (`r152`) and `st9` (`r245`) in `Z_T`**: both were still descending past `429 s` of their `600 s` windows (`st8`: `153@416s -> 152@437s`; `st9`: `246@318s -> 245@430s`).
- **Build a `st10` block seed using the new `st9_r245_zt` (`9+1` composition)** or **re-run `st10` with `--plateau 1000` / `--slack 12` / `kTabu`**: `st10 r351` is far above `st9 r245 + (9+1 overhead)` — note `9+1` adds `45 + 81 + 9 + 10 = 145 -> 390` (above `351`), so a better attack on `st10` is optimizing `gt5` / `sg5` or running `kTabu`/wider slack on `st10 r351 + r354`.
- **Switch `st7`, `kk8`, and `sk7` away from `F3` `flags=216939`** (either `F2`/`F5`, or `st7` from `r93/r96` without `r84` to avoid the 92% miss rate).
