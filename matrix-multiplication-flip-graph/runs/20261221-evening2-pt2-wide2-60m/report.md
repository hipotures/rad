# Evening 2 Part 2: Deep `wide=2` Pure-Ternary $Z_T$ `kTabu` Batch (`evening2-pt2-wide2-60m`)

- **Date (UTC)**: 2026-12-21 (`21:08:12Z` – `22:08:42Z`, ~60.5 min wall time; all 4 steps ran full budgets with low targets)
- **Host / Queue / Profile**: `gpu` (RTX 4090, 24564 MiB VRAM, 128 SMs) / `gpu0` / `gpu-session`
- **Session**: `evening2-pt2-wide2-60m` (`60b09dc4-2c47-4eb8-b412-9b98df66fb84`)
- **Binary**: prebuilt `work/builds/cargo-v25/release/fmm` (source `bd86b9991`, no recompilation)
- **Common flags**: `--ring zt --flags 314941 --plateau 3000 --harvest-every 4 --slack 16 --plus-denom 0 --pool-delta 2 --pool-every 5 --islands 8 --walks 1024 --save-best`
- **Kernel profile**: `wide=2`, `slots=32`, `regs=255`, `blocks/SM=2`, `warps/block=4`, `smem=0`, exact `1.000` wave.
- **Telemetry**: `visualis` (`/home/user/.local/share/visualis/spool`, passed via `--mv-spool "$SPOOL"` with atomic `.a2/mv-experiment`). All 4 streams drained cleanly (`pending=0 rejected=0 oldest=0s stale=0`).

## Main Results — 4/4 New Pure-Ternary $Z_T$ Records!

| Step | Run ID | Format | Starts | Start → Best (Naive) | Reduction vs Start (vs Naive) | Target | Elapsed (s) | Launches | `flips/s` | Promoted Witness (`nnz`) |
| --- | --- | --- | --- | --- | --- | ---: | ---: | ---: | ---: | --- |
| `step1-sk9-deep` | `598aeffb` | `sk9` | `r390` + `r418` | `390` → **`335`** (`648`) | **−55** (−83 vs `418`; **−48.3%** vs naive) | `260` | `1200.183` | `119` | `19,209,952` | [sk9_r335_zt.scheme.txt](../20261129T1003Z-structured-formats-n6/results/sk9_r335_zt.scheme.txt) (`3591`) |
| `step2-kk9-deep` | `70bc7d5b` | `kk9` | `r398` + `r403` | `398` → **`383`** (`576`) | **−15** (−20 vs `403`; **−33.5%** vs naive) | `260` | `908.016` | `82` | `17,937,593` | [kk9_r383_zt.scheme.txt](../20261129T1003Z-structured-formats-n6/results/kk9_r383_zt.scheme.txt) (`4090`) |
| `step3-sk10-ktabu` | `2909742e` | `sk10` | `r661` | `661` → **`482`** (`900`) | **−179** (**−46.4%** vs naive) | `380` | `906.772` | `57` | `11,955,821` | [sk10_r482_zt.scheme.txt](../20261129T1003Z-structured-formats-n6/results/sk10_r482_zt.scheme.txt) (`5587`) |
| `step4-kk10-ktabu` | `2937614c` | `kk10` | `r628` | `628` → **`626`** (`810`) | **−2** (**−22.7%** vs naive) | `380` | `612.289` | `36` | `11,434,029` | [kk10_r626_zt.scheme.txt](../20261129T1003Z-structured-formats-n6/results/kk10_r626_zt.scheme.txt) (`5272`) |

All 4 promoted witnesses passed BOTH strict ternary regex (`bad_ternary_rows=0`) and `fmm verify-struct` (`mismatches=0`, `maxden=1`, `lcmden=1`). Sparsest winners were chosen when `_best` differed from the named rank file (`sk9`: `nnz=3591` vs `3617`; `kk10`: `nnz=5272` vs `6376`).

## Exact Progression Timestamps

### `step1-sk9-deep` (`390 → 335`, seed `2026122191`, `pool_copies=4343`)
- `[   11.149s]` walk `596`: `361`
- `[   22.002s]` walk `534`: `355`
- `[   32.896s]` walk `616`: `350`
- `[   64.609s]` walk `456`: `346`
- `[   84.905s]` walk `252`: `345`
- `[   95.106s]` walk `529`: `344`
- `[  115.279s]` walk `600`: `337`
- `[  165.703s]` walk `520`: `336`
- `[  417.263s]` walk `821`: **`335`** (`nnz=3591` promoted)

### `step2-kk9-deep` (`398 → 383`, seed `2026122192`, `pool_copies=1855`)
- `[   11.234s]` walk `196`: `397`
- `[   66.942s]` walk `659`: `396`
- `[  244.324s]` walk `403`: `395`
- `[  288.726s]` walk `454`: `393`
- `[  377.407s]` walk `437`: `392`
- `[  665.247s]` walk `672`: `391`
- `[  676.249s]` walk `937`: `390`
- `[  698.323s]` walk `928`: `389`
- `[  775.656s]` walk `996`: `388`
- `[  819.824s]` walk `975`: `387`
- `[  841.927s]` walk `968`: `385`
- `[  897.034s]` walk `950`: **`383`** (`nnz=4090` promoted; **still actively descending at end of 900s budget!**)

### `step3-sk10-ktabu` (`661 → 482`, seed `2026122193`, `pool_copies=9801`)
Full 38-step verified progression (see `results/step3-sk10-ktabu.stderr.log` for all lines):
- `[   18.023s]` walk `771`: `652`
- `[  108.069s]` walk `353`: `642`
- `[  197.137s]` walk `439`: `624`
- `[  268.367s]` walk `500`: `601`
- `[  286.172s]` walk `456`: `582`
- `[  321.617s]` walk `508`: `555`
- `[  356.934s]` walk `444`: `537`
- `[  391.578s]` walk `482`: `523`
- `[  459.493s]` walk `479`: `510`
- `[  570.735s]` walk `436`: `500`
- `[  615.551s]` walk `326`: `495`
- `[  687.358s]` walk `324`: `489`
- `[  743.313s]` walk `312`: `486`
- `[  852.661s]` walk `334`: `484`
- `[  879.730s]` walk `334`: `483`
- `[  893.286s]` walk `263`: **`482`** (`nnz=5587` promoted; **still actively descending at end of 900s budget!**)

### `step4-kk10-ktabu` (`628 → 626`, seed `2026122194`, `pool_copies=0`)
- `[   16.983s]` walk `0`: `627`
- `[   34.002s]` walk `263`: **`626`** (`nnz=5272` promoted from `_best`; saved 1,104 nonzeros vs non-`_best` at `nnz=6376`)

## Smoke Test (`sk10`, 3s)
- `walks=1024`, `slots=32`, `regs=255`, `blocks/SM=2`, `smem=0`, `waves=1.000`, `18.009s` (1 launch), `10,642,146 flips/s`, dropped `661 → 654`, passed `visualis validate --check-layout`.

## Visualis Stream Status

| Experiment ID | `pending` | `rejected` | `oldest` | `stale` |
| --- | ---: | ---: | ---: | ---: |
| `evening2-pt2-step1-sk9-deep` | 0 | 0 | 0s | 0 |
| `evening2-pt2-step2-kk9-deep` | 0 | 0 | 0s | 0 |
| `evening2-pt2-step3-sk10-ktabu` | 0 | 0 | 0s | 0 |
| `evening2-pt2-step4-kk10-ktabu` | 0 | 0 | 0s | 0 |

## Recommended Next Step
- **`sk10` deep continuation**: `sk10` was still dropping rapidly at `893.3s / 906.8s` (`661 → 482`, `−179` ranks, `pool_copies=9801`). Launch a 20–30 min continuation from `sk10_r482_zt.scheme.txt` targeting `320` or `350`.
- **`kk9` deep continuation**: `kk9` was still dropping at `897.0s / 908.0s` (`398 → 383`, `pool_copies=1855`). Continue from `kk9_r383_zt.scheme.txt`.
- **`sk9` & `kk10`**: consider a higher-slack (`slack=24` or fresh multi-start basin) probe on `sk9` (plateaued after `417.3s`) and `kk10` (`pool_copies=0`, plateaued after `34.0s`).
