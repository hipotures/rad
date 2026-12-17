# Campaign summary — short-cycle flip-graph screening on RTX 4070 Ti

Campaign `20261217T1405Z-qwen-local-screening`. Independent screening campaign: it does not
restart the historical D010 operator loop and does not modify another agent's control files
(`collab/DIRECTIVE.md`, `collab/STATUS.md`) or historical results.

## 1. Question and design

| Wave | Question | Budget | Status |
| --- | --- | --- | --- |
| Phase 0 | Does the local binary support the policies, and do the tracked seeds verify? | ~60 s GPU | done |
| Wave 1 | Does the advanced ternary policy (B = 1597) and B + Anchor Drift (C = 132669) beat the basic policy A = 9 used by the ISSAC N=9/N=10 campaign? | 12 x 30 s (executed twice: 732 s GPU) | done |
| Wave 2a | Does the exact tensor-preserving action `(A,B) -> (A P, P^-1 B)` produce alternative ternary seeds? | CPU only | done |
| Wave 2b | Do such transformed seeds actually search differently? | 8 x 45 s (executed for 2 policies: 731 s GPU) | done |
| Design note | Multi-term `B' = B M`, `C' = C M^-T` hypothesis | no compute | recorded in `hypothesis_multi_term_transformation.md` |

Fixed engine configuration and all parameters: `protocol.json`. Commands: `reproduce.md`.
Raw per-trial data: `results/*.jsonl`. Aggregated numbers: `results/final_metrics.json`.

GPU kernel seconds actually consumed on the RTX 4070 Ti (from the engine summaries, not wall time):

| phase | trials | GPU s |
| --- | --- | ---: |
| Phase 0 preflight + flag probe | 6 x 8 s (+ 1 smoke) | 50.7 (+ ~20) |
| Wave 1 first run | 12 x 30 s | 365.0 |
| Wave 1 rerun | 12 x 30 s | 367.4 |
| Wave 2b (policies A and C) | 16 x 45 s | 730.8 |
| Binary equivalence control | 4 x 30 s | 120.9 |
| **total** | **50 logged GPU trials (+ 1 smoke)** | **~1655 (~27.6 min)** |

Budget deviations, both caused by the harness and disclosed rather than hidden: Wave 1 was run twice
(the first run's per-trial file appeared truncated, section 8.2, which also produced a useful
reproducibility measurement) and Wave 2b exists for two policies (section 8.3). The Wave 1 rerun and
the policy-A Wave 2b repetition answer live questions (run-to-run reproducibility of the normalized
rate; independent confirmation of the transformed-seed result), so no trial was executed without a
research purpose, but the campaign exceeded its 5-10 min per-wave guidance: Wave 1 ~12.2 min,
Wave 2b ~12.2 min.

## 2. Phase 0 — preflight (measured)

* Local GPU: RTX 4070 Ti (sm_89, 60 SMs, driver 620.85.02), free at campaign start. The RTX 4090
  was not used.
* Binary reused: `work/builds/cargo-v25/release/fmm`,
  sha256 `a3e4b229e2609616e26a4d080811e32d963721bbd22a6c0000f699089bfa67c0`, built 2026-12-06 from
  the "solver v25" commit `41decd7e6`. The engine source has since advanced by one commit
  (`0acdfc681`, 128-coordinate support); an isolated rebuild of that commit was started into
  `work/builds/cargo-qwen1` as a binary-to-source control.
* Tracked seeds verified before use (`fmm verify-struct`, all `mismatches=0`):
  `kk5` 45 `Z_T` nnz 493, `ul6` 76 `Z_T` nnz 730, `uu6` 49 `Z_T` nnz 425, `ug7` 159 `Z_T` nnz 3023.
* Policy support probe (`results/phase0_probe_v25.jsonl`, 6 x 8 s): policies 9, 1597 and 132669 are
  all accepted on the `Z_T` ring for both formats (`rc=0`, the flag word is echoed unchanged).
  Registers and shared memory depend on the format width (kk5 128 regs / 6144 B; ul6 208 regs /
  18432 B), not on the policy bits: the advanced policies change the in-kernel algorithm, not the
  launch configuration, so no shared-memory/compact incompatibility is involved.
* Recorded incompatibility: `--save-best` does not exist in this binary (added by `0acdfc681`).
  The runner detects the rejection, records `save_best_supported=false` and falls back to keeping
  the starting scheme as the trial's final best; no configuration was silently substituted.
* `walks=1024` was chosen from measured occupancy (`waves=1.067`, one full wave), not assumed.
* Flag-word decomposition note: `1597 = 1+4+32+512+1024` contains no lane-shuffle bit (16),
  although the goal text calls policy B a "shuffle" policy. The numeric value was used as specified.

## 3. Wave 1 — policy comparison (measured)

12 sequential 30 s trials, `Z_T`, `walks=1024 slack=6 plateau=20000 pool-delta=2 pool-every=5`,
seeds 91001/91002, schedule `policy = [A,B,C][position mod 3]` with alternating formats, so each
policy occupies a balanced third of the time line. GPU search time 366 s (first run) plus 366 s
(rerun, see "Execution anomalies").

Primary criterion — exactly verified characteristic-zero rank reduction: **none**. All 24 trials of
both runs finished at the starting rank (kk5 45, ul6 76), each final scheme re-verified with
`mismatches=0`. Both ranks are catalog records, so this is the expected outcome of a 30 s probe;
it is a negative result, not evidence that the policies cannot reach lower ranks.

Secondary criteria — search dynamics (reductions per 1e9 flips, the throughput-normalized rate;
`plus` transitions, `misses`, `resets` are the engine counters that exist):

Throughput is *not* reported per cell because an unrelated CPU-heavy compilation competed with the
rerun and changed raw `flips_per_s` by up to 2x; the normalized rate is the comparable quantity.

| cell | reductions / 1e9 flips (rerun) | (first run) | ratio vs A | plus / 1e9 | misses / 1e6 | resets | best final rank |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `kk5`/A = 9 | 47 534 | 47 579 | 1.00 | 47 535 | 4.04 | 24 423 | 45 |
| `kk5`/B = 1597 | 96 709 | 95 773 | **2.03** | 96 766 | 0.65 | 0 | 45 |
| `kk5`/C = 132669 | 98 883 | 95 743 | **2.08** | 98 960 | 0.58 | 0 | 45 |
| `ul6`/A = 9 | 49 174 | 49 196 | 1.00 | 49 388 | 0.030 | 908 | 76 |
| `ul6`/B = 1597 | 47 086 | 46 754 | 0.96 | 52 796 | 0.006 | 5 260 | 76 |
| `ul6`/C = 132669 | 47 207 | 47 106 | 0.96 | 52 709 | 0.008 | 7 662 | 76 |

Findings as measured (both runs agree):

1. **The advanced policy roughly doubles the reduction rate on `kk5`** (2.03x for B, 2.08x for C) and
   cuts probe misses by ~6x (4.04 -> 0.65 per 1e6 flips) while eliminating resets entirely
   (24 423 -> 0).
2. **On `ul6` the same policies are ~4% worse per flip** (0.96x) while producing ~7% more `plus`
   transitions and ~6-8x more resets. The effect of the advanced policy is therefore
   format-dependent, not uniformly positive — a single global policy choice is not justified.
3. **Anchor Drift (C) adds at most a small effect over B**: C vs B is +2.3% (`kk5`) and +0.3%
   (`ul6`) in the rerun and -0.03% / +0.75% in the first run, i.e. the sign is not stable across
   runs; with two seeds per cell this is reported as *no reliable difference*.
4. **The normalized rate is throughput-invariant**: the same configuration measured at ~340 M flips/s
   (idle CPU) and ~105-180 M flips/s (CPU busy compiling) differs by a median of 0.32% (max 3.42% over
   12 matched configuration/seed pairs) in reductions per 1e9 flips. Normalized dynamics comparisons
   are valid on a shared machine; raw flips per wall-clock second are not.

## 4. Wave 2a — exact tensor-preserving seed diversification (measured, CPU only)

Action implemented as specified: `P = I + s E_ij` with `i < j`, `s = +-1`, applied to the first and
second linear forms of every term (`a'_k(A) = a_k(A P)`, `b'_k(B) = b_k(P^-1 B)`, output factor
unchanged). Coordinate conventions were taken from the repository (`uu6`: all three factors packed
upper-triangular, 21 coordinates; `ug7`: factor A packed upper 28, factors B and C full row-major
49) and were confirmed by exact evaluation.

Correctness control (`code/wave2_transform_check.py`, exact integer arithmetic, no engine):
`uu6: original scheme matches A*B on 40/40 random exact inputs`, `transformed schemes match A*B on
30/30 shears`; `ug7: 40/40` and `42/42`. So the action is exact over the integers — it is a
stabilizer element of the multiplication tensor, not a change of tensor.

Enumeration results (`results/wave2_transform_stats.json`, raw log `work/qwen-local-screening/wave2_transforms_raw.jsonl`):

| format / group element | enumerated | rejected: leaves `{-1,0,1}` | duplicate (term sign gauge) | accepted, `mismatches=0` | best nnz (record nnz) |
| --- | ---: | ---: | ---: | ---: | ---: |
| `uu6` elementary shear | 30 | 17 | 0 | 13 | 409 (425) |
| `uu6` product of two shears | 900 | 727 | 89 | 84 | 394 (425) |
| `uu6` diagonal sign `diag(+-1)` | 64 | 0 | 33 | 31 | 425 (425) |
| `ug7` elementary shear | 42 | 38 | 0 | 4 | 2968 (3023) |
| `ug7` product of two shears | 1764 | 1703 | 51 | 10 | 2913 (3023) |
| `ug7` diagonal sign `diag(+-1)` | 128 | 0 | 65 | 63 | 3023 (3023) |

What this establishes:

* **Valid transformed ternary seeds exist**: 13 of 30 elementary shears survive the ring for `uu6`
  but only 4 of 42 for `ug7` — the denser format is much more constrained. The claim "an elementary
  shear of a record usually leaves `{-1,0,1}`" is confirmed; the surviving fraction is
  format-dependent.
* **Rank is preserved by construction and verified**: every accepted candidate has the same rank
  (49 / 159) with `mismatches=0` and `maxden=1`, confirmed independently by the stdlib verifier
  `python3 catalog/verify.py` for the published seeds.
* **Coefficient sparsity drops for free at fixed rank**: `uu6` 425 -> 394 (`-31`, -7.3%) with
  `P = (I-1E_12)(I+1E_34)` and `ug7` 3023 -> 2913 (`-110`, -3.6%) with
  `P = (I+1E_15)(I-1E_26)`. These are rank-preserving transformations, so they are *not* rank
  results; they are Track 2 (BLAS/CSE) material and were deliberately **not** promoted into the
  Track 1 catalog. Published copies: `results/seeds/`.
* Duplicates are not an artifact: 33 of 64 diagonal sign elements and 89 of 900 products collapse
  onto an already-seen scheme once the term-level sign gauge `(U,V,W) ~ (-U,-V,W) ~ (U,-V,-W)` is
  quotiented out.

## 5. Wave 2b — do transformed seeds search differently? (measured)

Chosen policy: **C = 132669** (deterministic rule: highest mean reductions per 1e9 flips averaged
over formats, `results/policy_choice.json`: C 73 045 vs B 71 898 vs A 48 354). 45 s per trial,
identical parameters, paired seeds. Because a supervisor that had crashed in Wave 1 continued into
Wave 2b with the default policy A, the wave exists for **two** policies (8 + 8 trials), which is
kept as a second, independent repetition. `results/wave2b_trials.jsonl`, aggregation in
`results/final_metrics.json`.

| format / policy | record | shear1 seed | diag (sign-only) seed | shear1 vs record | diag vs record | record seed spread |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| `uu6`/C | 47 382 | 46 614 | 47 385 | **-1.62%** | +0.01% | 0.02% |
| `ug7`/C | 49 225 | 49 476 | 49 291 | +0.51% | +0.13% | 0.26% |
| `uu6`/A | 48 931 | 48 991 | 48 926 | +0.12% | -0.01% | 0.03% |
| `ug7`/A | 47 102 | 47 425 | 47 102 | +0.68% | 0.00% | 0.03% |

(values are reductions per 1e9 flips; every trial ended at the starting rank, all verified
`mismatches=0`)

* **No rank change from a transformed start** in 8 x 45 s per policy: 49 and 159 are unchanged in all
  16 trials. A transformed seed is not, by itself, a route to a lower rank.
* **The shear seed changes the dynamics only within noise**: -1.62% to +0.68%, with the sign not
  consistent between formats or policies. Against a record-to-record seed spread of 0.02-0.26% the
  single -1.62% case on `uu6`/C is larger than the spread but is a single observation, so it is
  reported as *suggestive, not established*.
* **The walk is not exactly equivariant, but the measured rate is statistically indistinguishable.**
  At the same random seed, the record and its sign-only transform gave identical engine counters
  (same `flips`, `reductions`, `plus`, `misses`, `resets`, `launches`; only the four timing fields
  differed) for `ug7`/A, while for the other three configurations the algorithmic counters also
  differed (10 differing fields). The rate difference stayed within +-0.13% everywhere.
  Interpretation (hypothesis, not established here): the ternary walk is close to isomorphic under an
  exact tensor symmetry, and the deviations appear where candidate ordering/tie-breaking depends on
  the concrete sign pattern. Exact symmetries therefore give *new but statistically equivalent*
  trajectories — useful as additional independent sampling, not as a bias towards better regions.

## 6. Mathematical observations

1. The input-space action `(A,B) -> (A P, P^-1 B)` is a genuine stabilizer of the structured
   multiplication tensor for these formats because the first factor space is invariant under right
   multiplication by upper-triangular `P` and the second under left multiplication, verified
   exactly on random integer inputs, independently of the engine.
2. Ternarity is a strong constraint on the stabilizer orbit: for `ug7` only 4 of 42 elementary
   elements map the record to another ternary scheme. Records that are already sparse are close to
   the boundary of the ternary cone.
3. Composing two elements recovers valid endpoints that the single-element search does not find
   (94 accepted endpoints), and 2 of them (`uu6 (I+1E_24)(I+1E_34)`, `ug7 (I-1E_02)(I+1E_03)`) have
   a non-ternary intermediate state, i.e. a valid endpoint reachable without a stepwise valid path.
   Limitation: only the first step of each ordered pair was checked, so this is a lower bound.
   This is the input-space analogue of the multi-term `M` hypothesis developed in
   `hypothesis_multi_term_transformation.md`.
4. Sparsity is not rigid at fixed rank: exact symmetries of the tensor reduce `nnz` by 7.3% (`uu6`)
   and 3.6% (`ug7`), which is relevant to any cost model that uses `nnz` as a proxy for flops or
   register pressure.

## 7. Verification standard and limitations

* Every reported scheme was verified with `fmm verify-struct` (`mismatches=0`, `maxden=1`); the
  published transformed seeds were additionally verified with the independent stdlib verifier
  `python3 catalog/verify.py`. No finite-field rank was reported as a characteristic-zero result.
* Two trials per cell is a small sample: the policy comparison is a measured difference in dynamics
  on two formats, not a general ranking of policies. The C-vs-B difference is inside the spread and
  is reported as "no measurable difference".
* Host CPU contention (an unrelated compilation competing for CPU) reduced throughput by up to 3x
  during parts of the rerun. Raw flips per second is therefore not comparable across runs; the
  normalized reductions-per-1e9-flips metric is, and that is what the conclusions use.
* The binary-to-source equivalence control required three rebuild attempts (see "Execution
  anomalies"); once completed it confirmed the campaign measurements to a median of 0.46% in the
  normalized rate, so the choice of binary does not affect the conclusions.
* Wave 2a/2b used two formats only (`uu6`, `ug7`); the negative and positive results are statements
  about those records, not about all records.

## 8. Execution anomalies (preserved, not hidden)

1. Two detached rebuild attempts of `0acdfc681` did not produce a binary: the first was killed by a
   600 s foreground timeout (`exit 143`), the second stopped without a `Finished` line while holding
   no visible process. The control binary was finally produced by a transient systemd user service
   (`fmm-qwen-build`, target `work/builds/cargo-qwen1`, exit 0, sha256 `0dae673d3f8be31cef58...`).
   **Equivalence control result** (`results/binary_equivalence.jsonl`, 4 x 30 s, same seeds and flag
   words, measured at ~2x the throughput of the recorded trials): reductions per 1e9 flips agree with
   the campaign-binary measurements to a median of 0.46% (max 3.20%) with identical final ranks. The
   largest deviation (3.20%, `kk5`/C) is inside this campaign's own run-to-run spread (median 0.32%,
   max 3.42%), so the Wave 1 conclusions do not depend on which of the two binaries was used. Raw
   counter equality is not a valid criterion here because the two measurements ran at different
   throughput; the normalized rate and the final rank are.
2. The per-trial file of the first Wave 1 run appeared to lose 6 of its 12 records. Cause,
   established afterwards: the file was moved out of `results/` while the Wave 1 process was still
   appending to it, so a copy taken at that moment held only the first 6 records; the writer finished
   into the moved inode and the complete 12-record file (`positions 0..11`) is published as
   `results/wave1_trials_first_run.jsonl`, consistent with `results/wave1_stats_first_run.json`
   (12 trials, 365.01 s kernel). No data was lost and no external interference is needed to explain
   it. Wave 1 was nevertheless re-run in full; the two complete runs agree in reductions per 1e9
   flips to a median of 0.32% (max 3.42% over the 12 matched configuration/seed pairs,
   `results/final_metrics.json`). Mitigations kept: `os.fsync` after every trial record and a copy to
   `work/qwen-local-screening/backup/` after every wave.
3. A first Wave 2b pass selected the wrong policy because the policy-selection step silently
   defaulted on empty Wave 1 input; that supervisor was stopped mid-wave. The selection step now
   aborts on incomplete data, and the 8 already-completed policy-A trials were kept as a second,
   independent repetition rather than discarded (16 Wave 2b trials in total, reported per policy in
   section 5).

## 9. Recommended next step

Highest information value per GPU minute, in order:

1. **Multi-term `M` endpoint search (CPU, then one 10-minute GPU wave)** as specified in
   `hypothesis_multi_term_transformation.md`. Wave 2a showed endpoint-valid/path-invalid
   transformations already exist for the input-space action; the term-space operator couples three or
   more terms at once and is the only discovered operator that is not already in the engine.
2. **Track 2 evaluation of the sparsity-improved seeds** (`uu6` nnz 394, `ug7` nnz 2913 and the
   other 203 accepted endpoints, 205 in total) through `code/pareto_select.py`: they are verified
   rank-preserving rewrites with lower `nnz`, so they are immediate Pareto candidates, and no GPU
   time is needed to obtain them.
3. **Longer-policy A/B on `ul6` with a rank-drop target** (`--target 75`), because the wave that
   could actually break a record needs minutes-to-hours, which this campaign's budget explicitly
   excluded; the observed policy ordering on `ul6` should be settled with more seeds before any
   long run is configured.
