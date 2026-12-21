# Night 5 RTX 4090 60-Minute `kTabu` `Z_T` Blitz (`night5-ktabu-zt-blitz-60m`)

## Objective

Run a sequential 6 x 600 s (`60 min` total) direct pure-ternary `Z_T` campaign using **`kTabu` (`flags=314941 = 52797 | 262144`, `--plateau 3000`, `--harvest-every 4`)** on `gpu` (NVIDIA GeForce RTX 4090, 24 GB VRAM, 128 SMs) via `a2` (`--queue gpu0 --profile gpu-session --session night5-ktabu-zt-blitz-60m`) with the prebuilt `work/builds/cargo-v25/release/fmm` binary (commit `bd86b9991`, no recompile, hardlinked into each step's `bin/fmm`), exact integer waves on 128 SMs, and live Machina Visualis telemetry (`$MV_SPOOL`).

Pre-flight 1-launch probes confirmed exact wave counts under `kTabu` (notably shifting `st7` from `128 regs / 4 blk/SM` to `157 regs / 3 blk/SM`, so `3072w` gave exact `2.00` waves instead of `4096w = 2.667` waves).

## Headline Breakthroughs

1. **NEW `st10` `Z_T` RECORD: `316 -> 314` (-2 ranks, `-40` vs initial `block55 r354`, `-236 / -42.9%` vs naive `550`)**:
   - Gap vs `220 Z[1/2]` narrowed to **`94`**.
   - Promoted sparsest verified witness (`nnz=2555` vs `2634` in `_best`): [`runs/20261129T1003Z-structured-formats-n6/results/st10_r314_zt.scheme.txt`](../20261129T1003Z-structured-formats-n6/results/st10_r314_zt.scheme.txt). Strictly pure ternary `{'0': 49255, '+': 1300, '-': 1255}`, `mismatches=0`, `maxden=1`.
2. **NEW `st9` `Z_T` RECORD: `243 -> 242` (-1 rank, `-60` cumulative vs Night 2 start `302`, `-163 / -40.2%` vs naive `405`)**:
   - Massive sparsity drop: **`nnz: 2672 -> 1874` (-798 nnz / `-29.9%` vs `r243`; `-2934 / -61.0%` vs original `r302` `4808`)** — note the jump to a much sparser `r242` witness (likely a sparser basin opened by `kTabu` from `r278`/`r243`).
   - Gap vs `165 Z[1/2]` narrowed to **`77`**.
   - Promoted sparsest verified witness (`nnz=1874` vs `1880` in `_best`): [`runs/20261129T1003Z-structured-formats-n6/results/st9_r242_zt.scheme.txt`](../20261129T1003Z-structured-formats-n6/results/st9_r242_zt.scheme.txt). Strictly pure ternary `{'0': 30796, '+': 955, '-': 919}`, `mismatches=0`, `maxden=1`.

## Measured Results

Exact per-step JSON summaries are stored in [`results/summaries.jsonl`](results/summaries.jsonl), and run parameters are recorded in [`protocol.json`](protocol.json). Total compute: **504.9 B flips** across 60 minutes at **100.0% GPU duty cycle** on every step, **0 OOMs**, and **0 verification failures**.

| Step | a2 Run ID | Format | Starts (`Z_T`) | Start -> Best `Z_T` | Kernel / Wall (s) | Duty | Throughput (`flips/s`) | Total Flips | Kernel (`regs`, `blk/SM`, `slots`, `waves`) | Pool Copies | Outcome (`mismatches=0`) |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| 1 | `eecc2d76` | `st10` | 2 (`r316, r354`) | **316 -> 314** | 601.0 / 601.1 | 100.0% | 64.5 M | 38.8 B | 223, 1, 12, 4.00 | 1,024 | **NEW `Z_T` RECORD `r314`, `nnz=2555`** (`315@13s -> 314@459s`) |
| 2 | `f89b7b7d` | `st9` | 2 (`r243, r278`) | **243 -> 242** | 603.9 / 603.9 | 100.0% | 71.8 M | 43.4 B | 223, 1, 9, 4.00 | 1,024 | **NEW `Z_T` RECORD `r242`, `nnz=1874`** (`242@57s`, **-798 nnz!**) |
| 3 | `d3f8a5e9` | `st8` | 2 (`r152, r159`) | 152 -> 152 | 601.1 / 601.2 | 100.0% | 156.7 M | 94.2 B | 223, 2, 6, 2.00 | 1,024 | Held `r152` (`nnz=1528`) |
| 4 | `7bcc2b3d` | `sk7` | 6 (`r156..162`) | 156 -> 156 | 600.1 / 600.2 | 100.0% | 146.2 M | 87.7 B | 223, 2, 6, 2.00 | 1,023 | Held `r156` (`nnz=1961`) |
| 5 | `9aba77d0` | `st7` | 3 (`r96..100`) | 96 -> 96 | 600.5 / 600.6 | 100.0% | **230.7 M** | **138.5 B** | 157, 3, 4, 2.00 | 2,047 | Held `r96` (`nnz=928`) |
| 6 | `84594a53` | `ss6` | 2 (`r105, r111`) | 105 -> 105 | 600.2 / 600.3 | 100.0% | 170.5 M | 102.3 B | 223, 2, 4, 2.00 | 0 | Held `r105` (`nnz=1371`) |

## Exact Verification

```text
runs/20261129T1003Z-structured-formats-n6/results/st10_r314_zt.scheme.txt: op=st n=10 rank=314 nnz=2555 denominators=[1] mismatches=0 naive=550 maxden=1 lcmden=1
runs/20261129T1003Z-structured-formats-n6/results/st9_r242_zt.scheme.txt:  op=st n=9  rank=242 nnz=1874 denominators=[1] mismatches=0 naive=405 maxden=1 lcmden=1
```

Both promoted witnesses were additionally verified character-by-character to contain strictly `{'0', '+', '-'}`.

## Observations & Operational Notes

1. **Clear `kTabu` regime boundary**: Under `kTabu` (`flags=314941`), both large symmetric-transpose tensors (`st10` and `st9`) still yielded new records (`316 -> 314`, and `243 -> 242` with a **-30% sparsity jump** to `nnz=1874`), whereas the smaller/tighter basins (`st8 r152`, `sk7 r156`, `st7 r96`, `ss6 r105`) resisted both plain `52797` (Nights 2–4) and `kTabu 314941` (Night 5).
2. **Telemetry & wakes**: Step 6 (`84594a53`) emitted the same `TELEMETRY_UNAVAILABLE` probe alert (`mv_source: error sending request`) despite `machina-visualis doctor` reporting all `OK`. Both the alert and the `DONE` wake were acknowledged cleanly via `a2 ack 84594a53-0984-413d-a282-dd2ecf8e15a4`.
3. **Raw artifacts**: Intermediate schemes (`st10_r315`, `st10_r314_best`, `st9_r242_best`), `stderr.log`, and `verify.log` remain in ignored local storage under `work/a2-sessions/night5-ktabu-zt-blitz-60m/step*/out/`.

## Cumulative 5-Hour Nightly `Z_T` Progression

| Format | Naive | Start of Night | After Night 5 | Total Improvement | Best Overall | Remaining Gap |
| --- | ---: | ---: | ---: | --- | --- | ---: |
| `st8` `Z_T` | 288 | 173 | **152** (`nnz=1528`) | **-21** (-47.2% vs naive) | 120 `Z[1/2]` | 32 |
| `st9` `Z_T` | 405 | 302 | **242** (`nnz=1874`) | **-60** (-40.2% vs naive, -61.0% nnz!) | 165 `Z[1/2]` | 77 |
| `st10` `Z_T` | 550 | *(none)* | **314** (`nnz=2555`) | **-236 vs naive** (-42.9%) | 220 `Z[1/2]` | 94 |

## Recommended Next Steps

- **Exploit the brand-new sparse `st9 r242` (`nnz=1874`) basin** with `kTabu` (`flags=314941`) and/or `F3` lifting, and continue `st10 r314` (`nnz=2555`) with `kTabu` / larger `--slack` (note `st10` supports up to `max_slots=14 -> 448` -> `slack` can easily grow beyond `8`!).
- **Consider `kTabu` on `st9` and `st10` in longer windows (`1800s`)** rather than repeating `st8`/`sk7`/`st7`/`ss6` `Z_T` at the same flags.
