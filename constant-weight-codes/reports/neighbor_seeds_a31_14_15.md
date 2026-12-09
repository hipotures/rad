# Neighbor seeds for A(31,14,15): analysis

Date: 2026-12-08. Input: `work/neighbor_seeds/a31_14_15/` (12 files written by `cwc seed-neighbor`,
not tracked; regenerate with the commands below). Reference: `seeds/a31_14_15_72.hex` (M=72, record).
Related runs: `work/runs/20261208T194522Z-mode-b-p3_soft_a31_14_15`, `work/runs/20261208T205043Z-mode-b-p3_soft_a31_14_15`.

## Question

Can neighbor-derived seeds (shorten/lengthen from adjacent table cells, then greedy-augmented to
M=73) give Mode B a better starting point for A(31,14,15) than the 72-word record?

## Inputs (what the 12 files are)

| Tag | Source | Operation | Valid base M | Augmented |
|---|---|---|---|---|
| `s0_b00`, `s0_b01` | A(32,14,15)=96 | shorten-0 at bit 0 / 1 | 51 | augM73 (+22 words) |
| `s1_b00`, `s1_b01` | A(32,14,16)=122 | shorten-1 at bit 0 / 1 | 61 | augM73 (+12) |
| `l0_p00`, `l0_p01` | A(30,14,15)=62 | lengthen-0, identity / one random permutation | 62 | augM73 (+11) |

## Measured results

All 12 files: 31-bit, weight 15, no duplicates. The 6 base files are valid codes (max overlap 8).

1. **Effective diversity is 3 seeds, not 6.** `l0_p01` is a coordinate permutation of `l0_p00` by
   construction. `b00`/`b01` pairs for s0 and s1 have identical word-overlap and column-overlap profiles
   (invariant check, not a formal isomorphism test). Every coordinate of the 96- and 122-word sources
   gives the same slice size, so `b00`/`b01` were chosen only by index order.
2. **Base codes are far from 72 and almost maximal** (exhaustive scan of all C(31,15)=300,540,195 words):

   | Code | M | Free words (E=0) | Max reachable by adding words | Best single-word E for +1 |
   |---|---|---|---|---|
   | record | 72 | 0 | 72 | 6 (12 words, at least 5 conflicting codewords) |
   | `l0` | 62 | 0 | 62 | 5 (720 words) |
   | `s0` | 51 | 0 | 51 | 1 (12 words) |
   | `s1` | 61 | 16 | **62** | 3 |

   The 16 free words for `s1` are all 15-subsets of the 16 columns of weight 30. They overlap each other
   in 14 positions, so only one can be added (61→62). The random greedy augmentation (128 samples per
   word) did not find one of them.
3. **Augmented M=73 seeds are very poor states.** Total excess E=94/95 (`l0`), 126/132 (`s1`), 204/197 (`s0`).
   Each added word has E between 5 and 12 against its base. Greedy deletion of the added words gives back exactly the
   base code, so no added word is compatible with all of its base.
4. **The GF(2) "out-of-hull" metric is vacuous for this target.** The record's affine hull has dim 30. That is
   the whole odd-weight coset, so every weight-15 word is "in hull" (`ooh=0` for every file and both
   runs). The hull-escape argument for neighbor seeds therefore does not apply to A(31,14,15).
5. **Mode B use (2 × 900 s, 768 islands, 8 cohorts):** neither run produced hits from neighbor cohorts.
   Best cohort E: `s1` 41 (stalled from second 5), `l0` 49, `s0` 58–61 (0 Snap-Back tries),
   orbit M62 seeds 43–46, from-scratch `greedy_pack` 59–60. Record-derived `melt_*` cohorts: best E=6.
   Overall best stayed at M=72, `isl_e_min=6`.

## Interpretation

- Measured: the neighbor cohorts did no better than the from-scratch greedy-pack cohort. They stayed
  about 35–55 excess units above the trivial "record + best single word" state (E=6).
- Inferred: the neighbor cohorts used about 3/8 of the islands (6/8 counting the orbit and greedy_pack cohorts)
  without producing a usable state. The bases are 10–21 words below the record. A shortened or lengthened
  structured code is not a nearby point of the A(31,14,15)=72 landscape.
- Measured: Mode B's best 73-word state (E=6) equals the exhaustive minimum for adding one word to the
  unchanged record. In these runs Mode B did not get below the trivial extension.

Confidence: high for items 1–4 (exact, exhaustive computations). Medium for item 5: there are only two short
runs, and the cohort share policy (PAWS) affects how many tries each cohort got.

## Recommendations

1. Remove the `nb_*augM73` and `greedy_pack` cohorts from A(31,14,15) Mode-B runs, or reduce their share to near 0.
   Give their island share to record-derived cohorts.
2. Do not use `ooh`/hull-escape as a novelty criterion when the seed hull is already full (dim = n-1 for
   constant odd weight). Use an equivalence-class or a distance-to-record measure instead.
3. If neighbor seeds are kept, augment them with an exhaustive minimum-E word choice (as in `ext_scan.c`)
   instead of 128 random samples. Also deduplicate slices by code invariants, not by index order.
4. The more informative target is the record itself: 12 words give E=6. Next, enumerate 2-word
   and k-word removal + re-add moves around those 12 words (D&R from this exact cavity).

## Reproduction

```bash
cd constant-weight-codes
# regenerate inputs (seed 42 is the CLI default; --top 2 matches the 2 slices per operation)
for spec in "32 14 15 seeds/a32_14_15_96.hex" "32 14 16 seeds/a32_14_16_122.hex" "30 14 15 seeds/a30_14_15_62.hex"; do
  set -- $spec
  ./target/release/cwc seed-neighbor --n 31 --d 14 --w 15 --target-m 73 --from-n $1 --from-d $2 --from-w $3 \
    --from $4 --ref-seed seeds/a31_14_15_72.hex --top 2 --out-dir work/neighbor_seeds/a31_14_15
done
python3 scripts/analysis/neighbor_seed_stats.py work/neighbor_seeds/a31_14_15 seeds/a31_14_15_72.hex
gcc -O3 -march=native -fopenmp scripts/analysis/ext_scan.c -o work/ext_scan
OMP_NUM_THREADS=8 work/ext_scan seeds/a31_14_15_72.hex work/neighbor_seeds/a31_14_15/nb_a31_14_15_{l0_p00_M62,s0_b00_M51,s1_b00_M61}.hex
gcc -O3 -march=native scripts/analysis/free_words.c -o work/free_words
work/free_words work/neighbor_seeds/a31_14_15/nb_a31_14_15_s1_b00_M61.hex
```

The exact generation command is not recorded with the files. The commands above were checked on 2026-12-08.
The deterministic files (`s0_b00_M51`, `s0_b01_M51`, `s1_b00_M61`, `s1_b01_M61`, `l0_p00_M62`) reproduce
byte-for-byte. The RNG-dependent files (`l0_p01_M62` and all `augM73`) do **not** match with `--seed 42`,
so the original run used another seed that was not recorded. Equivalent but not identical files are
obtained, and items 1-4 above do not depend on the RNG for the base codes. The scan takes about 6 s for
4 codes on 8 threads.

## Follow-up: verification of commit f0fd5c189 (2026-12-08)

Commit `f0fd5c189` adds a GPU min-E cavity scanner, `cwc cavity`, the Mode-B `--init-mode cavity` option, dist-hist novelty and ML/UCB changes.

- **GPU cavity scanner: PASS.** It matches the CPU exhaustive scan (`scripts/analysis/ext_scan.c`) on all four codes:
  record E_min=6 (12 words), `l0` 5 (720; 30,180 with E<=6), `s0` 1 (12; 168 with E<=2), `s1` 0 (16).
  `cargo test --release --lib`: 16/16 tests pass.
- **`cwc cavity` off-by-one: FAIL.** `rs/cavity.rs:319` passes `k_for_m = M - |valid_base|` to
  `solve_snap_back_budgeted`. In that function, `upgrade` has k words and the alternatives have k-1 words.
  As a result, size-M codes are saved and announced as NEW_RECORD, every size-M alternative is dropped
  (`full.len() != base_m`), and M+1 is never searched. Measured over 20 s from the `l0` M=62 base:
  the original code wrote 7,853 false "records" (all M=62, VERIFIED as codes, sharing 59 words with the base),
  with `distinct_m_codes=1`. Patched to `job.k_for_m + 1`, it found 9 genuine M=63 codes (verify_cwc VERIFIED)
  and 2,244 basins (1,780 distinct dist-hists). On the 72-word record, both versions found nothing
  in 20 s (about 2,800 BBMC jobs, `r` up to 12).
- **UCB damping has no effect on behavior.** `arm_shares()` is used only for telemetry, and `score_candidate()` is never called.
  Island-to-cohort assignment stays static (`group_idx % n_cohorts`).
- **Minor:** `scan_min_e_cavities` takes E_min from a probe that may have overflowed. Callers also ignore
  `overflowed`, so a truncated set of cavity words (in arbitrary order) can be used silently.
  The `cwc cavity` out-dir receives about 90 basin files/s on non-record bases, which is an inode risk on long runs.
- Not exercised: a live Mode-B `--init-mode cavity` run. The GPU was in use by another job.

## Follow-up 2: verification of fix commit 951b879ec (2026-12-08)

The checks below build HEAD in an isolated target dir. `cargo test --release --lib`: 16/16 pass.

- **k+1 fix: PASS.** Upgrades are now M+1 (s0 base: 64 VERIFIED M=52 records, stopped by the 64-record cap).
  Alternative size-M codes now feed the basin frontier (`l0`: about 3,000 distinct M codes in 30 s).
- **Inode caps: PASS.** The basin-file cap is 64, plus a few `dropped_e` saves (64-66 observed). The same-M record cap is 64.
- **Overflow-safe `scan_min_e_cavities`: PASS on the tested paths.** E_min stays exact (`l0` 5/720, `s0` 1/12, record 6/12).
  When E_min+slack overflows, the scan falls back to the E_min words only.
- **Mode-B live ML routing:** `arm_shares` now orders the Snap-Back prefetch (pass 2), and `score_candidate` orders BBMC jobs.
  GPU island allocation per cohort is still static. All `extra_ks` holes are now GPU-scanned before dispatch,
  so the ones that do not fit the queue are scanned and then dropped.
- **Search-yield regression (measured), with its cause identified.** From the `l0` M=62 base:
  - fixed HEAD: 0 M=63 hits in 6 runs × 30 s (seeds 42/7/11, slack 1/2, max-cavities 256/1024/4096);
  - f0fd5c189 + k+1-only patch: 9 hits per 30 s, reproducibly;
  - HEAD + shuffle of same-E cavity groups also in pass 0 (`rs/cavity.rs:626`, drop `pass > 0`): 12/8/9 hits for seeds 42/7/11.

  Cause: pass 0 attacks the first 64 E_min cavities sorted by word value. This is a deterministic, coordinate-biased subset,
  and the basin frontier rarely revisits the seed. The old overflow bug happened to supply a random subset instead.
  On the 72-word record, no version found anything in 20 s.

## Follow-up 3: verification of the uncommitted pass-0 shuffle fix (2026-12-08)

These checks used a working-tree snapshot on top of 43f236468, with sha256 prefixes of `rs/cavity.rs` and `rs/mode_b.rs` = e47f35b5d6ea ea6bfb22c3dd .
The fix shuffles each equal-E cavity group before truncating to `max_cavities_per_basin` and in every pass, pass 0 included.
The pair pool now uses the shuffled list. Mode B adds a cap on queued Snap-Back jobs (`inflight + ready >= 2*workers + 2`).
`cargo test --release --lib`: 16/16 pass.

- `l0` M=62 base, 30 s: M=63 found for seeds 42, 7 and 11, with 1, 7 and 12 records (VERIFIED).
  Without the fix, the same setup found 0 in 6 runs. The regression from Follow-up 2 is resolved.
- 72-word record, 20 s: no M=73 and no new basins. This matches every earlier version.
- Mode B `--init-mode cavity`, 256 islands, 60 s: no deadlock (1,188 Snap-Back jobs submitted and completed).
  All four cohorts reached best E=6, compared with E 41-61 for the earlier neighbor cohorts. There were no novel hits.

## Follow-up 4: rigidity of the 72-word record with the fixed `cwc cavity` (2026-12-09)

Run `work/runs/20261209T061923Z-cavity-p6_rigid_a31`: production binary at dfe850125, with
`--e-slack 1 --r-list 0,4,8,12,16,20,22 --workers 12 --seconds 180`.

- Measured: 345,898 Mode-A scans and 168,250 BBMC solves, with 3.0 % timeouts, 8 jobs too large and 0 % scan overflow.
  It found 1 distinct M-code and 1 dist-hist. E_min stayed at 6 and nothing was saved.
- Conclusion within this search model: no other 72-word code containing any of the 396 cavity words with E<=7
  was reachable by removing N(x) plus up to 22 ranked or sampled shell words. About 97 % of the BBMC solves finished within budget.
  The 72-word record is locally rigid at this radius. This confirms the earlier runs made before the fixes.
- Not covered: cavity words with E>=8; shells outside the ranked/sampled pools; r>22; the 3 % of holes that timed out.
- Next: an upward ladder (iterated `cwc cavity` from the `l0` M=62 and `s0` M=51 bases). It measures whether the tool can reach 72
  from a different structure at all, which is the only way to interpret the absence of 73.

## Follow-up 5: upward cavity ladder from `l0` M=62 (2026-12-09)

Run: `scripts/analysis/ladder_cavity.sh <l0_p00_M62> l0_s7 7 60` (seed 7, 60 s per rung, single path; each rung takes
the first M+1 record by file name). Output is in `work/ladder/l0_s7/`. Dashboard runs: `20261209T0630..0633Z-cavity-l0_s7_M6{2,3,4}`.

| Rung | Seed E_min (count) | BBMC solves (timeouts) | Distinct M-codes | Best basin E_min | M+1 records |
|---|---|---|---|---|---|
| 62 | 5 (720) | 2,330 (43) | 6,673 | 1 | 11 x M=63 |
| 63 | 4 (1) | 32,254 (3) | 4,639 | 1 | 44 x M=64 |
| 64 | 4 (1) | 70,373 (0) | 1,107 | 3 | 0 |

- Measured: the ladder climbed 62 -> 63 -> 64 and stopped. The top code is VERIFIED M=64 and shares 33/64 words with the `l0` start.
  On the M=64 rung, BBMC never timed out and the best basin reached only E_min=3.
- Inference (low-moderate confidence: one seed, one path, 60 s per rung): along this path the tool reaches about 64, 8 below the
  record. So the absence of 73 around the record does not by itself show that 72 is optimal.
- Not yet discriminated: whether the stop comes from the 60 s budget, from the arbitrary choice of one of the 44 M=64 codes,
  or from a real ceiling of the one-word cavity move. Next: rerun rung 64 with 300 s, and run 120 s from 4-8 other
  M=64 codes in `work/ladder/l0_s7/M63/records/`. The `s0` M=51 ladder has not been run.
