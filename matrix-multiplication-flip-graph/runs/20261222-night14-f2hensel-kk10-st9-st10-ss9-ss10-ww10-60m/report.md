# Night 14 — F2 + Live Hensel Lifting (`kk10`, `st9`, `st10`, `ss9`, `ss10`, `ww10`)

- **Session:** `night14-f2hensel-kk10-st9-st10-ss9-ss10-ww10-60m`
- **Date (UTC):** 2026-12-22
- **Queue / Profile:** `gpu0` / `gpu-session` (sequential, 6 × 600s, `--no-wake` on steps 1–5, wake enabled on step 6)
- **Binary:** `work/builds/cargo-v25/release/fmm` (prebuilt, no recompile)
- **Settings:** `--ring f2 --walks 4096 --slack 12 --flags 199791 --plateau 3000 --plus-denom 0 --pool-delta 2 --pool-every 5 --islands 8 --harvest-every 4 --seconds 600 --save-best` with Visualis live telemetry (`--mv-spool`).

## Summary Table

| Step | Run ID | Format | Start | Best F2 | Harvest Unique | Lift Tested | Mod4 | Ternary | Lifted $Z_T$ | Lifted $Q$ | Prior Record | New Record |
| :--- | :--- | :--- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | :--- | :--- |
| 1 | `a5e0eb83` | `kk10` | 410 | 409 | 157 | 151 | 151 | 108 | 108 | 0 | 410 $Z_T$ | **409 $Z_T$** (−1) |
| 2 | `03818477` | `st9` | 199 | 195 | 5522 | 1704 | 1704 | 910 | 885 | 16 | 199 $Z_T$ (165 $Q$) | **195 $Z_T$** (−4 $Z_T$) |
| 3 | `a3af49d2` | `st10` | 263 | 263 | 0 | 0 | 0 | 0 | 0 | 0 | 263 $Z_T$ (220 $Q$) | unchanged (263) |
| 4 | `b64b6d31` | `ss9` | 320 | 319 | 159 | 159 | 158 | 60 | 60 | 6 | 320 $Z_T$ / 319 $Q$ | **319 $Z_T$** (−1 $Z_T$, ties 319) |
| 5 | `787fb755` | `ss10` | 430 | 428 | 345 | 345 | 345 | 63 | 63 | 7 | 430 $Z_T$ | **428 $Z_T$** (−2) |
| 6 | `febfc58b` | `ww10` | 430 | 428 | 371 | 317 | 317 | 317 | 317 | 0 | 430 $Z_T$ / 429 $Z[1/2]$ | **428 $Z_T$** (−2 $Z_T$, −1 overall) |

## Promoted & Verified Winners

All promoted winners were verified with `fmm verify-struct OP N SCHEME.txt` (`denominators=[1] mismatches=0 maxden=1 lcmden=1`):

- `runs/20261129T1003Z-structured-formats-n6/results/kk10_r409_zt.scheme.txt` — `op=kk n=10 rank=409 nnz=5307 mismatches=0`
- `runs/20261129T1003Z-structured-formats-n6/results/st9_r195_zt.scheme.txt` — `op=st n=9 rank=195 nnz=1902 mismatches=0`
- `runs/20261129T1003Z-structured-formats-n6/results/ss9_r319_zt.scheme.txt` — `op=ss n=9 rank=319 nnz=4290 mismatches=0`
- `runs/20261129T1003Z-structured-formats-n6/results/ss10_r428_zt.scheme.txt` — `op=ss n=10 rank=428 nnz=5583 mismatches=0`
- `runs/20261129T1003Z-structured-formats-n6/results/ww10_r428_zt.scheme.txt` — `op=ww n=10 rank=428 nnz=5939 mismatches=0`

## Post-Lift Retries (`fmm lift --hensel --attempts 16`)

No un-lifted mod4-passing witnesses remained at the best rank for `st9` (r195) or `ww10` (r428). The 3 un-lifted `ss10` r428 mod4-passing witnesses were retried:

- `ss10_r428_4a5bc360e5903857`: `stuck_step_2` (0.746s)
- `ss10_r428_99e1e35dc666bf90`: `stuck_step_2` (0.563s)
- `ss10_r428_f10e48cc50b0e783`: `lifted_den_15` (`Q`, 1.000s; dominated by the pure-$Z_T$ winner `ss10_r428_0ec951c35369feac_zt.scheme.txt`)

## Artifacts

- `protocol.json` — exact run configuration, seeds, run IDs, and promoted records
- `results/summaries.json` — terminal JSON summaries for all 6 steps
- `results/lift_summary.json` — live Hensel and post-lift retry counts
- `results/promoted_verify.txt` — exact `fmm verify-struct` output for all 5 promoted files
