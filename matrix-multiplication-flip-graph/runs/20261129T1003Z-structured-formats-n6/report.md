# Run 20261129T1003Z: Structured matrix products at n = 5, 6 (`Format::Struct`) — `ut6` rank 49 over Z

Protocol: [`protocol.json`](protocol.json). Summaries: [`results/`](results/). Verified scheme: [`results/ut6_r49_zt.scheme.txt`](results/ut6_r49_zt.scheme.txt).
Independent verifier: `fmm verify-struct` ([`../../code/fmm/rs/structcheck.rs`](../../code/fmm/rs/structcheck.rs); Rust port of the former `fmm verify-struct`, identical output on all 14 scheme files it had checked, including two failing cases). Sweep driver: [`../../code/struct_sweep.sh`](../../code/struct_sweep.sh).

## What was added

`Format::Struct(op, n)` in `code/fmm/rs/scheme.rs` (format names `ug5`, `ul6`, `us6`, `ss4`, `gt6`, `ut6`, `st6`, `kt6`, `wt6`, ...; `uu` and `gg` keep their dedicated formats). It generates the tensors of `khoruzhii/flip-cpd` `generator.py` (all entries are +-1 and unique, so the naive scheme has one term per entry). Unit test `structured_formats` checks dims, naive ranks, naive validity over F2/ZT/F3 and that `target_entry` equals the entry list. Full suite: 23/23 pass. Modes with more than 32 entries (`gt6`, `ug6`, `ul6`, `us6`: 36) work for F2 only.

## Calibration at n = 5 (reference = best rank in the published catalog file names)

| format | ring | our best | time | reference | outcome |
|---|---|---:|---:|---:|---|
| `gt5` (SYRK) | F2 | **63** | 60 s | 63 | matched |
| `ut5` | F2 | **32** | 20 s | 32 | matched |
| `kt5` | ZT | **30** | 30 s | 30 | matched |
| `ug5` | F2 | 65 | 60 s | 63 | not matched (F2 rank, short run) |
| `st5` | ZT | 40 | 30 s | 35 | not matched |
| `wt5` | ZT | 42 | 30 s | 40 | not matched |

(An earlier 15 s pass printed only to the terminal: `gt5` 65, `ug5` 65, `ul5` 48 vs reference 47; not archived.) Unmatched cases are short, untuned runs; `st`/`wt` with ZT lose the F2 shortcut, so the gap is expected to need longer or tuned runs.

## First descents at uncharted n = 6 (45 s F2, 30 s ZT, single run each)

| format | dims | naive | ring | best | note |
|---|---|---:|---|---:|---|
| `ut6` | 21,21,21 | 56 | F2 | **49** (see below) | exact over Z |
| `ul6` | 21,21,36 | 91 | F2 | 82 | F2 rank only |
| `us6` | 21,21,36 | 126 | F2 | 89 | F2 rank only |
| `ug6` | 21,36,36 | 126 | F2 | 119 | slow descent (36-entry modes) |
| `gt6` | 36,36,21 | 126 | F2 | 122 | slow descent |
| `kt6` | 15,15,21 | 90 | F2 / ZT | 52 / 57 | ZT is valid over Z |
| `st6` | 21,21,21 | 126 | F2 / ZT | 64 / 67 | ZT valid over Z; F2 loses signs |
| `wt6` | 21,21,21 | 126 | F2 / ZT | 64 / 69 | ZT valid over Z |

F2 numbers for `s`, `k`, `w` structures are not ranks over Z (signs vanish mod 2); only the ZT rows are. `ul6`, `us6`, `ug6`, `gt6` were not lifted.

## Main result: `ut6` (X X^T, X upper triangular, n = 6) has rank <= 49 over Z

* F2 + ternary lifting (`--harvest 49 --hensel-rank 49`, P2000 PD4 S6, `--seconds 120`, 249 s wall including the lift queue, 1.6e11 flips): best rank 49, 6,813 unique harvested schemes, **4,026 exact Z_T = {-1,0,1} schemes of rank 49** and 4,847 exact rational (`_q`) lifts.
* **Rank 49 is rare and seed-dependent.** Both local hits (45 s sweep and the 120 s harvest run) used the same configuration and `--seed 1` (2880 walks, P2000 PD4 S6), so they are effectively one sample. With the same configuration and seeds 2-6 (45 s each, [`results/summary-seed-ut6.jsonl`](results/summary-seed-ut6.jsonl), script [`../../code/seed_sweep.sh`](../../code/seed_sweep.sh)) the best rank was 50 every time; a 60 s harvest at P1000 PD4 S4 also stayed at 50 (1,769 exact Z_T rank-50 lifts). Hit rate for 49: 1 of 6 seeds at 45 s (small sample).
* **RTX 4090, 600 s each** ([`results/summary-4090-ut6-uu6-deep.jsonl`](results/summary-4090-ut6-uu6-deep.jsonl), exact command [`results/run-4090-ut6-uu6-deep.sh`](results/run-4090-ut6-uu6-deep.sh)): `ut6` (`--harvest 48`) and `uu6` (`--harvest 49`), seed 4090, 6144 walks, P2000 PD4 S6, ~1.7e12 flips each: best rank **50** in both; the harvest never saw a scheme of rank <= 48 / <= 49. So no evidence yet for 48 (`ut6`) or 49 (`uu6`); rank 49 for `ut6` has been reached from one seed only.
* Sparsest Z_T rank-49 scheme (`nnz = 473`): independently verified by `fmm verify-struct` (built from the matrix definition, no fmm code): 0 mismatches over all tensor entries; `fmm verify` also OK. The verifier flags a deliberately corrupted copy.
* Comparison: our `uu6` is 50 (run 20261129T0925Z). `ut` and `uu` coincide at n = 5 (32 in the catalog); at n = 6 we now see 49 for `ut6` against 50 for `uu6`. No published n = 6 value is known to us; we did not search the literature for it.

## F3 + 3-adic lift for the signed structures: `st5` rank 35 (calibration) and `st6` rank 63 over Q

Policy tuning on n = 5 did not close the catalog gaps: four policies (P/PD/S = 500/4/4, 1000/4/6, 5000/0/6, 2000/2/8, 40 s each) gave `st5` ZT 40 and `ug5` F2 64-65 (data: [`results/summary-tuning-f3.jsonl`](results/summary-tuning-f3.jsonl), tags `tune-n5/*`). Changing the ring did: 30 s F2 `st5` 39, **F3 `st5` 35** (`ug5`: F2 65, F3 73).

* **`st5` (calibration, matches the catalog's 35):** F3 harvest (`--harvest 35`, 60 s, P1000 PD4 S4) gave 1,065 exact rational rank-35 schemes. Sparsest-denominator one: [`results/st5_r35_q.scheme.txt`](results/st5_r35_q.scheme.txt), independently verified over Q by `fmm verify-struct` (0 mismatches, nnz = 373, denominators up to 64 from free factor scaling). Reproduces a known rank; not a new result.
* **`st6` (uncharted):** F3 from the naive start stalls (`st6` 69, `wt6` 92, `kt6` 62 in 45 s), as for octonions. Starting F3 from the best ZT scheme (header `field=` rewritten ZT -> F3; `st6` 67, `wt6` 69, `kt6` 57) gave F3 ranks `st6` 63, `wt6` 68, `kt6` 57 in 40 s. F3 harvest on `st6` from the ZT rank-67 start (`--harvest 64`, 90 s kernel time, 305 s wall including lift queue): 9,564 unique schemes tested, **482 exact rational rank-63 schemes over Q** and 1 of rank 64 (the 107k skipped / 4k dropped at stop are queue overflow, not failures). Sparsest-denominator rank-63 scheme: [`results/st6_r63_q.scheme.txt`](results/st6_r63_q.scheme.txt), independently verified over Q (0 mismatches over all tensor entries, nnz = 733, denominators up to at least 14 incl. 5 and 7; the maximum is 320 for this file). So `st6` <= 63 over Q against naive 126 and our ZT 67.
* Not lifted / not claimed: `wt6` 68 and `kt6` 57 are F3 ranks only (no lift attempted); the Z-valid ZT results for those are 69 and 57.
* Caveat: the catalog stops at n = 5 and we did not search the literature for n = 6 values, so `st6` = 63 is only "not in the catalog", not "new".

### F3 pushes with lift, `wt6` / `kt6` / `st6` (script [`../../code/f3_push.sh`](../../code/f3_push.sh), data [`results/summary-f3-push.jsonl`](results/summary-f3-push.jsonl))

Starts: best ZT schemes (`field=` rewritten to F3), 2880 walks, P1000 PD4 S4, 60 s kernel time each, `--harvest-every 5`.

| format | harvest rank | best F3 rank | lifts tested (rank: lifted / not) | verified result |
|---|---:|---:|---|---|
| `wt6` | 68 | 68 | 68: 39 / 140 | **rank 68 over Q** ([`results/wt6_r68_q.scheme.txt`](results/wt6_r68_q.scheme.txt), nnz = 772, denominators up to 512; previous ZT 69) |
| `kt6` | 57 | 57 | 57: 2,295 / 6,091 | rank 57 over Z with integer coefficients ([`results/kt6_r57_q.scheme.txt`](results/kt6_r57_q.scheme.txt), nnz = 544); equals our ZT 57, no gain |
| `st6` (4 seeds 11-14) | 62 | 63 each | none (no scheme of rank <= 62 seen) | no improvement over 63 |

Both schemes were re-checked with `fmm verify-struct` (extended to `kt`/`wt`, built from the structure definition; 0 mismatches). The F3 search found no `st6` rank below 63 in 4 x 60 s.

## RTX 4090: 40 short seeds on `ut6` (rank 49 is reproducible, 48 not found)

Script [`../../code/seed_harvest.sh`](../../code/seed_harvest.sh); data [`results/summary-4090-ut6-seeds.jsonl`](results/summary-4090-ut6-seeds.jsonl). Command: `seed_harvest.sh work/raw/ut6-seeds ut6 60 "2000 4 6" 6144 49 $(seq 101 140)` (F2, 6144 walks, `--harvest 49 --harvest-every 5 --hensel-rank 49`, 60 s kernel time per seed, 2,320 s kernel / 2,839 s wall in total including lift queues; commit `cc8ade2aa`).

* **8 of 40 seeds (20%) reached rank 49** (seeds 104, 106, 107, 111, 125, 135, 136, 138); the other 32 stayed at 50. **No rank <= 48 scheme was seen.**
* Harvest produced **18,035 exact Z_T rank-49 schemes** and 23,862 exact rational rank-49 lifts across the seeds (not individually verified; the one verified scheme is the local `ut6_r49_zt.scheme.txt`). Only that one is committed.
* This replaces the earlier "1 of 6 seeds" estimate: with a 6144-walk 60 s budget, rank 49 for `ut6` is reproducible at roughly 20% per seed, and 48 was not reached in 40 seeds (2,400 s of 4090 time). Not evidence that 48 is impossible.
* With `--harvest-every 5` the GPU stayed near 100% utilisation (the post-run lift queue is what makes wall exceed kernel time).

## RTX 4090: 20 short seeds on `uu6` (no rank 49)

Same script/policy as the `ut6` series (`seed_harvest.sh work/raw/uu6-seeds uu6 60 "2000 4 6" 6144 49 $(seq 201 220)`); data [`results/summary-4090-uu6-seeds.jsonl`](results/summary-4090-uu6-seeds.jsonl). **All 20 seeds ended at rank 50; no rank <= 49 scheme was seen** (no harvest, no lifts). Together with the 600 s `uu6` run above (also 50), `uu6` looks harder to push than `ut6` (rank 49 in 8 of 40 seeds under the same policy). The two tensors differ (`uu`: U*V with both upper triangular; `ut`: U*U^T), so equal ranks at n = 5 do not imply equal ranks at n = 6. Absence of 49 is not proof that it does not exist.

## Probe: lifting F2 schemes with 36-entry modes (`gt6`), inconclusive

A 20 s F2 `gt6` run with `--harvest 123 --hensel-rank 123` (killed by a 150 s timeout while the lift queue was still draining; output not archived) tested 34 rank-123 schemes: all passed `general_mod4`, none lifted (33 stuck at Hensel step 2, 1 at step 3). The lifter does not crash on 36-entry modes, but signed (`ZT`/`F3`) schemes are limited to 32 entries per mode (`pos | neg << 32`), so a ternary/F3 lift of `gt6`/`ug6`/`ul6`/`us6` is not representable in the current code. Whether the Hensel failure is genuine non-liftability or a limitation is not established.

## F3 + lift from ZT starts on `ut6` / `uu6` (negative, local)

[`../../code/seed_harvest.sh`](../../code/seed_harvest.sh) with `RING=F3 START=<ZT scheme, field= rewritten to F3>`; 2880 walks, P1000 PD4 S4, seeds 1 and 2, 60 s each ([`results/summary-f3-ut6-uu6.jsonl`](results/summary-f3-ut6-uu6.jsonl)). Starts: `ut6` rank-49 and `uu6` rank-50 ZT schemes; harvest ranks 48 and 49.

| format | start | seeds | best F3 rank | harvested |
|---|---:|---:|---:|---|
| `ut6` | 49 | 1, 2 | 49 | none (<= 48 never seen) |
| `uu6` | 50 | 1, 2 | 50 | none (<= 49 never seen) |

Unlike `st6` (67 -> 63) the F3 walk did not descend at all from these starts within 4 x 60 s. Small sample (2 seeds per format, one policy); it does not show that F3 cannot do better. Not sent to the 4090 because there was no sign of progress locally.

## Operational note: GPU idle gap with `--harvest` (RTX 4070 Ti, `ut6` F2, 30 s each)

Prompted by a 4090 run showing ~87% GPU utilisation instead of ~100%. Script: [`../../code/gap_ab.sh`](../../code/gap_ab.sh); data: [`results/summary-gap-ab.jsonl`](results/summary-gap-ab.jsonl). Gap = (`seconds` - `kernel_seconds`) per launch (`--launch-steps 50000`).

| walks | pool (`--pool-delta`) | harvest | `--harvest-every` | kernel/wall | gap ms/launch |
|---:|---|---|---:|---:|---:|
| 2880 | 2 | 48 | 1 (default) | 0.951 | 4.8 |
| 5760 | 2 | 48 | 1 | 0.948 | 10.1 |
| 5760 | off | 48 | 1 | 0.924 | 14.8 |
| 5760 | 2 | off | - | **0.998** | 0.4 |
| 5760 | 2 | 48 | 5 | 0.983 | 3.1 |
| 5760 | 2 | 48 | 20 | 0.994 | 1.0 |

* **Measured:** the gap comes from `--harvest` (host-side scan of all walks after every launch, even when no walk reaches the harvest rank; best rank was 50 > 48 in all runs) and grows roughly with the number of walks. The pool is not the cause. `--harvest-every 5` removes most of it.
* **4090 measurement:** in the 600 s runs above `kernel_seconds / seconds` was 0.868 (`ut6`) and 0.865 (`uu6`), i.e. 14.6-14.9 ms gap per launch at 6144 walks, consistent in magnitude with 10.1 ms at 5760 walks here (the 4090 kernel launch is shorter, ~110 ms vs ~190 ms, so the same gap is a larger fraction).
* **Not measured:** whether rarer harvest snapshots lower the lift yield (fewer snapshots of walks resting at the harvest rank).
* Recommendation (to verify on the 4090): use `--harvest-every 5` for long runs; keep default 1 only for short exploratory harvests.

## Longer F3 `st6` seeds on the RTX 4090: rank 57 over Q (2026-11-29)

* Setup: `code/seed_harvest.sh` with `RING=F3`, `START` = the ZT rank-67 `st6` scheme with header `field=F3` (same start as above), 300 s per seed, P1000 PD4 S4, 2880 walks, `--harvest 62 --harvest-every 5`, seeds 21-28, binary `work/builds/cargo-v10` (commit `0ce868cd0`, `FMM_NVCC_DEFS="-DFMM_COMPACT -DFMM_ZT_FAST -DFMM_F2_EXACT -DFMM_LEAN_RNG"`, sm_89). Raw output on the server: `work/raw/st6-f3-long/run/`.
* **Seed 21: F3 rank 57** (from 67; previous best 63 after 4 x 60 s). Lifter: 48,999 schemes tested, of rank 57: 47,856 tested, **903 exact rational lifts**; also 100 lifts of rank 60 and 15 of rank 61.
* **All 903 rank-57 schemes verified exactly** by `fmm verify-struct st 6` (tensor built from the matrix definition, independent of the search code): 0 mismatches each. Smallest maximum denominator among them is 128 (free factor scaling); one such scheme: [`results/st6_r57_q.scheme.txt`](results/st6_r57_q.scheme.txt) (nnz = 736), re-verified on the local machine too.
* So **`st6` <= 57 over Q** (naive 126; previous 63; flip-cpd PR #1 claims 63).
* Seed 22: F3 rank 57 again.
* **Seed 23: F3 rank 56.** Lifter: 79,362 schemes tested; of rank 56: 72,255 tested, **345 exact rational lifts**, all 345 verified by `fmm verify-struct st 6` (0 mismatches). Smallest maximum denominator 128: [`results/st6_r56_q.scheme.txt`](results/st6_r56_q.scheme.txt) (nnz = 733, denominators powers of 2), re-verified locally.
* So **`st6` <= 56 = C(8,3) over Q**. This matches the pattern of the published bilinear Q ranks `st2..st5` = 4, 10, 20, 35 = `C(n+2,3)`. No lower bound beyond flattening (21) is known, so 56 is an upper bound, not a proven rank.
* Full series (data: [`results/summary-st6-f3-4090.jsonl`](results/summary-st6-f3-4090.jsonl)):

| seed | 21 | 22 | 23 | 24 | 25 | 26 | 27 | 28 |
|---|---|---|---|---|---|---|---|---|
| best F3 rank | 57 | 57 | **56** | 58 | 57 | 59 | **56** | **56** |
| exact Q lifts of rank 56 | 0 | 0 | 345 | 0 | 0 | 0 | 0 | 166 |
| exact Q lifts of rank 57 | 903 | 606 | 32 | 0 | 175 | 0 | 1979 | 83 |

  F3 rank 56 in 3 of 8 seeds, exact Q rank 56 in 2 (seed 27 reached 56 over F3 but none of its rank-56 schemes lifted); nothing below 56.
* **Under-used hardware (configuration error):** the series used 2880 walks and 12 lift threads, settings carried over from the local RTX 4070 Ti. On the 4090 this fills 0.80 of one wave (`waves` 0.804; 128 SMs x 7 blocks x 4 walks = 3584 slots); GPU power was about 220-290 W against a 480 W limit (earlier 4090 series with 6144 walks reached about 420 W), and the lifter used 12 of 16 cores. Next `st6` series should use 6144 walks, `LIFT_THREADS=15` and harvest rank 55.
* **Series 2 (seeds 31-38, same ZT-67 start, 6144 walks, `LIFT_THREADS=15`, harvest 55; [`results/summary-st6-f3-4090-run2.jsonl`](results/summary-st6-f3-4090-run2.jsonl)):** best F3 ranks 56, 62, 57, 56, 63, 57, 57, 57; nothing below 56. GPU power stayed about 235 W with 6144 walks (`waves` 1.71) and flips/s (0.46-1.51e9) was in the same range as with 2880 walks, so the low power of these F3 runs is **not** explained by the walk count (the ~420 W of earlier 4090 series were F2/ZT runs); cause not measured. Flips/s is lower in seeds that sit at low rank (~0.5e9 at 56 vs ~1.5e9 at 62-63).
* **Series 3 (seeds 41-46, 600 s each, start = an F3 rank-56 scheme of seed 23, otherwise as series 2; [`results/summary-st6-f3-4090-run3.jsonl`](results/summary-st6-f3-4090-run3.jsonl)):** all six stayed at 56.
* Time to first reach rank 56 on the 4090 (from the ZT-67 start): 113 s (seed 23), 186 s (28), 78 s (31), 110 s (34).
* **Local 60 s descent screen (RTX 4070 Ti, GPU only, no lift; script [`../../code/descent_screen.sh`](../../code/descent_screen.sh), data [`results/summary-st6-descent-screen-4070ti.jsonl`](results/summary-st6-descent-screen-4070ti.jsonl)), seeds 23 and 28, best rank after 60 s from the ZT-67 start:** base P1000 S4: 63 / 60; plateau 300: 65 / 65 (clearly worse); plateau 3000: 63 / 58; plateau 10000: 60 / 62; slack 8: 60 / 63; plateau 3000 + slack 8: 63 / 60. Apart from plateau 300 the differences are within seed-to-seed noise (two seeds are not enough to rank them). From the rank-56 start (seeds 1, 2): base, slack 8, slack 16 and plateau 10000 all stayed at 56 in 60 s.
* **Summary:** 22 seeds on the 4090 (16 from rank 67, 6 x 600 s from rank 56) and the local screens never went below 56 over F3, while 56 itself was reached in 7 of 16 seeds from 67. This is consistent with 56 = `C(8,3)` being the rank (or a strong barrier for this flip-graph policy), but it is not a proof.

## Limitations

* Single short runs, one seed per cell; no n = 6 result is a claimed optimum. 36-entry formats need longer runs (or the 4090).
* Reference ranks come from catalog file names, not from reading the paper's tables; they may be recursion-oriented variants.

## Next steps

1. Many short seeds (rather than few long runs) for `ut6` 49/48 and `uu6` 49 on the RTX 4090, using `--harvest-every 5`.
2. F3 + lift for `wt6`/`kt6` and a longer, multi-seed `st6` attack (target < 63); F3 for `ut6` and `uu6` is also untried.
3. F2 + lift for `ug6`/`gt6` needs a wider signed representation (> 32 entries per mode); see the lifting probe above.

## Symmetry group of the `st` tensor (for a symmetric flip graph, 2026-11-29)

Question: does `st6` have the symmetries that make the Moosbauer-Poole symmetric flip graph effective (arXiv:2502.04514: cyclic C3 permutation of the three factors, optionally x Z2)? Notes on that paper and on the adaptive flip graph (Arai et al., arXiv:2312.16960) are in [`literature.md`](literature.md).

Method: `fmm struct-symmetry st N` (code/fmm/rs/structcheck.rs, commit `c66bb9aed`) tests every candidate (sigma, pi, d): sigma permutes the three modes (all three use the packed pair basis), pi permutes the matrix indices, d in {+-1}^n; basis pair (x,y) maps to sorted(pi x, pi y) with sign d_x d_y. Exhaustive over 6 * n! * 2^n candidates, exact comparison of the entry sets. Run on the RTX 4090 server (0.01 s).

Result (measured):

| tensor | candidates | symmetries (sigma, pi, d) | acting group order | with cyclic sigma |
|---|---:|---:|---:|---:|
| `st3` | 288 | 16 | 8 | 0 |
| `st6` | 276,480 | 128 | 64 | 0 |

The group is generated by the sign changes A -> DAD, B -> DBD, C -> DCD (D = diag(+-1); D and -D act identically, 2^(n-1) elements) and one involution: reversal of the index order (pi = n-1..0) combined with swapping the two input factors (sigma = swap01). **No cyclic (C3) symmetry** and no other index permutation is a symmetry within this family. Not tested: symmetries outside signed permutations (e.g. general GL(n) actions).

Interpretation: the C3 symmetry that Moosbauer-Poole exploit ("three flips at the cost of one", orbits of size 3) is not available for `st`. What remains is a Z2 involution (orbits of size <= 2) and a sign group of order 32, whose action on rank-one terms depends on their supports. The expected reduction of the search space is therefore much smaller than in their matrix-multiplication setting; whether the rank-56 schemes found are invariant under the involution has not been checked.

## Is C(n+2,3) a barrier for the flip graph at small n? (2026-11-29)

Question: does the F3 flip graph ever go below `C(n+2,3)` (4, 10, 20, 35, 56) for the small `st` tensors, where the search is cheap? If it never does, the stall of `st6` at 56 is the same barrier and not a lack of search time.

Method: `fmm gpu --ring F3 --format stN` from the naive scheme, `--target C(n+2,3)-1`, 2880 walks, plateau 1000, plus-denom 4, slack 4, pool-delta 2 (same policy as the `st6` runs), 3 seeds x 30 s each, RTX 4070 Ti, GPU only. Data: [`results/summary-st-barrier-n3-5-4070ti.jsonl`](results/summary-st-barrier-n3-5-4070ti.jsonl).

| tensor | naive rank | C(n+2,3) | best rank (3 seeds) | first reached | flips per run |
|---|---:|---:|---|---|---|
| `st3` | 18 | 10 | 10, 10, 10 | 0.27-0.33 s | 1.6-1.7e10 |
| `st4` | 40 | 20 | 20, 20, 20 | 0.24-0.25 s | 7.2-7.3e9 |
| `st5` | 75 | 35 | 35, 35, 35 | 2.3-16.6 s | 5.4-14.5e9 |

Result (measured): every run reached exactly `C(n+2,3)` within seconds and then spent the remaining time (billions of flips, 5e7-7e8 plus transitions) without finding rank `C(n+2,3)-1` over F3.

Interpretation: for n = 3, 4, 5 the flip graph reaches `C(n+2,3)` quickly and never beats it; `st6` behaves the same way (56 reached in 7 of 16 seeds, nothing below in 22 seeds). This is strong empirical evidence that `C(n+2,3)` is a barrier for this method, possibly the true rank of `st` over F3/Q. It is not a proof: the flip graph is not exhaustive and only F3 was searched. A proof would need a lower bound (flattening only gives 21 for `st6`).

## Koszul-Young flattening lower bounds (2026-11-29)

`fmm koszul-bound OP N [MAXDIM]` (code/fmm/rs/structcheck.rs): Landsberg-Ottaviani Koszul-Young flattenings with a random integer projection of mode A to C^(2p+1), all three mode choices, matrices up to 3000 x 3000, rank mod the prime 4294967291 (a valid lower bound on the rank over Q). Bounds are for the border rank over C, hence also for the rank over Q. Single thread, local, seconds.

Sanity check (measured): `mm 2` -> 6, `mm 3` -> 15, equal to the known Koszul-flattening bounds 2n^2-n for matrix multiplication.

| tensor | previous lower bound (flattening) | Koszul-Young bound | best known upper bound |
|---|---:|---:|---:|
| `st3` | 6 | **9** | 10 |
| `st4` | 10 | **16** | 20 |
| `st5` | 15 | **24** | 35 |
| `st6` | 21 | **35** | 56 |

The `st3` bound is one short of proving rank 10; its 6-dimensional modes allow at most p = 2. Larger p (bigger matrices) were not run for `st5`/`st6` and may raise those bounds slightly; the method's ceiling is about 2 x 21 for `st6`, so it cannot reach 56.

## RTX 4090 `st6` descent-policy screen (6 variants x 10 seeds x 60 s, 2026-11-29)

Question: which `fmm` descent policy descends fastest and most reliably on `st6` (F3, from the ZT rank-67 start)? The earlier local 2-seed screen was dominated by seed-to-seed variance.

Method: `code/descent_screen.sh` on the RTX 4090 (`work/builds/cargo-v10`, `--walks 6144 --flags 9 --launch-steps 50000 --pool-every 5`, no harvest/lift, seeds 1-10, 60 s per run). Data: [`results/summary-st6-descent-screen-4090.jsonl`](results/summary-st6-descent-screen-4090.jsonl) (copied from server `work/raw/st6-screen-4090/screen.jsonl`).

| variant | overrides vs base (`P1000 S4 PD4 pool-d2`) | best | median | stuck at 63 | <= 60 | <= 58 | seeds 1-10 best rank |
|---|---|---:|---:|---:|---:|---:|---|
| `base` | (none) | 57 | 63.0 | 7/10 | 3/10 | 1/10 | 59, 63, 60, 63, 63, 63, 57, 63, 63, 63 |
| `pd16` | `--plus-denom 16` | 57 | 63.0 | 7/10 | 3/10 | 1/10 | 60, 63, 60, 63, 63, 63, 57, 63, 63, 63 |
| `plat10000` | `--plateau 10000` | 57 | 60.5 | 4/10 | 5/10 | 1/10 | 57, 60, 63, 60, 61, 60, 60, 63, 63, 63 |
| `plat3000` | `--plateau 3000` | 57 | 60.0 | 4/10 | 6/10 | 3/10 | 58, 57, 63, 63, 60, 60, 57, 63, 63, 60 |
| `slack8` | `--slack 8` | 57 | 60.5 | 5/10 | 5/10 | **5/10** | 57, 58, 58, 63, 63, 63, 57, 63, 57, 63 |
| `nopool` | `--pool-delta 0` | 60 | 60.0 | **0/10** | **10/10** | 0/10 | 60, 60, 60, 60, 60, 60, 60, 60, 60, 60 |

Measured findings and interpretation:
* **Premature pool collapse at rank 63:** with `--pool-delta 2 --pool-every 5`, any walk more than 2 above the global minimum is overwritten by a rank-`gmin` elite every 5 launches (~0.5 s). Once a single walk hits a dead-end rank-63 basin (typically at 3-7 s), cloning wipes out population diversity and traps 40-70% of seeds at 63. Disabling the pool (`nopool`) eliminates this completely (0/10 stuck at 63; 10/10 reach 60).
* **Pool is still needed below 60:** without pooling, 0/10 seeds break past 60 within 60 s, whereas pooled runs reach 57-58.
* **`--slack 8` strongly helps deep descent:** every `slack8` seed that escaped 63 reached <= 58 (5/5 escapees: three 57s and two 58s, in 11-43 s), vs 1/3 for `base` and 3/6 for `plat3000`. `--plus-denom 16` gave no benefit over `base`.
* **Next testable hypothesis:** combine `--slack 8` (and optionally `--plateau 3000`) with gentler/less frequent pooling (larger `--pool-delta` or `--pool-every`) to get both reliable escape from 63 and fast descent to <= 57.

## Local RTX 4070 Ti knob screen on `st6`: `--probes`, `--plus-denom 0`, `kCyclic` (2026-11-29)

Question: why does F3 `flips/s` drop at low rank, and do higher `--probes`, pure-plateau plus (`--plus-denom 0`), or cyclic mode probing (`--flags 13`) improve descent under `--slack 8 --pool-delta 4`?

Method: `code/descent_screen.sh` on RTX 4070 Ti (`work/builds/cargo-v9-lean`, `--walks 2880 --slack 8 --plateau 1000 --pool-delta 4 --pool-every 5`, 60 s per run, no harvest/lift, from the ZT-67 F3 start). Data: [`results/summary-st6-knobs-4070ti.jsonl`](results/summary-st6-knobs-4070ti.jsonl).

| variant | overrides vs `ref` (`probes 16, pd 4, flags 9`) | seed 1 (best / Mflips/s) | seed 2 (best / Mflips/s) | notes |
|---|---|---:|---:|---|
| `ref` | (none) | 60 / 514 | 60 / 538 | 23.4M misses on seed 1 |
| `probes32` | `--probes 32` | 60 / 668 | - | +30% flips/s; misses drop 215x (23.4M -> 109k) |
| `probes64` | `--probes 64` | 60 / 659 | - | misses drop to 1.1k; same speed as 32 |
| `pd0` | `--plus-denom 0` | **58** (21.6 s) / 519 | **58** (55.5 s) / 718 | reached 58 on both seeds (pure plateau plus) |
| `cyclic` | `--flags 13` (`kCyclic`) | **58** (42.7 s) / 572 | 60 / 777 | +11-44% flips/s; ~2x fewer misses than `ref` |
| `combo` | `--probes 32 --flags 13 --plus-denom 0` | - | 60 / 776 | matches `cyclic` speed on seed 2 |

Measured findings:
* Every run with `--pool-delta 4` (9/9) escaped rank 63 on the 4070 Ti (0% stuck at 63).
* Raising `--probes` from 16 to 32 eliminates 99.5% of probe misses on `st6` (23.4M -> 109k) and raises throughput by ~30%; `--flags 13` (`kCyclic`) also cuts misses roughly in half and improves throughput.
* Pure-plateau plus (`--plus-denom 0`) was the only setting to reach rank 58 on both seeds (21.6 s and 55.5 s on the 4070 Ti), making it a candidate for multi-seed testing on the 4090.

## Local RTX 4070 Ti screen on `wt6` (F3) and `wt5` (Z_T): `wt5` rank 41 over Z (2026-11-29)

Method: same new policy settings on RTX 4070 Ti (`work/builds/cargo-v9-lean`, 2880 walks, 60 s per run, seed 1).
* **`wt5` over Z_T (from naive rank 75):** `--ring zt --format wt5 --flags 13 --probes 32 --slack 8 --plateau 1000 --plus-denom 0 --pool-delta 4 --pool-every 5 --target 40` reached rank 42 in 1.43 s and **rank 41 in 9.47 s** (786M flips/s, 3 misses in 47.2e9 flips). Data: [`results/summary-wt5-zt-r41-4070ti.json`](results/summary-wt5-zt-r41-4070ti.json).
* Independent verification (`fmm verify-struct wt 5`): [`results/wt5_r41_zt.scheme.txt`](results/wt5_r41_zt.scheme.txt) (`rank=41`, `nnz=330`, `denominators=[1]`, `mismatches=0`). This improves on the ISSAC '26 published integer rank `wt5 = 44` by 3 (and our earlier `Z_T = 42` by 1), standing 1 above the published rational rank `40`.
* **`wt6` over F3 (from the ZT rank-69 start):** all three 60 s variants (`s8_pd4`, `pd0`, `combo`) reached rank 68 (`combo`: in 3.8 s at 863M flips/s) and stalled at 68 within 60 s. Data: [`results/summary-wt6-screen-4070ti.jsonl`](results/summary-wt6-screen-4070ti.jsonl).

## RTX 4090 `st6` descent-policy screen 2: pool-frequency vs pool-delta (3 variants x 10 seeds x <=60 s, 2026-11-29)

Question: testing the pool-collapse hypothesis from screen 1 — does widening `--pool-delta` (2 -> 4) or reducing sync frequency (`--pool-every` 5 -> 30) prevent the rank-63 trap while keeping deep descent to <= 57?

Method: `code/descent_screen.sh` on the RTX 4090 (`work/builds/cargo-v10`, same ZT-67 F3 start, `--walks 6144 --plus-denom 4 --slack 8 --target 57`, 60 s cap, same seeds 1-10). Data: [`results/summary-st6-descent-screen2-4090.jsonl`](results/summary-st6-descent-screen2-4090.jsonl).

| variant | settings (`--slack 8`) | median | stuck at 63 | <= 60 | <= 58 | <= 57 | times to 57 (s) |
|---|---|---:|---:|---:|---:|---:|---|
| `base` (screen 1, `S4`) | `P1000 pool-d2 pe5` | 63.0 | 7/10 | 3/10 | 1/10 | 1/10 | 38.0 |
| `slack8` (screen 1) | `P1000 pool-d2 pe5` | 60.5 | 5/10 | 5/10 | 5/10 | 3/10 | 24.8, 31.0, 43.2 |
| `s8_pd4` | `P1000 pool-d4 pe5` | 60.0 | **0/10** | **10/10** | 3/10 | 1/10 | 23.1 |
| **`s8_pe30`** | **`P1000 pool-d2 pe30`** | **57.0** | **0/10** | 9/10 | **7/10** | **6/10** | **16.4, 33.7, 39.1, 39.8, 45.0, 46.0** |
| `s8_p3000_pd4_pe30` | `P3000 pool-d4 pe30` | 60.0 | **0/10** | **10/10** | 3/10 | 2/10 | 28.7, 47.4 |

Measured findings and interpretation:
* Both fixes eliminate rank-63 collapse completely (**0/10 stuck at 63** in all three variants vs 7/10 `base` and 5/10 `slack8`).
* Widening `--pool-delta` to 4 is too loose below rank 60 (walks stay spread at 60-64 instead of concentrating on 60), dropping `<= 57` to 1-2/10.
* Keeping tight `--pool-delta 2` while reducing sync frequency to **`--pool-every 30`** (~6-9 s between syncs) is the clear winner: **6/10 seeds reach rank 57 within 16-46 s (median rank 57.0 vs 63.0 for `base`, a 6x jump in rank-57 hit rate)**.

## Local RTX 4070 Ti screen of `--islands` and compact `kShuffle` (`fmm v11`, 2026-11-29)

Code changes (commit `d006b6e98`, 23/23 GPU+CPU tests pass):
* `--islands K` in `code/fmm/rs/main.rs`: partitions walks into `K` disjoint elite-pooling islands (local `lmin` per island, zero extra GPU syncs).
* Compact-compatible `kShuffle` (`--flags` bit 4) in `code/fmm/cuda/walk.cu`: every 1024 steps, lane pairs `(l, l^m)` swap a random live slot `< min(nl, nl_p)`, preserving `FMM_COMPACT` packing (`0..nl-1`) with zero holes so terms in the same lane do not stay permanently blind to each other in `__match_any_sync`.

Method: RTX 4070 Ti (`work/builds/cargo-v11`, `st6` F3 from ZT-67, 2880 walks, `--slack 8 --plateau 1000 --plus-denom 0 --pool-delta 2 --probes 32`, seed 1, 60 s). Data: [`results/summary-st6-islands-shuf-4070ti.jsonl`](results/summary-st6-islands-shuf-4070ti.jsonl).

| variant | flags / islands / pe | best | Mflips/s | misses | time to 63 (s) |
|---|---|---:|---:|---:|---:|
| `base_pe30` | `13` / 1 / 30 | 60 | 559 | 261,206 | 10.8 |
| `isl8_pe5` | `13` / 8 / 5 | 60 | 643 | 103,885 | 9.0 |
| `isl8_pe30` | `13` / 8 / 30 | 60 | 647 | 93,684 | 10.8 |
| `shuf_pe30` | `29` (`+kShuffle`) / 1 / 30 | 63 | **790** | **0** | 5.6 |
| `isl8_shuf` | `29` (`+kShuffle`) / 8 / 5 | 60 | **783** | **5,441** | **4.0** |

Measured finding: enabling compact `kShuffle` (`--flags 29`) cuts probe misses from 261k down to 0-5k and raises F3 throughput by **+40%** (559M -> 783-790M flips/s on 4070 Ti), reaching rank 63 ~2x faster (4.0-5.6 s vs 10.8 s). On seed 1, `--islands 8` kept `isl8_shuf` from getting trapped at 63 (60 vs 63 for `shuf_pe30`). Multi-seed comparison belongs on the 4090.

## Warp-parallel F3 group reductions (`flags 31`) + `--islands 8` on RTX 4070 Ti (2026-11-29)

Code change (commit `ae8b5bd87`, 23/23 tests pass): implemented warp-parallel F3 group reductions in `code/fmm/cuda/walk.cu` (`kGroupReduce` for `F3` + `kSmem`). For any probe group of size `g >= 3` (taking up to 4 members), lanes 0-23 evaluate all 24 weight-3 and weight-4 F3 linear combinations of sign-normalized mode-e/f factors in parallel in a single warp ballot, eliminating one term immediately on any dependency. Uses 64 registers (vs 66 without groups; `waves` 1.50 on 4070 Ti).

Method: RTX 4070 Ti (`work/builds/cargo-v11`, 2880 walks, `--slack 8 --plateau 1000 --plus-denom 0 --pool-delta 2 --probes 32 --flags 31`, 60 s per run). Data: [`results/summary-st6-f3grp-4070ti.jsonl`](results/summary-st6-f3grp-4070ti.jsonl).

| run | islands / pe | seed 1 (best / t_58 / t_57) | seed 2 (best / t_58) | F3 group reductions / 60 s |
|---|---|---|---|---:|
| `st6_f3grp_pe30` | 1 / 30 | 60 / - / - | **58** / 56.0 s | 2.48-3.22M |
| **`st6_f3grp_isl8`** | **8 / 5** | **57** / **17.9 s** / **41.1 s** | **58** / **24.3 s** | 2.54-3.35M |

Measured finding: `st6_f3grp_isl8` (`flags 31 --islands 8`) is the **first configuration to reach `st6` rank 57 within 60 s on the RTX 4070 Ti** (41.1 s on seed 1; rank 58 in 17.9 s and 24.3 s on seeds 1 and 2), firing 2.5-3.3M F3 group reductions per minute. On `wt6` (ZT-69 start) and `kt6` (ZT-57 start) it fired 3.58M and 4.89M F3 group reductions per minute (`best_rank` 68 and 57 in 60 s). Candidate promoted for multi-seed 4090 benchmark once `st6-screen3` completes.

## `kt6` rank 55 over Z (`Z_T`) via `v11` ZT search and F2-from-ZT 2-adic lifting (2026-11-29)

Method: two independent paths on RTX 4070 Ti (`work/builds/cargo-v11`):
1. **Direct `Z_T` search** (`--ring zt --format kt6 --flags 29 --probes 32 --slack 8 --plateau 1000 --plus-denom 0 --pool-delta 2 --pool-every 5 --islands 8 --target 55`): reached **rank 55 in 9.93 s** from naive rank 90 (previous best: 57; AlphaTensor peeling baseline: 59).
2. **`F2` + 2-adic lifting from the F2 image of our liftable `kt6` ZT-57 scheme** (`--flags 31 --pool-delta 0 --harvest 56 --hensel-rank 56`, 60 s): staying in the liftable component (unlike naive F2, which plunged to unliftable rank 51 in 4.7 s) yielded **384 exact ternary `Z_T` lifts of rank 55** (out of 828 tested, 46% lift rate) and 1,724 of rank 56.
* Independent verification (`fmm verify-struct kt 6`): sparsest rank-55 ternary scheme [`results/kt6_r55_zt.scheme.txt`](results/kt6_r55_zt.scheme.txt) (`rank=55`, `nnz=469`, `denominators=[1]`, `mismatches=0`). Direct ZT rank-55 scheme also verified (`nnz=491`, `mismatches=0`).

## RTX 4090 `st6` descent-policy screen 3: `probes 32 + kCyclic + pd0` falsified (3 variants x 10 seeds x <=60 s, 2026-11-29)

Question: does combining our 4070 Ti throughput knobs (`--probes 32 --flags 13 --plus-denom 0`) with our 4090 screen-2 winner (`s8_pe30`: 6/10 rank 57, median 57.0) improve rank-57 hit rate further?

Method: `code/descent_screen.sh` on RTX 4090 (`work/builds/cargo-v10`, same ZT-67 F3 start, `--walks 6144 --slack 8 --plateau 1000 --pool-delta 2 --probes 32 --flags 13 --target 57`, seeds 1-10, 60 s cap). Data: [`results/summary-st6-descent-screen3-4090.jsonl`](results/summary-st6-descent-screen3-4090.jsonl).

| variant | settings | median | stuck at 63 | <= 60 | <= 58 | <= 57 | Mflips/s range |
|---|---|---:|---:|---:|---:|---:|---|
| `s8_pe30` (screen 2, **winner**) | `probes 16, flags 9, pd 4, pe 30` | **57.0** | **0/10** | **9/10** | **7/10** | **6/10** | 1045-1493 |
| `s8_pe30_p32_c` | `probes 32, flags 13, pd 4, pe 30` | 61.5 | 5/10 | 5/10 | 3/10 | 1/10 | 1161-1710 |
| `s8_pe30_p32_c_pd0` | `probes 32, flags 13, pd 0, pe 30` | 61.5 | 5/10 | 5/10 | 3/10 | 1/10 | 1038-1709 |
| `s8_pe60_p32_c_pd0` | `probes 32, flags 13, pd 0, pe 60` | 60.0 | 1/10 | 8/10 | 3/10 | 1/10 | 931-1704 |

Measured findings (decisive negative result for `probes 32` on `st6`):
* Despite running at up to 1.71B flips/s (+15-20% higher raw throughput), `--probes 32 --flags 13` dropped rank-57 hit rate from **6/10 down to 1/10** across all three variants.
* `s8_pe30_p32_c` (`pd 4`) and `s8_pe30_p32_c_pd0` (`pd 0`) produced **identical ranks on all 10 seeds** (`63, 63, 63, 57, 58, 60, 60, 63, 58, 63`), proving why: with `probes 32`, probe misses drop near zero, completely silencing `plus-denom 4`.
* **Interpretation:** in `s8_pe30` (`probes 16, plus-denom 4`), probe misses are **useful, not waste** — they act as an implicit hardness-adaptive plus trigger that kicks walks out of low-flip-degree (rigid) basins faster than a fixed `--plateau 1000`. Next 4090 screen keeps `probes 16, flags 9, pd 4, pe 30` as the base and tests `--islands 8` and warp-parallel F3 group reductions (`flags 11`).

## New ISSAC '26 n=5 record: `uw5` rank 53 over Z (`Z_T`), beating published 54 over Z and Q (2026-11-29)

Method: 2-stage Z_T -> F3 local screen on RTX 4070 Ti (`work/builds/cargo-v11`, 30 s Z_T with `--flags 29 --islands 8 --probes 32 --slack 8 --plus-denom 0`, then 30 s F3 with `--flags 31 --islands 8`) across five ISSAC '26 n=5 formats (`ww5`, `sw5`, `ss5`, `kk5`, `uw5`).

Measured results:
* **`uw5` (upper triangular x skew+diagonal, 5x5):** reached **exact ternary `Z_T` rank 53 in 27.6 s** from naive rank 75 (data: [`results/summary-uw5-zt-r53-4070ti.json`](results/summary-uw5-zt-r53-4070ti.json)).
  * Published ISSAC '26 catalog (`khoruzhii/flip-cpd`, commit `9eeb17f4`): best published schemes over both Z and Q are **rank 54** (`uw-555-rank54-rec-0-9-0-z.txt`, `uw-555-rank54-rec-0-13-0-q.txt`, `uw-555-rank54-rec-1-12-0-q.txt`; F2 rank 52 is explicitly noted in arXiv:2511.10786 as non-liftable). Not mentioned in flip-cpd PR #1.
  * Independent cross-verification (`fmm verify-struct`, extended to all two-letter `Mul(a, b)` ops in `code/fmm/rs/structcheck.rs`): the authors' published `uw-555-rank54-rec-0-9-0-z.txt` passes with **0 mismatches** (confirming identical tensor definition), as do their published `ww-555` (68), `sw-555` (64), and `kk-555` (48). Our [`results/uw5_r53_zt.scheme.txt`](results/uw5_r53_zt.scheme.txt) passes with **`rank=53`, `nnz=461` (vs published 518), `denominators=[1]`, `mismatches=0`**.
* **`ww5`:** 30 s Z_T matched published rank 68; 30 s warm-started F3 reached **67 in 0.28 s** (matching flip-cpd PR #1's 67 Q, not yet lifted). `sw5`: ZT 70 -> F3 69; `ss5`: ZT 70; `kk5`: ZT 50 (in 4.6 s). Pure naive F3 (without Z_T warm-start) stalled high on `ww5/sw5/ss5/kk5` (`103, 97, 97, 58`), confirming Z_T warm-starting is essential for these formats.

## RTX 4090 `st6` descent-policy screen 4: 2x2 factorial (`--islands 8` x F3 group reductions) and 15-variant synthesis (2026-11-29)

Question: starting from our screen-2 champion `s8_pe30` (`probes 16, flags 9, pd 4, pe 30, islands 1`: 6/10 rank 57, median 57.0), do `--islands 8` and/or warp-parallel F3 group reductions (`flags 11`) improve 60 s descent on `st6`?

Method: `code/descent_screen.sh` on RTX 4090 (`work/builds/cargo-v11`, commit `457295fba`, same ZT-67 F3 start, `--walks 6144 --plus-denom 4 --slack 8 --plateau 1000 --pool-delta 2 --pool-every 30 --probes 16 --target 57`, seeds 1-10, 60 s cap). Data: [`results/summary-st6-descent-screen4-4090.jsonl`](results/summary-st6-descent-screen4-4090.jsonl).

| variant | flags / islands | median | stuck at 63 | <= 60 | <= 58 | <= 57 | Mflips/s |
|---|---|---:|---:|---:|---:|---:|---|
| **`s8_pe30` (screen 2, champion)** | **`9` / 1** | **57.0** | **0/10** | 9/10 | **7/10** | **6/10** | 1045-1493 |
| `s8_pe30_isl8` | `9` / 8 | 58.0 | **0/10** | **10/10** | 6/10 | 2/10 | 1220-1508 |
| `s8_pe30_f3grp` | `11` (F3 groups) / 1 | 61.0 | 2/10 | 5/10 | 1/10 | 0/10 | 985-1216 |
| `s8_pe30_f3grp_isl8` | `11` (F3 groups) / 8 | 60.0 | **0/10** | 8/10 | 2/10 | 1/10 | 1120-1205 |

Synthesis across all 150 controlled 60 s RTX 4090 runs (15 variants x seeds 1-10):
* **Clear F3 descent champion (`st6`):** `s8_pe30` (`--slack 8 --plateau 1000 --plus-denom 4 --pool-delta 2 --pool-every 30 --probes 16 --flags 9 --islands 1`): 6x more rank-57 hits than `base` (6/10 vs 1/10; median 57.0 vs 63.0). Every factor is experimentally justified: `--slack 8` enables deeper climbs, `--pool-every 30` eliminates rank-63 premature collapse (0/10 stuck) without diluting walk concentration below 60 (unlike `--pool-delta 4` or `--islands 8`, which both achieved 10/10 `<= 60` but only 1-2/10 `<= 57`), and `--probes 16 --plus-denom 4` preserves hardness-adaptive plus triggers.
* **F3 group reductions (`flags 11`):** verified correct and fire 2.5-4.9M times/min, but cost ~15% raw throughput (disabling `FMM_COMPACT`) and reduce deep `st6` descent on the 4090 (0-1/10 rank 57).
* **Z_T champion (`v11`):** for direct ternary `Z_T` search, `--flags 29` (`kCyclic` + compact `kShuffle`) + `--islands 8 --probes 32 --slack 8 --plus-denom 0` rapidly produced three new exact integer records on the 4070 Ti (`wt5 = 41` in 9.5 s, `kt6 = 55` in 9.9 s, `uw5 = 53` in 27.6 s) and matched `st5 = 39`.

## New ISSAC '26 n=5 rational records via published-scheme F3 warm starts: `ss5` rank 58 over Q and `sw5` rank 61 over Q (2026-11-29)

Method: converted five verified published ISSAC '26 integer schemes (`khoruzhii/flip-cpd`, commit `9eeb17f4`, all cross-verified with 0 mismatches via `fmm verify-struct`) mod 3 into `fmm` F3 starts using `fmm to-f3` (commit `c265c130a`), then ran our proven `s8_pe30` F3 + 3-adic lifting recipe (`--flags 9 --probes 16 --slack 8 --plateau 1000 --plus-denom 4 --pool-delta 2 --pool-every 30 --harvest-every 5 --lift-threads 4`, 60 s each on RTX 4070 Ti).

Measured results:
* **`ss5` (symmetric x symmetric, 5x5; published ISSAC '26: 59 over Z and Q; flip-cpd PR #1: 58 over F3 only, unlifted):** reached **rank 57 over F3** and produced **4 exact rational lifts of rank 58 over Q** (data: [`results/summary-ss5-f3-r58-4070ti.json`](results/summary-ss5-f3-r58-4070ti.json)). All 4 verified with `fmm verify-struct ss 5` (0 mismatches each); sparsest saved as [`results/ss5_r58_q.scheme.txt`](results/ss5_r58_q.scheme.txt) (`rank=58`, `nnz=729`, `mismatches=0`).
* **`sw5` (symmetric x skew+diagonal, 5x5; published ISSAC '26: 64 over Z and Q; flip-cpd PR #1 claims 61 Q without files):** reached rank 60 over F3 and produced 385 exact rational lifts of rank 61 over Q locally (`results/sw5_r61_q.scheme.txt`, `nnz=793`), and then stepping down from our verified rank-61 scheme on the RTX 4090 (`s8_pe30`, 180 s, seed 21, `--harvest 60`) produced **9 exact rational lifts of rank 60 over Q** (all 9 independently verified with `fmm verify-struct sw 5`, 0 mismatches each). Sparsest saved as [`results/sw5_r60_q.scheme.txt`](results/sw5_r60_q.scheme.txt) (`rank=60`, `nnz=817`, dyadic denominators, `mismatches=0`) — **4 below ISSAC '26 (64) and 1 below flip-cpd PR #1 (61)**.
* **`kk5` (48), `sk5` (50), `us5` (52):** stayed at their published start ranks in 60 s on the 4070 Ti.
* **`ww5` (skew+diagonal x skew+diagonal, 5x5; published ISSAC '26: 68 over Z and Q; flip-cpd PR #1 claims 67 Q):** on the RTX 4090 (2 seeds x 180 s, `s8_pe30` F3 + 3-adic lift from our ZT-68 start, `--harvest 67`), **both seeds reached rank 66 over Q**, yielding **11 exact rational lifts of rank 66** (6 + 5) and 9,082 of rank 67 (and 767 more rank-67 lifts locally on 4070 Ti from the published `ww-555` start). All 11 rank-66 schemes independently verified with `fmm verify-struct ww 5` (0 mismatches each); sparsest saved as [`results/ww5_r66_q.scheme.txt`](results/ww5_r66_q.scheme.txt) (`rank=66`, `nnz=707` vs published 763, `mismatches=0`) — **2 below ISSAC '26 (68) and 1 below flip-cpd PR #1 (67)**.
* **`sw4` (symmetric x skew+diagonal, 4x4; published ISSAC '26: Z = 35, Q = 31):** direct `Z_T` search on RTX 4070 Ti (`v11`, `--flags 29 --islands 8 --probes 32 --slack 8 --plus-denom 0`, 60 s) reached **exact ternary `Z_T` rank 33 over Z** ([`results/sw4_r33_zt.scheme.txt`](results/sw4_r33_zt.scheme.txt), `nnz=351`, `mismatches=0`), improving the published integer rank `35` by 2 (while `ww4`=35, `kk4`=22, `sk4`=26 matched the published integer catalog).

## Uncharted 36-entry 6x6 formats via wide 2-adic lifting: `us6` 86 (Z_T), `ul6` 79 (Z_T), `sk6` 89 (Q), `ss6` 101 (Z) (2026-11-29)

Code changes:
* Commit `10a76cf24`: enabled wide (`>32` entries per mode, up to 64) exact ternary `{-1, 0, 1}` lifting output and verification in `code/fmm/rs/lift.rs` and `Harvester` (`code/fmm/rs/main.rs`).
* Commit `a657d9bac`: implemented 128-bit `S64` (`uint64_t pos, neg`) wide signed GPU `Z_T` and `F3` kernels (`S = 2..9`, ranks up to 288) in `code/fmm/cuda/walk.cu` and unified 64-bit signed `Scheme` across Rust (`24/24` CPU+GPU tests passing, including `uw6`/`uk6`/`kk6` wide signed GPU verification).

Measured results on RTX 4070 Ti (60 s screens) and RTX 4090 (`wide6x6-4090`, `v11`, `--ring f2 --flags 31 --walks 6144 --probes 32 --slack 8 --plateau 1000 --plus-denom 0 --pool-delta 2 --pool-every 15 --islands 8 --harvest-every 5 --hensel-rank ... --lift-threads 15`):
* **`us6` (upper triangular x symmetric, 6x6; `21x21x36`; naive 126; block 2x(3x3) baseline 103):** 60 s on 4070 Ti gave 2 exact `Z_T` lifts at rank 87 ([`results/us6_r87_zt.scheme.txt`](results/us6_r87_zt.scheme.txt), `nnz=1097`, data: [`results/summary-us6-f2-r87-4070ti.json`](results/summary-us6-f2-r87-4070ti.json)); 300 s on RTX 4090 (`1.54e9` flips/s, `263/263` `general_mod4` at rank 86) improved to **exact ternary `Z_T` rank 86 over Z** ([`results/us6_r86_zt.scheme.txt`](results/us6_r86_zt.scheme.txt), `rank=86`, `nnz=1101`, `denominators=[1]`, `mismatches=0`) — **17 below block 2x(3x3)** and **40 below naive**.
* **`ul6` (upper x lower, 6x6; `21x21x36`; naive 91; block 2x(3x3) baseline 83):** 300 s on RTX 4090 (`1.76e9` flips/s, `6934/6934` `general_mod4` at rank 79) produced **28 exact ternary `Z_T` lifts of rank 79 over Z** (sparsest: [`results/ul6_r79_zt.scheme.txt`](results/ul6_r79_zt.scheme.txt), `rank=79`, `nnz=862`, `denominators=[1]`, `mismatches=0`) — **4 below block 2x(3x3)** and **12 below naive**.
* **`sk6` (symmetric x skew-symmetric, 6x6; `21x15x36`; naive 180; block 2x(3x3) baseline 134):** 180 s on RTX 4090 (`1.23e9` flips/s) reached F2 rank 89 (`13/13` `general_mod4` at 89, `433/433` at 90) and 2-adic Hensel lifting produced an **exact rational rank-89 scheme over Q** ([`results/sk6_r89_q.scheme.txt`](results/sk6_r89_q.scheme.txt), `rank=89`, `nnz=2249`, odd denominators, `mismatches=0`) plus 4 lifts at rank 90 — **45 below block 2x(3x3)** and **91 below naive**.
* **`ss6` (symmetric x symmetric, 6x6; `21x21x36`; naive 216; block 2x(3x3) baseline 148):** 180 s on RTX 4090 reached F2 rank 101 and 2-adic Hensel lifting produced **exact pure integer rank 101 over Z** ([`results/ss6_r101_z.scheme.txt`](results/ss6_r101_z.scheme.txt), `rank=101`, `nnz=1686`, `denominators=[1]`, `mismatches=0`, alongside 4 odd-denominator rational rank-101 lifts) — **47 below block 2x(3x3)** and **115 below naive**.
* **Sign-erasure barrier on F2 for skew/W formats:** `uw6` (60 s 4070 Ti: F2 87, `0/645` `general_mod4`), `kk6` (F2 100, `0/518` `general_mod4`), `sw6` (F2 112, `0/84` `general_mod4`), and `uk6` (180 s 4090: F2 82, `0/3226` at 82, `0/9756` at 83, `15/5427` at 84) confirm that `-1 == +1 (mod 2)` collapses skew/W tensors onto symmetric tensors over F2, motivating our wide `S64` signed `Z_T`/`F3` kernels.
* **First direct 128-bit `S64` `Z_T` screen on signed 36-entry 6x6 formats (60 s each on RTX 4070 Ti, `v11`, commit `a657d9bac`, `--ring zt --flags 29 --islands 8 --probes 32 --slack 8 --plateau 1000 --plus-denom 0 --pool-delta 2 --pool-every 5`):** all 5 formats immediately broke their block `2x(3x3)` baselines directly over exact ternary `Z_T = {-1, 0, 1}` (all independently verified `mismatches=0` with `fmm verify-struct`):
  * **`uw6` (`21x21x36`, naive 126, block 103):** **rank 89 `Z_T`** ([`results/uw6_r89_zt.scheme.txt`](results/uw6_r89_zt.scheme.txt), `nnz=910`, `373M` flips/s) — 14 below block; `S64 F3` + `kSparseLam` (`flags 169`/`681`, 4070 Ti) improved this to **19 exact rational lifts of rank 88 over Q** (sparsest: [`results/uw6_r88_q.scheme.txt`](results/uw6_r88_q.scheme.txt), `rank=88`, `nnz=842`, `mismatches=0`) — **15 below block**.
  * **`uk6` (`21x15x36`, naive 105, block 94):** **rank 83 `Z_T`** ([`results/uk6_r83_zt.scheme.txt`](results/uk6_r83_zt.scheme.txt), `nnz=912`, `416M` flips/s) — 11 below block.
  * **`kk6` (`15x15x36`, naive 150, block 124):** 60 s on 4070 Ti gave **rank 102 `Z_T`** ([`results/kk6_r102_zt.scheme.txt`](results/kk6_r102_zt.scheme.txt)); 180 s on RTX 4090 (`726M` flips/s) broke 100 to **rank 99 `Z_T`** ([`results/kk6_r99_zt.scheme.txt`](results/kk6_r99_zt.scheme.txt), `nnz=1043`, `denominators=[1]`, `mismatches=0`) — **25 below block** and **51 below naive**.
  * **`sk6` (`21x15x36`, naive 180, block 134):** 60 s on 4070 Ti gave rank 101 `Z_T`; 180 s on RTX 4090 (`609M` flips/s) improved to **rank 100 `Z_T`** ([`results/sk6_r100_zt.scheme.txt`](results/sk6_r100_zt.scheme.txt), `nnz=1104`, `denominators=[1]`, `mismatches=0`, alongside our rank-89 Q scheme) — **34 below block**.
  * **`sw6` (`21x21x36`, naive 216, block 148):** **rank 118 `Z_T`** ([`results/sw6_r118_zt.scheme.txt`](results/sw6_r118_zt.scheme.txt), `nnz=1387`, `227M` flips/s) — 30 below block; `S64 F3` + `kSparseLam` (`flags 233`/`169`, 4070 Ti) improved this to **rank 117 over Q** (4 exact lifts; sparsest: [`results/sw6_r117_q.scheme.txt`](results/sw6_r117_q.scheme.txt), `nnz=1405`, `mismatches=0`) — **31 below block**.
  * **`ww6` (`21x21x36`, naive 216, block 148):** **rank 119 `Z_T`** ([`results/ww6_r119_zt.scheme.txt`](results/ww6_r119_zt.scheme.txt), `nnz=1329`, `224M` flips/s) — 29 below block; `S64 F3` + `kSparseLam` (`flags 233`/`169`, 4070 Ti) reached F3 rank 116 and improved the exact rational record to **4 lifts of rank 117 over Q** (sparsest: [`results/ww6_r117_q.scheme.txt`](results/ww6_r117_q.scheme.txt), `rank=117`, `nnz=1332`, `mismatches=0`) — **31 below block**.
  * **`sg6` (6x6 SYMM, `21x36x36`, naive 216, block 2x(3x3) 164 / `<3,3,6>` block 152):** **rank 126 `Z_T`** ([`results/sg6_r126_zt.scheme.txt`](results/sg6_r126_zt.scheme.txt), `nnz=1506`, `200M` flips/s) — 26 below `<3,3,6>` block and 90 below naive.
  * **`wg6` (`21x36x36`, naive 216, block 164 / 152):** **rank 126 `Z_T`** ([`results/wg6_r126_zt.scheme.txt`](results/wg6_r126_zt.scheme.txt), `nnz=1468`, `199M` flips/s) — 26 below `<3,3,6>` block and 90 below naive.
  * **`kg6` (`15x36x36`, naive 180, block 2x(3x3) 152 / `<3,3,6>` block 140):** naive `Z_T` reached `165` (`pd0`) / `170` (`pd4`) in 60 s and block-152 `Z_T` reached `151`. Observing that skew-symmetric $K$ is the zero-diagonal subspace ($W_{ii} = 0$) of $W$, projecting our verified `wg6_r126_zt.scheme.txt` onto $W_{ii} = 0$ immediately produced an **exact ternary `Z_T` rank-126 scheme for `kg6`** ([`results/kg6_r126_zt.scheme.txt`](results/kg6_r126_zt.scheme.txt), `nnz=1432`, `denominators=[1]`, `mismatches=0`) — **26 below block 2x(3x3)**, **14 below `<3,3,6>` block**, and **54 below naive**.
* **Block `2x(3x3)` warm starts (`fmm block6`, commit `c8b91c076`) for `gt6` (SYRK) & `ug6` (TRMM):** naive F2 starts crawled slowly (`121`/`122` in 60 s). Starting from verified `2x(3x3)` rank-114 block warm starts (using published/ternary `gt3=17`, `ug3=17` + `gg3=23`) immediately broke both below block `2x(3x3)` (114) on RTX 4070 Ti in 60 s:
  * **`gt6` (6x6 SYRK, naive 126, block 2x(3x3) 114, Smirnov `<3,3,6>:40` block 108):** F2 + 2-adic lifting from rank 114 reached **rank 109 over Q** ([`results/gt6_r109_q.scheme.txt`](results/gt6_r109_q.scheme.txt)) and direct `S64 Z_T` reached **rank 112 `Z_T`** ([`results/gt6_r112_zt.scheme.txt`](results/gt6_r112_zt.scheme.txt)). Embedding Smirnov's `<3,3,6>:40` (`fmm block6-s40`, commit `7da3813c0`) into `4*gt3(17) + 40 = 108` (`Z[1/8]` and `F3`), then running 60 s of 128-bit `S64 F3` + 3-adic Hensel lifting on RTX 4070 Ti with our 4-slot probe scaling (`--probes 6 --plus-denom 4 --flags 9 --slack 8 --pool-every 30`) broke strictly below 108 to **38 exact rational lifts of rank 106 over Q** (and 5 at 107; sparsest and cleanest: [`results/gt6_r106_q.scheme.txt`](results/gt6_r106_q.scheme.txt), `rank=106`, `nnz=1575`, `denominators=[1, 7, 8, 56, 64, 448, 512, 4096]`, `mismatches=0`) — **2 below Smirnov `<3,3,6>` block (108)**, **8 below `2x(3x3)` block (114)**, and **20 below naive (126)**.
  * **`ug6` (6x6 TRMM, naive 126, block 2x(3x3) 114, Smirnov `<3,3,6>:40` block 108):** direct 128-bit `S64 Z_T` from pure ternary rank-114 start reached **exact ternary `Z_T` rank 110 over Z** ([`results/ug6_r110_zt.scheme.txt`](results/ug6_r110_zt.scheme.txt), `nnz=1078`), `fmm block6-s40` gave exact dyadic **rank 108 over `Z[1/8]`** ([`results/ug6_r108_q.scheme.txt`](results/ug6_r108_q.scheme.txt), `denominators=[1, 8]`), 60 s of `S64 F3` (`flags 41`) reached rank 107 over Q ([`results/ug6_r107_q.scheme.txt`](results/ug6_r107_q.scheme.txt), `nnz=1696`, with `0/176` lifting at F3 rank 106), and 240 s with **`kSparseLam`** (`flags 233`) on RTX 4090 unlocked **103 exact rational lifts of rank 106 over Q** (`567/617` `supp_mod9`; cleanest: [`results/ug6_r106_q.scheme.txt`](results/ug6_r106_q.scheme.txt), `rank=106`, `nnz=1547`, `denominators=[1, 7, 8, 49, 56, 64, 512, 4096]`, `mismatches=0`) — **2 below Smirnov `<3,3,6>` block (108)**, **8 below `2x(3x3)` block (114)**, and **20 below naive (126)**. All **19/19** structured 6x6 formats from the ISSAC '26 catalog are now strictly below both `2x(3x3)` and Smirnov `<3,3,6>` block bounds over exact Z/Q.

## Pioneer `n = 7` structured matrix products (`uu7`, `ut7`, `kt7`, `st7`, `wt7`, 2026-11-30)

All five `n = 7` symmetric/triangular/skew formats fit in `<= 28` entries per mode (narrow 64-bit GPU kernels). RTX 4090 campaign (`work/raw/n7-campaign-4090`, `v11`, `300 s` `Z_T` on `st7/kt7/wt7`, `240 s` `F2` + 2-adic ternary lifting on `ut7/uu7`; all independently verified `mismatches=0` with `fmm verify-struct <op> 7`):
* **`uu7` (7x7 upper x upper, naive 84, peeling from `uu6=50`: 78):** **65 exact ternary `Z_T` lifts of rank 74** (`1.85e9` F2 flips/s, `911/911` `general_mod4`; sparsest: [`results/uu7_r74_zt.scheme.txt`](results/uu7_r74_zt.scheme.txt), `rank=74`, `nnz=801`, `denominators=[1]`, `mismatches=0`) — **4 below peeling**, **10 below naive**.
* **`ut7` (7x7 `U U^T`, naive 84, peeling from `ut6=49`: 77):** **42 exact ternary `Z_T` lifts of rank 74** (`1.85e9` F2 flips/s, `1078/1078` `general_mod4`; sparsest: [`results/ut7_r74_zt.scheme.txt`](results/ut7_r74_zt.scheme.txt), `rank=74`, `nnz=912`, `denominators=[1]`, `mismatches=0`) — **3 below peeling**, **10 below naive**.
* **`kt7` (7x7 `K K^T`, naive 147, peeling from `kt6=55`: 112):** **rank 97 exact `Z_T`** (`1.16e9` `Z_T` flips/s; [`results/kt7_r97_zt.scheme.txt`](results/kt7_r97_zt.scheme.txt), `nnz=1086`, `denominators=[1]`, `mismatches=0`) — **15 below peeling**, **50 below naive**.
* **`st7` (7x7 `S S^T`, naive 196, conjecture `C(9,3) = 84` over Q):** `Z_T` reached **rank 100** (`1.06e9` flips/s; [`results/st7_r100_zt.scheme.txt`](results/st7_r100_zt.scheme.txt), `nnz=1047`). Warm-started F3 with `--probes 16` stalled at 98, while our 4-slot probe scaling + `kBurstPlus` (`--flags 41 --probes 8 --plus-denom 4 --pool-every 30`, 300 s on RTX 4090) broke cleanly through to **rank 93 over Q** with **16 exact rational lifts at rank 93** and 150 at rank 94 (all 16 rank-93 lifts independently verified `mismatches=0`; sparsest: [`results/st7_r93_q.scheme.txt`](results/st7_r93_q.scheme.txt), `rank=93`, `nnz=1085`, `mismatches=0`) — **103 below naive** and 9 from `C(9,3) = 84`.
* **`wt7` (7x7 `W W^T`, naive 196):** **rank 105 exact `Z_T`** (`1.09e9` `Z_T` flips/s; [`results/wt7_r105_zt.scheme.txt`](results/wt7_r105_zt.scheme.txt), `nnz=943`, `denominators=[1]`, `mismatches=0`) — **91 below naive**.

## Pioneer `n = 8` structured matrix products (`uu8`, `ut8`, `kt8`, `st8`, `wt8`, 2026-11-30)

All five `n = 8` formats (`36x36x36` or `28x28x36`) fit in our 128-bit `S64` wide signed GPU kernels (`S = 4..7`). Added `fmm block8 (uu|ut|st|kt|wt) (q|f3) DIAG4.txt XG4.txt [GT4.txt]` in `code/fmm/rs/structcheck.rs` to assemble exact `2x(4x4)` block warm starts from published ISSAC '26 `n = 4` schemes (`uu4=19, ut4=19, gt4=34, ug4=34, st4=20 Q, sg4=40, kt4=15, kg4=36, wt4=22, wg4=40`), then ran 60 s each on RTX 4070 Ti (`v11`, `--ring f3 --flags 105` = `kSettle|kSmem|kBurstPlus|kAutoProbe` + 3-adic Hensel lifting). All five independently verified `mismatches=0` with `fmm verify-struct <op> 8`:
* **`uu8` (8x8 `U V`, naive 120, `2x(4x4)` block 106, earlier naive-walk best 111):** `block8` gave exact integer rank 106 over Z ([`results/uu8_r106_z.scheme.txt`](results/uu8_r106_z.scheme.txt), `nnz=834`, `denominators=[1]`). Running 60 s of wide `F2` (`flags 31 --islands 8 --probes 32`) + 2-adic Hensel lifting from the `block8` F2 image broke strictly below 106 in 14.4 s (`6/6` `general_mod4` at rank 105), yielding an **exact `Z[1/3]` scheme of rank 105** ([`results/uu8_r105_q.scheme.txt`](results/uu8_r105_q.scheme.txt), `rank=105`, `nnz=1218`, `denominators=[1, 3]`, `mismatches=0`) — **1 below `2x(4x4)` block** and **15 below naive**.
* **`ut8` (8x8 `U U^T`, naive 120, `2x(4x4)` block 106, earlier naive-walk best 112):** `block8` gave exact integer rank 106 over Z ([`results/ut8_r106_z.scheme.txt`](results/ut8_r106_z.scheme.txt), `nnz=929`, `denominators=[1]`). Running 300 s of wide `F2` (`flags 31 --islands 8 --probes 32`, `1.44e9` flips/s) + 2-adic ternary lifting from the `block8` F2 image on RTX 4090 (`17/17` `general_mod4` at rank 105) broke strictly below 106 to an **exact ternary `Z_T` scheme of rank 105 over Z** ([`results/ut8_r105_zt.scheme.txt`](results/ut8_r105_zt.scheme.txt), `rank=105`, `nnz=1169`, `denominators=[1]`, `mismatches=0`) — **1 below `2x(4x4)` block** and **15 below naive**. All **5/5** structured `n = 8` formats (`uu8`, `ut8`, `kt8`, `st8`, `wt8`) are now strictly below their `2x(4x4)` block bounds over exact Z/Q.
* **`kt8` (8x8 `K K^T`, `28x28x36`, naive 224, `2x(4x4)` block 170):** 60 s `S64 F3` (`flags 105`) on 4070 Ti dropped to 18 lifts at rank 165 ([`results/kt8_r165_q.scheme.txt`](results/kt8_r165_q.scheme.txt)); 300 s with **`kSparseLam`** (`flags 233`, `576M` flips/s) on RTX 4090 plunged 8 more ranks to **205 exact rational lifts of rank 157 over Q** (345 total lifts; sparsest: [`results/kt8_r157_q.scheme.txt`](results/kt8_r157_q.scheme.txt), `rank=157`, `nnz=1477`, `mismatches=0`) — **13 below `2x(4x4)` block** and **67 below naive**.
* **`st8` (8x8 `S S^T`, `36x36x36`, naive 288, `2x(4x4)` block 188):** 60 s `S64 F3` (`flags 105`, `245M` flips/s) dropped 9 below block to 15 exact lifts at rank 179 ([`results/st8_r179_q.scheme.txt`](results/st8_r179_q.scheme.txt), `nnz=1826`, `19.5%` lift rate). Enabling **`kSparseLam`** (`flags 233`, commit `b75adda39`, preferring the sparser of `lam/-lam` in `F3` using the already-computed `c0/c1` registers) dropped another 5 ranks in 30 s to **48+ exact rational lifts of rank 174 over Q** at a **50% (48/96) lift rate** (2.6x higher than without `kSparseLam`; sparsest: [`results/st8_r174_q.scheme.txt`](results/st8_r174_q.scheme.txt), `rank=174`, `nnz=1641`, `mismatches=0`) — **14 below `2x(4x4)` block** and **114 below naive**. On `st7` (from 100, 60 s on 4070 Ti), `kSparseLam` (`flags 233`/`169`) reached F3 rank `96` (vs `99` for `flags 105`) while cutting resets by 21x–47x (`12.9k–28.1k` vs `604.5k`).
* **`wt8` (8x8 `W W^T`, `36x36x36`, naive 288, `2x(4x4)` block 192):** 60 s `S64 F3` (`flags 105`) on 4070 Ti dropped to 5 lifts at rank 189 ([`results/wt8_r189_q.scheme.txt`](results/wt8_r189_q.scheme.txt)); 300 s with **`kSparseLam`** (`flags 233`, `518M` flips/s) on RTX 4090 plunged 12 more ranks to 59 lifts at rank 177 ([`results/wt8_r177_q.scheme.txt`](results/wt8_r177_q.scheme.txt)), a second 300 s run reached F3 rank 176, and three short follow-ups on 4070 Ti stepped down to 175 ([`results/wt8_r175_q.scheme.txt`](results/wt8_r175_q.scheme.txt)), 174 ([`results/wt8_r174_q.scheme.txt`](results/wt8_r174_q.scheme.txt)), and **3 exact rational lifts of rank 173 over Q** (`10/10` `supp_mod9`; sparsest: [`results/wt8_r173_q.scheme.txt`](results/wt8_r173_q.scheme.txt), `rank=173`, `nnz=1864`, `mismatches=0`) — **19 below `2x(4x4)` block** and **115 below naive**.
* **`uu10` (10x10 `U V`, `55x55x55`, naive `C(12,3) = 220`):** generalizing `fmm block8` to `2x(5x5)` using published `uu5=32` and `ug5=63` produces a verified exact integer **rank-190 scheme over Z** ([`results/uu10_r190_z.scheme.txt`](results/uu10_r190_z.scheme.txt), `rank=190`, `nnz=2044`, `denominators=[1]`, `mismatches=0`) — **30 below naive**.
* **`ut10` (10x10 `U U^T`, `55x55x55`, naive `220`):** relaxing `Format::parse_struct` to `n <= 10` (still `<= 64` entries/mode) and assembling `2*ut5(32) + gt5(63) + ug5(63)` via `fmm block8 ut10` produces a verified exact integer **rank-190 scheme over Z** ([`results/ut10_r190_z.scheme.txt`](results/ut10_r190_z.scheme.txt), `rank=190`, `nnz=2091`, `denominators=[1]`, `mismatches=0`) — **30 below naive**.

## RTX 4090 `st6` descent-policy screen 5: `kBurstPlus` (`flags 41`) and `kAutoProbe` (`flags 73`, `105`) (2026-11-30)

Method: `code/descent_screen.sh` on RTX 4090 (`work/builds/cargo-v11`, same `st6` ZT-67 F3 start, `--walks 6144 --probes 16 --slack 8 --plateau 1000 --plus-denom 4 --pool-delta 2 --pool-every 30 --islands 1 --target 57`, 60 s cap, seeds 1–10). Data: [`results/summary-st6-descent-screen5-4090.jsonl`](results/summary-st6-descent-screen5-4090.jsonl).

| variant | flags | median | stuck at 63 | <= 60 | <= 58 | <= 57 | seeds 1–10 best rank |
|---|---|---:|---:|---:|---:|---:|---|
| `s8_pe30` (screen 2 ref) | `9` | **57.0** | **0/10** | **9/10** | **7/10** | **6/10** | (see screen 2) |
| `s8_pe30_bp` (`kBurstPlus`) | `41` | 61.0 | 4/10 | 5/10 | 3/10 | 1/10 | 63, 58, 57, 60, 63, 63, 60, 63, 58, 62 |
| `s8_pe30_ap` (`kAutoProbe`) | `73` | 63.0 | 8/10 | 1/10 | 0/10 | 0/10 | 63, 63, 63, 63, 63, 63, 63, 62, 63, 60 |
| `s8_pe30_bp_ap` | `105` | 63.0 | 7/10 | 3/10 | 1/10 | 1/10 | 59, 63, 63, 57, 63, 63, 63, 63, 60, 63 |

Measured finding and regime separation: on dense, low-rank `st6` (`S=3`, starting at 67), forcing `~0.4%` probe misses via `kAutoProbe` (`flags 73`/`105`) or multi-step burst pluses (`flags 41`) harms deep descent compared to clean `flags 9` (`6/10` rank 57, `0/10` stuck at 63). Conversely, on sparse high-rank block starts (`st8`, `kt8`, `wt8`, `ug6`, `gt6`), `kAutoProbe` + `kBurstPlus` breaks decoupled block boundaries rapidly — and adding **`kSparseLam`** (`flags` bit 7 = `128`) dramatically improves both descent and 3-adic lift rate (`50%` vs `19.5%` on `st8`, 21x–47x fewer resets on `st7`).

## RTX 4090 `st6` descent-policy screen 6 (`kSparseLam`) and simulated tempering (`kAnnealLam`, 2026-11-30)

Method: same 10-seed `st6` benchmark on RTX 4090 (`--walks 6144 --probes 16 --slack 8 --plateau 1000 --plus-denom 4 --pool-delta 2 --pool-every 30 --islands 1 --target 57`, 60 s cap). Data: [`results/summary-st6-descent-screen6-4090.jsonl`](results/summary-st6-descent-screen6-4090.jsonl).

| variant | flags | median | stuck at 63 | <= 60 | <= 58 | <= 57 | seeds 1–10 best rank |
|---|---|---:|---:|---:|---:|---:|---|
| `s8_pe30` (screen 2 ref) | `9` | **57.0** | **0/10** | **9/10** | **7/10** | **6/10** | (see screen 2) |
| `s8_pe30_sl` (`kSparseLam`) | `137` | 63.0 | 6/10 | 3/10 | 2/10 | 0/10 | 58, 60, 63, 63, 63, 58, 63, 63, 62, 63 |
| `s8_pe30_bp_sl` | `169` | 63.0 | 7/10 | 2/10 | 1/10 | 0/10 | 58, 63, 60, 63, 63, 63, 63, 63, 61, 63 |
| `s8_pe30_cyc_sl` | `141` | 62.5 | 5/10 | 0/10 | 0/10 | 0/10 | 63, 62, 63, 63, 61, 61, 63, 61, 62, 63 |

Diagnosis and new mechanism (**`kAnnealLam`**, `flags` bit 8 = `256` in `code/fmm/cuda/walk.cu`): always-on `kSparseLam` (`diff < 0`) pulls `st6` into the sparse rank-63 local minimum (`0/30` hit 57 vs `6/10` for unbiased `flags 9`). Combining `kSparseLam | kAnnealLam` (`flags 393 = 9 + 128 + 256`) implements state-dependent **simulated tempering**: at `rank == best` it *heats* (`diff > 0`, preferring denser non-cancelling `lam` to escape sparse traps), while at `rank > best` it *cools* (`diff < 0`, preferring sparse cancelling `lam` to condense and trigger rank reductions). While seed 1 on 4070 Ti hit rank 57 in 25.5 s, the controlled 10-seed RTX 4090 screen 7 ([`results/summary-st6-descent-screen7-4090.jsonl`](results/summary-st6-descent-screen7-4090.jsonl)) proved that `flags 393` still traps `8–9/10` seeds at rank 63 (`s8_pe30_anneal`: median 63.0, `0/10 <= 60`; `s16_pe30_anneal`: median 63.0, `1/10 <= 60`) and widening slack to `--slack 16` under `flags 9` (`s16_pe30`) drops rank-57 hits to `0/10` (`2/10 <= 58`, `6/10 <= 60`, median 60.0 vs 57.0 for `--slack 8`).

## Breakthrough mechanism: warp-parallel nearest-neighbor `do_plus()` (`kOverlapPlus`, `flags` bit 10 = `1024`, 2026-11-30)

Observation: standard `do_plus()` picks two uniformly random terms `(x, y)` while 31 of 32 warp lanes sit idle; on tight schemes, unrelated pairs have near-zero overlap and add dense noise. **`kOverlapPlus`** (`flags` bit 10 = `1024`, commit `56f5d173a` in `code/fmm/cuda/walk.cu`) broadcasts term `x`, has all 32 lanes inspect a random live slot in parallel, and selects partner `y` minimizing 3-mode Hamming/projective distance `d_a + d_b + d_c` across all 3 rings (`F2`/`Z_T`/`F3`), keeping random `(P, nP, nQ)` orientation for exploration (`72` regs, `7` blocks/SM on narrow F3 — zero occupancy drop).

Local RTX 4070 Ti screening on `st6` (`--walks 2880 --slack 8 --plateau 1000 --plus-denom 4 --pool-delta 2`, 60 s per run; baseline `flags 9` on 4070 Ti stalls at `63` on seeds 1–3):
* **`flags 1033` (`9 + kOverlapPlus`, 11 runs across `pe=30/10/5`, `probes=16/32`, `islands=1/8`):** **`0/11` stuck at rank 63**, **`11/11 <= 60` (100%)**, **`10/11 <= 58` (91%)**, and **`1/11` hit rank 57 (`52.6 s` with `--pool-every 5`)**; seed 4 skipped rank 63 completely (`65 -> 62 -> 60 -> 58` in `19.1 s` on the 4070 Ti).
* **`flags 1545` (`kOverlapPlus + kSparsePlus`, 4 runs):** `1/4 <= 58`, `2/4 <= 60`, `3x` more resets (`321k–614k` vs `93k–333k`), confirming that pairing structurally close terms (`kOverlapPlus`) while preserving random sign/mode orientation beats deterministic sparse sign selection.
* **Controlled 10-seed RTX 4090 `st6` screen 8** ([`results/summary-st6-descent-screen8-4090.jsonl`](results/summary-st6-descent-screen8-4090.jsonl), `--walks 6144 --slack 8 --plateau 1000 --plus-denom 4 --pool-delta 2 --target 57`, 60 s cap):
  * **`s8_pe30_ov` (`flags 1033`, `pe30`, `probes 16`):** **`9/10 <= 58`** (new all-time best `<= 58` rate, vs `7/10` for `flags 9`!), `9/10 <= 60`, `1/10` stuck at 63, `2/10` hit 57, median `58.0`.
  * **`s8_pe5_ov` (`flags 1033`, `pe5`, `probes 16`):** **`8/10 <= 58`**, `4/10` hit 57, `2/10` stuck at 63, median `58.0` (dominating `flags 9 pe5`'s `5/10` stuck at 63 and `3/10` rank 57).
  * **`s8_pe5_cyc_ov_p32` (`flags 1037`, `pe5`, `probes 32`):** `6/10 <= 58`, `4/10` hit 57, `4/10` stuck at 63, median `58.0`.
  * Interpretation: `kOverlapPlus` overwhelmingly wins the `67 -> 58` descent (`9/10 <= 58`), while pure random `do_plus()` (`flags 9`) converts `58 -> 57` more often (`6/7` vs `2/9` at `pe30`), directly motivating a stochastic hybrid (e.g. 50% `kOverlapPlus` + 50% random `do_plus()`).
* **Local 4070 Ti `kAllSlotOverlap` (`flags 3085`, 100% full-scheme scan, seeds 1–5):** `57 (56.9 s), 60, 59, 63, 61` (slower/weaker than 32-candidate `kOverlapPlus` `flags 1037` on seeds 6–10: `57 (32.2 s), 58, 58, 58, 63`), showing that stochastic 32-candidate sampling beats deterministic full-scheme nearest-neighbor selection.

## Lean 4 kernel certificates for the upper bounds (`fmm emit-lean`)

`fmm emit-lean OP N SCHEME.txt NAME` ([`../../code/fmm/rs/structcheck.rs`](../../code/fmm/rs/structcheck.rs)) writes a Lean 4 module (core library only, no Mathlib) for the `StructuredMM` library intended for github.com/hipotures/conjectures. Each rational term is scaled to integers, `c * U (x) V (x) W` with `c = D / (du dv dw)`, and the module states `IsScheme n kind tr dA dB dC D s`: indices in range and `sum c U(x)V(x)W = D * T` entrywise, where `T` is defined in `StructuredMM/Basic.lean` from the matrix definition alone (structured entry map `ent`, packed index `pk`, sums over `j`). The kernel checks it with `decide +kernel`.

First version (one `decide` over all entries): `kt6` 26 s / 6.6 GB, `st6` 53 s / 12.3 GB. Current version: one kernel lemma per output coordinate, combined by a `match` (peak memory down about 10x). Measured on the 4090 server (Lean 4.36.0, one core, one module at a time): `kt6` r57 26.7 s / 0.93 GB, `st6` r56 (D = 256) 58.1 s / 1.25 GB, `ut6` r49 46.9 s / 1.16 GB, `uu6` r50 49.2 s / 1.16 GB, `wt6` r68 (D = 200704) 67.3 s / 1.34 GB, `wt5` r41 13.8 s / 0.80 GB. `#print axioms`: `propext`, `Quot.sound` for the six `*_rank_le_*` theorems (from `omega`/`match`), none for `pk_bij_5/6`. Negative control: one coefficient of `st6` changed (32 -> 33) makes the kernel reject the lemmas of the two affected output coordinates. Published in github.com/hipotures/conjectures commits `a181e89`..`33ea1d7` (`lean/StructuredMM/`; draft paper, scheme files and a self-contained copy of the `fmm` source in `results/structured-matrix-products-n6/`). Koszul-Young bounds for the paper's Table 2 (same `fmm koszul-bound` defaults): ut6 30, uu6 30, wt6 35, kt6 26, wt5 24, ut5 21, kt5 17 (st5 24, st6 35 as above).
