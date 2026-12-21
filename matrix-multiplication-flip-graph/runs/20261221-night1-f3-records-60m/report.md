# Night 1 RTX 4090 60-Minute Multi-Basin `F3` Campaign (`night1-f3-records-60m`)

## Objective

Run a sequential 6 x 600 s (`60 min` total) multi-basin `F3` campaign on `gpu` (NVIDIA GeForce RTX 4090, 24 GB VRAM, 128 SMs) via `a2` (`--queue gpu0 --profile gpu-session --session night1-f3-records-60m`) using the prebuilt `work/builds/cargo-v25/release/fmm` binary (source commit `bd86b9991`, no recompile, hardlinked into each step's `bin/fmm`) with `--f3-quad`, `--harvest-every 4`, exact `2.00` waves on 128 SMs, and live Machina Visualis telemetry (`$MV_SPOOL`).

Only `F3=OK` basins (verified free of `3|den` and passing `fmm verify`) were seeded; `ss6_r95_q`, `ug6_r102_q`, `ug6_r103_q`, `ug6_r104_q`, and `kw5_r53_q` were excluded.

## Outcome Summary

- **No new rank, ring, or `Z_T` records**: all 6 steps held their starting best `F3` rank (`ww5 60`, `sw5 60`, `wt6 66`, `ss6 96`, `ug6 103`, `kw5 53`), and `exact_zt=0` across all `724,406` tested 3-adic lifts (`718,179` lifted to `Q`). Accordingly, no canonical catalog record file was replaced or promoted.
- **Total compute**: **2,484.7 B flips** (~2.48 trillion) across 60 minutes, `98.2%–100.0%` GPU duty cycle, **0 verification failures** across all 6 final `F3` best schemes and all `3,663` saved lifted schemes (`verify.log`).
- **Four verified sparsity (`nnz`) improvements** at existing best rank & ring (saved under [`results/`](results/)):
  - **`ww5 r60 Z[1/2]`**: `nnz 654 -> 651` (**-3 nnz** vs Step 6 promoted `ww5_r60_q.scheme.txt`; also `r60 Q maxden=16 nnz=648`).
  - **`sw5 r60 Z[1/2]`**: `nnz 810 -> 805` (**-5 nnz** vs catalog `sw5_r60_q.scheme.txt`; also `r60 Q maxden=16 nnz=802`).
  - **`wt6 r66 Z[1/2]`**: `nnz 686 -> 648` (**-38 nnz**, **-5.5%** vs catalog `wt6_r66_q.scheme.txt`; also `r66 Q maxden=5 nnz=647`).
  - **`kw5 r53 Z`**: `nnz 671 -> 661` (**-10 nnz** vs Step 6 `671`, **-72 nnz** vs catalog `733`; `5,142` exact `maxden=1` `Z` lifts found in `lift.jsonl`).

## Measured Results

Exact per-step JSON summaries are stored in [`results/summaries.jsonl`](results/summaries.jsonl), and run parameters are recorded in [`protocol.json`](protocol.json).

| Step | a2 Run ID | Format | Starts (`F3=OK`) | Start -> Best `F3` Rank | Kernel / Wall (s) | Duty | Throughput (`flips/s`) | Total Flips | Kernel (`regs`, `blk/SM`, `slots`, `waves`) | Pool Copies | Tested / Lifted | `Z` / `Z[1/2]` / `Z_T` in `lift.jsonl` | Best Verified Witness (`mismatches=0`) |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| 1 | `62e6cf31` | `ww5` | 7 (`r60..66`) | 60 -> 60 | 601.2 / 603.2 | 99.7% | 358.2 M | 215.3 B | 94, 5, 3, 2.00 | 2,924 | 80,242 / 78,845 | 0 / 9,745 / 0 | [`ww5_r60_q_nnz651.scheme.txt`](results/ww5_r60_q_nnz651.scheme.txt) (`Z[1/2]`, `nnz=651`) |
| 2 | `614934d6` | `sw5` | 3 (`r60..66`) | 60 -> 60 | 590.3 / 601.1 | 98.2% | 896.7 M | 529.3 B | 94, 5, 3, 2.00 | 1,706 | 216,434 / 215,705 | 0 / 176,087 / 0 | [`sw5_r60_q_nnz805.scheme.txt`](results/sw5_r60_q_nnz805.scheme.txt) (`Z[1/2]`, `nnz=805`) |
| 3 | `d927ad2e` | `wt6` | 4 (`r66..69`) | 66 -> 66 | 597.0 / 600.1 | 99.5% | 913.4 M | 545.4 B | 94, 5, 3, 2.00 | 1,280 | 142,296 / 138,195 | 0 / 17,987 / 0 | [`wt6_r66_q_nnz648.scheme.txt`](results/wt6_r66_q_nnz648.scheme.txt) (`Z[1/2]`, `nnz=648`) |
| 4 | `bba148f2` | `ss6` | 6 (`r96..111`) | 96 -> 96 | 599.9 / 600.2 | 100.0% | 386.2 M | 231.7 B | 128, 4, 4, 2.00 | 2,047 | 0 / 0 | — | `F3 r96` (harvest cap `95`) |
| 5 | `0b0002ec` | `ug6` | 6 (`r103..106`) | 103 -> 103 | 600.9 / 601.3 | 99.9% | 581.1 M | 349.2 B | 128, 4, 4, 2.00 | 2,047 | 0 / 0 | — | `F3 r103` (harvest cap `102`) |
| 6 | `47f6f8a0` | `kw5` | 4 (`r53..55`) | 53 -> 53 | 595.3 / 600.0 | 99.2% | **1,031.2 M** | **613.9 B** | 94, 5, 2, 2.00 | 0 | 285,434 / 285,434 | **5,142** / 225,638 / 0 | [`kw5_r53_z_nnz661.scheme.txt`](results/kw5_r53_z_nnz661.scheme.txt) (`Z`, `nnz=661`) |

## Exact Verification

```text
runs/20261221-night1-f3-records-60m/results/ww5_r60_q_nnz651.scheme.txt: op=ww n=5 rank=60 nnz=651 denominators=[1, 2] mismatches=0 naive=125 maxden=2 lcmden=2
runs/20261221-night1-f3-records-60m/results/sw5_r60_q_nnz805.scheme.txt: op=sw n=5 rank=60 nnz=805 denominators=[1, 2] mismatches=0 naive=125 maxden=2 lcmden=2
runs/20261221-night1-f3-records-60m/results/wt6_r66_q_nnz648.scheme.txt: op=wt n=6 rank=66 nnz=648 denominators=[1, 2] mismatches=0 naive=126 maxden=2 lcmden=2
runs/20261221-night1-f3-records-60m/results/kw5_r53_z_nnz661.scheme.txt: op=kw n=5 rank=53 nnz=661 denominators=[1]    mismatches=0 naive=100 maxden=1 lcmden=1
```

All 6 final best `F3` schemes also verified `OK` via `fmm verify`.

Coefficient histograms for the four saved witnesses:
- `ww5_r60_q_nnz651.scheme.txt`: `{'-1': 292, '1': 237, '-2': 40, '2': 39, '1/2': 21, '-1/2': 16, '-4': 3, '5': 1, '-5': 1, '4': 1}`
- `sw5_r60_q_nnz805.scheme.txt`: `{'1': 337, '-1': 333, '-1/2': 56, '1/2': 54, '-2': 16, '2': 9}`
- `wt6_r66_q_nnz648.scheme.txt`: `{'-1': 306, '1': 283, '1/2': 16, '2': 12, '-1/2': 12, '-2': 8, '3': 3, '-3/2': 3, '-3': 3, '3/2': 2}`
- `kw5_r53_z_nnz661.scheme.txt`: `{'1': 324, '-1': 311, '-2': 14, '2': 12}`

## Observations & Operational Notes

1. **Throughput anomaly on `ww5` step 1**: Starting from `ww5_r60_q` (`7` basins `r60..66`), throughput was **358.2 M flips/s** (`misses=1.779 B`, `0.826%` of flips, `launches=212`, `215.3 B` total flips in 601 s), vs **745.5 M flips/s** (`misses=0.894 B`, `0.404%` of flips, `launches=217`, `221.3 B` total flips in 297 s) in Step 6. Every subsequent step (`sw5 896.7 M`, `wt6 913.4 M`, `ss6 386.2 M`, `ug6 581.1 M`, `kw5 1,031.2 M`) ran at full speed. The measured difference is a ~2.04x higher `misses/flip` rate and ~2.08x slower launch time when seeded directly at `r60`; exact cause was not isolated.
2. **Harvester file cap**: Steps 1, 2, and 3 hit `--max-lifted-files 1000` before the end of the 600 s window (`84.4 s`, `148.4 s`, and `403.7 s` respectively), while continuing to log all lifts to ignored `work/a2-sessions/night1-f3-records-60m/step*/out/lift.jsonl`.
3. **Telemetry & wake notes**:
   - Machina Visualis reports `pending=0 rejected=0 oldest=0s stale=0` for the checked experiments and `machina-visualis doctor` reports all checks `OK`; each step's `.a2/summary.txt` logged a transient `mv_source` probe error (`error sending request`, `unavailable_secs=301`), which emitted an `ALERT` wake (`5dd5c9d1`) alongside the `DONE` wake (`6f042a09`).
   - Both wakes for `47f6f8a0` were stuck in `WAITING_QUOTA` (`remaining 5h=2.75%, required=10%`). Manual wakeup was issued via `herdr`, and both wakes were closed with `a2 wake dismiss`.
4. **Raw evidence location**: Full `lift.jsonl` (`15–53 MB` each), `lifted/`, `mod4/`, `stderr.log`, and `verify.log` remain in ignored local storage under `work/a2-sessions/night1-f3-records-60m/step*/out/` and are not committed to Git.

## Next Step

Per the user's updated instruction, **Batch 2 (`night2-zt-gaps-60m`) is NOT queued yet**. Waiting for user review before launching further GPU work.
