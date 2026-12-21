# night8-sk10-kk9-deep-60m

Sequential 60-minute `wide=2` (`slots=32`, `walks=1024`, exact `1.000` wave on RTX 4090 128 SMs) pure-ternary `Z_T` `kTabu` deep search batch on `gpu` (`queue=gpu0`, `profile=gpu-session`), reusing prebuilt `work/builds/cargo-v25/release/fmm` (no recompilation) with live Visualis telemetry (`--mv-spool /home/user/.local/share/visualis/spool`, atomic `.a2/mv-experiment`).

- A2 session: `night8-sk10-kk9-deep-60m` (`1e4ba8b2-bdf2-42bb-8370-0c2b7caea83b`)
- Common flags: `--ring zt --flags 314941 --plateau 3000 --harvest-every 4 --plus-denom 0 --pool-delta 2 --pool-every 5 --islands 8 --walks 1024 --save-best`
- Visualis final status: all 3 streams (`night8-step1-sk10-deep`, `night8-step2-kk9-deep`, `night8-step3-kk10-s24`) reported `pending=0 rejected=0 oldest=0s stale=0`.

## Summary Table

| Step | Run ID | Format | Start | Best | Delta | Promoted nnz | Slack | Time (s) | Launches | `flips/s` | `pool_copies` |
| --- | --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `step1-sk10-deep` | `a3164311` | `sk10` | 482 | **480** | -2 | 5337 | 16 | 1807.028 | 152 | 16,117,709 | 512 |
| `step2-kk9-deep` | `0ec03cb9` | `kk9` | 383 | **368** | -15 | 3682 | 16 | 1200.241 | 111 | 18,224,671 | 2996 |
| `step3-kk10-s24` | `d91ed69a` | `kk10` | 626 | **624** | -2 | 7145 | 24 | 611.316 | 36 | 11,451,314 | 0 |

All three runs exited with code `0`, `stopped_by_file=false`, `regs=255`, `blocks_per_sm=2`, `warps_per_block=4`, `smem_per_block=0`, `waves=1.000`.

## Exact Progression Timestamps

### `step1-sk10-deep` (`sk10`, `r482` + `r661` → `r480`, `seed=2026122201`, `0x78c42bd9`)
- `[   14.425s]` walk 766: rank `481` (verified)
- `[  283.730s]` walk 181: rank `480` (verified)
- Note: two verified `r480` witnesses were emitted; `sk10_r480_1d9165429c4bed34_best.scheme.txt` (`nnz=5337`) was sparser than `sk10_r480_d67d4bb639c57a31.scheme.txt` (`nnz=5378`) and was promoted.

### `step2-kk9-deep` (`kk9`, `r383` + `r398` → `r368`, `seed=2026122202`, `0x78c42bda`)
- `[   11.099s]` walk 564: rank `381` (verified)
- `[   66.004s]` walk 31: rank `380` (verified)
- `[  120.419s]` walk 904: rank `379` (verified)
- `[  174.814s]` walk 928: rank `378` (verified)
- `[  218.321s]` walk 562: rank `377` (verified)
- `[  229.143s]` walk 514: rank `376` (verified)
- `[  337.500s]` walk 994: rank `375` (verified)
- `[  391.627s]` walk 999: rank `374` (verified)
- `[  456.547s]` walk 954: rank `373` (verified)
- `[  488.996s]` walk 1016: rank `372` (verified)
- `[  499.783s]` walk 912: rank `371` (verified)
- `[  553.842s]` walk 908: rank `370` (verified)
- `[  715.664s]` walk 900: rank `369` (verified)
- `[  834.229s]` walk 1007: rank `368` (verified)
- Note: two verified `r368` witnesses were emitted; `kk9_r368_08abe9d15af61fce.scheme.txt` (`nnz=3682`) was sparser than `kk9_r368_927c1fe55845bd46_best.scheme.txt` (`nnz=3688`) and was promoted.

### `step3-kk10-s24` (`kk10`, `r626` → `r624`, `slack=24`, `seed=2026122203`, `0x78c42bdb`)
- `[   16.979s]` walk 90: rank `625` (verified)
- `[  339.738s]` walk 172: rank `624` (verified)
- Note: `kk10_r624_8d539880fec6b12e_best.scheme.txt` (`nnz=7145`) was promoted.

## Verification and Promoted Witnesses

Each promoted witness passed both strict ternary regex verification (`# field=ZT`, every row matching `^\d+: [0+-]+ [0+-]+ [0+-]+$`, `bad=0`) and `fmm verify-struct` (`mismatches=0`, `denominators=[1]`, `maxden=1`, `lcmden=1`):

- `sk10`: `runs/20261129T1003Z-structured-formats-n6/results/sk10_r480_zt.scheme.txt` (`rank=480`, `nnz=5337`, `naive=900`, sha256 prefix `1844a6cf1581812a`)
- `kk9`: `runs/20261129T1003Z-structured-formats-n6/results/kk9_r368_zt.scheme.txt` (`rank=368`, `nnz=3682`, `naive=576`, sha256 prefix `9e2d093bf006f262`)
- `kk10`: `runs/20261129T1003Z-structured-formats-n6/results/kk10_r624_zt.scheme.txt` (`rank=624`, `nnz=7145`, `naive=810`, sha256 prefix `f971f78039b7c624`)

## Observations & Limitations

- **`kk9` (`383 → 368`, `-15`)**: sustained steady drops throughout the 1200s window (`last drop at 834.229s`), with strong pool activity (`pool_copies=2996`) and `18.22M flips/s`. Further time on `kk9` is still clearly productive.
- **`sk10` (`482 → 480`, `-2`)**: improved early (`283.730s`) and then plateaued for the remaining ~1523s (`pool_copies=512`).
- **`kk10` (`626 → 624`, `-2`)**: raising `slack` from `16` to `24` unlocked 2 drops (`16.979s`, `339.738s`) at `11.45M flips/s` (`pool_copies=0`).
- **Format note**: staged `sk10_r661_c21701f85c516980_zt.scheme.txt` was losslessly converted from `# field=Q` CSV-pipe notation (`{-1,0,1}`) to compact `# field=ZT` (`0+-`) inside `work/` and re-verified before launch; the tracked source file was untouched.
