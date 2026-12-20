# Step 6 RTX 4090 30-Minute Campaign (`step6-rtx4090-30m`) — New `ww5` Record: Rank 60 over `Z[1/2]`

## Objective

Execute the third sequential 6 x 300 s (`30 min` total) production campaign on `gpu` (NVIDIA GeForce RTX 4090, 24 GB VRAM, 32 CPU threads) via `a2` (`--queue gpu0 --profile gpu-session --session step6-rtx4090-30m`), switching from `F5` to **multi-basin `F3`** (with `--f3-quad`, `--harvest-every 4`, exact `2.000` waves on 128 SMs) plus direct pure-ternary `Z_T` search on `kw5` (`flags=52797`).

## Headline Result

**NEW `ww5` RECORD: rank `60` over `Z[1/2]`** (`maxden=2, lcmden=2, nnz=654, mismatches=0`) — **-1 below previous record `61 Z[1/2]`**, **-8 below ISSAC 2026 (`68 Q`)**, and **-65 (52.0%) below naive `125`**. Promoted to [`runs/20261129T1003Z-structured-formats-n6/results/ww5_r60_q.scheme.txt`](../20261129T1003Z-structured-formats-n6/results/ww5_r60_q.scheme.txt) (`516` exact 3-adic rank-60 lifts discovered, `243` saved and verified with `0` mismatches).

## Measured Results

Raw per-step JSON records are preserved in [`results/summaries.jsonl`](results/summaries.jsonl).

| Step | a2 Run ID | Format | Ring / Start | Start -> Best Search Rank | Kernel / Wall (s) | Duty | Throughput (`flips/s`) | Total Flips | Kernel (`regs`, `blk/SM`, `slots`, `waves`) | Pool Copies | Tested / Lifted | Best Verified Outcome (`mismatches=0`) |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| 1 | `b694931b` | `kw5` | `F3` 4-basin (`r53..55`) | 53 -> 53 | 298.2 / 300.5 | 99.2% | **1,032.7 M** | 308.0 B | 94, 5, 2, 2.00 | 0 | 143,150 / 143,150 | **`r53 Z`, `nnz=671`** (**-14 nnz** vs Step 4 `685`, **-62 nnz** vs orig `733`; `2,409` `maxden=1`) |
| 2 | `8e7fbcc1` | `ww5` | `F3` 6-basin (`r61..66`) | **61 -> 60** | 296.9 / 300.1 | 98.9% | **745.5 M** | 221.3 B | 94, 5, 3, 2.00 | **3,412** | 227,668 / 227,655 | **NEW RECORD `r60 Z[1/2]`, `nnz=654`** (`516` lifted, `243/243` saved OK); also `r61 Z[1/2] nnz=599` |
| 3 | `8aae5b10` | `ug6` | `F3` 5-basin (`r103..106`) | 103 -> 103 | 301.1 / 301.3 | 99.9% | **582.5 M** | 175.4 B | 128, 4, 4, 2.00 | 1,638 | 0 / 0 | `F3 r103` (**3.45x faster** than `F5V64`) |
| 4 | `97206744` | `ss6` | `F3` 4-basin (`r97..111`) | **97 -> 96** | 300.1 / 300.3 | 99.9% | **386.0 M** | 115.8 B | 128, 4, 4, 2.00 | 3,072 | 0 / 0 | `F3 r96` (1 above harvest cap `95`; **2.60x faster** than `F5V64`) |
| 5 | `d9b86739` | `oct` | `F3` 3-basin (`r25..26`) | 25 -> 25 | 300.3 / 300.7 | 99.9% | **560.1 M** | 168.2 B | 94, 5, 2, 2.00 | 0 | 7,738 / 5,584 | **`r25 Z[1/2]`, `nnz=286`** (**-5 nnz** vs baseline `291`) |
| 6 | `ba572045` | `kw5` | `Z_T` 2-basin (`r55, r59`) | 55 -> 55 | 300.1 / 300.2 | 99.9% | **922.8 M** | 276.9 B | 128, 4, 3, 2.00 | 2,048 | — | `Z_T r55` `nnz=661` (ties catalog `Z_T` record) |

### Exact Verification

```text
../20261129T1003Z-structured-formats-n6/results/ww5_r60_q.scheme.txt: op=ww n=5 rank=60 nnz=654 denominators=[1, 2] mismatches=0 naive=125 maxden=2 lcmden=2
results/ww5_r60_q_nnz654.scheme.txt:                                  op=ww n=5 rank=60 nnz=654 denominators=[1, 2] mismatches=0 naive=125 maxden=2 lcmden=2
results/ww5_r61_q_nnz599.scheme.txt:                                  op=ww n=5 rank=61 nnz=599 denominators=[1, 2] mismatches=0 naive=125 maxden=2 lcmden=2
results/kw5_r53_z_nnz671.scheme.txt:                                  op=kw n=5 rank=53 nnz=671 denominators=[1]    mismatches=0 naive=100 maxden=1 lcmden=1
results/oct_r25_z12_nnz286.scheme.txt:                                op=oct n=8 rank=25 nnz=286 denominators=[1, 2] mismatches=0 naive=64  maxden=2 lcmden=2
```

Coefficient histogram for [`results/ww5_r60_q_nnz654.scheme.txt`](results/ww5_r60_q_nnz654.scheme.txt):
`{-1: 256, +1: 253, -2: 42, 1/2: 41, +2: 35, -1/2: 21, -4: 3, +4: 2, -5: 1}` (pure dyadic `Z[1/2]`).

## Interpretation & Key Findings

1. **Multi-basin `F3` with exact `2.000` waves dramatically outperforms `F5` on RTX 4090**:
   - **Throughput**: `1.033 B flips/s` on `kw5`, `745.5 M` on `ww5`, `582.5 M` on `ug6` (**3.45x** `F5V64`), `386.0 M` on `ss6` (**2.60x** `F5V64`), `560.1 M` on `oct`.
   - **Duty cycle**: `98.9–99.9%` on every single step thanks to `--harvest-every 4` and exact `2.000` waves.
   - **Cross-basin yields**: `ww5` broke the rank-61 wall to **rank 60 `Z[1/2]`** (`516` lifts); `kw5 r53 Z` improved to `nnz=671`; `oct r25 Z[1/2]` improved to `nnz=286`; `ss6 F3` descended `97->96`.
2. **All `F3` rank-60 lifts for `ww5` had `maxden >= 2`** (`0/516` at `maxden=1`). Next step on `ww5` can immediately seed `F3` (and `F5`) from the new `ww5_r60_q.scheme.txt` basin targeting **`<= 59`** or `Z/Z_T` at `60`!

## Recommended Next Steps

- **Follow up on the new `ww5 r60` breakthrough**: seed `ww5` `F3` (`5120w = 2.00 waves`) and `F5` (`4096w`) from `ww5_r60_q.scheme.txt` (`maxden=2`) to push toward **`ww5 r59`** and lower `nnz` at `60`.
- **Continue `ss6` `F3` from `r96` (`step4-ss6-multi-f3/out/ss6_r96_*`)** to break through to `r95` / `r94` without the `3|den` barrier (or convert `ss6_r95_q_nnz1438` into `F5` and `ss6_r96` into `F3`).
- **Push `kw5` `F3` with `kTabu`/wider slack or longer `600s` run** now that `kw5 F3` sustains **1.033 B flips/s** and `2,409` `maxden=1` lifts in 5 minutes (`nnz=671`).
