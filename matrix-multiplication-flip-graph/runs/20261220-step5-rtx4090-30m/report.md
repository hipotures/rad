# Step 5 RTX 4090 30-Minute Campaign (`step5-rtx4090-30m`)

## Objective

Execute the follow-up sequential 6 x 300 s (`30 min` total) production campaign on `gpu` (NVIDIA GeForce RTX 4090, 24 GB VRAM, 32 CPU threads) via `a2` (`--queue gpu0 --profile gpu-session --session step5-rtx4090-30m`), applying all recommendations from `step4-rtx4090-30m`:

- **Naive-start `F5` (`kw5`, `ww5`, `oct`)**: test whether fresh `F5` trajectories escape the single-basin warm-start trap seen in Step 4.
- **Multi-basin `F5` (`ss6`, 5 basins `r95..105`)**: keep `slots=4` while seeding `islands=8` from diverse Q/Z/ZT basins including Step 4's `ss6_r95_q_nnz1457`.
- **High-duty-cycle exact-wave `F2` (`ug6` `5120w = 2.0 waves`, `kw5` `6144w = 2.0 waves`, `--harvest-every 4`)**: eliminate host-side harvest overhead so the GPU stays near 100% duty cycle.

## Measured Results

Raw per-step JSON records are preserved in [`results/summaries.jsonl`](results/summaries.jsonl).

| Step | a2 Run ID | Format | Ring / Start | Start -> Best Search Rank | Wall / Kernel (s) | Duty | Throughput (`flips/s`) | Total Flips | Kernel (`regs`, `blk/SM`, `slots`, `waves`) | Pool Copies | Tested / Lifted | Best Verified Outcome (`mismatches=0`) |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| 1 | `21b820b9` | `kw5` | `F5` naive | 100 -> 80 | 300.6 / 300.2 | 99.9% | **429.2 M** | 128.8 B | 124, 4, 4, 2.00 | 9,552 | 0 / 0 | `F5 r80` (27 above record 53; did not reach harvest cap 53) |
| 2 | `5f935b91` | `ww5` | `F5` naive | 125 -> 104 | 300.7 / 298.7 | 99.3% | **362.4 M** | 108.2 B | 124, 3, 5, 3.00 | 10,372 | 0 / 0 | `F5 r104` (43 above record 61; did not reach harvest cap 61) |
| 3 | `7287c993` | `ug6` | `F2` 7-basin (`r102..106`) | 102 -> 102 | 301.1 / 249.5 | 82.9% | **1,245.9 M** | 310.9 B | 94, 5, 4, 2.00 | 0 | 9,855 / 776 | `r102 Q` `maxden=3` `nnz=1811` (19x `maxden=3`; baseline `nnz=1771`) |
| 4 | `15cc27cb` | `ss6` | `F5` 5-basin (`r95..105`) | 95 -> 95 | 306.0 / 296.2 | 96.8% | **148.7 M** | 44.1 B | 168, 2, 4, 4.00 | **1,638** | 12,083 / 10,692 | **`r95 Q` `maxden=6`, `lcmden=12`, `nnz=1438`** (**-19 nnz** vs Step 4 `1457`, **-52 nnz** vs orig `1490`) |
| 5 | `a304a282` | `oct` | `F5` naive | 64 -> 43 | 301.4 / 301.0 | 99.9% | **538.1 M** | 161.9 B | 124, 4, 3, 2.00 | 14,694 | 0 / 0 | `F5 r43` (18 above record 25; did not reach harvest cap 25) |
| 6 | `b468086a` | `kw5` | `F2` 5-basin (`r53..55`) | **53 -> 51** | 300.0 / **299.7** | **99.9%** | **1,859.0 M** | **557.2 B** | **80**, **6**, 2, **2.00** | 0 | 2,210 / 0 | **F2 `r51`** (0/73 `mod4` at r51, 0/2,137 at r52; **3.11x total flips** vs Step 4.6) |

### Exact Verification

```text
ss6_r95_q_nnz1438.scheme.txt: op=ss n=6 rank=95 nnz=1438 denominators=[1, 2, 3, 4, 6] mismatches=0 naive=216 maxden=6 lcmden=12
kw5_r51_f2.scheme.txt:        OK rank 51 kw5 over F2
```

## Interpretation & Key Findings

1. **Exact-wave + `--harvest-every 4` + `--harvest 52` maximized `F2` throughput**: Step 6 (`kw5`, `6144w = 2.00 waves`) went from Step 4.6's `114.7 s / 300.4 s` (`38%` duty cycle, `179.2 B` flips, `1.563 B flips/s`) to **`299.7 s / 300.0 s` (`99.9%` duty cycle, `557.2 B` flips, `1.859 B flips/s`)** — a **3.11x increase** in total flips per 5-minute run. Even with `557.2 B` flips across 5 basins, `0 / 73` unique `kw5 F2 r51` and `0 / 2,137` unique `kw5 F2 r52` schemes passed `general_mod4`.
2. **Naive-start `F5` is ineffective in 300 s under `flags=216939`**: All three naive `F5` runs (`kw5 100->80`, `ww5 125->104`, `oct 64->43`) stalled 18–43 ranks above the known frontier despite `99.3–99.9%` duty cycle and `9.5k–14.7k` pool copies. Warm multi-basin starts remain strictly superior for `F5` (compare Step 4 `ss6` `r95 Q` `nnz=1457` -> Step 5 `ss6` `r95 Q` `nnz=1438`, with `1,638` cross-basin pool copies active).
3. **`ug6` `F2` multi-basin**: At `5120w = 2.00 waves` and `--harvest-every 4`, `ug6` achieved `1.246 B flips/s` (`82.9%` duty cycle, `310.9 B` flips), `harvest_skipped=0`, `9,855 / 9,855` `general_mod4` pass, and `776` exact Q lifts at rank `102` (19 with `maxden=3`, best `nnz=1811` vs baseline `1771`).

## Recommended Next Steps

- **Do not repeat naive `F5` 300 s runs**; use `F3` or `Z_T` for naive descent, or warm multi-basin starts for `F5`.
- **Switch `kw5`/`ww5`/`ug6`/`ss6` to `F3` multi-basin (with `--f3-quad`, `--harvest-every 4`, exact wave counts)** and/or **targeted `Z_T` / `Z` polishing** from `kw5_r53_z_nnz685.scheme.txt` (`maxden=1`, only `18` non-ternary entries) to probe for pure-ternary `Z_T` rank `53`/`54` (vs catalog `Z_T 55`).
- For `kw5 F2`, `2,137` unique `r52` and `73` unique `r51` schemes all failed `general_mod4`; future `F2` probes should focus on `r53 -> r52` with higher `--slack` (`10..12`, wait: `55+12+1=68` pushes `slots` from 2 to 3 — instead test `kw5 r53..55` with `--flags 461935` `kTabu+LAHC` at `6144w = 2.00 waves`, `harvest<=52`, `harvest-every=4`, or test `ww5`/`ss6` `F2`).
