# Night 11 Report: `night11-f2hensel-uk-uw-and-sw10-f3-60m`

- **Session:** `night11-f2hensel-uk-uw-and-sw10-f3-60m` (queue `gpu0`, profile `gpu-session`, 6 × 600s target)
- **Binary:** `work/builds/cargo-v25/release/fmm` (prebuilt, no recompilation)
- **Telemetry:** Visualis live spool (`/home/user/.local/share/visualis/spool`) via `--mv-spool` and atomic `.a2/mv-experiment`; `rejected=0` across all 6 completed steps.
- **Outcome:**
  - **0 strict new char-0 rank records** promoted to `runs/20261129T1003Z-structured-formats-n6/results/`.
  - **1 new verified `F2` rank drop:** **`uk9` rank 263 over `F2`** (`-1` vs catalog `Z` 264; 3 unique mod-4-passing witnesses, best `obs=19` at Hensel step 2, all deterministically `stuck_step_2` on retry).
  - **1 dramatically cleaner same-rank `Q` witness:** `uk8_r185_5125f2921d1fe4dc_q.txt` (`rank=185, nnz=2486, denominators=[1, 3], maxden=3, lcmden=3, mismatches=0`) — **25× smaller `maxden`** and **17 fewer `nnz`** than the catalog's `uk8_r185_q.scheme.txt` (`maxden=75, lcmden=675, nnz=2503`).

## Per-Step Results

| Step | Run ID | Format | Ring | Start | Best | Δ vs Start | Flips | Flips/s | Wall (s) | Live Hensel (`lifted`) | Visualis |
| --- | --- | --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | --- | --- |
| `step1-uk8-f2-deep-r2` | `7872d7be` | `uk8` | `F2` | 185 | 185 | 0 | 218,648,949,852 | 1,044,045,893 | 600.4 | 25 `Q` (16 @ r185, 9 @ r186) | `pending=0 rejected=0` |
| `step2-uk9-f2-r2` | `ed9d2f98` | `uk9` | `F2` | 264 | **263** | **-1** | 35,901,480,515 | 65,532,908 | 609.5 | 12 `Q` @ r264; 3 mod4 @ r263 (0 lifted) | `pending=0 rejected=0` |
| `step3-uk10-f2-r2` | `cb426c0d` | `uk10` | `F2` | 356 | 356 | 0 | 38,351,117,776 | 76,324,305 | 608.2 | 7 `Q` @ r356 | `pending=0 rejected=0` |
| `step4-uw9-f2-r2` | `1da34cf0` | `uw9` | `F2` | 273 | 273 | 0 | 47,098,064,334 | 85,151,836 | 832.3 | 125 (118 `Z_T` + 7 `Q`) @ r273 | `pending=0 rejected=0` |
| `step5-sw10-f3-deep-r2` | `45037c6f` | `sw10` | `F3` | 473 | 473 | 0 | 9,410,287,918 | 15,664,248 | 600.8 | n/a | `pending=1 rejected=0` |
| `step6-ug9-f3` | `aeb462fe` | `ug9` | `F3` | 332 | 332 | 0 | 12,374,487,016 | 20,601,394 | 600.7 | n/a | `pending=0 rejected=0` |

*(Exact counters are in `results/summaries.json` and `results/lift_summary.json`.)*

## Seed Format Remediation
Initial attempts for steps 1–5 exited immediately (`exit=2`) because of seed encoding mismatches in `runs/20261222-night11-seeds/starts/`:
- `uk8_r185_seed_f2.scheme.txt` and `sw10_r473_seed_f3.scheme.txt` were in `|`-separated `verify-struct` format (`expected three factors`) → replaced inside the ignored session `starts/` dirs with night10's native winners (`uk8_r185_2629a7a533bcc784_best.scheme.txt` over `F2`, `sw10_r473_c9f320682ab80129_best.scheme.txt` over `F3`).
- `uk9_seed_f2.scheme.txt`, `uk10_seed_f2.scheme.txt`, and `uw9_seed_f2.scheme.txt` had `field=F2` with `0/1` bitstrings (`number too large to fit in target type`) → converted inside the ignored session `starts/` dirs to native LSB hex `F2` masks (`1 << i`).
- All 5 fixed starts passed CPU `fmm verify` before re-submission as `*-r2` (while `step6-ug9-f3` ran uninterrupted on `gpu0`).

## Verification & Lifting Notes
- **`uk9` rank 263 (`F2`):** Verified with `fmm verify` (`OK ... rank 263 uk9 over F2`). All 3 unique mod-4-passing rank-263 schemes (`c79510ae75dabc6a`, `204b999cc95ac298`, `c4552478b00d73cd`) were retried with `fmm lift --hensel` (`--attempts 16` for `obs=19`, `--attempts 8` for the others); all remained deterministically `stuck_step_2` (~0.17s each).
- **`uk8` rank 185 (`Q`):** All 16 lifted rank-185 witnesses verified with `fmm verify-struct uk 8` (`mismatches=0`). Best denominator witness: `uk8_r185_5125f2921d1fe4dc_q.txt` (`nnz=2486, denominators=[1, 3], maxden=3, lcmden=3`).
- **`uk9` rank 264 (`Q`):** All 12 lifted witnesses verified `mismatches=0` (best `maxden=3, lcmden=3`, `uk9_r264_1f21531d10994433_q.txt`).
- **`uk10` rank 356 (`Q`):** All 7 lifted witnesses verified `mismatches=0` (best `maxden=5, lcmden=15`, `uk10_r356_871e7cfe5cd58318_q.txt`).
- **`sw10` / `ug9` (`F3`):** Neither improved over its starting rank (473 and 332); no new `fmm lift-f3` run was needed.

## Next Steps
- Run a longer `uk9` `F2`+Hensel campaign with `--harvest 263 --hensel-rank 263` starting from `uk9_r263_204b999cc95ac298_best.scheme.txt` to collect more rank-263 `F2` witnesses until one clears Hensel step 2 (the first batch already reached `obs=19` out of 3 mod-4-passing candidates!).
- Consider exporting `uk8_r185_5125f2921d1fe4dc_q.txt` (`maxden=3, nnz=2486`) if replacing the catalog's `uk8_r185_q.scheme.txt` (`maxden=75, nnz=2503`) with a simpler witness is desired.
- For `sw10` (r473) and `ug9` (r332), try wider slack / different seed basins or `F2`+Hensel (`uw9` proved `F2`+Hensel drains 118 `Z_T` lifts at rank 273, though `n≥9` CPU Hensel latency should be accounted for in step budgets).
