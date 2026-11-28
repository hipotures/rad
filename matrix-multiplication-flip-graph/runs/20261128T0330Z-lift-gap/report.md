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

### Rational lifts of the smoke-test schemes (Hensel, `fmm lift --hensel`)

The 244 smoke-test schemes that passed the general mod-4 test were lifted 2-adically to mod 2^64
with all free variables zero at every step, then every coefficient was rationally reconstructed
(|p|, q < 2^31, q odd) and the scheme was checked exactly. Raw:
[`results/smoke-445/hensel-mod4-attempts1.jsonl`](results/smoke-445/hensel-mod4-attempts1.jsonl).

| rank | tested in smoke run | ternary lift | rational lift (any) | of which integer, non-ternary | stuck / no reconstruction |
|---|---|---|---|---|---|
| 62 | 35 | 2 | 10 | 2 | 24 |
| 63 | 409 | 3 | 36 | 3 | 175 |

All 46 rational schemes pass an independent exact check over Q (`code/verify_rational.py`, Python
`fractions`). Their denominators are small odd numbers (3, 5, 7, 9, ...), numerators up to about 100.

* Measured: among F2 schemes of rank 62-63 visited by the walk, rational lifts are about 5-10 times
  more frequent than ternary lifts (29% vs 6% at rank 62, 9% vs 0.7% at rank 63).
* Measured: the zero-free-variable Hensel lift is incomplete. All 5 ternary-liftable schemes got
  stuck at step 2-3 (or failed reconstruction), and so did the F2 image of one known ZT `<4,5,6>`:90
  scheme. A failure is therefore not a proof that no lift exists; only the mod-4 tests are proofs.
* Measured: re-randomizing the free variables of the first step (8 attempts) found no additional
  lift on these 244 schemes ([`hensel-mod4-attempts8.jsonl`](results/smoke-445/hensel-mod4-attempts8.jsonl)).
* Consequence for the gap formats: the best known char-0 rank of `<4,4,5>` is 61 (Lille catalog,
  Perminov Q table), so any rational lift with odd denominators of an F2 rank-60 scheme would be a new
  char-0 record, not only a ternary one.

### H1, H2: `<4,4,5>` over F2, harvest at rank <= 61 (policy `--plus-denom 4 --plateau 1000 --slack 4`, pool D2 N5)

* **H1** (seed 1), start = F2 image of Perminov's ZT `<4,4,5>`:61 (`alpha_evolve/4x4x5_m61_mod0`):
  the first harvest (1.5 s) caught 20 distinct rank-61 schemes one or two flips away from the start,
  all of them liftable (ternary). After that no walk returned to rank <= 61 for 11 minutes, and no
  rank 60 appeared; the run was stopped early (SIGINT; no JSON summary). Logs: `work/logs/harvest-445-h1.log`.
* **H2** (seed 2), from the naive scheme, 1200 s: best F2 rank 63 (reached at 84 s, then stuck);
  nothing harvested at <= 61. Summary: [`results/h2-445-summary.json`](results/h2-445-summary.json).

Interpretation: with frequent plus transitions the F2 walks on `<4,4,5>` live 2-4 ranks above their
best and almost never come back down; this policy is unsuitable for this format (the smoke run without
pool, seed 1, reached 62). A policy sweep and plateau walks at the record rank follow.

### H3: `<4,4,4>` over F2, harvest at rank <= 48 (best known: F2 47, Z 49, Q 48 with 1/2)

`fmm gpu --start 4x4x4 --seconds 1200 --seed 3 --probes 4 --plus-denom 4 --plateau 1000 --slack 4
--flags 1 --harvest 48 --harvest-every 2 --lift-threads 8 --hensel-rank 48`. Summary:
[`results/h3-444-summary.json`](results/h3-444-summary.json); per-rank table
[`results/h3-444-by-rank.md`](results/h3-444-by-rank.md); the full 36 MB `lift.jsonl` is kept in
ignored `work/raw/harvest-444-h3/` and published as gzip evidence (see `evidence/`).

| rank | distinct F2 schemes tested | general mod 4 pass | ternary lift |
|---|---|---|---|
| 47 | 954 | 0 | 0 |
| 48 | 158,766 | 0 | 0 |

Rank 47 was reached after 6.6 s; all 159,795 harvested schemes were tested (none skipped).

* Measured: not one of 159,720 distinct F2 `<4,4,4>` schemes of rank 47 or 48 visited by the walk
  satisfies the first-order 2-adic lifting condition. None of them lifts to Z, nor to Q with odd
  denominators (this is a proof per scheme, not a heuristic failure).
* Contrast: on `<4,4,5>` at ranks 62-63 between 51% and 97% of the visited F2 schemes pass that test.
* Interpretation (hypothesis): the F2 flip graph of `<4,4,4>` below rank 49 consists of schemes
  that are intrinsically characteristic-2, consistent with 49 being the best integer rank and 48
  being known over Q only with the coefficient 1/2. Limitation: one seed and one walk policy; the
  walk samples the component reachable from the naive scheme, which may not cover all rank-48 F2 schemes.
