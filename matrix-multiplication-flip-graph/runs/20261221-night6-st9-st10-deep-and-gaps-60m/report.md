# Night 6: Deep `st9`/`st10` `kTabu` (`slack=16`) and `kk8`/`sk6` `Z_T` Gaps (60 min)

## Objective

Run Batch 6 (`night6-st9-st10-deep-and-gaps-60m`, `session_id=05f4cb50-e6fc-4ebf-b11f-50e4853ebc6d`) on `gpu` (`RTX 4090`, 24564 MiB VRAM, 128 SMs) using the prebuilt `work/builds/cargo-v25/release/fmm` (source commit `bd86b9991`, `FMM_CUDA_ARCH=sm_89`, no recompilation). All four steps ran direct pure-ternary `Z_T` search with `kTabu` (`flags=314941`, `--plateau 3000`, `--harvest-every 4`, `--plus-denom 0`, `--pool-delta 2`, `--pool-every 5`, `--islands 8`):

1. `st10` `Z_T` (`1200s`, `--slack 16`, `2048w = 4.00 waves`): push below `314` from `st10_r314_zt` + `st10_r354_block55_zt`.
2. `st9` `Z_T` (`1200s`, `--slack 16`, `2048w = 4.00 waves`): push below `242` from ultra-sparse `st9_r242_zt` (`nnz=1874`) + `st9_r278_block45_proj_zt`.
3. `kk8` `Z_T` (`600s`, `--slack 8`, `2048w = 2.00 waves`): first `kTabu` attempt below `227` (gap `11` vs `216 Z`) from `kk8_r227..r239_zt`.
4. `sk6` `Z_T` (`600s`, `--slack 8`, `2048w = 2.00 waves`): first `kTabu` attempt below `93` (gap `8` vs `85 Z`) from `sk6_r93..r101_zt`.

## Results

Total flips: **330.97 B** (`330,968,040,736`), zero OOMs, zero verification failures, `100.0%` GPU utilization across all 4 steps.

| Step | Run ID | Format | Secs | Slack | Walks / Waves | Slots | Regs / blk/SM | Flips (B) | Flips/s (M) | Start → Best `Z_T` | Best `nnz` | Verified |
| --- | --- | --- | ---: | ---: | --- | ---: | --- | ---: | ---: | --- | ---: | --- |
| 1 | `a7d24392` | `st10` | 1203.1 | 16 | `2048w / 4.00` | 12 | `223 / 1` | 77.62 | 64.5 | **`314 → 313`** | **2516** (`-39` vs `2555`) | `mismatches=0, maxden=1` |
| 2 | `fec7c52a` | `st9` | 1200.1 | 16 | `2048w / 4.00` | 10 | `223 / 1` | 84.43 | 70.4 | **`242 → 239`** | **1811** (`-63` vs `1874`) | `mismatches=0, maxden=1` |
| 3 | `ea3b7903` | `kk8` | 600.9 | 8 | `2048w / 2.00` | 8 | `223 / 2` | 78.43 | 130.5 | `227 → 227` | 3071 | `mismatches=0, maxden=1` |
| 4 | `99894615` | `sk6` | 600.5 | 8 | `2048w / 2.00` | 4 | `223 / 2` | 90.49 | 150.7 | `93 → 93` | 1080 | `mismatches=0, maxden=1` |

### Progression Timestamps

- `step1-st10-ktabu`: `walk 380` reached `rank 313` at `410.278s`. Two verified witnesses were produced: `nnz=2653` (`st10_r313_ba6fa3e632e0cd9d.scheme.txt`) and the promoted sparsest witness **`nnz=2516`** (`st10_r313_bcbe2ef6f65060bc_best.scheme.txt`).
- `step2-st9-ktabu`: descended three times — `241` (`nnz=1842`) at `57.884s`, `240` (`nnz=1834`) at `360.573s`, and **`239` (`nnz=1811`)** at `1200.094s`.
- `step3-kk8-ktabu` and `step4-sk6-ktabu`: held `227` and `93` respectively despite `45.8M` / `71.8M` reductions under `kTabu`.

## Promoted Records

Both promoted witnesses were checked line-by-line with strict regex `(\d+): ([0+-]+) ([0+-]+) ([0+-]+)` and verified with `work/builds/cargo-v25/release/fmm verify-struct`:

- **`st10_r313_zt.scheme.txt`** (`op=st n=10 rank=313 nnz=2516 denominators=[1] mismatches=0 naive=550 maxden=1 lcmden=1`):
  - `runs/20261221-night6-st9-st10-deep-and-gaps-60m/results/st10_r313_zt.scheme.txt`
  - `runs/20261129T1003Z-structured-formats-n6/results/st10_r313_zt.scheme.txt`
- **`st9_r239_zt.scheme.txt`** (`op=st n=9 rank=239 nnz=1811 denominators=[1] mismatches=0 naive=405 maxden=1 lcmden=1`):
  - `runs/20261221-night6-st9-st10-deep-and-gaps-60m/results/st9_r239_zt.scheme.txt`
  - `runs/20261129T1003Z-structured-formats-n6/results/st9_r239_zt.scheme.txt`

## Telemetry & Infrastructure Notes

- All 4 steps logged the benign pre-existing `mv_source: error sending request` (`unavailable_secs=301`) alert probe, emitting one `TELEMETRY_UNAVAILABLE` wake on step 4 (`99894615`), while `machina-visualis doctor` reported `OK` on every check and `machina-visualis status` showed `pending=0 rejected=0` for all completed steps.
- `night6-deep-step1-st10-ktabu` had `pending=0 rejected=0` locally with an identical `session.id` (`night6-st9-st10-deep-and-gaps-60m`) and `group_id` (`st10_ZT`) as steps 2–4, even though the web UI showed `3/4 observed` during step 4. No computation or verification was affected.

## Cumulative Overnight Campaign Summary (Nights 1–6, 6 Hours)

| Batch | Focus | Flips (B) | Strict Rank / `Z_T` Promotions | Commit |
| --- | --- | ---: | --- | --- |
| Night 1 | Multi-basin `F3` (`ww5, sw5, wt6, ss6, ug6, kw5`) | 2,484.7 | None (`4` sparsity-only wins archived) | `a7d3dea67` |
| Night 2 | Direct `Z_T` (`52797`) gaps (`st8, st10, sk7, st7, ss6, sk6`) | 1,410.4 | **`st8` `173→159`**, **first `st10` `354→351`** | `b1d297a3c` |
| Night 3 | `st` `Z_T` (`52797`) + `F3` (`st7, kk8, sk7`) | 811.8 | **`st8` `159→152`**, **`st9` `302→245`** (`-57`) | `eb236b481` |
| Night 4 | `st` `Z_T` (`52797`, `st10` `kTabu`) + `F5` (`ss7, ss8, sk8`) | 471.9 | **`st9` `245→243`**, **`st10` `351→316`** (`-35`) | `1a59a24f7` |
| Night 5 | Full `kTabu` `Z_T` blitz (`314941`, `slack=8`) | 504.9 | **`st10` `316→314`**, **`st9` `243→242`** (`nnz 2672→1874`) | `309e6f641` |
| Night 6 | Deep `kTabu` `Z_T` (`slack=16` on `st10/st9`, `slack=8` on `kk8/sk6`) | 331.0 | **`st10` `314→313`** (`nnz 2516`), **`st9` `242→239`** (`nnz 1811`) | (this commit) |

### Net `Z_T` Gains Across the Campaign

- **`st8` `Z_T`**: `173 → 152` (`-21` ranks, naive `288`, gap vs `120 Z[1/2]` narrowed `53 → 32`)
- **`st9` `Z_T`**: `302 → 239` (`-63` ranks, naive `405`, `nnz` dropped to `1811`, gap vs `165 Z[1/2]` narrowed `137 → 74`)
- **`st10` `Z_T`**: *(missing)* `→ 354` (exact `5+5` block) `→ 313` (`-41` from block55, `-237` vs naive `550`, `nnz=2516`, gap vs `220 Z[1/2]` `= 93`)

## Conclusions & Next Steps

1. Widening `--slack 8 → 16` with `kTabu` (`flags=314941`) on `st9` and `st10` unlocked immediate further progress (`st9` still descended at `t=1200.1s`!), with `st9` dropping both rank (`242→239`) and sparsity (`1874→1811`).
2. Smaller tight basins (`kk8 r227`, `sk6 r93`, `st8 r152`, `sk7 r156`, `st7 r96`, `ss6 r105`) remain completely frozen under both `52797` and `314941` (`slack=8`).
3. **Recommended next step (if continuing)**: another deep `st9` `kTabu` run (`slack=16` or higher if slot-safe) seeded from `st9_r239_zt.scheme.txt` (`nnz=1811`), since rank `239` was hit at the very end of the 1200s budget. `st10 r313` (`nnz=2516`) is also a strong candidate for continued `kTabu` descent or a fresh `block55` perturbation.
