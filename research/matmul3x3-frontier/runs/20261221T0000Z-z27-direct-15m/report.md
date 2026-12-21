# 15-minute 16-core direct `Z` rank-27 to rank-23 closing sweep (`a2` + Machina Visualis)

Date: 2026-12-21 UTC. Scope: authorized 900-second, 16-core direct `Z` `27 -> 23` sweep executed via Agent Angel (`a2`, `cpu-strict` with `cpu_quota_pct = 1600`, queue `serial`, node `tensor-rank-lower-bounds`), combining **12 ternary `{-1, 0, 1}` threads** (`192,000` accepted valid flips/walk) and **4 bounded non-binary `[-2, 2]` threads** (`s in {-1, +1}`, `nb_cap = 8`, `96,000` accepted valid flips/walk), with exact `729/729` `Z` verification on every hit and off-hot-path exact `F_2` BFS / `GL_3(F_2)^3` screening.

## Execution & telemetry notes

* **Run ID:** `08371f72-93b7-4628-9ca7-1c4b8b25760f` (`z27-15m-16c`, `is_test: false`, `acked`)
* **Session:** `z27-direct-15m` (`65351f15-1d9b-41e1-b581-cfe5422a0c9a`, `CLOSED`)
* **Exit / resources:** `exit_code = 0`, `elapsed = 900.02 s`, `oom = 0`, `queue_drops = 0`, `fd.open = 7 / 4096`.
* **Startup self-check:** `[self-check] c4096 PASS (size=4096, min_d_f2=60, min_std_fl_f2=55)`.
* **Telemetry incident & recovery:** The running binary had a double-`gen_uuid_v4()` bug in `emit_mv` (JSON `measurement_id` differed from `<filename>.json`), so `mv-source` retained all 30 files with `measurement identity mismatch`. The bug is fixed in [code/z27_mv.cpp](../../code/z27_mv.cpp) (single `mid` used for both fields). All 30 immutable measurements were atomically republished without modifying the source spool into `z27-15m-08371f72-fixed` (`machina-visualis validate` PASS).

## Prior calibration (16 cores, `work/z27-pilot/`, ignored)

Uniform sampling over valid (non-overflowing) flips and accepted-flip horizons turned the old `0 / 220,704` ternary negative into high-rate direct `Z` discovery:

| Mode | Horizon | Walks/s | Hit % (`r=23`) | Hits/min | Notes |
|---|---:|---:|---:|---:|---|
| `tern` (`{-1,0,1}`) | `48k` | `395.8` | `0.68%` | `161` | `27/27` Python `729/729` PASS, `0` alerts |
| `tern` (`{-1,0,1}`) | `96k` | `209.0` | `4.12%` | `517` | — |
| **`tern` (`{-1,0,1}`)** | **`192k`** | **`117.3`** | **`19.13%`** | **`1,345`** | `8.4×` over `48k`; `73.3%` reach `r<=24` |
| `tern_smart` (Bo4 low-nnz) | `48k` | `318.2` | `0.00%` | `0` | Greedy bias kills exploration (`r=24: 0`) |
| **`z` (`ma=2, nb_cap=8`)** | **`96k`** | **`41.5`** | **`0.58%`** | **`14.6`** | `3` non-binary hits (`nb=5..7`), `0` alerts |
| `z` (`ma=2, nb_cap=16`) | `96k` | `41.0` | `0.00%` | `0` | Too many `±2` entries hurt cancellation |

## 15-minute headline results ([summary.json](results/summary.json))

* **Ternary `{-1, 0, 1}` (`12` cores, `192k`):** `65,074` walks → **`11,882` verified `729/729` rank-23 `Z` hits (`18.26%`, `792.1/min`)**, `11,879` distinct raw `F_2` comps (`3` cross-walk collisions). `tern_rank_hist`: `{23: 11882, 24: 36078, 25: 13853, 26: 3039, 27: 222}`.
* **Non-binary `[-2, 2]` (`4` cores, `nb_cap = 8`, `96k`):** `10,585` walks → **`22` verified `729/729` non-binary rank-23 `Z` hits (`0.21%`)**, `nb_hist = {1: 2, 2: 2, 3: 3, 4: 1, 5: 3, 6: 5, 7: 3, 8: 3}`, **`mod2z_hits = 0 / 22`**. `z_rank_hist`: `{23: 22, 24: 541, 25: 2341, 26: 4613, 27: 3068}`.
* **Total distinct raw `F_2` comps:** **`11,901`** (`capped_comps = 0`, `alerts = 0`, `hits_lt23 = 0`, `mod2z_hits = 0`).
* **Direct `d_Z <= 61` hits from rank 27 ([low_dz_hits.jsonl](results/low_dz_hits.jsonl)):** **`142`** (`8` ternary at **`d_Z = 60`**, `134` ternary at `d_Z = 61`).
* **Size ceiling & invariance:** **`50` distinct sizes**, **`new_sizes_vs_52 = []`** (only `[22, 96]` absent), and `min_d_f2 == max_d_f2` on **all `50 / 50` sizes (`0` exceptions)**.
* **Histograms:**
  * `d_Z`: `{60: 8, 61: 134, 62: 805, 63: 2388, 64: 3953, 65: 2989, 66: 1254, 67: 352, 68: 19, 69: 2}`
  * `min_d_f2`: `{60: 3086, 61: 1516, 62: 2835, 63: 2591, 64: 930, 65: 604, 66: 256, 67: 72, 68: 9, 69: 2}`
  * `min_std_fl_f2`: `{52: 2386, 53: 1043, 54: 1328, 55: 2741, 56: 1429, 57: 1827, 58: 515, 59: 415, 60: 146, 61: 49, 62: 15, 63: 6, 64: 1}`

## Key finding: direct `Z` vs `F_2` distribution (`d_F2 = 60` share)

Sampling directly over `Z` produced a markedly different component distribution than `pure 48k F_2` (`runs/20261220T2316Z-pure48k-15m-16c/report.md`, `157,566` comps):

| Metric | `pure 48k F_2` (`157,566`) | Direct `Z` (`11,901`) | Shift |
|---|---:|---:|---|
| `d_F2 = 60` overall | `26,619` (`16.89%`) | `3,086` (**`25.93%`**) | **`1.54×`** |
| Class 0 (`10,560`) share of `d=60` | `16,923` (`63.57%`) | `2,386` (**`77.32%`**, incl. `4` non-binary `Z`) | **`1.22×`** |
| `c4096` (`4,096`) share of `d=60` | `2,079` (`7.81%`) | `386` (**`12.51%`**) | **`1.60×`** |
| Class 1 (`13,248`) share of `d=60` | `7,617` (`28.61%`) | `314` (**`10.18%`**) | **`2.81×` lower** |
| Alerts / `r<=22` / `mod2z>0` / `d<=59` | `0` | **`0`** | Identical ceiling |

## Artifacts & provenance

* Source: [code/z27_mv.cpp](../../code/z27_mv.cpp) (fixed `measurement_id` UUID bug post-run; `0` warnings `-Wall -Wextra`).
* Compact results retained here: [summary.json](results/summary.json), [z_nonbin_hits.jsonl](results/z_nonbin_hits.jsonl) (`22` verified non-binary `Z` hits), [low_dz_hits.jsonl](results/low_dz_hits.jsonl) (`142` verified `d_Z <= 61` hits, incl. `8` at `d_Z = 60`).
* Full `comps.jsonl` (`1.4 MiB`, `11,901` lines) remains in ignored `work/a2-z27-15m/out/comps.jsonl` (deterministically regenerable from `code/z27_mv.cpp` with `seed=2026122399`).

## Conclusion & limitation

Even under a **completely different direct-`Z` sampling measure** (producing `1.54×` more `d_F2 = 60` hits, `1.60×` more `c4096`, `2.81×` fewer Class 1, `8` direct `d_Z = 60` ternary schemes, and `22` direct non-binary `[-2, 2]` schemes), **all `11,901` verified rank-23 `Z` hits stayed strictly inside the known `52`-size ceiling and `{4096, 10560, 13248}` at `d_F2 = 60`**, with `0` mod-2 collapses and `0` `rank <= 22` hits. As with the `175,532`-comp `F_2` sweep, this closes the direct-`Z` rank-27 blind-search gap at this scale (`~10^-4` frequency for ternary, `~5%` for non-binary `nb_cap=8`), without logically ruling out an ultra-rare disconnected class or `rank_{F_2}(T_{3,3,3}) <= 22`.
