# Night 13: F2 + Live Hensel (`kk9`, `kk10`, `ss9`, `sk9`, `sk10`, `uk9`)

- **A2 session**: `night13-f2hensel-kk9-kk10-ss9-sk9-sk10-uk9-60m` (`d3458433-976d-46ca-9499-4ae90ae87ef1`)
- **Queue / profile**: `gpu0`, `gpu-session`, sequential `6 x 600s` (RTX 4090)
- **Binary**: prebuilt `work/builds/cargo-v25/release/fmm` (no recompile)
- **Parameters**: `--ring f2 --walks 4096 --slack 12 --flags 199791 --plateau 3000 --plus-denom 0 --pool-delta 2 --pool-every 5 --islands 8 --harvest-every 4 --seconds 600 --save-best`
- **Telemetry**: Visualis live spool (`/home/user/.local/share/visualis/spool`) with `.a2/mv-experiment` registration on every step.
- **Pre-flight**: All 6 start files passed CPU `fmm verify` with `OK` prior to submission.

## Summary of all 6 steps

| Step | Format | Run ID | Start → Best F2 | Wall (s) | Kernel (s) | Harvest unique | Lift tested | General mod4 | Ternary mod4 | Lifted Z_T | Lifted Q | Outcome |
|---|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---|
| 1 | `kk9` | `4c4416b5` | 297 → **296** | 1050.1 | 69.7 | 4089 | 4029 | 4024 | 0 | 0 | 0 | 58 mod4-pass at r296; retries `stuck_step_2` |
| 2 | `kk10` | `9c789a84` | 411 → **403** | 1101.1 | 291.9 | 722 | 165 | 159 | 67 | **66** (66 @ r410) | 0 | **Promoted `kk10_r410_zt.scheme.txt` (-1)**; r403..409 retries `stuck_step_2` |
| 3 | `ss9` | `ddd3d78a` | 321 → **319** | 873.3 | 584.4 | 613 | 613 | 608 | 168 | **166** (166 @ r320) | 25 (2 @ r319) | **Promoted `ss9_r320_zt.scheme.txt` (-1) and `ss9_r319_q.scheme.txt` (-2 over Q)** |
| 4 | `sk9` | `7c0f0d61` | 276 → 276 | 601.9 | 600.0 | 0 | 0 | 0 | 0 | 0 | 0 | No drop |
| 5 | `sk10` | `28c8d777` | 375 → 375 | 603.5 | 601.7 | 0 | 0 | 0 | 0 | 0 | 0 | No drop |
| 6 | `uk9` | `7f022412` | 262 → 262 | 610.6 | 609.4 | 0 | 0 | 0 | 0 | 0 | 0 | No drop |

Note on `step1` and `step2` wall times: `fmm` spent significant CPU time lifting harvested F2 candidates (causing brief `GPU_IDLE` alerts on `4c4416b5` and `9c789a84` while CPU lifting ran, before both exited 0 cleanly).

## Promoted witnesses (verified with `fmm verify-struct`, `mismatches=0`)

All promoted files are in `runs/20261129T1003Z-structured-formats-n6/results/` (full logs in [promoted_verify.txt](results/promoted_verify.txt)):

1. **`kk10_r410_zt.scheme.txt`** — `op=kk n=10 rank=410 nnz=5012 denominators=[1] maxden=1 lcmden=1 mismatches=0` (sparsest of 66 verified r410 Z_T lifts; **-1** vs prior record `kk10_r411_zt.scheme.txt`, rank 411).
2. **`ss9_r320_zt.scheme.txt`** — `op=ss n=9 rank=320 nnz=3900 denominators=[1] maxden=1 lcmden=1 mismatches=0` (sparsest of 95 retained/verified r320 Z_T lifts; **-1** vs prior record `ss9_r321_zt.scheme.txt`, rank 321).
3. **`ss9_r319_q.scheme.txt`** — `op=ss n=9 rank=319 nnz=4241 denominators=[1, 3, 7] maxden=7 lcmden=21 mismatches=0` (lowest `maxden`/`lcmden` of 2 verified r319 Q lifts; **-2** over Q vs prior record `ss9_r321_zt.scheme.txt`, rank 321).

## Post-run Hensel retry (`--hensel --attempts 16`)

All 87 sub-record F2 `mod4/` witnesses (`58` `kk9` at r296, `16` `kk10` at r403..409, `13` `ss9` at r319) were retried with `fmm lift --hensel --attempts 16` (see [lift_summary.json](results/lift_summary.json)). All 87 passed `general_mod4` and returned `ternary_mod4: false, lifted: false`:
- `kk9_r296` (58): `stuck_step_2: 58`
- `kk10_r403..409` (16): `stuck_step_2: 16`
- `ss9_r319` (13): `stuck_step_2: 8`, `no_reconstruction: 4`, `stuck_step_3: 1`

## Artifacts

- [protocol.json](protocol.json)
- [results/summaries.json](results/summaries.json)
- [results/lift_summary.json](results/lift_summary.json)
- [results/promoted_verify.txt](results/promoted_verify.txt)
- Full raw outputs (ignored): `work/a2-sessions/night13-f2hensel-kk9-kk10-ss9-sk9-sk10-uk9-60m/`

## Recommended next step

- **`kk10`** dropped **8 ranks** over F2 (`411 → 403`) in only 291.9s of kernel time and still has un-harvested depth below 410 (only 165/722 harvested candidates were lifted before stop). A follow-up F2 + Hensel run from the `kk10` r403/r410 basins with targeted `harvest=409` (or direct F3 kTabu from `kk10_r410_zt.scheme.txt`) is very high leverage.
- **`ss9`** achieved `320 Z_T` and `319 Q` (`maxden=7, lcmden=21`). Try direct F3 kTabu from `ss9_r320_zt.scheme.txt` or a longer F2 run targeting `r319` ternary/Z_T lifts.
- **`kk9`** dropped again over F2 (`297 → 296`), though all 58 r296 mod4 witnesses stalled at `stuck_step_2`. Consider testing F3 kTabu from `kk9_r303_zt.scheme.txt` rather than further pure-F2 hunting on the same basin.
