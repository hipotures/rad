# Goal — Short-Cycle Flip Graph Screening on RTX 4070 Ti

## Brief (2026-12-17)

Independent, short-cycle experimental campaign on the local workstation (NVIDIA RTX 4070 Ti).
The objective is not to brute-force a rank record but to measure **which search strategies
produce useful information** and raise the probability of finding lower-rank
characteristic-zero decompositions with the existing FMM engine. Results are published for an
external research coordinator to formulate follow-up goals.

## Objective

1. **Wave 1 — Search policy comparison.** Does the advanced ternary search policy
   (shuffle/burst/sparse/overlap, and that policy plus Anchor Drift) beat the basic policy
   `flags=9` used by the most recent ISSAC N=9/N=10 campaign, measured by exactly verified
   characteristic-zero rank reduction and by normalized search dynamics?
2. **Wave 2 — Tensor-preserving seed diversification.** Can exact tensor-preserving
   (stabilizer) transformations of a verified ternary record produce alternative starting
   schemes that remain in `{-1,0,1}` and behave differently under the same ternary heuristics?
3. Record the multi-term `B' = B M`, `C' = C M^-T` hypothesis as a design note for future work.

## Constraints

- Local RTX 4070 Ti only. The remote RTX 4090 is serving the language model and is **not** used.
- Each wave consumes ~5-10 minutes of GPU time (compilation excluded). No multi-hour searches.
- Short, independently interpretable waves; no repeated identical configuration with new seeds
  unless a defined research question requires it.
- Strictly separate: finite-field rank, exactly verified characteristic-zero rank,
  rank-preserving transformations, coefficient sparsity, numerical observation, proved statement.
- A lower finite-field rank is never reported as a characteristic-zero improvement.
- The historical D010 operator campaign is not restarted; no other agent's control files
  (`collab/DIRECTIVE.md`, `collab/STATUS.md`) are edited.

## Experimental design constants

- Ring: `Z_T` (`{-1,0,+1}`), seeded runs from tracked verified records.
- Identical walk parameters across policies: `--walks 1024 --slack 6 --plateau 20000
  --pool-delta 2 --pool-every 5`, 30 s per trial, trials run sequentially in a balanced,
  time-spread schedule (see `code/wave1_policy_compare.sh`).
- Fixed seeds per trial, recorded in `results/wave1_trials.jsonl`.

## Success criteria

- Primary: an exactly verified characteristic-zero rank reduction (`mismatches=0`).
- Secondary: measurable differences in search dynamics (reductions per 1e9 flips, plus
  transitions, misses, resets) or in the existence of valid transformed ternary seeds.
- A negative result is a valid and preserved outcome.

## Completion criteria

- Phase 0 preflight recorded (binary, source revision, flag support matrix, seed verification,
  GPU smoke).
- Wave 1 and Wave 2 executed within budget with per-wave compact summaries in `waves.jsonl`
  and narrative in `summary.md`.
- Verified improved schemes promoted by the established procedure, or the absence recorded.
- Durable artifacts committed and pushed to `origin/main`.
