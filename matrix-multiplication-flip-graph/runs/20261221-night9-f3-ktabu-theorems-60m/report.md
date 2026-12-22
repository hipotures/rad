# Night 9: `night9-f3-ktabu-theorems-60m`

- **Session**: `night9-f3-ktabu-theorems-60m` (`0a72338c`), queue `gpu0`, profile `gpu-session`, 6 x 600s sequential runs (`F3`, `flags=314941`, `plateau=3000`, `harvest-every=4`, `plus-denom=0`, `pool-delta=2`, `pool-every=5`, `islands=8`, `slack=16`, `--save-best`).
- **Binary**: prebuilt `work/builds/cargo-v25/release/fmm` (no recompilation).
- **Telemetry**: Visualis live spool (`/home/user/.local/share/visualis/spool`, atomic `.a2/mv-experiment`). All 6 steps completed with `pending=0 rejected=0 oldest=0s stale=0`.

## Results Summary

| Step | Run ID | Format | Start Rank | Best `F3` Rank | Delta | Time (s) | Flips/s | Waves | Char-0 (`Q`) Lift |
|---|---|---|---:|---:|---:|---:|---:|---:|---|
| `step1-sk10-f3` | `4fe80cf6` | `sk10` | 375 | 375 | 0 | 608.34 | 19.71M | 1.000 | — |
| `step2-kk10-f3` | `1773984c` | `kk10` | 464 | **458** | **-6** | 602.12 | 15.32M | 1.000 | **Yes** (`r458`, `max_den=217462`; also `r459`, `max_den=106865`) |
| `step3-ww10-f3` | `76ee4078` | `ww10` | 466 | 466 | 0 | 601.82 | 14.70M | 1.000 | — |
| `step4-ss10-f3` | `c003f4e0` | `ss10` | 430 | 430 | 0 | 604.61 | 16.22M | 1.000 | — |
| `step5-kk9-f3` | `b8844676` | `kk9` | 347 | **341** | **-6** | 605.79 | 18.60M | 1.000 | **Yes** (`r341`, `max_den=442` and `max_den=704`) |
| `step6-wt10-f3` | `f5528cec` | `wt10` | 256 | 256 | 0 | 607.85 | 53.87M | 8.000 | — |

## Promoted Verified Char-0 (`Q`) Records
1. `runs/20261129T1003Z-structured-formats-n6/results/kk10_r458_q.scheme.txt` — lifted from `kk10_r458_da0b4d60d2f845b9.scheme.txt` via `fmm lift-f3 --attempts 50 --f3-quad` (`nnz=4998`, `max_den=217462`, `recon_fails=0`). Independently verified **exact over `Q`** (`mismatches=0`) with Python arbitrary-precision `fractions.Fraction` (`fmm verify-struct` panicked on `i128` overflow due to denominator size). Improves previous best `Q` record `kk10_r464_q.scheme.txt` by **-6**.
2. `runs/20261129T1003Z-structured-formats-n6/results/kk9_r341_q.scheme.txt` — lifted from `kk9_r341_e1559fea71257cc8_best.scheme.txt` via `fmm lift-f3` (`nnz=3506`, `max_den=442`, `lcmden=4814337997589120`). Verified exact over `Q` with `fmm verify-struct kk 9` (`mismatches=0`). Improves previous best `Q` record `kk9_r347_q.scheme.txt` by **-6**.

## Verification Notes
- All 6 start seeds verified with `fmm verify-struct` (`mismatches=0` mod 3).
- All 5 improved `F3` witnesses (`kk10` r458 x2, `kk10` r459, `kk9` r341 x2) verified with `fmm verify-struct` (`mismatches=0` mod 3).
- Additional verified lifts not promoted (superseded or higher denominator):
  - `kk10_r459_e8a40b2c35baa064.scheme.txt` (`max_den=106865`, `fmm verify-struct` `mismatches=0` and Python `Fraction` `mismatches=0`).
  - `kk9_r341_be76f734a7817f42.scheme.txt` (`nnz=3496`, `max_den=704`, `fmm verify-struct` `mismatches=0`).
- `kk10_r458_5cc8916e24622c00_best.scheme.txt` failed `supp_mod9` and did not lift.
