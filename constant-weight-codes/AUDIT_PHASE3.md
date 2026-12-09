# Independent Zero-Trust Audit — constant-weight-codes, Phase 3 + `cwc-dash`

- Date: 2026-12-09
- Audited revision: `2a0bc33ff4a5126e62210e30caaf088193e484c6` (branch `main`, clean tree).
- Scope:
  - `rs/*` (15 modules, ~16.8 kLOC), `cuda/{mode_b.cu,cwc_gpu.cu}`, `build.rs`, `.cargo/config.toml`, `scripts/verify_cwc.py`;
  - the standalone `dashboard/` crate (Rust sources, tests and `assets/js`).
- Rules followed:
  - No project source, build, config, script, seed or ignore file was modified. Nothing was committed or pushed. This report is the only file written in the project tree.
  - All binaries were built into a session scratchpad under `/tmp/claude-1000/.../audit3/` (`--target-dir`, `TMPDIR`). All run outputs, checkpoints, profiles, records and the dashboard DB went there too. `work/` was only read: `work/triage/Andw.html` was used as parser input.
- Pre-flight check:
  - GPU: 0 % utilization, 1 MiB used, no `cwc`, `nsys` or `ncu` process running.
  - One pre-existing `cwc-dash` (the operator's live dashboard on `:8788`, 0.3 % CPU, no GPU context) was left running on purpose. It does not touch the GPU and is user-owned. The overhead test below used a separate scratch `cwc-dash` instance on `127.0.0.1:8799`.
- Hardware and toolchain:
  - AMD Ryzen 9 7950X3D (16 cores, 62 GiB), NVIDIA RTX 4090 (driver 615.71.09), `sm_89`.
  - CUDA 13.4.3, from the toolkit path `build.rs` defaults to. rustc 1.100.1.
- Binaries:

  | Binary | SHA-256 | Notes |
  |---|---|---|
  | `cwc`, fresh scratch build of this revision | `3ed0f2aae37e0a9ac37213eb259b63dc25e6c0d24c217733f40bbae0064ea332` | Every measurement below uses this build. |
  | Shipped `target/release/cwc` | `bc1d2c07a6c00f55681609f4953e7badf421187893d9bb6efa34d3458f4a899b` | Built 2026-12-08 22:48. Its bytes differ from the fresh build, so it was not used. |
  | `cwc-dash`, scratch build | `838192f931b3857f2224eed43dbfdec7c26322bc9a1e8ba7cfedc47b8cbe9982` | |

---

## 1. Executive verdict

| Area | Verdict | One-line reason |
|---|---|---|
| (a) Mathematical correctness & result soundness | **PASS-with-fixes** | See "Area (a)" below the table. |
| (b) Concurrency, memory, signal & checkpoint integrity | **PASS-with-fixes** | See "Area (b)" below the table. |
| (c) Algorithmic health & search efficiency | **PASS-with-fixes** | See "Area (c)" below the table. |
| (d) Hardware optimality & microbenchmark performance | **PASS** | See "Area (d)" below the table. |
| (e) `cwc-dash` & telemetry decoupling | **PASS** | See "Area (e)" below the table. |

Area (a) details:
- Emitted codes: **1,169 / 1,169** codes from `mode-b`, `dr`, `seed-neighbor` (unaugmented), `orbit-search` and `prepare-submission` pass both `verify_cwc.py` and an independent checker.
- Exactness checks:
  - BBMC snap-back: exact on 96 constant-weight instances against Bron–Kerbosch.
  - Orbit groups: 16 subgroup constructions are closed and of the exact order.
  - Orbit enumeration and compatibility graphs: exact on 54 brute-force cases.
  - Weighted BBMC: optimal on all solvable cases. Weighted Tabu always returned valid codes.
- Defects found:
  - The PT exchange is **not** detailed-balanced for the margin (×16 soft) and PAWS ladders (**M-1**).
  - `seed-neighbor` silently defaults `--target-m 442` for every target (**M-2**).

Area (b) details:
- Clean:
  - No CUDA race found.
  - The async stream ordering is sound.
  - SIGINT exit latency is **0.11 s** (D&R with 5 s BBMC budgets) and **0.16 s** (Mode B). N1 is fixed.
  - Resume stays within `--seconds`.
  - All 14 corruption, truncation and trailing-byte cases and 5 mismatch cases were rejected.
  - Bit-exact GPU resume passes.
- Defect: PT ladder order, `pt_t_scale` and ML controller state are **not checkpointed**, so a resumed run pairs non-adjacent temperatures (**M-3**).

Area (c) details:
- Greedy augmentation misses free words: E = 11 added where E = 0 words exist (**M-4**).
- Hull escape is vacuous on A(31,14,15), so D&R `--prefer-escape` silently does nothing (**L-4**).
- PAWS weights reset on every kernel launch (**L-5**).
- 50 % of islands have not improved for ≥ 204 k steps, and the E p90 is 1,723 versus a minimum of 5.

Area (d) details:
- Union GPU busy: **99.05 %** on A(32,12,13) and **97.61 %** on A(31,14,15).
- Scan kernels overlap the Mode B kernel by **99.7 %**.
- Kernel resources: 0 spills, 40 registers, one exact full wave at 768 islands.
- Shared-memory bank conflicts are 3·10⁻⁶ of wavefronts.
- The binary uses hardware `popcnt`/`vpopcnt`.
- The program's own `gpu_busy_pct` and `host_gap_ms` metrics are wrong (they sum overlapping streams, clamped to 100 %, **L-2**).

Area (e) details:
- Mode B throughput change with telemetry on, live polling and a mid-run SIGKILL of `cwc-dash`: **−0.36 %** (noise).
- `cwc-dash`: 1.7 % of one core, 21.5 MB RSS.
- API p50: snapshot 2.5 ms, diff 0.35 ms.
- The root `Cargo.lock` contains only `cwc`.
- Minor tailer edge cases (**L-7**).

No CRITICAL or HIGH findings. Four MEDIUM, eight LOW and four informational items follow.

---

## 2. Findings ranked by severity

### M-1 (MEDIUM): PT replica exchange uses the wrong energy and temperature scale for margin/PAWS ladders, and the "exact detailed balance" claim is false

- **Where:**
  - Swap: `rs/mode_b.rs:1709-1737`, using `pt_accept_prob` (`rs/mode_b.rs:846-856`) with `e = cur_strict_e` and `t = temp_base`.
  - Kernel objective: `cuda/mode_b.cu:340-349`. Soft penalty = strict × 16 + `margin_w` at `o == max_ov` when the margin is enabled.
  - Kernel moves:
    - Gumbel soft-min at temperature 0.5·T (`cuda/mode_b.cu:595-603`),
    - then a Metropolis test on `dsoft` at T (`:624-633`),
    - plus tabu (`:588`) and aspiration (`:591`).
  - Ladder regimes: `rs/mode_b.rs:1332-1338`.
    - Regime 2 uses `margin_w = 1`, so the ×16 scale applies.
    - Regime 3 uses PAWS: `64 << 16`, dynamic weights.
- **Defect:**
  - For regime-2 ladders the kernel samples with factor `exp(-ΔE_soft/T)`, where `E_soft ≈ 16·E_strict + #kissing pairs`. The exchange instead uses `exp((β_a-β_b)(E_strict,a-E_strict,b))`, so the exponent is about 16× too small. Swaps are far too permissive.
  - For regime-3 (PAWS) ladders the objective is non-stationary, because weights change every 64 steps.
  - In all regimes the chain itself (Gumbel selection, then Metropolis, then tabu and aspiration) is not a Metropolis–Hastings chain targeting `exp(-E/T)`.
  - PT is therefore a useful heuristic, but the comments ("exact detailed balance", `mode_b.rs:1331`, `:1347`) and the unit test `parallel_tempering_metropolis_exact_detailed_balance` overstate it. The test only re-evaluates the formula, so it is tautological.
- **Reproduction:**
  - Code inspection.
  - The rung acceptance on A(32,12,13) is 40–61 % per rung (`sz32a`), aggregated across all four regimes. The runtime does not separate the regime-2 rate.
- **Impact:** PT mixing statistics and Robbins–Monro tuning (`:1741-1759`) are driven by a mixture of inconsistent Hamiltonians. The tuner then rescales every ladder by one global factor.
- **Fix:**
  1. Track the soft energy on the GPU: add `cur_soft_e` to `ModeBIslandMeta`, using the reserved padding, and update it in Step C. Use it for exchanges in margin ladders.
  2. Exclude PAWS ladders from PT, or freeze their weights between exchanges.
  3. Tune `pt_t_scale` per regime.
  4. Reword the claims as "Metropolis replica exchange (heuristic for non-Boltzmann move kernels)".

### M-2 (MEDIUM): `seed-neighbor` defaults `--target-m` to 442 for every target

- **Where:** `rs/main.rs:1509` (`let mut target_m = 442usize;`). The `--ref-seed` size is never used to derive it.
- **Reproduction:**

  ```
  cwc seed-neighbor --n 31 --d 14 --w 15 --from seeds/a32_14_15_96.hex --from-n 32 --from-d 14 --from-w 15 \
      --ref-seed seeds/a31_14_15_72.hex --top 3 --augment --seed 7 --out-dir <scratch>
  ```

  - Output: `target_m=442`, files `nb_a31_14_15_s0_b0{0,1,2}_augM442.hex`.
  - Those files hold 442 words (6.1× the A(31,14,15) record of 72, 2.4× its upper bound of 183). They fail `verify_cwc.py`, as expected for augmented seeds. They are presented as Mode B extra seeds for M=442.
- **Impact:** Unless the operator remembers `--target-m`, every non-A(32,12,13) neighbor campaign gets cohorts initialised at an absurd M. Earlier campaigns passed `--target-m 73` explicitly.
- **Fix:**
  - Default `target_m = ref_seed.len() + 1`.
  - Require `--target-m` when there is no `--ref-seed`.
  - Reject `target_m` above the Johnson bound or above the Brouwer upper bound (UB) when available.

### M-3 (MEDIUM): PT ladder permutation, `pt_phase`, `pt_t_scale` and ML controller state are not checkpointed

- **Where:**
  - Ladders are built as the identity `lid*pt_rungs + r` at `rs/mode_b.rs:1089-1091`, then mutated by `ladder.swap` at `:1733`.
  - `ModeBCheckpoint` (`rs/checkpoint.rs:394-432`) stores the island `meta` (permuted `temp_base`) but not `ladders`, `pt_phase` or `ml_ctrl`. A grep for `ladder|pt_t_scale|ml_ctrl` in `checkpoint.rs` returns nothing.
- **Impact after `--resume`:**
  - Ladders are rebuilt as the identity while temperatures stay permuted. Adjacent ladder slots no longer hold adjacent temperatures, so PT attempts swaps between arbitrary rungs. That is still a valid Metropolis pair, but acceptance and mixing are far lower, and `pt_rung_acc` is attributed to the wrong rungs.
  - `pt_t_scale` restarts at 1.0 while the stored temperatures are already scaled. The `[0.40, 2.50]` clamp in `ml_ctrl.rs:778` is then applied relative to a wrong baseline, so repeated resumes can push temperatures outside the intended range, bounded only by the `[0.02, 40]` clamp.
  - UCB arm statistics restart from zero.
- **Reproduction:**
  - Code inspection.
  - Resume works (`mbres`: wall 4.24 s for `--seconds 4`), but nothing reconstructs the ladder order.
- **Fix:**
  - Either persist `ladders`, `pt_phase`, `pt_t_scale` and the bandit arms in the v2 body (bump to v3),
  - or rebuild each ladder by sorting its islands by `temp_base` on resume. That is cheap and needs no format change.

### M-4 (MEDIUM): Neighbor-seed augmentation and greedy packing ignore exact free and low-E words

- **Where:** `rs/neighbor.rs:227-267`. The fill loop draws 32 random weight-w words per slot and keeps the lowest-E one. It is used by `seed-neighbor --augment`, the Mode B `greedy_pack` cohort and sub-record climb injections (`rs/mode_b.rs:1777`).
- **Evidence:**
  - The shorten-1 slice of A(32,14,16)=122 is a valid M=61 A(31,14,15) code with 16 exactly free words (E=0), measured earlier with the exhaustive CPU scanner and GPU cavity-scanner parity in `reports/neighbor_seeds_a31_14_15.md`.
  - `greedy_augment_to_target(s1, M=61 → 62, samples=32)` added a word with **E = 11** (independent harness, section 5).
  - Random sampling hits one of 16 free words among C(31,15) = 300,540,195 with probability ≈ 1.7·10⁻⁶ per draw.
- **Impact:**
  - Augmented seeds start at E=94–204 (previous report), although the base codes plus the exact cavity ranking would give E within a few units of the minimum.
  - In earlier Mode B runs the neighbor cohorts stalled at E 41–61, which is algorithmically wasted GPU time.
- **Fix:** Fill from `GpuScanner::scan_min_e_cavities` / `scan_cavities` (already exact and verified):
  1. Add E=0 words greedily as a clique.
  2. Add the lowest-E cavities next.
  3. Fall back to random sampling only when both are exhausted.

### L-1 (LOW): CPU-only build (`--no-default-features`) does not compile

- **Reproduction:** Build a crate depending on `cwc` with `default-features = false`. It fails with three `E0432` errors: `unresolved import crate::gpu::GpuScanner` at `rs/cavity.rs:20`, `rs/dr.rs:12` and `rs/mode_b.rs:19`. `GpuScanner` is `#[cfg(feature = "gpu")]` (`rs/gpu.rs:213`).
- **Impact:** `build.rs:115-118` tells the user to "build with --no-default-features" when nvcc is missing. That path is dead.
- **Fix:** Gate `cavity`, `dr` and `mode_b` (or their GPU-dependent items) behind `cfg(feature = "gpu")`, and add a CI `cargo check --no-default-features`.

### L-2 (LOW): Reported `gpu_busy_pct` and `host_gap_ms` are invalid under the async overlap pipeline

- **Where:**
  - `gpu_pct = (gpu_modeb_ms + gpu_scan_ms)/elapsed` at `rs/mode_b.rs:2639`. Clamped to 100 at `:2822-2823`.
  - `host_gap = (dt_ms − (d_modeb + d_scan)).max(0)` at `:2543`, `:2846`.
- **Measured (nsys, 5 s windows):**

  | Target | Naive sum of kernel time / window | Union of kernels + memcpy | Inter-kernel host gap |
  |---|---|---|---|
  | A(32,12,13) | 143 % | 99.08 % | p50 0.55 ms, sum 1.07 % of the window |
  | A(31,14,15) | 122.7 % | 97.66 % | p50 0.54 ms, sum 2.48 % |

  - The program reports `gpu_busy_pct = 100.0` in every run and `host_gap_ms = 0.0`.
- **Impact:** The dashboard's GPU-busy and host-gap panels carry no information. Any optimisation decision based on them is blind.
- **Fix:** Measure the Mode B kernel only, via the `ev_start`/`ev_stop` it already has, and report `host_gap = wall − Σ(modeb kernel)`. Report the scan stream as a separate overlap figure.

### L-3 (LOW): `shorten_0`/`shorten_1` deduplicate only by exact hash, so seeds are isomorphic copies

- **Where:** `rs/neighbor.rs:74-90`, `:116-132`.
- **Evidence (harness, section 5):**
  - All 32 shorten-0 slices of A(32,14,15)=96 (M=51) share one isomorphism invariant (distance histogram plus sorted column weights).
  - The same holds for all 32 shorten-1 slices (M=61).
  - `--top 3` therefore emits three copies of the same seed under different coordinates. This is consistent with the earlier "3 effective seeds, not 6" result.
- **Fix:** Dedupe on an isomorphism invariant, at minimum the (distance histogram, sorted column weights, sorted per-word overlap profile). Keep one slice per class.

### L-4 (LOW): Escape metrics are vacuous when `hull_dim == n − 1`; D&R has no fallback

- **Why:** For odd w every codeword has odd parity, so the affine hull is contained in a parity coset of dimension n − 1. A(31,14,15) has `hull_dim = 30`, so `out_of_hull ≡ 0` for every code.
- **Mode B:** handles this case (`hull_is_full`, `rs/mode_b.rs:1591`, `:2239`, `:2289`) by switching to distance-signature novelty.
- **D&R (`rs/dr.rs`, 89 `ooh` uses) has no such branch:**
  - `escape_ok = !prefer_escape || ooh >= cur_ooh || …` (`dr.rs:1202`) is always true.
  - `--prefer-escape` and `escape_accepts` are therefore silently no-ops on A(31,14,15).
  - Measured (`dr31`): `hull_dim=30`, `escape_accepts=0`, `max_out_of_hull_valid=0`, `unique_states_visited=1`.
- **Fix:** In D&R, mirror Mode B. Use dist-hist novelty when `hull.dim >= n-1`, and warn at startup that `--prefer-escape` is vacuous.

### L-5 (LOW): PAWS weights are not persistent across kernel launches

- **Where:**
  - `s_word_wt[j] = 1u` on every launch (`cuda/mode_b.cu:358`).
  - The trigger uses the per-launch counter `it` (`:426-427`).
- **Impact:** Weights build up for at most `steps_per_round` steps (default 2,000, i.e. ≤ 31 PAWS periods) and then reset, so regime-3 islands never accumulate long-term breakout pressure. With `--steps-per-round < 64`, PAWS never triggers at all.
- **Fix:** Store `s_word_wt` in global memory alongside `d_word_tabus` (+M bytes per island), or derive the trigger from `s_meta.step`.

### L-6 (LOW): Built-in `parity-mode-b` ignores its arguments and never exercises the PAWS path

- **Where:**
  - `cmd_parity_mode_b` (`rs/main.rs:1224-1225`) discards `args` and always runs four fixed targets.
  - `run_mode_b_parity` uses `margin_w ∈ {0, 2}` only (`rs/mode_b.rs` around 724-733). The PAWS bits (`margin_w >> 16`) are never set, so `eval_swap_deltas_paws` (`cuda/mode_b.cu:253-278`) and the PAWS weight update (`:424-439`) have **no parity coverage**.
- **Impact:** A quarter of the PT ladders (regime 3) run a code path with no parity coverage. The strict-delta arithmetic looks identical by inspection, but that is not verified.
- **Fix:**
  - Add `(pow, margin_w | (64 << 16))` cases to the Step-B and Step-C parity.
  - Parse or reject the CLI arguments.

### L-7 (LOW): `cwc-dash` tailer and sampler edge cases

1. **Offset not advanced on unparsable lines.** When a tail chunk contains only unparsable lines, `stats.rows == 0`, so the offset is not advanced (`dashboard/src/services/ingest.rs:418`). The same bytes are re-read and re-parsed on every poll until a valid line arrives. The cost is CPU only; there is no data loss.
2. **Truncation detection gap.** Truncation is detected only by `file_len < p_off` or an inode change (`:227`). If a file is truncated and regrown past the old offset between two polls (possible at `--poll-ms ≥ 2500`), or if ext4 reuses the inode after delete and recreate, ingestion resumes mid-file, and the earlier rows are lost or kept stale.
3. **`nvidia-smi` timeout leaks the child.** `query_nvidia_smi` wraps the child in a 2 s `tokio::time::timeout` but does not set `kill_on_drop(true)` (`:560-566`). A hung `nvidia-smi` is left running and another is spawned every `host_poll_sec`.

**Fix:**
- Always persist `new_offset` after a complete-line read.
- Also key the reset on a header fingerprint, such as a hash of the first line.
- Add `.kill_on_drop(true)`.

### L-8 (LOW): `orbit-search` reports "NEW RECORD" against a default baseline of 0

- **Where:** `base_record_m = 0` default (`rs/main.rs:1570`).
- **Reproduction:** `cwc orbit-search --n 31 --d 14 --w 15 --group auto --seconds 12` prints `Outcome: NEW RECORD M=62 (+62 over baseline M=0)`. The known record is 72.
- **Fix:** Default the baseline to the Brouwer lower bound (LB) from the triage cache, or print "best M" without the record wording when no baseline is given.

### Informational

- **I-1. Unused reserved header bytes.** Bytes 56–63 of the checkpoint header are reserved and covered neither by a check nor by the CRC.
  - Measured: each of the 64 header bytes was bit-flipped. Only flips in 56–63 were accepted. Every other header byte, every body flip, truncation by −1 byte or by half, one trailing byte, an empty file, a cross-mode file, a parameter mismatch, an `--islands` mismatch and a seed-hash mismatch were all rejected.
  - Harmless today. Reject non-zero padding to keep the format strict.
- **I-2. Cross-Hamiltonian energy comparisons.** "Worst island" selection for feedback and climb injections (`rs/mode_b.rs:1770-1775`, `:1800-1805`) and `update_cohort_min_e` (`:1692-1701`) compare `cur_strict_e` across `strict_pow ∈ {1, 2}` islands. Quadratic-penalty islands look systematically "worse", so injections are biased toward p2 ladders.
- **I-3. Tuner scope and clamp.** The Robbins–Monro tuner (`rs/mode_b.rs:1749-1756`) also rescales islands outside any PT ladder. None exist at the default 768/8, but they do for `--islands` values not divisible by `--pt-rungs`. Its clamp `[0.02, 40]` can collapse rungs to equal temperatures.
- **I-4. Possible weak Tabu result on `block:15x2`.** `orbit-search --group auto` truncated `Z15x2` to the 12,000 heaviest orbits (`--max-orbits` default). Weighted Tabu (250,696 iterations) then returned a single orbit (M=15). This was not investigated further. It may be a genuinely sparse graph or a Tabu weakness. The harness confirmed Tabu optimality only on graphs with ≤ 48 orbits.

### Previous-phase items re-verified (zero-trust)

| Item | Status | Evidence |
|---|---|---|
| **N1** D&R interruptibility / BBMC cap | **PASS** | See "N1 details" below the table. |
| **N2** Snap-Back self-reconstruction | **PASS (mechanism) / not re-measured** | See "N2 details" below the table. |
| **N3** distinct injection islands | **PASS** | `injected_this_round` set (`:1798-1805`). Climb injections use their own set, and an injected island gets `cur_strict_e = 0`, so it is never re-picked as "worst" in the same round. |
| **N5** D&R `core_set` on resume | **PASS** | `core_set` is persisted (`rs/checkpoint.rs:627-628`, `:670`, `:727`). |
| **N6** bounded retries | **PASS** | `MAX_SNAP_RETRIES` is applied to timeouts (`:2161-2168`) and overflows (`:2439-2446`). |
| **H1** duplicate ban | **PASS** | See "H1 details" below the table. |
| **P3** bitmask tabu | **PASS** | Bitmask tabu is exactly the linear-ring rule, by inspection (`:547-556`, `:588`). It is also covered by Step-B parity. |
| **L6** warp-parallel bit split | **PASS** | See "L6 details" below the table. |
| **N7** async Mode B pipeline | **PASS** | See "N7 details" below the table. |
| Barrier breaker (E ≤ 12, vc ≤ 6) | **PASS (logic)** | `extra_ks = {0,4,8,12}` only when `prio == 0 && k_vc <= 6` (`:2380-2387`). Barrier candidates are kept at the queue front (`:1988`). |
| M7 / adaptive UCB floor | **PASS** | `min_floor` is clamped to ≤ 0.9/k and set to 0.05 (`rs/dr.rs:571`, `:1586`). Floor enforcement is at `:619-627`. The unit test exercises it. |
| Signal handler | **PASS** | See "Signal handler details" below the table. |
| Zero-dependency root crate | **PASS** | Root `Cargo.toml` `[dependencies]` is empty. `Cargo.lock` has exactly one package (`cwc`). `dashboard/` is a separate `[workspace]`. |

N1 details:
- Measured SIGINT latency:

  | Run | Settings | Exit latency | Exit code |
  |---|---|---|---|
  | D&R on A(31,14,15) | `--k-list 28,34 --bbmc-ms 5000 --node-budget 1e8` | **0.114 s** | 130, checkpoint saved |
  | Mode B | | **0.164 s** | |

- Resume with `--seconds 4`: wall time 4.23 s (D&R) and 4.24 s (Mode B).
- The hard cap check comes before candidate-graph construction (`rs/mode_b.rs:2449`, `maxclique.rs` `skipped_too_large`).

N2 details:
- `h == pre_extra_hash` is rejected (`rs/mode_b.rs:2231`).
- Novelty is `novel_dist || drift > pre_extra_drift` (hull full), otherwise `(ooh, drift) > pre-extra`.
- Residual weakness: `drift` is relative to the fixed seed word set and is not isomorphism-invariant, so a relabelled copy of known structure can count as "novel". Use dist-signature novelty for the headline count.

H1 details:
- `is_dup` is checked before aspiration (`cuda/mode_b.cu:586-608`).
- `parity-mode-b`: 0 duplicates in 4 targets × 32 islands × 3,000 steps, with deliberate near-duplicates.
- 0 duplicates were reported in every campaign run in this audit.

L6 details:
- `__ballot_sync` with a full mask inside `tid < 32`, i.e. the whole warp 0, so it is well-defined (`cuda/mode_b.cu:510-524`).
- Stall share of the bit-split region: **2.86 %** (was ~7.5 % on thread 0 in Phase 2.5).

N7 details:
- The only host↔device ops between `step_wait` and `step_async` are `update_meta`, `set_island`, `get_island*` and `dump_state`. All are on the same stream and issued while no step is in flight.
- PT `update_meta` uploads the fresh `last_meta` from `step_wait`, so no stale-meta overwrite is possible.
- Union busy 97.6–99.1 %.

Signal handler details:
- `handle_signal` does a relaxed atomic store and re-arms `SIG_DFL` via `signal()`, which is async-signal-safe (`rs/telemetry.rs:22-28`).
- A second signal kills the process.

---

## 3. Independent microbenchmark & profiling tables

### 3.1 Static binary / PTX audit

- **`objdump` of the fresh `cwc` build:**
  - **111 `popcnt` and 22 `vpopcnt[dq]`**.
  - 9 hits of SWAR magic constants, **all in `core::str`/`memchr` helpers**. There are none in hot loops.
  - Hottest popcnt sites:
    - `dr::select_hole_guided` 21,
    - `mode_b::run_mode_b_campaign` 20,
    - `maxclique::solve_hole_repair_budgeted` 4,
    - `orbit::{enumerate_valid_orbits, build_orbit_graph}` thread closures,
    - `code::verify_code` 2.
  - `target-cpu=native` emits AVX-512 (5,227 `zmm` lines), so the binary is host-specific.
- **`nvcc -O3 -arch=sm_89 -Xptxas -v`** (CUDA 13.4.3):

  | Kernel | Registers | Spills (st/ld) | Stack | Static smem | Dynamic smem |
  |---|---|---|---|---|---|
  | `cwc_mode_b_kernel` | 40 | 0 / 0 | 0 B | 2,992 B | 19·M + 2·⌈M⌉₂ + 64 B (9.35 KB at M=442) |
  | `cwc_mode_b_eval_step_b_kernel` | 35 | 0 / 0 | 0 B | 352 B | 5·M |
  | `cwc_scan_kernel` | 22 | 0 / 0 | 0 B | 144 B | 3.95 KB (A32,12,13) |
  | `cwc_cavity_scan_kernel` | 22 | 0 / 0 | 0 B | 144 B | — |
  | `cwc_reservoir_kernel` | 39 | 0 / 0 | 32 B frame | 176 B | — |

### 3.2 `nsys` traces (5 s Mode B, 768 islands, PT on, `--pt-every 4`, steps/round 2,000)

| Target | Mode B kernels | Mean / p50 kernel | Scan kernels | Scan time overlapped with Mode B | Union busy (kernels) | Union (+memcpy/memset) | Mode B inter-kernel gap p50 / p90 / max | Gap total |
|---|---|---|---|---|---|---|---|---|
| A(32,12,13) M=442 | 77 | 64.2 / 63.9 ms | 489 (2,205 ms) | 2,198.9 / 2,205.0 ms (99.7 %) | **99.05 %** | 99.08 % | 0.55 / 0.83 / 8.2 ms | 53 ms (1.07 %) |
| A(31,14,15) M=73 | 213 | 22.9 / 22.9 ms | 628 (1,259 ms) | 1,255.1 / 1,259.4 ms (99.7 %) | **97.61 %** | 97.66 % | 0.54 / 0.75 / 6.7 ms | 124 ms (2.48 %) |

### 3.3 `ncu` (`--set full`, one steady-state launch, A(32,12,13))

| Metric | `cwc_mode_b_kernel` (768 islands) | `cwc_scan_kernel` |
|---|---|---|
| Duration | 70.17 ms | 0.617 ms |
| SM (compute) throughput | 65.9 % | 79.1 % |
| L1/TEX throughput | **96.0 %** (shared-memory bound) | 71.0 % |
| L2 / DRAM | 0.03 % / 0.01 % | 0.96 % / 0.05 % |
| Grid / waves per SM | 768 / **1.00** | 65,399 / 85.15 |
| Block limit (regs / smem / warps) | 6 / 7 / 6 → theoretical 100 % | 10 / 12 / 6 → 100 % |
| Achieved occupancy | **68.0 %** (32.6 of 48 warps) | 94.8 % |
| IPC (active) / issue busy | 1.72 / 29.6 % | 2.94 / 79.1 % |
| Shared bank conflicts (ld / st) | 22,981 / 814 vs 7.25·10⁹ ld wavefronts (≈ 3·10⁻⁶) | 0 / 1.03·10⁶ |
| Top stalls | mio_throttle 37.0 %, barrier 21.0 %, short_scoreboard 13.5 %, wait 8.9 %, not_selected 8.8 % | not_selected 20.7 %, wait 19.5 %, branch_resolving 12.4 %, math_pipe 11.0 % |

Mode B stall samples by source region (8.0 M samples, SASS-level `Warp Stall Sampling`):

| Region (`cuda/mode_b.cu`) | Share |
|---|---|
| Step B swap evaluation, `eval_swap_deltas_prod` (200-248) | **47.4 %** |
| Step B, PAWS variant (lines 272-273 alone) | ~7.9 % |
| `block_argmin_f32` + helpers (122-188); line 176 `__syncthreads` alone is 8.2 % | 13.4 % |
| Word selection + argmax (465-507) | 4.2 % |
| Step B scoring / Gumbel (563-609) | 4.2 % |
| Barrier after accept (line 659) | 4.5 % |
| Warp-parallel bit split (509-525) | **2.86 %** |
| Step A active list + tabu mask (534-557) | 2.3 % |
| Step C incremental update (666-735) | 0.56 % |
| Thread-0 accept logic (615-657) | 0.34 % |

On full-wave occupancy: one wave holds 6 blocks/SM × 128 SMs = 768 islands. 768 islands is exactly one wave, and 512 leaves a third of the slots empty. Achieved occupancy (68 %) sits below theoretical (100 %) because warps idle at the 8+ per-step `__syncthreads()` barriers (21 % barrier stalls) and blocks finish unevenly.

### 3.4 Mode B scaling microbenchmark (6 s each, default config unless noted)

| Run | Target | Islands | PT | moves/s | cand. swaps/s | PT acc. % | Snap submitted | Novel / escape | Best E (p1/p2) |
|---|---|---|---|---|---|---|---|---|---|
| sz31 | A(31,14,15) M=73 | 768 | every 4 | **65.5 M** | 1.57·10¹⁰ | 33.6 | 665 | 0 / 0 | 6 / 7 |
| sz28 | A(28,12,13) M=113 | 768 | every 4 | **57.8 M** | 1.13·10¹⁰ | 42.4 | 413 | 0 / 0 | 8 / 10 |
| sz32a | A(32,12,13) M=442 | 768 | every 4 | **23.7 M** | 5.85·10⁹ | 52.8 | 453 | 109 / 6 | 5 / 2 |
| sz32b | A(32,12,15) M=647 | 768 | every 4 | **21.9 M** | 5.57·10⁹ | 51.8 | 207 | 32 / 0 | 21 / 6 |
| g512 | A(32,12,13) | 512 | every 4 | 21.1 M (−10.7 % vs 768) | 5.22·10⁹ | 48.6 | 594 | 147 / 9 | 2 / 3 |
| g1024 | A(32,12,13) | 1024 | every 4 | 24.4 M (+3.0 %) | 6.03·10⁹ | 56.1 | 371 | 82 / 6 | 5 / 2 |
| pt0 | A(32,12,13) | 768 | **off** | 22.5 M | 5.56·10⁹ | — | 370 | 84 / 10 | 6 / 2 |
| pt1 | A(32,12,13) | 768 | **every 1** | 23.6 M | 5.83·10⁹ | 35.9 | 306 | 77 / 7 | 5 / 2 |

Per-rung PT acceptance:
- A(31,14,15): 27.3, 30.4, 33.1, 35.3, 36.9, 37.2, 34.9 %.
- A(32,12,13): 44.0, 56.8, 61.4, 57.3, 57.6, 53.5, 39.8 %.
- `pt-every 1`: 25.9–43.4 %.

No rung is frozen (< 10 %) or saturated (> 90 %). Replica round-trip times are not exposed by telemetry, so they were not measured.

The PT overhead is below the run-to-run noise: off → every 4 → every 1 gives 22.5 → 23.7 → 23.6 M moves/s, within ±5 %.

### 3.5 Mode A scan + BBMC

| Measurement | A(32,12,13) | A(31,14,15) |
|---|---|---|
| `bench-gpu` exact full-space scan, k=16/24 (p50) | 0.61 ms (≈ 5.7·10¹¹ candidates/s, 98 k sweeps/min) | 0.44–0.46 ms (≈ 6.6·10¹¹ candidates/s, 132–136 k sweeps/min) |
| `|V|` after scan, k=24 ball / bridge (p95) | 28 / 29 | 3,282 / 7,394 |
| `dr` 10 s: holes/min | 86,838 | 115,029 |
| `dr` GPU p50 / p95 | 0.582 / 0.586 ms | 0.422 / 0.428 ms |
| `dr` CPU (BBMC) p50 / p95 | 0.003 / 0.008 ms | 0.025 / 0.985 ms |
| `dr` timeouts | 0 % | 0.005 % (1 hole) |
| `dr` peak RSS | 185.8 MB | 194.9 MB |
| `dr` novel / unique states | 42 % / 6,132 | 0 % / **1** (rigid record) |

BBMC p99 is not reported by `dr` or Mode B telemetry; only p50 and p95 are exposed.

### 3.6 Orbit search (A(31,14,15), C(31,15) = 300,540,195)

| Group | \|G\| | Words tested | Enumeration (16 threads) | Rate | Valid orbits | Graph build | Best M |
|---|---|---|---|---|---|---|---|
| AGL(1,31) | 930 | 67.9 M (2-transitive slice) | 159.8 ms | 425 M/s | 1 | 0.1 ms | 62 (exact) |
| AGL(1,31), q=3 | 93 | 145.4 M | 160.8 ms | 904 M/s | 102 | 0.3 ms | 62 (exact) |
| D31 | 62 | 145.4 M | 153.6 ms | 947 M/s | 16 | 0.3 ms | 62 (exact) |
| D30 | 60 | 145.4 M | 139.5 ms | 1.04 G/s | 41 | 0.3 ms | 32 (exact) |
| Z15×2 | 15 | 300.5 M | 541.6 ms | 555 M/s | 12,000 (truncated) | 17.1 ms | 15 (Tabu, 250,696 iterations) |

Enumeration thread scaling (D31): 1 → 4 → 16 threads gives 2,046.6 → 521.7 → 205.0 ms, i.e. **3.92× / 9.98×**.

### 3.7 Telemetry & `cwc-dash` overhead (A(32,12,13), 15 s)

| Configuration | moves/s | Wall | Exit |
|---|---|---|---|
| `--run-dir` OFF | 23,735,776 | 15.61 s | 0 |
| `--run-dir` ON, `--metrics-sec 1`, scratch `cwc-dash` polling every 500 ms, API hammered every 250 ms, **SIGKILL of `cwc-dash` at t = 8.1 s** | 23,650,343 (**−0.36 %**) | 15.65 s | 0 |

`cwc-dash` while polling:
- 1.7 % of one core, RSS max 21.5 MB.
- API latency:

  | Endpoint | Requests | p50 | p95 | max |
  |---|---|---|---|---|
  | `/api/runs` | 33 | 1.02 ms | 1.23 ms | |
  | `/snapshot` | 30 | 2.47 ms | 3.38 ms | 3.81 ms |
  | `/diff` | 30 | 0.35 ms | 0.41 ms | |

- All five run files were written (`timeseries` 15 rows), unaffected by the SIGKILL.
- SQLite runs in WAL mode with `synchronous=NORMAL`, `busy_timeout` 10 s, 8 connections, and a `wal_checkpoint(TRUNCATE)` on shutdown.

---

## 4. Algorithmic health (Pillar 3)

- **Island utilisation** (A(32,12,13), 15 s, last telemetry row):
  - Island E: min 5, p10 25, p50 139, **p90 1,723**, max 1,800.
  - Stall p50 / p90: **203,980 / 456,177 steps**. In a run of about 460 k steps, half the islands have not improved their best for about half the run.
  - `reheat_pct` is 0 % because PT ladders disable reheat (`stall_limit = 0`). Stuck hot-rung or `greedy_pack` islands are only refreshed when picked as the "worst" island for an injection.
  - Cohort shares stayed at 25 % each for all 15 s (UCB warm-up), although per-cohort yield differs: melt_deep 51 %, melt_near 37 %, greedy_pack 23 %, parity_melt 19 %.
  - On A(31,14,15) Mode B produced **0 novel hits from 665 snaps** and D&R visited **1 unique state**. This is consistent with the previously documented local rigidity of the 72-word record, and with neighbor cohorts starting at E 94–204 because of **M-4**.
- **PT ladder health:** see §3.4. There are no frozen or saturated rungs, but the Hamiltonian mismatch (**M-1**) makes the regime-2 and regime-3 statistics uninterpretable.
- **Escape metric validity:** `hull_dim = n − 1` on A(31,14,15) (30 / 31). Mode B handles it; D&R does not (**L-4**).
- **Existing suite** (`cargo test --release`: 16/16 pass; `cwc parity`: 8/8 pass; `cwc parity-mode-b`: 4/4 pass; dashboard: 5/5 pass):
  - Tautological: `parallel_tempering_metropolis_exact_detailed_balance` only re-evaluates the formula (**M-1**). `telemetry::tests::utc_epoch_conversion` is a pure-function test.
  - Weak: `parity-mode-b` has no PAWS coverage and ignores its arguments (**L-6**). `neighbor::tests::shorten_and_lengthen_produce_valid_codes_and_distinct_augment` checks distinctness by hash, which is blind to isomorphism (**L-3**).
  - Strong (independently confirmed):
    - `maxclique::tests::bbmc_and_snap_back_match_exhaustive_on_cw_graphs`;
    - `orbit::tests::orbit_enumeration_and_compatibility_graph_match_bruteforce_exact`;
    - `checkpoint::tests::checkpoint_roundtrip_corruption_and_param_rejection`;
    - the dashboard `incremental_tail_partial_line_and_truncation_reset`.

---

## 5. Top 5 highest-ROI optimizations

| # | Change | Evidence | Expected impact | Effort | Verdict |
|---|---|---|---|---|---|
| 1 | **Exact cavity-based seed augmentation and greedy packing** (M-4): fill from `scan_min_e_cavities`, E=0 first, before random sampling. | Free words exist (16 in s1) but the greedy fill adds E=11. Neighbor cohorts start at E 94–204 and stalled at E 41–61. One exact scan costs 0.44 ms. | Neighbor and greedy cohorts start within a few E-units of the minimum, so their islands become productive. Highest algorithmic leverage on A(31,14,15). | Small (scanner exists and is parity-verified) | **GO** |
| 2 | **Consistent PT Hamiltonians** (M-1 + M-3): soft-energy exchange for margin ladders, no PT or frozen weights for PAWS ladders, per-regime `pt_t_scale`, ladder order rebuilt on resume. | Exchange exponent is ~16× off for regime 2. The ladder order is lost on resume. | Correct mixing for 50 % of ladders. Tuner stops fighting inconsistent signals. | Small–medium | **GO** |
| 3 | **Step-B shared-load reduction**: pack each active neighbor into one 32-bit record (24-bit word index or `ov` + 3 precomputed penalty deltas for `no ∈ {o−1, o, o+1}`), removing the two `s_pen_*[]` lookups per neighbor. | Step B is ~55 % of stall samples. L1/TEX is 96 % with mio_throttle 37 %, so the kernel is bound by the shared-memory pipe. Amdahl: halving Step B shared traffic gives at most ≈ 1/(0.45 + 0.55/2) ≈ 1.38× kernel speed-up. GPU is already 97–99 % busy, so that translates ~1:1 into moves/s. | +20–35 % moves/s (estimate; must be measured) | Medium (parity coverage exists) | **GO (prototype + parity)** |
| 4 | **Stalled-island recycling**: when an island's stall exceeds about 100 k steps in PT ladders, re-seed it from its cohort's best snapshot or a cavity-augmented seed. Persist PAWS weights (L-5). | Stall p50 204 k steps, island E p90 1,723 versus min 5, reheat 0 %. | Recovers some of the islands now idle at high E. | Small | **GO** |
| 5 | Further host-side / PT / telemetry / grid tuning. | Host gaps total 1.1–2.5 %. PT on/off is within noise. Telemetry costs −0.36 %. 768 → 1024 islands gives +3 % with one wave at 768. | ≤ 2.5 % by Amdahl | — | **NO-GO** |

---

## 6. Reproducible verification log & confidence

All commands ran from `/home/user/DEV/rad/constant-weight-codes` with `S=<scratchpad>/audit3`, `B=$S/target/release/cwc`, `TMPDIR=$S`.

```bash
cargo build --release --target-dir $S/target                       # 16.8 s
cargo test  --release --target-dir $S/target                       # 16 passed
nvcc -O3 --std=c++17 -arch=sm_89 -lineinfo -Xptxas -v -c cuda/{cwc_gpu,mode_b}.cu
objdump -d --no-show-raw-insn $B | grep -cP '\t(v)?popcnt'
$B parity ; $B parity-mode-b
# independent harness (path dep on cwc, own brute-force references): $S/harness/src/main.rs
#   [2] snap-back vs Bron-Kerbosch on CW graphs (A(16,6,6), A(16,6,5), A(17,6,6), A(18,8,6), A(16,4,4), A(20,8,7))
#   [3] group closure/order vs independently generated groups; parse edge cases
#   [4] orbit partition, graph edges, weighted BBMC vs reference, Tabu validity (54 group x target cases)
#   [5] shorten-0/1, lengthen-0 validity + isomorphism invariants; greedy augment energy
nsys profile -t cuda,osrt -o $S/prof/nsys_aN $B mode-b --n .. --seconds 5 ...      # x2, union/gap via sqlite export
ncu --set full -k regex:cwc_mode_b_kernel --launch-skip 3 -c 1 ...                # and cwc_scan_kernel --launch-skip 20
$B mode-b ... --seconds 6 [--islands 512|1024] [--pt-every 0|1]                    # 8 runs, table 3.4
$B bench-gpu --k-list 8,16,24 --reps 10 ; $B dr ... --seconds 10                  # table 3.5
python3 (SIGINT at t=6/5 s, --resume --seconds 4, 19 corruption/mismatch cases, 64 header-byte flips)
$B orbit-search --group auto --seconds 12 --threads 16 ; --group dihedral:31 --threads 1|4|16
$B seed-neighbor ... --augment ; $B prepare-submission --dry-run --html work/triage/Andw.html ; $B triage --html ...
python3 scripts/verify_cwc.py + independent checker over every emitted *.hex      # 1,169 codes
cd dashboard && cargo test --release --target-dir $S/dtarget                       # 5 passed
python3 (15 s run-dir OFF vs ON + scratch cwc-dash on :8799, API polling, SIGKILL at 8.1 s)
```

Runtime budget:
- GPU/CPU benchmarking and profiling: about 230 s of wall-clock in total.
  - nsys: 2 × 7 s.
  - ncu: 2 runs.
  - Scaling: 8 × 6.7 s.
  - D&R: 2 × 10 s.
  - SIGINT and resume tests.
  - Orbit runs: 12 s + 3 s.
  - Telemetry test: 2 × 15.6 s.
  - Short parity and corruption runs.
- **Disclosed overrun:** the first version of the brute-force *verification* harness was killed by its own `timeout` after 300 s. It was a single CPU thread spent on Bron–Kerbosch over candidate graphs that were too dense. No GPU was involved. The rerun with smaller instances took 5.6 s.

Verified versus not verified:
- **Verified by measurement or independent reference:**
  - validity of all 1,169 emitted codes;
  - BBMC snap-back exactness;
  - group closure and order;
  - orbit partition and graph exactness;
  - weighted BBMC optimality;
  - Tabu validity;
  - checkpoint rejection matrix;
  - SIGINT latency and resume budget;
  - GPU union busy, overlap and gaps;
  - occupancy, waves, stalls and bank conflicts;
  - scaling and PT overhead;
  - telemetry overhead and SIGKILL safety;
  - Andw.html spot values against an independent regex parse (A(31,14,15) = 72–183, A(32,12,13) = 441–1497, A(32,12,15) = 646–2511, A(28,12,13) = 112–244).
- **Code inspection only:** M-1, M-3, L-4 (D&R path), L-5, L-6, L-7, I-2, I-3, and the H1, N2, N3 and N7 mechanisms.
- **Not verified:**
  - PT round-trip times (not instrumented);
  - BBMC p99 (not exposed);
  - the N2 self-reconstruction rate (not re-measured);
  - the I-4 Tabu result on Z15×2;
  - `cwc-dash` behaviour under truncate-and-regrow (L-7 item 2, reasoned from code);
  - a 512-vs-768 `ncu` occupancy capture (inferred from block limits and the 6 blocks × 128 SMs wave arithmetic).

Confidence per finding:

| Finding | Confidence | Basis |
|---|---|---|
| M-2 | High | Reproduced |
| M-4 | High | Reproduced |
| L-1 | High | Reproduced |
| L-2 | High | Reproduced |
| L-3 | High | Reproduced |
| L-8 | High | Reproduced |
| M-1 | High | Exact code semantics |
| M-3 | High | Exact code semantics |
| L-6 | High | Exact code semantics |
| L-4 | Medium–high | Measured vacuity, code path inspected |
| L-5 | High | Code |
| L-7 | Medium | Code reasoning |
| I-1 | High | Measured |
| I-2 | Medium | Code |
| I-3 | Medium | Code |
| I-4 | Low | Single observation |
| ROI #3 speed-up | Low–medium | Amdahl estimate, not prototyped |

---

## 8. Fix status (2026-12-09)

Fixes were applied in the working tree after the read-only audit. Verification: `cargo test --release` 18/18, `cargo test --no-default-features` 18/18 (plus a clean `cargo check --no-default-features --all-targets`), dashboard 5/5 (the ingest test was extended), `cwc parity` all PASS, and `cwc parity-mode-b` 4/4 PASS.

| ID | Status | Change |
|---|---|---|
| M-1 | Fixed | Kernel tracks `cur_soft_e`, the exact unweighted energy the move kernel samples (meta grows 80 → 88 bytes). PT exchange uses it. PAWS ladders (regime 3, non-stationary energy) do not exchange. Comments and the test no longer claim exact detailed balance (the tabu/Gumbel kernel has no Boltzmann stationary law). |
| M-2 | Fixed | `seed-neighbor --target-m` is optional: it defaults to `|ref-seed| + 1`, and augmentation is rejected without a target or above the Johnson bound (`code::johnson_upper_bound`). |
| M-3 | Fixed | Checkpoint v3 stores the PT ladder permutation, per-regime scales, PT phase and PAWS weights. v2 files still load: ladders are rebuilt by sorting on `temp_base` and scales come from the rung-0 ratio (tested by resuming a v2 file written by the HEAD binary). |
| M-4 | Fixed | `neighbor::cavity_augment_to_target` adds, word by word, an exact minimum-E word, using `scan_min_e_cavities` pools with a sound completeness bound and rescanning when the pool cannot certify the minimum. It is used in `seed-neighbor`, the Mode B init augmentation and climb injections, and falls back to random greedy without a GPU. On A(31,14,15), s1 M=61 → 73 now starts at E=49–50 (insertion energies 0,4,…,5) instead of 94–204. |
| L-1 | Fixed | CPU-only build compiles. GPU commands return a clear error. |
| L-2 | Fixed | `gpu_busy_pct` and `host_gap_ms` use max(Mode B, scan) kernel ms (overlapping streams), not the sum. |
| L-3 | Fixed | Shorten slices are deduplicated by a coordinate-permutation invariant (column weights plus sorted per-word overlap profiles). For A(32,14,15)→s0 and A(32,14,16)→s1 all 32 slices collapse to one class. |
| L-4 | Fixed (partial) | D&R warns when `hull_dim ≥ n−1` and disables the vacuous `--prefer-escape`. Distance-signature novelty in D&R is not implemented. |
| L-5 | Fixed | PAWS weights persist in `d_word_wt` across launches (reset for fresh/injected islands), with the period keyed on the island step counter. |
| L-6 | Fixed | `parity-mode-b` covers PAWS islands and margin 0/1/2, checks `cur_soft_e` against a CPU recompute, checks bit-exact resume including PAWS weights, and accepts `--n --d --w --seed` (rejects other args). A mutation test (dropping the soft delta) is caught. |
| L-7 | Fixed | The tailer persists the offset whenever complete lines were consumed. It resets when the byte before the stored offset is not `\n` (in-place rewrite with the same inode). `nvidia-smi` uses `kill_on_drop(true)`. |
| L-8 | Fixed | With no baseline, the end summary prints `BEST M=…` instead of "NEW RECORD". |
| I-1 | Fixed | Non-zero reserved header bytes 56..64 are rejected. |
| I-2 | Fixed | Worst-island selection for injections uses `cur_conf_words` (comparable across `strict_pow`). `update_cohort_min_e` is unchanged. |
| I-3 | Fixed | Per-regime Robbins–Monro scale. Temperatures are rewritten as `base_ladder[r] × scale` for ladder islands only, with the scale clamped to [0.40, 2.50]. |
| I-4 | Not addressed | — |

**Regression caught during the fixes:** the first L-5 version keyed the PAWS trigger on shared `s_meta.step`. Thread 0 advances it in Step 0 without a barrier, so warps could disagree about entering a block that contains `__syncthreads()`. This corrupted energy accounting (an E==0 "record" with real E=6–258 in 6–15 s smoke runs, never in HEAD). It now uses the register value `step0 + it`. After the fix, two 15 s runs, an 8+6 s checkpoint/resume and an 8 s A(32,12,13) run were clean. The E==0 path now reports the island meta and a CPU recompute instead of a bare distance error. `parity-mode-b` did not detect this race (32 islands, timing-dependent).

**Throughput after the fixes:** 65.46 M moves/s on A(31,14,15), against 65.31 M for HEAD on the same command, and 26.3 M on A(32,12,13). PT acceptance in a 15 s run was 16 % (soft energy, PAWS excluded), against a tuner target of 27 %. Long-run tuner convergence was not measured.
