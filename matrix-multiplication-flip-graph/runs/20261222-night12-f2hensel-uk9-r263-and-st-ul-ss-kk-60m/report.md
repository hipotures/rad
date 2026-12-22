# Night 12: F2 + Live Hensel (`uk9` r263 hunt, `st9`, `st10`, `ul9`, `ss8`, `kk9`)

- **A2 session**: `night12-f2hensel-uk9-r263-and-st-ul-ss-kk-60m` (`d3068511-ee72-48f0-9b7e-1ae926793b32`)
- **Queue / profile**: `gpu0`, `gpu-session`, sequential `6 x 600s` (RTX 4090)
- **Binary**: prebuilt `work/builds/cargo-v25/release/fmm` (no recompile)
- **Parameters**: `--ring f2 --walks 4096 --slack 12 --flags 199791 --plateau 3000 --plus-denom 0 --pool-delta 2 --pool-every 5 --islands 8 --harvest-every 4 --seconds 600 --save-best`
- **Telemetry**: Visualis live spool (`/home/user/.local/share/visualis/spool`) with `.a2/mv-experiment` registration on every step.
- **Pre-flight**: All 6 start files passed CPU `fmm verify` with `OK` prior to submission.

## Summary of all 6 steps

| Step | Format | Run ID | Start → Best F2 | Wall (s) | Harvest unique (dropped) | Lift tested | General mod4 | Ternary mod4 | Lifted Z_T | Lifted Q | Outcome |
|---|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---|
| 1 | `uk9` | `293931db` | 263 → **262** | 611.1 | 2771 (0) | 2771 | 2552 | 0 | 0 | 0 | 3 mod4-pass at r262; retry `stuck_step_2` |
| 2 | `st9` | `3b2057f2` | 201 → **199** | 652.3 | 4214 (1067) | 3147 | 3106 | 2289 | **2272** (99 @ r199) | 126 | **Promoted `st9_r199_zt.scheme.txt` (-2)** |
| 3 | `st10` | `fa895152` | 265 → **263** | 775.6 | 939 (65) | 874 | 820 | 550 | **544** (5 @ r263) | 34 | **Promoted `st10_r263_zt.scheme.txt` (-2)** |
| 4 | `ul9` | `47301560` | 236 → 236 | 602.6 | 0 (0) | 0 | 0 | 0 | 0 | 0 | No drop |
| 5 | `ss8` | `956d3076` | 220 → 220 | 603.0 | 0 (0) | 0 | 0 | 0 | 0 | 0 | No drop |
| 6 | `kk9` | `e47cd3ef` | 304 → **297** | 637.6 | 1256 (1137) | 119 | 110 | 37 | **36** (36 @ r303) | 1 | **Promoted `kk9_r303_zt.scheme.txt` (-1)**; r297..302 retries `stuck_step_2` |

## Promoted witnesses (verified with `fmm verify-struct`, `mismatches=0`)

All promoted files are in `runs/20261129T1003Z-structured-formats-n6/results/` (full logs in [promoted_verify.txt](results/promoted_verify.txt)):

1. **`st9_r199_zt.scheme.txt`** — `op=st n=9 rank=199 nnz=1970 maxden=1 lcmden=1 mismatches=0` (sparsest of 99 verified r199 Z_T lifts; **-2** vs prior Z_T record `st9_r201_zt.scheme.txt`, rank 201).
2. **`st10_r263_zt.scheme.txt`** — `op=st n=10 rank=263 nnz=2813 maxden=1 lcmden=1 mismatches=0` (sparsest of 5 verified r263 Z_T lifts; **-2** vs prior Z_T record `st10_r265_zt.scheme.txt`, rank 265).
3. **`kk9_r303_zt.scheme.txt`** — `op=kk n=9 rank=303 nnz=3479 maxden=1 lcmden=1 mismatches=0` (sparsest of 36 verified r303 Z_T lifts; **-1** vs prior Z_T/Z record `kk9_r304_zt.scheme.txt` / `kk9_r304_z.scheme.txt`, rank 304).
4. **`uk8_r185_d3_q.scheme.txt`** (from Night 11 `step1-uk8-f2-deep-r2/out/lifted/uk8_r185_5125f2921d1fe4dc_q.txt`) — `op=uk n=8 rank=185 nnz=2486 denominators=[1, 3] maxden=3 lcmden=3 mismatches=0` (same-rank denominator/sparsity record vs `uk8_r185_q.scheme.txt`: `maxden 75 → 3`, `lcmden 675 → 3`, `nnz 2503 → 2486`).

## Post-run Hensel retry (`--hensel --attempts 16`)

All 38 sub-record F2 `mod4/` witnesses (`3` `uk9` at rank 262, `35` `kk9` at ranks 297..302) were retried with `fmm lift --hensel --attempts 16` (see [lift_summary.json](results/lift_summary.json)). All 38 passed `general_mod4` and returned `ternary_mod4: false, hensel: "stuck_step_2", lifted: false`.

## Artifacts

- [protocol.json](protocol.json)
- [results/summaries.json](results/summaries.json)
- [results/lift_summary.json](results/lift_summary.json)
- [results/promoted_verify.txt](results/promoted_verify.txt)
- Full raw outputs (ignored): `work/a2-sessions/night12-f2hensel-uk9-r263-and-st-ul-ss-kk-60m/`

## Recommended next step

- Deepen **`kk9` from r303** (and **`st9` from r199**, **`st10` from r263**) over F2 with live Hensel: `kk9` dropped 7 ranks to F2=297 in only 311s of kernel time with `harvest_dropped_at_stop=1137` queued candidates at stop, so longer/targeted harvesting near `r=297..302` or direct F3 kTabu from `kk9_r303_zt` / `st9_r199_zt` / `st10_r263_zt` is high-leverage.
- Note that `uk9` reached F2=262 (3 mod4-passing witnesses, all `stuck_step_2`), making it a strong candidate for F2-from-262 hunting or F3 search.
