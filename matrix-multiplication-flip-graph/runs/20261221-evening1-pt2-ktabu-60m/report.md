# Evening 1 Part 2: Pure-Ternary $Z_T$ `kTabu` Batch (`evening1-pt2-ktabu-60m`)

- **Date (UTC)**: 2026-12-21 (`19:10:23Z` – `20:01:25Z`, ~51 min actual wall time because `sk9` hit target `390` in `36.771s`)
- **Host / Queue / Profile**: `gpu` (RTX 4090, 24564 MiB VRAM, 128 SMs) / `gpu0` / `gpu-session`
- **Session**: `evening1-pt2-ktabu-60m` (`a67d3203-0668-4bf7-9482-4cea151d914f`)
- **Binary**: prebuilt `work/builds/cargo-v25/release/fmm` (source `bd86b9991`, no recompilation)
- **Base commit**: `73802460f`
- **Common flags**: `--ring zt --flags 314941 --plateau 3000 --harvest-every 4 --slack 16 --plus-denom 0 --pool-delta 2 --pool-every 5 --islands 8 --seconds 600 --save-best`
- **Telemetry**: `visualis` (`/home/user/.local/share/visualis/spool`, passed via `--mv-spool "$SPOOL"` from `$VISUALIS_SPOOL` / `visualis spool`, with atomic `.a2/mv-experiment` mapping `$A2_RUN_ID` to `--mv-id`). Both `sg6` and `ug9` smoke outputs passed `visualis validate --check-layout`.

## Main Results

Two pure-ternary $Z_T$ records were broken in this batch (`wide=2`, `kSlots128=32`, `1024` walks = `1.00` wave):

- **`sk9` (`step5-sk9-ktabu`)**: **`418 → 390` (−28 ranks, −39.8% vs naive `648`)** in **`36.771s`** (4 launches, hit `--target 390` immediately!).
  - Promoted sparsest verified witness: [sk9_r390_zt.scheme.txt](../20261129T1003Z-structured-formats-n6/results/sk9_r390_zt.scheme.txt) (`nnz=4446`, `mismatches=0`, `maxden=1`, `lcmden=1`, strict ternary regex `bad_ternary_rows=0`).
- **`kk9` (`step6-kk9-ktabu`)**: **`403 → 398` (−5 ranks, −30.9% vs naive `576`)** in **`606.597s`** (54 launches).
  - Promoted sparsest verified witness: [kk9_r398_zt.scheme.txt](../20261129T1003Z-structured-formats-n6/results/kk9_r398_zt.scheme.txt) (`nnz=3991`, saving 152 nonzeros vs `_best` at `nnz=4143`; `mismatches=0`, `maxden=1`, `lcmden=1`, strict ternary regex `bad_ternary_rows=0`).
- **`sg6`, `wg6`, `uu9`, `ug9`**: held steady at their starting ranks (`126`, `126`, `148`, `339`) for ~600s each; no `iso-twin` (`ut9`/`gt9`) promotion needed.

## Per-Step Summary

| Step | Run ID | Format | Wide | Slots | Walks (Waves) | Regs / Blocks/SM / Smem | Start → Best (Target) | Elapsed (s) | Launches | `flips/s` | Outcome |
| --- | --- | --- | ---: | ---: | --- | --- | --- | ---: | ---: | ---: | --- |
| `step1-sg6-ktabu` | `8fedffb7` | `sg6` | 1 | 5 | `4096` (`4.00`) | `223 / 2 / 30720` | `126` → `126` (`120`) | `604.673` | `117` | `137,867,590` | No drop |
| `step2-wg6-ktabu` | `65904b7a` | `wg6` | 1 | 5 | `4096` (`4.00`) | `223 / 2 / 30720` | `126` → `126` (`120`) | `601.838` | `117` | `140,090,531` | No drop |
| `step3-uu9-ktabu` | `506d6950` | `uu9` | 1 | 6 | `4096` (`4.00`) | `223 / 2 / 36864` | `148` → `148` (`141`) | `605.463` | `106` | `143,195,593` | No drop |
| `step4-ug9-ktabu` | `559d9a0c` | `ug9` | 2 | 32 | `1024` (`1.00`) | `255 / 2 / 0` | `339` → `339` (`320`) | `603.194` | `58` | `19,278,040` | No drop |
| `step5-sk9-ktabu` | `75d139d3` | `sk9` | 2 | 32 | `1024` (`1.00`) | `255 / 2 / 0` | `418` → **`390`** (`390`) | `36.772` | `4` | `17,368,404` | **Target hit (-28)** |
| `step6-kk9-ktabu` | `87577f58` | `kk9` | 2 | 32 | `1024` (`1.00`) | `255 / 2 / 0` | `403` → **`398`** (`380`) | `606.597` | `54` | `17,663,200` | **New record (-5)** |

## Progression Timestamps

### `step5-sk9-ktabu` (`418 → 390`, seed `2026122185`)
- `[   11.403s]` walk `465`: rank **`406`** (verified, `nnz=4492`)
- `[   22.593s]` walk `97`: rank **`404`** (verified, `nnz=4550`)
- `[   33.870s]` walk `855`: rank **`392`** (verified, `nnz=4335`)
- `[   36.771s]` walk `855`: rank **`390`** (verified, `nnz=4446`, **target reached**)

### `step6-kk9-ktabu` (`403 → 398`, seed `2026122186`)
- `[   11.317s]` walk `37`: rank **`402`** (verified, `nnz=3832`)
- `[   33.766s]` walk `381`: rank **`401`** (verified, `nnz=3773`)
- `[  393.246s]` walk `1022`: rank **`400`** (verified, `nnz=4026`)
- `[  404.520s]` walk `966`: rank **`399`** (verified, `nnz=4027`)
- `[  550.568s]` walk `1002`: rank **`398`** (verified, `nnz=3991`, sparsest witness promoted; `_best` had `nnz=4143`)

## 3-Second Smoke Test (Walks Selection)

- **`wide=1` (`sg6`, `slots=5`, `regs=223`, `blocks/SM=2`, `smem=30720`)**:
  - `2048` walks: `2.000` waves, `134,160,935` flips/s (`5.313s`, 2 launches)
  - **`4096` walks**: `4.000` waves, `135,124,491` flips/s (`5.277s`, 1 launch) — selected for steps 1–3
- **`wide=2` (`ug9`, `slots=32`, `regs=255`, `blocks/SM=2`, `smem=0`)**:
  - `512` walks: `0.500` waves, `14,872,029` flips/s (`6.731s`, 1 launch)
  - **`1024` walks**: `1.000` waves, `19,238,739` flips/s (`10.406s`, 1 launch) — selected for steps 4–6
  - `2048` walks: `2.000` waves, `19,342,674` flips/s (`20.701s`, 1 launch)

## Format Normalization Note

Three starting schemes (`ug9_r339_d857a966e6d6_zt.scheme.txt`, `sk9_r418_ef103a50f9a3218d_zt.scheme.txt`, and `kk9_r403_15c4dbec8aa27ad9_zt.scheme.txt`) are stored on disk in `# field=Q` CSV-pipe notation with all entries strictly in `{-1, 0, 1}`. `fmm gpu --ring zt` expects compact `# field=ZT` (`0+-`) notation, so the staged copies under `work/a2-sessions/evening1-pt2-ktabu-60m/*/starts/` were losslessly converted and verified with `fmm verify-struct` (`mismatches=0`, `maxden=1`, `lcmden=1`). Original tracked files were left untouched.

## Visualis Stream Status

| Experiment ID | `pending` | `rejected` | `oldest` | `stale` |
| --- | ---: | ---: | ---: | ---: |
| `evening1-pt2-step1-sg6-ktabu` | 0 | 0 | 0s | 0 |
| `evening1-pt2-step2-wg6-ktabu` | 0 | 0 | 0s | 0 |
| `evening1-pt2-step3-uu9-ktabu` | 0 | 0 | 0s | 0 |
| `evening1-pt2-step4-ug9-ktabu` | 0 | 0 | 0s | 0 |
| `evening1-pt2-step5-sk9-ktabu` | 0 | 0 | 0s | 0 |
| `evening1-pt2-step6-kk9-ktabu` | 1 | 0 | 26s | 0 |

(Final terminal sample for `step6-kk9-ktabu` was written immediately before wakeup and not yet swept at check time; `rejected=0`, `stale=0` across all 6 streams.)

## Recommended Next Step

- **`sk9` deep push**: since `sk9` plunged `418 → 390` (−28) in just `36.771s`, launch a deep `kTabu` run from `sk9_r390_zt.scheme.txt` with a much lower target (e.g. `320` or `340`) for 20–30 minutes.
- **`kk9` continuation**: continue from `kk9_r398_zt.scheme.txt` (`nnz=3991`) since it was still actively descending at `550.6s` of its `600s` budget.
