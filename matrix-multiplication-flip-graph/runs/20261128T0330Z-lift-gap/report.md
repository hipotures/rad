# Run 20261128T0330Z: F2 → Z lifting gap

Protocol: [`protocol.json`](protocol.json). Question: for `<4,4,5>`, `<4,5,5>`, `<4,5,6>` the best F2
ranks (60, 73, 89) are below the best integer ranks (61, 76, 90). Do F2 schemes at or near the F2
record rank admit an exact lift with coefficients in {-1,0,1}?

## Tool validation (`fmm lift`)

Raw: [`results/lift-controls.jsonl`](results/lift-controls.jsonl); conversion check of the known ZT
schemes: [`results/known-zt-verify.txt`](results/known-zt-verify.txt) (12 files, all verified over Z; the F2 images exclude the `naive_addition_reduced_ZT` copies).

| input | rank | general mod 4 | ternary mod 4 | dim | lifted |
|---|---|---|---|---|---|
| F2 images of Perminov ZT schemes `<4,4,5>` (2) | 61 | pass | pass | 11 | 2/2 |
| F2 images of Perminov ZT schemes `<4,5,5>` (3) | 76 | pass | pass | 21-25 | 3/3 |
| F2 images of Perminov ZT schemes `<4,5,6>` (3) | 90 | pass | pass | 19-20 | 3/3 |
| our F2 `<4,4,4>` schemes (2) | 47 | fail | fail | - | 0/2 |
| Arai `<4,5,5>` F2 record | 73 | fail | fail | - | no |
| Kauers `<4,5,6>` F2 records (2) | 89 | fail | fail | - | 0/2 |

Each test takes 0.02-0.4 s on one CPU core. The positive controls show that the sign system recovers
a valid integer scheme from its F2 support alone; the negative controls fail already at the linear
mod-4 stage, so these F2 records have no lift to Z (nor to Q with odd denominators) at all, not only
no ternary one.

## Harvest experiments

### Smoke test: `<4,4,5>` over F2 from the naive scheme, 240 s

`fmm gpu --start 4x4x5 --seconds 240 --seed 1 --probes 4 --plus-denom 4 --plateau 1000 --slack 4
--flags 1 --harvest 63 --harvest-every 5 --lift-threads 4`. Raw: [`results/smoke-445/`](results/smoke-445/).

The F2 search reached rank 62 (63 at 25 s, 62 at 104 s; 1.36e9 flips/s). 444 distinct schemes of
rank <= 63 were harvested and all were tested:

| rank | tested | general mod 4 | ternary mod 4 | ternary lift |
|---|---|---|---|---|
| 62 | 35 | 34 | 2 | 2 |
| 63 | 409 | 210 | 3 | 3 |

Every scheme that passed the ternary mod-4 system also had an exact lift (5/5); the 5 integer schemes
verify over Z and are in the results directory. So the pipeline produces integer schemes from an F2
search, at a low rate (about 1% of harvested schemes).
