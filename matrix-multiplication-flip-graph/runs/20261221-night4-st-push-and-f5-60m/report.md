# Night 4 RTX 4090 60-Minute `st` Push (`kTabu` Breakthrough) & `F5` Campaign (`night4-st-push-and-f5-60m`)

## Objective

Run a sequential 6 x 600 s (`60 min` total) campaign on `gpu` (NVIDIA GeForce RTX 4090, 24 GB VRAM, 128 SMs) via `a2` (`--queue gpu0 --profile gpu-session --session night4-st-push-and-f5-60m`) using the prebuilt `work/builds/cargo-v25/release/fmm` binary (source commit `bd86b9991`, no recompile, hardlinked into each step's `bin/fmm`), exact `4.00` waves on 128 SMs, `--harvest-every 4`, and live Machina Visualis telemetry (`$MV_SPOOL`):

- Steps 1–2: direct pure-ternary `Z_T` (`flags=52797`, `--plateau 3000`) on `st8` and `st9`.
- Step 3: direct pure-ternary `Z_T` on `st10` using **`kTabu` (`flags=314941 = 52797 | 262144`, `--plateau 3000`)**, selected after pre-flight 1-launch probes showed `--plateau 1000` and `--plateau 1500` stayed stuck at `351` while `kTabu` dropped **`351 -> 347` in 6.6 s**.
- Steps 4–6: multi-basin `F5` (`flags=216939`, `--plateau 20000`, `--f3-quad`, `lift-threads=16`) on `ss7`, `ss8`, and `sk8` (only `F5=OK` basins; `ss7_r153_q/r154_q`, `ss8_r230_q`, and `sk8_r220_q/r229_q/r234_q/r235_q/r236_q` excluded). All three fit within `max_slots=8` on the prebuilt binary.

## Headline Breakthroughs

1. **MASSIVE `st10` `Z_T` RECORD WITH `kTabu`: `351 -> 316` (-35 ranks; `nnz: 4162 -> 2564`, `-38.4%` sparser!)**:
   - Closed the `st10` `Z_T` gap vs `220 Z[1/2]` from `131` down to **`96`**, and **-234 (42.5%) below naive `550`**.
   - Discovered `24` distinct intermediate ranks (`347..316`) across the 600 s window and was **still descending at `532.2 s`** (`319@409s -> 318@461s -> 317@493s -> 316@532s`).
   - Strictly pure ternary `{'0': 49576, '-': 1247, '+': 1317}`, `mismatches=0`, `maxden=1`.
   - Promoted to [`runs/20261129T1003Z-structured-formats-n6/results/st10_r316_zt.scheme.txt`](../20261129T1003Z-structured-formats-n6/results/st10_r316_zt.scheme.txt).
2. **NEW `st9` `Z_T` RECORD: `245 -> 243` (-2 ranks, `-59` cumulative vs Night 2 start `302`; `nnz=2672`)**:
   - Closed the `st9` `Z_T` gap vs `165 Z[1/2]` from `137 -> 80 ->` **`78`**, and **-162 (40.0%) below naive `405`**.
   - Strictly pure ternary `{'0': 30133, '+': 1373, '-': 1299}`, `mismatches=0`, `maxden=1`.
   - Promoted to [`runs/20261129T1003Z-structured-formats-n6/results/st9_r243_zt.scheme.txt`](../20261129T1003Z-structured-formats-n6/results/st9_r243_zt.scheme.txt).

## Measured Results

Exact per-step JSON summaries are stored in [`results/summaries.jsonl`](results/summaries.jsonl), and run parameters are recorded in [`protocol.json`](protocol.json). Total compute: **471.9 B flips** across 60 minutes, `93.8%–100.0%` GPU duty cycle.

| Step | a2 Run ID | Format | Ring | Flags | Starts | Start -> Best | Kernel / Wall (s) | Duty | Throughput (`flips/s`) | Total Flips | Kernel (`regs`, `blk/SM`, `slots`, `waves`) | Pool Copies | Tested / Lifted | Outcome (`mismatches=0`) |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| 1 | `2dd18a2e` | `st8` | `Z_T` | `52797` | 2 (`r152, 159`) | 152 -> 152 | 600.5 / 600.6 | 100.0% | **367.0 M** | **220.4 B** | 217, 2, 6, 4.00 | 2,048 | — | Held `r152` (`nnz=1528`) |
| 2 | `4124a0e2` | `st9` | `Z_T` | `52797` | 2 (`r245, 278`) | **245 -> 243** | 602.1 / 602.3 | 100.0% | 168.0 M | 101.2 B | 216, 1, 9, 4.00 | 1,024 | — | **NEW `Z_T` RECORD `r243`, `nnz=2672`** (-59 vs `r302`) |
| 3 | `07bc9f27` | `st10` | `Z_T` | **`314941`** | 2 (`r351, 354`) | **351 -> 316** | 603.2 / 603.2 | 100.0% | 61.6 M | 37.2 B | 223, 1, 12, 4.00 | **13,759** | — | **NEW `Z_T` RECORD `r316`, `nnz=2564`** (-35 vs `r351`, -234 vs naive!) |
| 4 | `2e8b0b6d` | `ss7` | `F5` | `216939` | 7 (`r149..161`) | 149 -> 149 | 600.8 / 610.2 | 98.5% | 68.5 M | 41.2 B | 168, 1, 6, 4.00 | 1,168 | 10,356 / 9,207 | Held `r149` (`0` `Z`/`Z[1/2]`/`Z_T`; best `Q nnz=2333, md=203`) |
| 5 | `f69432f6` | `ss8` | `F5` | `216939` | 7 (`r220..234`) | 220 -> 220 | 603.1 / 611.1 | 98.7% | 43.6 M | 26.3 B | 168, 1, 8, 4.00 | 1,462 | 1,590 / 73 | Held `r220` (`0` `Z`/`Z[1/2]`/`Z_T`; best `Q nnz=3283`) |
| 6 | `4476c687` | `sk8` | `F5` | `216939` | 7 (`r215..227`) | 215 -> 215 | 603.1 / 643.2 | 93.8% | 75.8 M | 45.7 B | 168, 1, 8, 4.00 | 1,755 | 420 / 273 | Held `r215` (`0` `Z`/`Z[1/2]`/`Z_T`; `199/202` OK, `3` `i128` overflow) |

### Descent Timelines

- **`st9` (`4124a0e2`, `245 -> 243`)**: `244 (35.1s)`, **`243 (156.7s)`**.
- **`st10` (`07bc9f27`, `kTabu`, `351 -> 316`)**: `347 (6.6s)`, `346 (19.7s)`, `345 (32.7s)`, `343 (39.2s)`, `342 (45.7s)`, `341 (52.2s)`, `340 (65.2s)`, `338 (71.7s)`, `336 (78.1s)`, `334 (104.0s)`, `333 (130.0s)`, `331 (136.5s)`, `330 (142.9s)`, `329 (155.9s)`, `327 (168.9s)`, `326 (201.4s)`, `325 (214.4s)`, `323 (233.9s)`, `322 (285.9s)`, `320 (311.9s)`, `319 (409.2s)`, `318 (461.0s)`, `317 (493.4s)`, **`316 (532.2s)`**.

## Exact Verification

```text
runs/20261129T1003Z-structured-formats-n6/results/st9_r243_zt.scheme.txt:  op=st n=9  rank=243 nnz=2672 denominators=[1] mismatches=0 naive=405 maxden=1 lcmden=1
runs/20261129T1003Z-structured-formats-n6/results/st10_r316_zt.scheme.txt: op=st n=10 rank=316 nnz=2564 denominators=[1] mismatches=0 naive=550 maxden=1 lcmden=1
```

Both promoted `Z_T` records were verified character-by-character to contain strictly `{'0', '+', '-'}`.

## Observations & Operational Notes

1. **`kTabu` unlocked a qualitative step-change on `st10`**: At identical `--plateau 3000`, `flags=52797` held `st10` flat at `351` across all 600 s of Night 3 (and `--plateau 1000/1500` probes also stayed at `351`). Enabling `kTabu` (`| 262144 -> flags=314941`) dropped `st10` from **`351 -> 316`** in 600 s despite `2.2x` lower raw `flips/s` (`61.6 M` vs `134.5 M`).
2. **`verify-struct` `i128` overflow on 3 `sk8 F5` huge-denominator lifts**: In Step 6 (`sk8 F5`), `199/202` saved lifted `Q` files verified `mismatches=0`; the remaining `3` triggered an `i128 overflow in exact rational arithmetic` panic inside `rs/structcheck.rs:33` (not a mismatch, and none of the `sk8` lifts improved ring or rank).
3. **Telemetry & wakes**: Step 6 (`4476c687`) emitted the same `TELEMETRY_UNAVAILABLE` probe alert (`mv_source: error sending request`) despite `machina-visualis doctor` reporting all `OK`. Both the alert and the `DONE` wake were acknowledged cleanly via `a2 ack 4476c687-db6f-46cf-afed-28cc723a9fa8`.
4. **Raw artifacts**: All intermediate `st10_r347..r317` / `st9_r244` schemes, `lift.jsonl`, `lifted/`, `mod4/`, `stderr.log`, and `verify.log` remain in ignored local storage under `work/a2-sessions/night4-st-push-and-f5-60m/step*/out/`.

## Recommended Next Steps

- **Run `kTabu` (`flags=314941`) on `st8 r152`, `st9 r243`, and `st10 r316`!** `st10` was still dropping rapidly at `532 s`, and `kTabu` has **not yet been tested** on `st8` (`r152` plateaued without `kTabu`), `st9` (`r243`), `st7` (`r96`), `sk7` (`r156`), `ss6` (`r105`), `sk6` (`r93`), or `kk8` (`r227`). That is the highest-leverage next batch by far.
