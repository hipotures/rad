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

### P1: rank-60 F2 plateau of `<4,4,5>` around the Kauers-Moosbauer scheme, pure flips

Start: the F2-only `<4,4,5>`:60 scheme (Kauers-Moosbauer 2023, `445-60-mod2.exp`, via matmulcatalog;
it fails the mod-4 test itself). `fmm gpu --start <it> --seconds 1200 --seed 11 --probes 4 --plus-denom 0
--plateau 0 --slack 1 --flags 1 --harvest 60 --harvest-every 2 --lift-threads 8 --hensel-rank 60`.
Summary: [`results/plateau60-flips-summary.json`](results/plateau60-flips-summary.json).

* 4096 walks made only flips (1.42e9 flips/s) and stayed on the rank-60 plateau; no rank 59 appeared.
* 174,800 distinct rank-60 F2 schemes were lift-tested (the lift workers, 8 CPU threads at about
  145 schemes/s, were the bottleneck: 4.0e6 offers were deferred because the queue was full).
* **None** passes the first-order 2-adic test, so none lifts to Z or to Q with odd denominators.

**P2** (same start, seed 12, `--plus-denom 0 --plateau 50000 --slack 2`: walks may go up to rank 62
through 3.6e7 plus transitions and come back): 162,715 further distinct rank-60 schemes, again **none**
passes the general mod-4 test; no rank 59. Summary: [`results/plateau60-p50k-summary.json`](results/plateau60-p50k-summary.json).

Interpretation (hypothesis): the flip component of the known F2 rank-60 scheme is a characteristic-2
island. Since liftability is not invariant under flips in general (H1: liftable rank-61 schemes have
liftable flip neighbours; the smoke run mixes liftable and non-liftable schemes along one walk), the
complete absence over 1.7e5 schemes suggests an invariant of this component rather than low density.

### D1: how liftability changes along random F2 flips (`fmm liftdecay`, CPU)

`fmm liftdecay START 64 2 4`: 64 independent CPU walks per start, flips only (no plus, reductions
allowed but none occurred), the general and ternary mod-4 tests plus the exact ternary lift after
1, 2, 4, ..., 4096 flips. Raw: [`results/liftdecay/`](results/liftdecay/).

| start (F2) | rank | walks with ternary lift after 1 / 16 / 256 / 4096 flips | general mod 4 after 1 / 4096 |
|---|---|---|---|
| image of AlphaEvolve ZT `<4,4,5>`:61 | 61 | 64 / 64 / 64 / 64 | 64 / 64 |
| harvested liftable scheme `80ccbbce` | 63 | 61 / 43 / 19 / 8 | 64 / 64 |
| harvested general-only scheme `1b6f5723` | 63 | 0 / 0 / 0 / 0 | 64 / 64 |
| harvested general-only scheme `f0b5d5b5` | 63 | 0 / 0 / 0 / 0 | 59 / 3 |
| Kauers-Moosbauer F2 `<4,4,5>`:60 | 60 | 0 / 0 / 0 / 0 | 0 / 0 |
| our F2 `<4,4,4>`:47 | 47 | 0 / 0 / 0 / 0 | 0 / 0 |

(An earlier 128-walk run from the AlphaEvolve image gave 128/128 at every checkpoint.)

* Measured: liftability is **not** a flip invariant in general (the liftable rank-63 scheme loses its
  ternary lift on 56 of 64 walks within 4096 flips; general mod-4 liftability can also be lost).
* Measured: it can be very stable: every scheme within 4096 random flips of the AlphaEvolve rank-61
  image still has an exact ternary lift.
* Measured: from the non-liftable starts (including the F2 records) no walk ever gained a lift.
* Consequence: the GPU plateau walk P1 (0 of 174,800 at rank 60) and H3 (0 of 159,720 at rank 47-48)
  are consistent with "loss is possible, gain is rare or impossible". A liftable rank-60 scheme has to
  be reached from liftable territory through a reduction that keeps liftability, not by flips on a
  non-liftable plateau.

Further starts (32 walks each, seed 3):

| start (F2) | rank | ternary lift after 1 / 16 / 256 / 4096 flips | general mod 4 after 4096 |
|---|---|---|---|
| image of Perminov serendipitous ZT `<4,4,5>`:61 (`ee48672c`) | 61 | 32 / 32 / 32 / 32 | 32 |
| image of AlphaTensor ZT `<4,5,5>`:76 | 76 | 32 / 32 / 32 / 32 | 32 |
| image of Perminov ZT `<4,5,5>`:76 (`cd15ac58`) | 76 | 32 / 32 / 32 / 32 | 32 |
| image of Perminov ZT `<4,5,6>`:90 | 90 | 32 / 27 / 17 / 19 | 32 |
| image of Perminov ZT `<4,5,6>`:90 (`543e7653`) | 90 | 32 / 31 / 16 / 15 | 32 |
| Arai F2 `<4,5,5>`:73 | 73 | 0 / 0 / 0 / 0 | 0 |
| Kauers F2 `<4,5,6>`:89 (`k08dcabe`) | 89 | 0 / 0 / 0 / 0 | 0 |

The integer record schemes of `<4,4,5>` and `<4,5,5>` sit in F2 flip components where every sampled
scheme keeps an exact ternary lift; for `<4,5,6>`:90 about half of the schemes lose the ternary lift
but all keep the general mod-4 property. All F2-only records sit in components where no sampled
scheme passes even the general test.

### F2 policy sweep on `<4,4,5>` (from the naive scheme, target 60, 300 s, seed 5)

`--probes 4 --flags 1 --slack 4 --harvest 61 --hensel-rank 61` plus the policy below. Raw:
[`results/f2sweep-445/`](results/f2sweep-445/).

| policy | best rank | time to 60 | plus transitions |
|---|---|---|---|
| `--plus-denom 4 --plateau 1000` | **60** | 232 s | 5.0e8 |
| `--plus-denom 0 --plateau 3000` | **60** | 213 s | 8.8e7 |
| `--plus-denom 0 --plateau 10000` | 62 | - | 3.9e7 |
| `--plus-denom 0 --plateau 50000` | 62 | - | 7.8e6 |

Unlike ZT, F2 on `<4,4,5>` needs frequent plus transitions; the F2 record rank 60 is reached from the
naive scheme in about 4 minutes on one GPU. (H2's stall at 63 used the elite pool and another seed.)
The rank-60 and rank-61 schemes found here (1 + 1 and 1 + 2 tested) fail the general mod-4 test too.

### R1-R2: F2 walks from the integer records, looking for a liftable reduction

Start: F2 images of the ZT records `<4,5,5>`:76 (AlphaTensor) and `<4,5,6>`:90 (Perminov), which sit
in stably liftable flip components (D1). Harvest below the record rank with ternary and Hensel tests.
Summaries: [`results/reduce/`](results/reduce/).

| run | policy | seconds | best F2 rank | flips/s | plus transitions | resets |
|---|---|---|---|---|---|---|
| `<4,5,5>` from 76, seed 21 | `--plus-denom 0 --plateau 20000 --slack 2` | 558 (stopped) | 76 | - | - | - |
| `<4,5,5>` from 76, seed 24 | `--plus-denom 4 --plateau 1000 --slack 4` | 1200 | 76 | 1.18e9 | 3.4e10 | 2.1e7 |
| `<4,5,6>` from 90, seed 22 | `--plus-denom 4 --plateau 1000 --slack 4` | 1200 | 90 | 1.24e9 | 1.7e10 | 1.6e7 |

| `<4,4,5>` from 61 (AlphaEvolve image), seed 23 | `--plus-denom 4 --plateau 1000 --slack 4` | 1200 | 61 | - | 9.1e10 | 3.8e5 |

Step counters (flips / probe misses / plus / reductions):

| run | flips | misses | plus | reductions |
|---|---|---|---|---|
| `<4,4,5>` from 61 | 1.06e12 | 3.63e11 | 9.07e10 | 9.07e10 |
| `<4,5,5>` from 76 | 1.39e12 | 1.42e11 | 3.44e10 | 3.44e10 |
| `<4,5,6>` from 90 | 1.46e12 | 7.28e10 | 1.75e10 | 1.74e10 |
| `<4,4,5>` from naive (sweep d4-p1k, 300 s) | 3.11e11 | 1.23e9 | 4.99e8 | 4.90e8 |

* Measured: within rank + 4 of the integer records, 20 minutes of F2 search (about 1.4e12 flips per run)
  found no F2 scheme of lower rank at all, liftable or not.
* Measured: from the records about 5-25% of the steps find no flip (0.4% from the naive scheme), so the
  miss-triggered plus transition (`--plus-denom 4`) fires about 70 times more often per flip than from
  the naive scheme, balanced one-to-one by reductions. Hypothesis (not instrumented): most of these
  plus transitions are undone by the next reduction, so the walks oscillate in place around rigid
  record schemes that admit few flips.
  The plateau-triggered policy (first `<4,5,5>` row) did not find a reduction either. The F2 records (73, 89) lie elsewhere in
  the flip graph; the integer records are deep local minima of the F2 flip graph as well.

### D2: lift classes across plus transitions and reductions; descent profiles

Classes: 0 = fails the general mod-4 test (no lift to Z or Z_(2)), 1 = general mod 4 only,
2 = ternary mod 4 but no exact ternary lift, 3 = exact ternary lift.

**Plus/reduction events** (`fmm liftevents START 24 5 3 40`: 24 CPU walks with probes 16, plateau 1000,
slack 2; for up to 40 plus transitions and 40 reductions per walk, the scheme before and after the
step is classified). Raw: [`results/liftevents/`](results/liftevents/).

| start | event | 3→3 | 3→1 | 1→1 | 1→3 | 0→0 | other |
|---|---|---|---|---|---|---|---|
| AlphaEvolve `<4,4,5>`:61 image | plus | 912 | 48 | - | - | - | 0 |
| | reduction | 913 | 0 | - | 47 | - | 0 |
| harvested liftable `<4,4,5>`:62 | plus | 379 | 149 | 421 | 10 | - | 1 |
| | reduction | 396 | 1 | 422 | 141 | - | 0 |
| naive `<4,4,5>` (walks stay at 78-82) | plus | 200 | 5 | 750 | 3 | - | 2 |
| | reduction | 211 | 1 | 743 | 4 | - | 1 |
| Kauers-Moosbauer F2 `<4,4,5>`:60 | plus / reduction | - | - | - | - | 960 / 960 | 0 |
| our F2 `<4,4,5>`:60 (naive60 s31) | plus / reduction | - | - | - | - | 960 / 960 | 0 |
| our F2 `<4,4,4>`:47 | plus / reduction | - | - | - | - | 960 / 960 | 0 |

* Measured: unlike flips (D1), plus transitions and reductions change the class in both directions
  between 1 and 3 (an F2 plus transition does not correspond to the integer one, whose difference
  terms can have entries ±2).
* Measured: class 0 is absorbing in these samples: from the three class-0 starts, 2,880 plus
  transitions and 2,880 reductions never left class 0; and no class-0 scheme appeared from the
  class 1/3 starts at ranks 61-82.

**Descent profiles**: the chain of successive best schemes written by each GPU run from the naive
`<4,4,5>` scheme, classified with `fmm lift` (rank:class, from about 75 down):

| run | profile |
|---|---|
| smoke (seed 1) | 73:1 72:1 71:1 70:1 67:1 65:1 64:1 63:0 62:1 |
| H2 (seed 2) | 74:1 73:1 72:1 68:1 65:1 64:1 63:1 |
| sweep d4-p1k (seed 5) | 75:1 ... 64:1 62:1 **61:0 60:0** |
| sweep d0-p10k | 75:1 ... 63:1 62:1 |
| sweep d0-p50k | 74:1 ... 63:1 **62:0** |
| sweep d0-p3k | 75:1 ... 63:1 62:1 **61:0 60:0** |
| naive60 s31 | 74:1 ... 66:1 65:3 64:1 **63:0 62:0 60:0** |
| naive60 s32 | 75:1 ... 63:1 **62:0 60:0** |

* Measured: down to rank 62-64 the best schemes are almost always class 1 (2-adically liftable to
  first order, not ternary); every best scheme of rank 60 or 61 that the F2 search reached is class 0.
  Together with the harvest rates (rank 62: 3% class 0, rank 63: 49%; rank 60/61 from naive60 s31:
  3,524 of 3,524 class 0) the F2 descent below 62 passes into a characteristic-2 region that
  plus/reduction moves do not leave.
* Interpretation: for these formats, reducing the F2 rank and keeping liftability are in conflict;
  integer records are found by searches that stay in the integers (ZT/Z walks), consistent with the
  literature. Mod-4 classes give a cheap, exact diagnostic of where an F2 search leaves the integers.

### N1: rank-60 harvests from the naive `<4,4,5>` scheme (two seeds, 1800 s each)

GPU F2 search from the naive scheme with harvest at rank <= 61 (every walk's current scheme read every
2 launches, deduplicated, tested with general mod 4; ternary and Hensel only after a mod-4 pass).
Raw summaries: [`results/naive60/`](results/naive60/).

| run | policy | first rank 60 | distinct rank 60 | distinct rank 61 | general mod 4 pass | lifts |
|---|---|---|---|---|---|---|
| s31 | `--plus-denom 4 --plateau 1000 --slack 4` | 663 s | 2,020 | 1,504 | 0 | 0 |
| s32 | `--plus-denom 0 --plateau 3000 --slack 4` | 242 s | 4,819 | 1,088 | 0 | 0 |

* Measured: two more independent descents reach F2 rank 60 (matching Kauers-Moosbauer); none went
  below 60. All 9,431 distinct rank-60/61 schemes fail the general mod-4 test, so none has a lift
  to Z or to Q with odd denominators (Hensel is not even reached).
* With P1/P2 (337,515 schemes on the rank-60 plateau of the Kauers-Moosbauer scheme) this gives
  0 of about 347,000 rank-60/61 F2 schemes of `<4,4,5>` with a 2-adic lift, from three unrelated
  starting points.

### F1: exact F2 flip components of the records (`code/flip_orbit.py`, CPU breadth-first search)

Breadth-first search over flips only (both orientations of every pair sharing a factor); a flip that
creates a zero factor or a reducible pair is counted as an exit, not followed. Cap 300,000 schemes.
Raw: [`results/flip-orbit/orbits.jsonl`](results/flip-orbit/orbits.jsonl).

| start (F2) | rank | component size | closed | reducing flips |
|---|---|---|---|---|
| image of AlphaEvolve ZT `<4,4,5>`:61 | 61 | **9** | yes | 0 |
| image of Perminov ZT `<4,4,5>`:61 (`ee48672c`) | 61 | **9** | yes | 0 |
| images of the three ZT `<4,5,5>`:76 | 76 | > 300,000 | no (cap) | 0 |
| images of the three ZT `<4,5,6>`:90 | 90 | > 300,000 | no (cap) | 0 |
| Arai F2 `<4,5,5>`:73 | 73 | **81** | yes | 0 |
| Kauers F2 `<4,5,6>`:89 (two schemes) | 89 | > 300,000 | no (cap) | 0 |
| Kauers-Moosbauer F2 `<4,4,5>`:60 | 60 | > 300,000 | no (cap) | 0 |
| our naive descent s31, rank 60 (`b812d1ae`) | 60 | **117,306** | yes | 0 |

**H1b** (GPU, pure flips from the AlphaEvolve image, 900 s, 6.9e11 flips, harvest at 61): 9 distinct
schemes, all 9 with an exact ternary lift
([`results/flip-orbit/`](results/flip-orbit/)). The GPU walk saw exactly the BFS component.

* Measured: the F2 images of both integer `<4,4,5>`:61 records lie in **closed 9-scheme flip
  components**. The two components are disjoint (0 common schemes) but of equal size and edge count,
  probably images of each other under a symmetry (not checked). Neither has a flip that reduces to
  rank 60. All 9 schemes lift over Z. This explains D1, where "every scheme within
  4096 random flips keeps the lift": the walk can only visit these 9 schemes.
* Measured: the F2 record `<4,5,5>`:73 also sits in a small closed component (81 schemes). The
  rank-60 scheme found by our own descent sits in a closed component of 117,306 schemes, and none of
  its flips reduces.
* Inferred: an F2 descent can enter the 9-scheme `<4,4,5>`:61 component only through a reduction or
  a plus transition landing on one of 9 specific schemes. A random descent at rank 61 is therefore
  very unlikely to hit it, which is consistent with 0 liftable schemes among the 9,431 found by N1.
  A liftable rank-60 F2 scheme, if one exists, needs neither a flip path nor a small component; it
  may be just as isolated.
* Related: R1 (from this component with plus transitions, 9.1e10 plus transitions in 1200 s) found
  no rank 60; leaving the component by plus transitions and reducing again did not reach rank 60.

### Z1-Z3: direct ZT searches on the gap formats (GPU, 1800 s each)

Policy `--plus-denom 0 --plateau 50000 --slack 4`, 4096 walks, flags 9 (shared memory). Summaries:
[`results/zt-gap/`](results/zt-gap/). Best known over Z: `<4,4,5>` 61, `<4,5,5>` 76, `<4,5,6>` 90; over F2 60, 73 and 89.

| run | kernel | start | best ZT rank | time to best | flips | flips/s |
|---|---|---|---|---|---|---|
| Z1 `<4,4,5>` | v6 smem | naive (80) | 62 | 708 s | 1.75e12 | 0.97e9 |
| Z2 `<4,4,5>` | v9 | known ZT 61 (AlphaEvolve) | 61 (no 60) | - | 6.65e11 | 0.37e9 |
| Z3 `<4,5,5>` | v9 | naive (100) | 77 | 1183 s | 2.45e12 | 1.36e9 |
| Z4 `<4,5,6>` | v9 | naive (120) | 106 | - | 2.34e12 | 1.30e9 |

* Measured: direct ZT descents from the naive scheme end one rank above the integer records within
  30 minutes for `<4,4,5>` and `<4,5,5>` (62 vs 61, 77 vs 76). On `<4,5,6>` the descent is far from
  converged after 30 minutes (106 vs the record 90); this format needs much longer ZT runs.
* Measured: walks started at the `<4,4,5>`:61 record found no 60 in 6.6e11 flips. From the record the
  flip rate is 2.6x lower than from the naive start (most probes give non-ternary results), the ZT
  analogue of the rigidity seen over F2 (R1, F1).

### N2: F2 harvests from the naive `<4,5,5>` and `<4,5,6>` schemes (1800 s each, v9-lean)

Policy `--plus-denom 4 --plateau 1000 --slack 4`, flags 9, harvest at the integer record rank
(`<4,5,5>` <= 76, `<4,5,6>` <= 90). Summaries: [`results/naive-f2/`](results/naive-f2/).

| run | best F2 rank | time to best | flips | flips/s | schemes harvested |
|---|---|---|---|---|---|
| `<4,5,5>` seed 41 | 77 | 181 s | 4.57e12 | 2.62e9 | 0 |
| `<4,5,6>` seed 42 | 99 | - | 4.49e12 | 2.58e9 | 0 |

* Measured: from the naive scheme, F2 descents with the default F2 policy do not reach the integer
  record ranks within 30 minutes (77 > 76, 99 > 90), let alone the F2 records (73, 89). `<4,5,5>`
  stalled at 77 for 27 minutes. So the harvest-and-lift approach used for `<4,4,5>` (where the F2
  descent reaches 60-61 in 4-11 minutes) cannot yet be applied to these two formats; longer runs or
  starts closer to the records would be needed. Combined with F1 (the F2 record `<4,5,5>`:73 sits in
  a closed 81-scheme component), this suggests that the low F2 ranks of `<4,5,5>` are reached through
  narrow entrances that random descents rarely find.

### L1: long ZT runs (2 h, v9-lean) from the naive scheme and from composed starts

Composed starts are direct sums of known ZT schemes with a naive slice, built and checked over Z by
`code/compose.py` (e.g. `<4,4,5>` = `<4,4,4>`:49 (ours) + naive `<4,4,1>`:16 = 65). Policy as Z1-Z4.
Summaries: [`results/zt-gap/`](results/zt-gap/).

| run | start | best ZT rank | time to best | flips |
|---|---|---|---|---|
| `<4,4,5>` seed 51 | naive (80) | 62 | 596 s | 1.04e13 |
| `<4,4,5>` seed 81 | `<4,4,4>`:49 + `<4,4,1>` (65) | 63 | 5931 s | 9.81e12 |
| `<4,5,5>` seed 82 | `<4,4,5>`:61 (AlphaEvolve) + `<4,1,5>` (81) | 80 | 1803 s | 8.96e12 |

* Measured: 2 hours from the naive `<4,4,5>` scheme give the same 62 as 30 minutes (Z1); the walks
  stall one rank above the record.
* Measured: starts composed from record schemes are worse than the naive start: 63 instead of 62 on
  `<4,4,5>`, and 80 instead of 77 on `<4,5,5>` (where the naive start reaches 77 in 20 minutes).
  Inferred: the record part is rigid under ternary flips (as seen from the 61 record itself, Z2), so
  the walk can only rearrange the naive slice, which does not merge into the record block.

### L2: record start with slack 8, composed `<4,5,6>`, and repeated short naive runs

| run | start | budget | best ZT rank |
|---|---|---|---|
| `<4,4,5>` seed 71, slack 8 | record 61 | 1 h | 61 (no 60) |
| `<4,5,6>` seed 83 | `<4,5,5>`:76 + `<4,5,1>` (96) | 2 h | 94 (at 131 s) |
| `<4,4,5>` seeds 100-107 | naive | 15 min each | 62 in 8/8 (reached at 321-775 s) |
| `<4,5,5>` seeds 200-206 | naive | 30 min each | 77 in 6/7, 78 in 1/7 (reached at 1247-1618 s) |

* Measured: from the naive scheme `<4,4,5>` reaches 62 in every run, usually within 5-13 minutes, and
  never 61 (8 short runs plus 30 min and 2 h runs).
* Measured: `<4,5,5>` reaches 77 late in a 30-minute budget (21-27 minutes), so unlike `<4,4,5>` it is
  limited by time; longer independent runs on `<4,5,5>` are the better use of GPU time than more
  `<4,4,5>` seeds. Not run: a 2 h naive `<4,5,5>` run (dropped from the queue).
