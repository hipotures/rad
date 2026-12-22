# Night 10 Report: `night10-kk-f3-and-uk-f2-60m`

- **Session:** `night10-kk-f3-and-uk-f2-60m` (queue `gpu0`, profile `gpu-session`, 6 × 600s = 60 min)
- **Binary:** `work/builds/cargo-v25/release/fmm` (prebuilt, no recompilation)
- **Telemetry:** Visualis live spool (`/home/user/.local/share/visualis/spool`) via `--mv-spool` and atomic `.a2/mv-experiment`; `rejected=0` across all 6 steps.
- **Outcome:** **2 strict new verified char-0 (`Q`) records** promoted to `runs/20261129T1003Z-structured-formats-n6/results/`:
  - **`sw10` rank 473 over `Q`** (`-23` vs catalog `Z_T` 496; `-2` vs rank-475 tower seed), `maxden=368`, `lcmden=865664800`, `nnz=5155`.
  - **`uk8` rank 185 over `Q`** (`-2` vs catalog `Q` 187), `maxden=75`, `lcmden=675`, `nnz=2503` (12× smaller `maxden` and 1,854 fewer nonzeros than the prior rank-187 record).

## Per-Step Results

| Step | Run ID | Format | Ring | Start | Best | Δ vs Start | Flips | Flips/s | Time (s) | Visualis |
| --- | --- | --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| `step1-kk10-f3-deep` | `d6fb93e3` | `kk10` | `F3` | 458 | 458 | 0 | 9,466,732,426 | 15,771,206 | 600.3 | `pending=0 rejected=0` |
| `step2-kk9-f3-deep` | `3ae20043` | `kk9` | `F3` | 341 | 341 | 0 | 11,459,711,927 | 18,929,972 | 605.4 | `pending=0 rejected=0` |
| `step3-sw10-tower-f3` | `c01eb5a6` | `sw10` | `F3` | 475 | **473** | **-2** | 9,403,984,628 | 15,542,022 | 605.1 | `pending=0 rejected=0` |
| `step4-uk10-f3` | `199dd5d4` | `uk10` | `F3` | 357 | 357 | 0 | 12,128,647,036 | 19,982,008 | 607.0 | `pending=0 rejected=0` |
| `step5-uk9-f3` | `97430b8f` | `uk9` | `F3` | 265 | 265 | 0 | 14,502,993,568 | 24,172,007 | 600.0 | `pending=0 rejected=0` |
| `step6-uk8-f2` | `50c06a5d` | `uk8` | `F2` | 188 | **185** | **-3** | 231,690,553,353 | 1,047,696,866 | 604.2 | `pending=1 rejected=0` |

*(Exact flip counts are in `results/summaries.json`.)*

## Verification & Lifting

### `step3-sw10-tower-f3` → **`sw10_r473_q.scheme.txt`**
- `sw10_r473_c9f320682ab80129_best.scheme.txt` verified mod 3 (`mismatches=0`, `nnz=5155`).
- Default `fmm lift-f3` succeeded in **0.158s** (`lifted: true`, `lifted_steps: 23`, `step2_obs: 0`, `recon_fails: 0`, `max_den: 368`).
- Promoted witness verified with `fmm verify-struct sw 10`: `rank=473 nnz=5155 mismatches=0 naive=1000 maxden=368 lcmden=865664800`.

### `step6-uk8-f2` → **`uk8_r185_q.scheme.txt`**
- Live Hensel pipeline: `harvest_unique=47044`, `lift_tested=46976`, `general_mod4_pass=41281`, **`lifted_q=103`** (2 at rank 185, 3 at rank 186, 8 at rank 187, 90 at rank 188).
- Both rank-185 lifted schemes verified with `fmm verify-struct uk 8` (`mismatches=0`, no `i128` overflow):
  - **Promoted:** `uk8_r185_b22077f482999cef_q.txt` → `runs/20261129T1003Z-structured-formats-n6/results/uk8_r185_q.scheme.txt` (`rank=185 nnz=2503 maxden=75 lcmden=675`).
  - Secondary: `uk8_r185_3281325e9ddf0a09_q.txt` (`rank=185 nnz=2996 maxden=3759 lcmden=39065501475`).
- All 3 rank-186 lifted schemes also verified `mismatches=0` (best `uk8_r186_1f4ed1444af98c6a_q.txt` has `maxden=5, lcmden=15`).

## Promoted Artifacts
- [`runs/20261129T1003Z-structured-formats-n6/results/sw10_r473_q.scheme.txt`](../20261129T1003Z-structured-formats-n6/results/sw10_r473_q.scheme.txt)
- [`runs/20261129T1003Z-structured-formats-n6/results/uk8_r185_q.scheme.txt`](../20261129T1003Z-structured-formats-n6/results/uk8_r185_q.scheme.txt)

## Next Steps
- Deepen `sw10` over `F3` from the newly found rank-473 witness (it dropped `-2` in the first 35s of `step3`!).
- Continue `uk8` over `F2`+Hensel from rank-185 (`--harvest 186 --hensel-rank 186`) to push toward 182–184 over `Q`.
- Try `F2`+Hensel (or `F3` tower seeds) on `uk9` and `uk10` since `F3` kTabu stalled at 265 and 357 over 600s.
