# Adaptive 16-core `27 -> 23` discovery campaign over `F_2` and `Z`

Date: 2026-12-20 UTC. Scope: four adaptive 4-core tracks (`16/16` cores saturated, workers running `gemini-helium-medium`, coordinator `gemini-helium-high`) scaling from-scratch rank-`27 -> 23` `T_{3,3,3}` discovery paired with hardened `729/729`-verified `screen_f2` evaluation and exact `GL_3(F_2)^3 × S_3 × transpose` invariant checks.

Durable authored sources and compact logs/JSON summaries are retained under `code/` and `results/` (`412 KiB` total). Large hit dumps (`work/swarm-campaign/hits/*.jsonl`, `25,905` hits) and compiled binaries remain in ignored `work/`.

## 1. Grand campaign totals (`results/final_summary.json`)

* **Verified 729/729 rank-23 `F_2` hits:** **`25,905`** across 11 run shards (`c4096: 128`, `c4096_r24: 1,835`, `c4096_r24_b2: 938`, `nonbin: 83`, `nonbin_long: 1,282`, `nonbin_pure_peak: 2,107`, `oneshot54: 13,649`, `rank23-plus: 749`, `rank23-plus_long: 1,970`, `rank23-plus_hpeak: 1,183`, `rank23-plus_hpeak2: 1,981`).
* **Unique raw rank-23 states:** **`25,788`**.
* **Distinct raw `comp_hash`es (`screen_f2`, BFS cap `45,000`, `0` capped):** **`11,798`**.
* **Distinct `comp_size`s:** **`52`** (range `1` to `13,248`).
* **Alerts:** **`0`** (`r <= 22: 0`, `comp_size > 13,248: 0`, `min_d_f2 <= 59: 0`, `oneshot_f2_lb <= 54: 0`, `core_f2_lb <= 50: 0`, `d_F2 = 60` outside `{4096, 10560, 13248}: 0`).

### Exact `d_F2 = 60` and large-component equivalence census
* All **`2,299`** `min_d_f2 = 60` distinct raw components fell strictly into `{4096: 171, 10560: 1,227, 13248: 901}`.
* Exact `GL_3(F_2)^3 × S_3 × transpose` invariant checks across all `958` label-matched `d_F2 = 60` raw components in the final check (`comp_invariant.cpp`) collapsed to **strictly 3 equivalence classes** (`0` brand-new 4th class):
  * `comp_size =  4,096`: **`d23ae8c717a6fcb2`** — `90 / 90` (`c4096`)
  * `comp_size = 10,560`: **`72fe3a2e08520677`** — `482 / 482` (`Class 0`)
  * `comp_size = 13,248`: **`9b4edbecd7c149c3`** — `386 / 386` (`Class 1`)
* Earlier full exact census across the first 5 files (`16,327` unique states, `2,732` raw comps, `1,198` with `comp_size >= 1,000` or `min_d_f2 <= 60`; [large_class_census.json](results/oneshot54/large_class_census.json)): **13** distinct exact equivalence classes total (`13248: 1`, `10560: 1`, `4096: 1`, `3072: 1`, `2304: 1`, `2043: 1`, `1944: 1`, `1536: 2`, `1485: 1`, `1056: 2`, `1024: 1`).

### Monotonic `comp_size -> min_d_f2` ceiling (`11,798 / 11,798`, `0` exceptions)

| `comp_size` range | Raw comps | Sizes observed | `min_d_f2` | Closed bounds (`#14`/`#17`) |
|---|---:|---|---:|---|
| `1` | 10 | `1` | 69 | `fl>=56, os>=57` |
| `3` | 46 | `3` | 68 | — |
| `8–9` | 222 | `8, 9` | 67 | — |
| `16–32` | 588 | `16, 21, 22, 24, 27, 32` | 66 | — |
| `44–115` | 1,367 | `44, 48, 63, 64, 66, 69, 72, 81, 96, 115` | 65 | — |
| `128–216` | 1,471 | `128, 132, 144, 165, 168, 189, 192, 207, 216` | 64 | — |
| `256–729` | 2,374 | `256, 288, 352, 384, 504, 512, 576, 621, 648, 681, 729` | 63 | — |
| `864–2,043` | 2,179 | `864, 1024, 1056, 1485, 1536, 1944, 2043` | 62 | — |
| `2,304–3,072` | 1,096 | `2304, 3072` | 61 | `fl>=53, os>=56, core>=52` |
| `4,096` (`c4096`) | 171 | `4096` | 60 | `fl>=55, os>=56, core>=53` |
| `10,560` (`Class 0`) | 1,227 | `10560` | 60 | `fl>=52, os>=55, core>=51` |
| `13,248` (`Class 1`) | 901 | `13248` | 60 | `fl>=54, os>=57, core>=52` |

## 2. Method comparison and `90.1×` algorithmic speedup (4 cores each)

| Method | Horizon | Hit % / walk | Distinct raw comps / min | Speedup vs `3k` | Key finding |
|---|---:|---:|---:|---:|---|
| `V1_rare_plus` (`nonbin`, C++) | `3,000` | — | `16.6` | `0.65×` | Baseline |
| `V1_rare_plus` (`c4096`, Rust) | `3,000` | `0.016%` | `25.6` | `1.0×` | Baseline |
| `from27_long` (`rank23-plus`, `5k/8k`) | `5k / 8k` | `0.077% / 0.336%` | `47 / 205` | `8.0×` | Horizon dominates |
| `c3_break24` (`oneshot54`) | `C_3->24->free` | — | `224.4` | `8.8×` | `C_3` hits `r=24` at `28.6%` (`1,198` unique) |
| `r=24` reservoir (`c4096`) | `24×1,500` | — | `228.1` | `8.9×` | Non-saturating (`2,092` unique `r=24`) |
| `from27_horizon` (`rank23-plus`, `plus+shear`) | `48k / 128k` | `11.59% / 32.22%` | `1,215.7 / 1,399.4` | `54.7×` | Soft plateau around `~1.3–1.4k/min` |
| **`pure flip+reduce` (`nonbin`, NO `plus`/shear)** | **`48k` (`96k`)** | **`40.93%` (`67.00%`)** | **`2,304.9` (`1,961.6`)** | **`90.1×`** | **Global optimum (~`9,220/min` on 16 cores)** |

### Controlled ablation at `10,000` steps (`nonbin`)
* `pure flip + reduce` (no `plus`, no `shear`): `433 / 23,744` (`1.824%`, **`431.09` distinct/min**).
* `r24shear` (`plus p=1/96` at `r<=24` + `GL_3(F_2)^3` shear/128): `849 / 94,944` (`0.894%`, `211.85` distinct/min).
* Adding `plus` and periodic shear **halved** hit rate at identical `walks/s` (`394` walks/s).

### Eliminated methods
* **Direct `[-3, 3]` `27 -> 23` over `Z`** (`2,800` steps, `14,512` walks): `0` exited `r = 27` (`|entry| >= 2` floods rows with `~68` non-binary entries, killing cancellation).
* **Direct ternary `{-1, 0, 1}` `27 -> 23` over `Z`** (`4,000` steps, `220,704` walks): `r=26: 3.00%` (`15×` worse than `F_2`), `r=25: 0.037%` (`190×` worse than `F_2`), **`0` at `r <= 24`**.
* **Exact `C_3` / transpose-symmetric `27 -> 23` over `F_2`**: `C_3` (`715,362` walks) reached `r=24` in `28.6%` (`204,638`) and `r=25` in `9` walks, `0` at `r=23`; transpose-symmetric (`220,078` walks) never exited `r=27`.

## 3. Retracted false alarm and hardening

* Initial alert `c4096_w5069` (`comp_size >= 45,000`, `min_d_f2 = 58`) was caught as a **false alarm** within 80 seconds by independent verification: leg-major (`3×23`) output had been fed into `screen_f2.c`, which expects term-major (`23×3`). On the valid `729/729` original, `c4096_w5069` has exact `comp_size = 864`, `min_d_f2 = 62`, liftable to `Z` (`min_z_d = 62`).
* Hardened [screen_f2.c](code/screen_f2.c) with mandatory `verify_729_f2` validation on every input; all `25,905` hits in this report passed `729/729` exact verification.

## 4. Note on exact invariant sampling limit & next step

* The exact invariant tally (`958 / 958` `d_F2 = 60` comps) covered all label-matched `d_F2 = 60` entries in the final script (`52` lines in the invariant output were label-prefix collisions with `d_F2 >= 61` entries). All `2,299 / 2,299` `d_F2 = 60` raw comps fell exclusively in sizes `{4096, 10560, 13248}`.
* **Recommended next step if continuing with larger compute:** launch **`pure flip + reduce` at `48,000` steps** (no `plus`, no `shear`) piped live into `screen_f2` across 16 cores (**`~9,220` independent rank-23 `F_2` comps/min, `~553,000/hour`**) — exclusively watching for `r <= 22`, `comp_size > 13,248`, `min_d_f2 <= 59`, or a 4th `d_F2 = 60` equivalence class. Otherwise, the rank-23 `T_{3,3,3}` frontier is extraordinarily rigid across `11,798` independent components and `4,945` external schemes.
