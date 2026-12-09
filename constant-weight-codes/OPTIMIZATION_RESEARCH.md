# Empirical Optimization Research — `constant-weight-codes`

Date: 2026-12-09 (single session, ~08:47–09:45 CET compute window).
Repository state measured: `hipotures/rad` @ `caf1dc109` (clean tree). No production file was modified;
every prototype, harness, binary and profile lives in `/tmp/cwc_opt_research/` (see §5).
Hardware: RTX 4090 (sm_89, driver 615.71.09) + Ryzen 9 7950X3D (16C/32T), exclusive use.

Notation: **measured** = number produced by a harness in this session; **projected** = arithmetic
estimate from measured components (always labelled). "Parity EXACT" means the variant's output was
bit-identical to the production code path on the stated inputs (see each subsection for the oracle).

## Phase A implementation status (2026-12-09)

Phase A (B1+B2 and C1) is implemented in the production tree. Every number below was measured
on the implemented code, and the "before" binary is the `caf1dc109` build
(SHA-256 `5fc7ce36…ad85`).

- **B1+B2, `cuda/mode_b.cu`.**
  - The old helpers `eval_swap_deltas_prod`/`_paws` are replaced by the shared helpers
    `eval_swap_new_sums`/`_paws`, built on `pen_strict_alu` and `pen_soft_from_strict`.
  - Step A accumulates `s_old_soft`/`s_old_strict` with integer atomics.
  - `cwc_mode_b_eval_step_b_kernel` uses the same helper and the same hoisted subtraction, so
    Step-B parity tests the production math. That parity covers `strict_pow` ∈ {1,2} and
    `margin_w` ∈ {0,1,2}.
  - The `s_act_ov` byte slot is no longer written. It is kept as `reserved[M]` so the host
    shared-memory sizing is unchanged.
  - ptxas (`-Xptxas -v`): `cwc_mode_b_kernel` 48 registers, 0 spills (unchanged);
    `cwc_mode_b_eval_step_b_kernel` 22 registers, 0 spills.
- **C1, `rs/orbit.rs`.**
  - New type `PermLut`: 4×256 `u32` per group element, built once per group and shared via
    `Arc<Vec<PermLut>>`. It is used in `enumerate_valid_orbits`.
  - New unit test `perm_lut_matches_permute_word_exact` checks bit-for-bit equality with
    `permute_word` for every element of `cyclic:31`, `cyclic:16`, `block:15x2`, `block:8x4`,
    `dihedral:31`, `dihedral:30`, `agl:31` and `agl:31:6`, on 2,037 structured and pseudo-random
    words.
- **Verification.** All passed, with 0 compiler warnings:
  - `cargo test --release`: root 19/19, `dashboard/` 3/3;
  - `cwc parity`: all bit-exact;
  - `cwc parity-mode-b`: 4 targets, 100 % bit-exact, 0 duplicates.

| Sanity check | Before (`caf1dc109`) | After (Phase A) | Ratio | Output check |
|---|---|---|---|---|
| `mode-b` A(32,12,13), 768 islands, 15 s, seed 5: moves/s | 26.47M | 50.65M | 1.91× | 0 duplicates; best M=441 `VERIFIED` (`verify_cwc.py`) both runs |
| `orbit-search` A(31,14,15) `dihedral:31`, enum ms (median of 3) | 155.8 | 54.2 | 2.87× | orbits 16 = 16 |
| `orbit-search` A(31,14,15) `agl:31:6`, enum ms (median of 3) | 152.4 | 55.3 | 2.76× | orbits 1 = 1; best M=62 `VERIFIED`, identical canonical SHA-256 |

## Phase B implementation status (2026-12-09)

Phase B (A1 batched scan with batched D&R, and B5 block-size dispatch) is implemented on top of
Phase A (`c17bc43ad`). All numbers in this section were measured on the implemented code, on an
RTX 4090.

### A1: batched multi-hole scan (`cuda/cwc_gpu.cu`, `rs/gpu.rs`)

- New kernel `cwc_scan_batch_kernel` and FFI entry `cwc_gpu_scan_batch`. Hole h is the base code
  restricted to the words whose `u32` presence mask has bit h set, for B ≤ 32 holes.
  - Codewords present in every hole go into kill bins 0–15; the other codewords go into bins 16–31.
  - A tile killed through the upper bits is killed only for the holes that contain the killing word.
  - Each candidate tracks an `alive` hole mask and exits early when it reaches 0.
  - The output is (word, hole-mask) pairs plus an exact pair count.
- Rust API:
  - `GpuScanner::scan_batch(base_code, holes) -> BatchScanResult`, with per-hole sorted lists,
    `total_pairs`, `overflowed` and `kernel_ms`.
  - `scan_batch_regrow`: one H4 regrowth, up to the cap.
- Overflow is reported for the whole batch. On overflow every per-hole list is returned **empty**;
  a partial list is never returned.
- B = 1 is routed to the unchanged single-hole `cwc_scan_kernel`.
- `cwc parity` now includes a batched-scan check against B sequential single-hole scans (sorted
  per-hole sets):
  - targets: A(31,14,15) M=72, A(32,12,13) M=441 and A(28,12,13) M=112;
  - B ∈ {1, 4, 16, 32} × k ∈ {4, 12, 16};
  - plus the overflow (empty lists, exact total) and regrow path.
  - Result: all **EXACT**. On the parity holes, batched kernel time is 11.0 ms vs 69.5 ms
    sequential (A31) and 11.5 ms vs 97.0 ms (A32,12,13).

### A1: batched D&R (`rs/dr.rs`, `cwc dr --batch-holes B`, default 16)

Each island step works as follows:
1. Generate up to B holes from the island's current code. Each hole draws its own k from
   `--k-list` and its own policy (adaptive / surgical / phase-1).
2. Drop identical hole index sets, with up to 4 resamples per slot.
3. Run one `scan_batch_regrow`.
4. Count overflowed and too-large holes per hole, before any O(|V|²) allocation.
5. Send every remaining hole to the worker pool, which runs `solve_hole_repair_budgeted` with the
   unchanged budgets, `--max-bbmc-cands`, deadline and stop flag.
6. Workers pre-score their alternatives outside the pool lock (out-of-hull count, canonical hash).
7. The worker that finishes the last hole applies the batch (`apply_batch`):
   - **Accounting is per hole:**
     - `total_holes`, `too_large_holes`, `overflow_holes`, `global_step`, policy tries;
     - amortised GPU ms per hole, BBMC ms, candidate sizes, timeouts.
   - **Policy credit is per hole.** Every hole that produced a novel, escape-admissible
     alternative is credited a policy hit (and an escape hit if it raises out-of-hull). The
     adaptive yields and the 5 % floor therefore stay per-hole statistics.
   - **Move selection:**
     - A strict upgrade wins, highest out-of-hull first. It goes through `apply_upgrade`, which
       includes the M7 post-dip rule.
     - Otherwise the best novel replacement across the batch is chosen. Under `--prefer-escape`
       that is highest out-of-hull then novelty; otherwise novelty, with the top 4 shuffled. It is
       applied through `apply_alt_move`.
   - Stall and dip-recovery budgets advance by the number of completed holes.

The upgrade and replacement bodies were moved verbatim into `apply_upgrade` and `apply_alt_move`.
The single-hole path (`--batch-holes 1`) calls the same helpers and is otherwise unchanged.

- **Controlled-dip attempts** always use the single-hole path, so `--dip-max` / `--dip-stall`
  semantics are unchanged.
- **Producer blocking:** the work channel capacity covers `islands × B` items, so the producer
  never blocks on `send`.
- **Telemetry:** `timeseries.jsonl` adds `batch_holes` and `gpu_ms_per_hole`.
  - `sweeps_per_min` is already holes per minute, and `gpu_busy_pct` is unchanged.
  - `cwc-dash` ingests fields by name, so the schema is not broken.

Time-equal A/B (15 s, seed 2026, `--surgical --adaptive-policy`, 16 islands, 8 workers; best
emitted code `VERIFIED` by `scripts/verify_cwc.py` in all 6 runs):

| Target (k-list) | B | holes/min | × | unique states | escape accepts | max ooh (drift) | gpu_busy | BBMC p50/p95 ms | GPU ms/hole p50 | ovf / to % |
|---|---|---|---|---|---|---|---|---|---|---|
| A(32,12,13) (14,16,18,20) | 1 | 84,448 | 1.00 | 6,284 | 441 | 6 (24) | 82.0 % | 0.003 / 0.007 | 0.582 | 0 / 0 |
| A(32,12,13) (14,16,18,20) | 16 | 545,014 | **6.45** | **8,437** | **773** | 6 (25) | 61.0 % | 0.002 / 0.006 | 0.067 | 0 / 0 |
| A(32,12,13) (14,16,18,20) | 32 | 576,184 | 6.82 | 4,503 | 490 | 6 (24) | 58.8 % | 0.003 / 0.008 | 0.061 | 0 / 0 |
| A(31,14,15) (12,14,16,18) | 1 | 102,316 | 1.00 | 1 | 0 | 0 (0) | 71.6 % | 0.009 / 0.206 | 0.420 | 0 / 0 |
| A(31,14,15) (12,14,16,18) | 16 | 327,300 | 3.20 | 1 | 0 | 0 (0) | 46.8 % | 0.009 / 0.227 | 0.086 | 0 / 0 |
| A(31,14,15) (12,14,16,18) | 32 | 424,402 | 4.15 | 1 | 0 | 0 (0) | 32.5 % | 0.010 / 0.249 | 0.046 | 0 / 0 |

Interpretation:
- **B = 16 is the right default.** It gives 6.45× holes/min and +34 % unique states per unit time
  on A(32,12,13).
- B = 32 scans more holes but applies only one move per batch, so the accepted-move rate falls
  below B = 1.
- On A(31,14,15) no k ∈ 12..18 hole yields any novel replacement at any B: the M=72 record is
  rigid under these hole sizes, consistent with §3.D3.
- After batching, the host producer is the bottleneck, which is why gpu_busy falls to 33–61 %.
  It spends its time on hole generation and rem-code assembly.

SIGINT during `--batch-holes 16`: the run was interrupted 6 s into a 60 s budget.

| Target | Exit latency | Checkpoint | `--resume` |
|---|---|---|---|
| A(31,14,15) | 0.15 s | saved atomically | continued 28,560 → 50,224 holes |
| A(32,12,13) | 0.08 s | saved atomically | continued 53,808 → 90,256 holes; final code `valid_run=true` |

Mode B Barrier Breaker reuse was **not** batched, and is left single-hole on purpose:
- Its `extra_k ∈ {0,4,8,12}` bases are nested subsets of one stripped code, so they could share a
  batch.
- But the per-`extra_k` capacity gate, retry accounting and cohort climbing depend on the scan
  results of the preceding `extra_k`, so batching would change semantics.
- The path ran 0 sweeps in every measured campaign, and snap scans overlap the Mode B kernel.
  The expected gain is ≈ 0.

### B5: templated 128/256-thread Mode B kernel (`cuda/mode_b.cu`, `--block-threads auto|128|256`)

- `cwc_mode_b_kernel<BT>` is instantiated for BT = 128 and 256, and the warp-reduction helpers are
  templated on the warp count.
- Step B loops over `(255 + BT) / BT` passes: 1 pass for 256 threads, 2 for 128.
- The per-swap RNG and the stored deltas are keyed by the swap index. Ties keep the lowest swap index
  within a thread and across the block, so both block sizes select the same move.
- `cwc parity-mode-b` now runs:
  - the 256- and the 128-thread kernels from the same state, each against the CPU recomputation;
  - a bit-for-bit comparison of the two after every round (codes, best codes, tabu, PAWS weights,
    meta);
  - a 256 → 128 cross-kernel resume.
  - Result on all 4 targets: **PASS, 0 duplicates**.

Crossover calibration (production `cwc mode-b`, 5 s/point, seed 5, 768 islands, moves/s):

| M | 73 | 113 | 156 | 177 | 244 | 310 | 407 | 442 | 647 |
|---|---|---|---|---|---|---|---|---|---|
| 128 threads | 118.6M | 101.1M | 84.3M | 75.2M / 74.5M | 73.1M | 55.1M | 54.9M | 46.7M | 39.0M |
| 256 threads | 102.3M | 93.4M | 81.5M | 74.0M / 73.8M | 77.4M | 55.2M | 60.7M | 50.9M | 41.9M |
| 128 vs 256 | +16 % | +8 % | +3.4 % | +1.0–1.7 % | −5.5 % | −0.1 % | −10 % | −8 % | −7 % |

From this sweep, `auto` uses 128 threads for M ≤ 200 (`AUTO_BLOCK128_MAX_M`) and 256 above. Check
runs with `auto` confirm the winner is picked:

| Target | `auto` moves/s | Winner moves/s |
|---|---|---|
| M = 73 | 118.3M | 128 threads: 118.6M |
| M = 442 | 50.6M | 256 threads: 50.9M |

### B8 check (A(32,12,13), `auto`, 15 s, seed 5)

| `--steps-per-round` | moves/s | snaps completed | novel / escape hits | best p1 E | isl_e_min | host_gap ms/5 s |
|---|---|---|---|---|---|---|
| 2000 (default) | 50.47M | 966 | 201 / 28 | 1 | 2 | 87.1 |
| 4000 | 51.48M (+2.0 %) | 877 (−9 %) | 171 / 26 | 1 | 1 | 62.5 |

The default is unchanged: 4000 is not better on both throughput and snap/escape yield.

### ptxas (`-Xptxas -v`, sm_89)

| Kernel | Registers | Spill stores |
|---|---|---|
| `cwc_mode_b_kernel<256>` | 48 | 0 |
| `cwc_mode_b_kernel<128>` | 56 | 0 |
| `cwc_mode_b_eval_step_b_kernel` | 22 | 0 |
| `cwc_scan_batch_kernel` (new) | 40 | 0 |
| `cwc_scan_kernel` (unchanged) | 22 | 0 |
| `cwc_reservoir_kernel` / `cwc_cavity_scan_kernel` (unchanged) | 39 / 22 | 0 / 0 |

### Updated hunting commands

```bash
# Batched D&R (default --batch-holes 16), e.g. A(32,12,13) escape hunting:
./target/release/cwc dr --n 32 --d 12 --w 13 --seed-file seeds/a32_12_13_441.hex \
  --k-list 14,16,18,20 --surgical --adaptive-policy --prefer-escape --seconds 3600 \
  --checkpoint work/ckpt/dr_a32_12_13.ckpt --run-dir auto
# Mode B with automatic block-size dispatch (128 threads for M <= 200):
./target/release/cwc mode-b --n 31 --d 14 --w 15 --seed-file seeds/a31_14_15_72.hex \
  --seconds 3600 --block-threads auto --checkpoint work/ckpt/mb_a31.ckpt --run-dir auto
# Legacy single-hole D&R for A/B comparison:
./target/release/cwc dr ... --batch-holes 1
```

---

## 1. Executive summary and ranked decision table

**Headline.** One kernel change dominates everything else: hoisting the "old energy" term of a
candidate swap out of Mode B Step B into Step A (B1, with branchless penalty arithmetic B2).
It is bit-exact against both the microbenchmark oracle and the production `parity-mode-b` /
`parity` / `cargo test` suites, and in an end-to-end `cwc mode-b` campaign built from a scratch copy
of production it raises throughput **1.56× (A(31,14,15) M=73), 1.90× (A(32,12,13) M=442) and
1.92× (A(32,12,15) M=647)**. ncu shows why: the baseline Mode B kernel is LSU/shared-memory bound
(L1/TEX 89–95 %, `mio_throttle` 5–7 cycles/issue); after B1+B2 L1/TEX drops to ~46–50 % and
`mio_throttle` to 0.21, leaving `__syncthreads` barriers as the dominant stall.

Second tier: a batched multi-hole scanner (A1) is 8–20× faster per hole at batch 16–32 (bit-exact),
which would move the scan-bound D&R mode (85 % of per-hole time in the scan) by a projected ~4×,
but it needs a D&R design change to produce holes in batches. A byte-sliced permutation LUT (C1)
makes orbit enumeration 2.4–3.1× faster (bit-exact) at any thread count.

Most remaining ideas are neutral or negative and are reported as such. Track 4 produced one
important *diagnostic* result: on A(31,14,15) M=73 every lowest-energy (E=6) Mode B island is exactly
"record seed (72 words) + the single minimum-energy cavity word" — the search floor is the trivial
lift, and neither exact 1-word nor greedy 2-word re-insertion moves below it. Faster Mode B does not
change that floor (§3.D3).

| ID | Proposal | Domain | Parity | Speedup (M=73) | Speedup (M=442 / 647) | Est. E2E | Effort | Verdict |
|---|---|---|---|---|---|---|---|---|
| B1+B2 | Hoist old-swap energy into Step A + branchless penalty ALU | Mode B kernel | EXACT (bench hash + prod parity suites + 18 tests) | 1.58× (ABAB) | 1.91× (M=647 ABAB), 1.99× (M=442) | **Measured 1.56× / 1.90× / 1.92× moves/s** | S (≈40 lines CUDA) | **GO — Phase A** |
| A1 | Batched multi-hole scan (presence-mask kernel) | Mode A scanner / D&R | EXACT (sorted per-hole sets) | 8.8× @B=16, 10.7× @B=32 | 10.8× @B=16 (M=442); 19.9× @B=32 (M=647) | Projected ~3–4× D&R holes/s | M–L (kernel + D&R batching) | **GO — Phase B** |
| C1 | Byte-sliced LUT for `permute_word` in orbit enumeration | CPU hot path | EXACT (orbits, reps, members, weights, tested) | 2.4–3.1× (1.8× block:15x2) | n/a (A31 study) | Projected ~1.15–1.2× orbit-search wall (enum ≈23 %) | S | **GO — Phase A** |
| B5 | 128-thread block (B128) on top of B1+B2 | Mode B kernel | EXACT | +9 % vs B1+B2 | −19 % / −12 % | Conditional, small-M only | S (template dispatch on n_swaps) | CONDITIONAL — Phase B |
| B8 | `--steps-per-round` 2000 → 8000 | Mode B host loop | n/a (config) | +1.7 % base, +5.2 % with B1 | not measured | +5 % moves/s, −32 % snaps | none (flag) | CONDITIONAL (tradeoff) |
| B7 | More islands (768 → 1280–1536) | Mode B launch | n/a (config) | +13–17 % aggregate | +9–15 % aggregate | per-island rate ↓ | none (flag) | CONDITIONAL (search-quality question) |
| D2 | Drop the `greedy_pack` cohort (melt-only init) | Search policy | n/a | e_min 6 = 6; p10 10 vs 14–17 | not measured | No record-level effect shown | none (flag) | NEUTRAL — optional |
| B3 | Fused warp-0 argmax + double-buffered save flag (−2 barriers) | Mode B kernel | EXACT | +0.4 % (+1.2 % on B1+B2) | +0.3 % (−0.7 % on B1+B2) | ~0 | M | NO-GO |
| B4 | `__launch_bounds__(256,6)` to restore 6 blocks/SM | Mode B kernel | EXACT | −1.3 % | +0.4 % | ~0 | S | NO-GO |
| B6 | Warp-aggregated atomics in Step A | Mode B kernel | EXACT | −3.0 % vs B1+B2 | −3.6 % / −3.8 % | negative | S | NO-GO |
| B2-alone | Branchless penalty ALU without hoist | Mode B kernel | EXACT | −1.0 % | −4.8 % | negative | S | NO-GO alone (keep inside B1) |
| C2 | Flat u64 bitset adjacency in `strip_conflict_vertex_cover` | CPU snap path | EXACT | 1.66× (6.6→4.0 µs) | 1.26× / 1.17× | ≈0 (Amdahl) | S | NO-GO (no E2E lever) |
| C3 | BBMC preprocessing (fused degree+adjacency) | CPU D&R/snap | phase-timed copy == prod | — | — | ≈0 in campaigns; matters only for 500-cand A31 holes | M | DEFERRED |
| D1 | Exact min-E augmentation vs 128-sample random greedy | Seed-neighbor | n/a | start E 49 vs 130 | — | No difference in e_min after 2–30 s | (already in prod) | REFUTED as a lever |
| D3 | Exact single-word / greedy pair "teleport" from low-E islands | Search | exact scanner | E=7→6: 51/51; E=6→<6: 0/13 (1-word), 0/13 (2-word) | — | 0 below floor | M | REFUTED (diagnostic kept) |

Effort: S ≤ ½ day, M ≈ 1–2 days, L > 2 days. Speedups for kernels are kernel-time moves/s at 768
islands unless stated; ABAB = median of 3 interleaved rounds × 5 reps.

---

## 2. Baseline roofline and Amdahl map

### 2.1 Mode B kernel (`cuda/mode_b.cu`, 1 block × 256 threads per island)

| Metric (ncu, 768 islands) | A(31,14,15) M=73 | A(32,12,13) M=442 |
|---|---|---|
| Kernel duration (fixed step count) | 11.68 ms | 28.47 ms |
| L1/TEX throughput | 89.5 % | 95.4 % |
| `mio_throttle` stall (cycles/issue) | 5.08 | 6.86 |
| `barrier` stall | 5.76 | 3.80 |
| Warp cycles per issued instruction | 17.84 | 17.19 |
| Registers / occupancy | 48 regs, 5 blocks/SM | 48 regs, 5 blocks/SM |

ptxas: production kernel 48 registers, 0 spills. The pre-`caf1dc109` kernel (`2a0bc33`) compiled to
40 registers (6 blocks/SM); the M-1 fix in `caf1dc109` cost one block/SM of occupancy. At 768 islands
on 128 SMs this is 1.2 waves.

**Roofline position:** memory-pipe (shared-memory LSU) bound, not ALU- or DRAM-bound. Step B's
inner loop reads `s_act_word[k]`, `s_act_ov[k]` and two penalty LUT entries per active neighbour
per swap. That is 4 shared loads per popcount.

Baseline Mode B harness throughput (moves/s, 768 islands, kernel time only):
M=73 6.5–6.9e7, M=113 6.09e7, M=442 2.82e7, M=647 2.39e7. This matches production campaign telemetry:
A31 64.8–65.6M, A(32,12,13) 26.3M, A(32,12,15) 21.5M.

### 2.2 Campaign-level Amdahl map (production `cwc mode-b`, 15–30 s runs, 5 s telemetry windows)

| Component | A31 M=73 | A(32,12,13) M=442 | A(32,12,15) M=647 |
|---|---|---|---|
| `gpu_busy` | 97.1–97.5 % | 98.6–98.9 % | 99.1 % |
| Mode B kernel ms / 5 s window | ~4870 | ~4900 | ~4930 |
| Scan ms / 5 s (separate stream, overlaps) | 460–700 | 890–1520 | 40–175 |
| `host_gap_ms` / 5 s | 108–120 | 13–56 | 2–42 |
| BBMC p50 (CPU pool) | 0.002 ms | 0.003 ms | — |

Conclusions:
- Mode B moves/s is set by the Mode B kernel: ≥97 % of GPU time, and host gaps are ≤2.4 %. A kernel
  speedup s gives an E2E moves/s ceiling of ≈ s. This was confirmed by measurement (§3.B1).
- CPU work (BBMC, strip-VC, snap bookkeeping) runs in an overlapped pool and is ≈0 % of the critical
  path. **The Amdahl ceiling for any CPU-side optimisation of Mode B is ≈1.00×.**
- Scans compete with Mode B for SMs and do not add serial time. Their GPU share is 1–30 % of the
  window depending on target.

### 2.3 D&R (`cwc dr`, A(32,12,13), k ∈ {12,16,20}, 15 s)

Measured: 21,841 holes, 87,362 holes/min, per hole gpu p50 0.581 ms vs total ≈0.687 ms; cpu(BBMC)
p50 0.003 ms, cand p50 17. **The scan is 85 % of per-hole time**, so the scan-only Amdahl ceiling is
1/0.15 ≈ 6.5×.

Production single-hole scan kernel (ncu, A(32,12,13)): 615 µs, 22 regs, 95 % achieved occupancy,
SM throughput 79 %, L1/TEX 71 %, 14.4 warp-cycles/issue, with no dominant stall (`not_selected` 3.0,
`wait` 2.7). This is **already near compute-saturation per hole**. The only big lever is sharing work
across holes (A1).

### 2.4 orbit-search (A31, `--group auto`, 10 s budget)

Enumeration over 8 groups = 2,271 ms (99.7–535.8 ms per group). Graph build ≤17.6 ms. Enumeration is
≈23 % of the 10 s wall. The remainder is budgeted clique/tabu search.

### 2.5 CPU code generation

`objdump` of the baseline binary (built with `target-cpu=native`): 125 scalar `popcnt`, 37
`vpopcnt{d,q}`, 5,542 lines touching `zmm`. AVX-512 (including VPOPCNTDQ) is in use where the
autovectoriser applies. `strip_conflict_vertex_cover` and `enumerate_valid_orbits` use scalar
`popcnt`. The latter's hot cost is the bit-loop in `permute_word` (addressed by C1). No compiler-flag
lever was identified.

---

## 3. Detailed results

All kernel numbers below use `bench/modeb_bench.cu`. It includes the kernel source via `VARIANT_FILE`
and builds deterministic initial states, as in a campaign ladder:
- seed plus perturbations, plus 1 random distinct word;
- lid = isl/8;
- regime = (lid/4) % 4;
- geometric temperatures;
- PAWS on regime 3;
- strict_pow 2 on regime 1 or (regime 3 with odd lid).

Each rep runs warm steps, then timed steps, then dumps all island state (codes, energies, PAWS weights,
RNG) and FNV-hashes it. **Parity gate:** a variant's timing counts only if its hash equals the
production kernel's hash for the same inputs. All variants listed passed; `deterministic=yes` on every
rep. Inter-process noise is 5–6 %, so conclusions use interleaved ABAB rounds.

### B1 + B2 — Hoisted old-swap energy + branchless penalty (GO)

**Idea.**
- The swap delta was `Σ_k [pen(new_ov_k) − pen(old_ov_k)]`. The old term does not depend on the swap.
  It is accumulated once in Step A (`atomicAdd(&s_old_soft, wt·pen_soft[ov])`,
  `atomicAdd(&s_old_strict, pen_strict[ov])`, integer, hence order-independent and exact).
- Step B then computes only `popc(xc & s_act_word[k])` per neighbour, where `xc = x_u ^ (1<<b1) ^ (1<<b0)`.
- B2 replaces the two shared LUT reads with
  `ex = max(o − max_ov, 0); strict = pow2 ? ex² : ex; soft = strict·scale + (o == max_ov ? margin : 0)`.
- Net effect per (swap, neighbour): 4 shared loads → 1 (2 with PAWS weights).

**Parity.**
- Bench: identical hashes on all 4 targets × all regimes, PAWS included.
- Production port (scratch copy `e2e/`, patch in `logs/hoist_patch.diff`, 76 lines):
  - `cwc parity-mode-b`: "ALL MODE B STEP-B & STEP-C PARITY TESTS PASSED (100% BIT-EXACT, 0 DUPLICATES)", including PAWS islands and GPU resume.
  - `cwc parity`: "ALL ZERO-TRUST PARITY TESTS PASSED".
  - `cargo test --release`: 18/18.

**ptxas:** 48 regs, 0 spills (unchanged).

**Kernel throughput (moves/s, 768 islands):**

| Variant | M=73 | M=113 | M=442 | M=647 |
|---|---|---|---|---|
| base | 6.54e7 | 6.09e7 | 2.82e7 | 2.39e7 |
| B1 hoist only | 9.89e7 (1.51×) | 9.07e7 (1.49×) | 4.64e7 (1.65×) | 3.85e7 (1.61×) |
| B1+B2 | 1.089e8 (1.67×) | 9.65e7 (1.58×) | 5.39e7 (1.91×) | 4.57e7 (1.91×) |

ABAB medians vs base: 1.576× (M=73), 1.906× (M=647). A second ABAB (2 rounds × 5 reps): 1.618× / 1.586× / 1.985× / 1.907×
for M = 73/113/442/647.

**ncu (same step count):**

| Metric | base M=73 | B1+B2 M=73 | base M=442 | B1+B2 M=442 |
|---|---|---|---|---|
| Duration | 11.68 ms | 7.50 ms | 28.47 ms | 14.88 ms |
| L1/TEX | 89.5 % | 49.6 % | 95.4 % | 45.5 % |
| `mio_throttle` | 5.08 | 0.21 | 6.86 | 0.21 |
| `barrier` | 5.76 | 4.38 | 3.80 | 2.36 |
| cycles/issue | 17.84 | 12.41 | 17.19 | 10.90 |

**End-to-end (production `cwc mode-b`, 15 s, seed 5, 2 interleaved rounds, base vs patched copy):**

| Target | base moves/s | B1+B2 moves/s | E2E speedup | snaps completed (base → B1+B2) | isl_e_min |
|---|---|---|---|---|---|
| A(31,14,15) M=73 | 65.4M | 102.1M | **1.56×** | 714 → 870–873 | 6 / 6 |
| A(32,12,13) M=442 | 26.3M | 50.0M | **1.90×** | 756–761 → 945–1092 | 1–2 / 1 |
| A(32,12,15) M=647 | 21.5M | 41.2M | **1.92×** | 333–352 → 350–421 | 7–8 / 7–8 |

`gpu_busy` drops by about 1 pp and `host_gap` rises (e.g. 12→82 ms per 5 s on A(32,12,13)). The host
loop now accounts for a larger fraction, so B8 becomes relevant.

**Limitation.** Moves/s is a throughput metric. No record-level benefit was measured in 15 s runs
(none expected at that horizon). The new bottleneck is the barrier stall (~35 % of issue at M=73).

### B2 alone — branchless penalty without hoist (NO-GO alone)

Bit-exact, 48 regs. ABAB: 0.990× (M=73), 0.952× (M=647). Without the hoist, the old-overlap term still
needs `s_act_ov[k]` plus two evaluations. ALU replaces one cheap load with more instructions.
It only pays when combined with B1, where it adds +10–18 % on top of the hoist.

### B3 — Fused warp-0 argmax/bit-split + double-buffered `s_save_best` (NO-GO)

This removes 2 of ~10 `__syncthreads` per step. Bit-exact, 48 regs. ABAB vs base: 1.004× (M=73),
1.003× (M=647). On top of B1+B2: 1.594/1.576 = +1.1 % (M=73), 1.892/1.906 = −0.7 % (M=647). In the
second sweep, B1+B2+B3+B6 = 1.576 vs B1+B2+B6 1.569 at M=73.

This sits within noise despite barriers being the top stall after B1. Removing two barriers does not
shorten the critical path, because the remaining barriers still serialise the same phases.

### B4 — `__launch_bounds__(256, 6)` (NO-GO)

This forces 40 regs (8 B spill), so 6 blocks/SM. ABAB 0.987× (M=73), 1.004× (M=647). Stacked with
B1+B2+B3 ("all6"): 1.663× (M=73) vs 1.594× without B4 (+4 %), but 1.810× vs 1.892× at M=647 (−4 %).
Occupancy is not the limiter once the LSU pressure is gone. Do not trade spills for occupancy.

### B5 — 128-thread block (CONDITIONAL)

Step B uses a strided loop over `n_swaps ≤ 255`. B1+B2+B5: 56 regs, 9 blocks/SM at M=73. Bit-exact.

| Islands | M=73 | M=113 | M=442 | M=647 |
|---|---|---|---|---|
| 768, vs B1+B2 | +15 % (1.189e8 vs 1.031e8) | +1.8 % | −16 % | −12 % |
| 1536, vs B1+B2 | +11.6 % | +3.0 % | −4.7 % | −0.2 % |
| ABAB-2 (768), speedup vs base | 1.763× (B1+B2 1.618×) | 1.610× (1.586×) | 1.617× (1.985×) | 1.686× (1.907×) |

Mechanism: the w·(n−w) swap count is 225 for A(31,14,15) and ≤ 247 for the others. A 128-thread block
does 2 passes, which pays at small M (per-step fixed costs dominate, more blocks/SM). It loses at large M,
where Step B is long and the second pass is serial.

**Recommendation:** template the kernel on block size and dispatch on M (switch near M≈150; the crossover
was not pinned down between 113 and 442). Deferred to Phase B because the gain applies only to small-M
targets.

### B6 — Warp-aggregated atomics in Step A (NO-GO)

Uses `__ballot_sync` + one `atomicAdd` per warp for slot reservation and `__reduce_add_sync` for the
hoisted sums. Bit-exact, but ptxas reports **20 B spill stores** at 48 regs. Relative to B1+B2:
−3.0 % (M=73), −1.5 % (M=113), −3.6 % (M=442), −3.8 % (M=647). Step A atomics are not contended enough
to matter; at most a few dozen actives per step.

### B7 — Island count (CONDITIONAL, search-quality tradeoff)

Aggregate moves/s (kernel), base / B1+B2+B3:

| Islands | 512 | 640 | 768 | 1024 | 1280 | 1536 |
|---|---|---|---|---|---|---|
| M=73 base | 5.92e7 | 6.43e7 | 6.95e7 | 7.19e7 | 7.19e7 | 7.60e7 |
| M=73 B1+B2+B3 | 1.051e8 | 1.091e8 | 1.101e8 | 1.202e8 | 1.244e8 | 1.290e8 |
| M=442 base | 2.31e7 | 2.33e7 | 2.82e7 | 2.76e7 | 3.07e7 | 3.17e7 |
| M=442 B1+B2+B3 | 4.40e7 | 4.53e7 | 5.65e7 | 5.60e7 | 6.09e7 | 6.04e7 |
| M=647 base | 1.87e7 | 1.92e7 | 2.39e7 | 2.38e7 | 2.59e7 | 2.59e7 |
| M=647 B1+B2+B3 | 3.61e7 | 3.74e7 | 4.53e7 | 4.80e7 | 5.22e7 | 5.14e7 |

Going 768 → 1280 islands gives +9–17 % aggregate throughput, purely from better wave quantisation and
latency hiding. The per-island step rate falls by 25–35 %, though. Whether more, slower islands beat
fewer, faster ones depends on search dynamics that this session cannot measure. Treat this as a
campaign-policy question, not a performance fix.

### B8 — Steps per round (CONDITIONAL)

Production A31, 15 s, seed 5:

| `--steps-per-round` | base moves/s | B1+B2 moves/s | snaps (base / B1+B2) |
|---|---|---|---|
| 2000 (default) | 65.6M | 102.2M | 714 / 873 |
| 4000 | 66.4M | 106.5M | 650 / 730 |
| 8000 | 66.7M | 107.6M | 493 / 595 |

After B1 the host round-trip is a larger fraction (+5.3 % at 8000). That costs about 32 % of snap/D&R
feedback cycles. Recommend making the default M-aware only after B1 lands, and only if snap yield per
cycle is shown not to matter.

### A1 — Batched multi-hole scan (GO, needs D&R redesign)

**Kernel.** `scan_batch_kernel` scans B holes (each = code minus k words) in one pass over the C(n,w)
tile space:
- each code word carries a presence mask `pres` (bit h = "word present in hole h");
- words present in every hole are binned first;
- a candidate keeps `alive &= ~pres[k]` for each conflicting word, exiting early when `alive == 0`;
- the output is (word, hole-mask).

Tile, lower-16 and kill-bin construction are ported verbatim from `rs/gpu.rs`. 40 regs (production
scan 22).

**Parity:** per-hole sorted candidate sets identical to B sequential `cwc_gpu_scan` calls, for every
configuration below.

Kernel time, sequential production scans vs one batched launch, k=4:

| Target | B=1 | B=4 | B=16 | B=32 |
|---|---|---|---|---|
| A(31,14,15) L=72 | 0.80× | 3.09× | 8.82× | 10.70× (13.40 → 1.25 ms) |
| A(28,12,13) L=112 | 0.68× | 2.58× | 8.37× | 10.30× |
| A(32,12,13) L=441 | 0.70× (0.611 → 0.872 ms) | 2.77× | 10.77× (9.208 → 0.855 ms) | — |
| A(32,12,15) L=646 | 0.66× | 2.62× | 10.14× | 19.88× (30.76 → 1.547 ms) |

k sensitivity, A(32,12,13), B=16: k=2 10.92×, 6 10.45×, 8 10.21×, 12 9.74×, 16 8.93×, 24 7.52×.
Larger holes → more words absent from some holes → weaker shared early exit.

ncu (A(32,12,13), B=16): 908 µs for 16 holes vs 615 µs for 1, SM throughput 80 %, occupancy 92 %.
The win comes from amortising the candidate × code popcount work across holes, not from better
per-thread efficiency.

**E2E projection (not measured).** Per-hole D&R time is 0.581 ms scan + ~0.106 ms other. With B=16 at
A(32,12,13) k≈16 the scan is ≈0.06 ms/hole, giving ≈0.17 ms/hole and **≈4× holes/s**. The ceiling from
§2.3 is 6.5×.

This requires D&R to generate B holes per state step (e.g. B different k-subsets of the same current
code) and to consume B candidate sets. That changes D&R's move-acceptance semantics. It cannot be done
as a drop-in replacement, and the search-quality effect of batch-generated holes is unmeasured.

Mode B snaps could also batch scans across islands, but scans already overlap with Mode B there (§2.2),
so the projected gain is only the SM share freed (≤30 %).

At B=1 the batched kernel is 20–34 % slower, so **keep the single-hole kernel** for B=1.

### C1 — Byte-sliced permutation LUT for orbit enumeration (GO)

**Change.**
- `permute_word` loops over set bits. Each group element is precomputed as 4×256 u32 tables, so
  `y = T0[x&255] | T1[x>>8&255] | T2[x>>16&255] | T3[x>>24]`.
- That is 4 KiB per element. The bench builds one table set for every group element up front: 3.6 MiB
  for |G| = 930, shared read-only across threads via `Arc` (see `rbench/src/orbit_lut.rs`). Build cost
  is included in the timings.

**Parity:** orbit count, representatives, members, weights and tested count are identical for 7 groups.

16 threads, 5 reps (ms, median [min, max]):

| Group | base | LUT | Speedup |
|---|---|---|---|
| agl:31 | 120.0 [116.3, 124.0] | 50.5 [46.3, 61.8] | 2.37× |
| agl:31:3 | 202.9 | 67.3 | 3.02× |
| agl:31:6 | 206.3 | 66.6 | 3.10× |
| dihedral:31 | 201.3 | 67.7 | 2.97× |
| cyclic:31 | 231.3 | 96.4 | 2.40× |
| dihedral:30 | 175.6 | 56.1 | 3.13× |
| block:15x2 | 526.0 | 293.4 | 1.79× |

Thread scaling (dihedral:31): 1 / 4 / 8 / 16 / 32 threads → 3.02 / 2.99 / 2.92 / 2.93 / 2.95×. The gain
is per-element work, not memory bandwidth. Both versions saturate at 16 threads (V-cache CCD), so do not
assume 32-thread scaling.

**E2E:** enumeration is ≈23 % of a 10 s auto run. Projected wall-time gain is ≈1.15–1.2× if the search
budget is not fixed. If it is time-budgeted, the freed ~1.5 s goes to search instead.

### C2 — Bitset adjacency in `strip_conflict_vertex_cover` (NO-GO)

Uses a flat `u64` bitset adjacency and an identical RNG draw sequence. Run on 200 perturbed codes per
target; parity EXACT (same cover).

| Target | base µs/call | bitset µs/call | Speedup |
|---|---|---|---|
| A(31,14,15) M=73 | 6.6 | 4.0 | 1.66× |
| A(32,12,13) M=442 | 61.9 | 49.2 | 1.26× |
| A(32,12,15) M=647 | 107.5 | 92.2 | 1.17× |

The calls happen once per snap: ≤ 70 snaps/s × 0.1 ms ≈ 0.7 % of one core, in an overlapped CPU
pool. The Amdahl E2E effect is ≈0. Not worth the code churn.

### C3 — BBMC preprocessing (DEFERRED)

Real D&R holes were dumped from the scanner (32 holes per k) and fed to
`cwc::maxclique::solve_hole_repair_budgeted`, plus a phase-timed copy verified to give identical nodes,
upgrades and alternates.

| Hole set | mean cands | mean nodes | µs/hole | degree / kernelize / adjacency / expand |
|---|---|---|---|---|
| A(32,12,13) k=12…24 | 12–25 | 0 | 0.50–0.98 | — (trivial) |
| A31 k=16 | 33 | 2.3 | 4.1 | 30 / 11 / 43 / 17 % |
| A31 k=20 | 128 | 17 | 60 | 32 / 4 / 52 / 12 % |
| A31 k=24 | 502 | 252 | 1,962 | 15 / 0 / 24 / 60 % |

On the A(32,12,13) holes BBMC is sub-microsecond, consistent with the production p50 of 2–3 µs. On A31
with large holes, the O(n²) degree pass plus the adjacency rebuild (two full popcount passes over the
same pairs) costs 40–84 % of BBMC time.

A fused pass (build the bitset once, take degrees by popcount, kernelize on bitsets, then permute) is a
plausible ~1.5–2× on those holes. It was **not prototyped**: in every measured campaign BBMC is off the
critical path. Revisit only if A31-class D&R with k ≥ 20 becomes a campaign.

### D1 — Exact min-E augmentation vs random greedy (REFUTED as a lever)

`seed-neighbor` (A(32,14,16) → A(31,14,15), target M=73), same input:
- exact augmentation (production, `caf1dc109`): start strict **E=49**, 46 conflicting words;
- pre-fix random-greedy binary: **E=130**, 61 conflicting words.

Each was then used as `--alt-target-file` with `--init-mode lifted` in 30 s Mode B runs (2 seeds each).
Island minimum energy:

| Start | t=2 s | t=6 s | t=10 s | t=30 s |
|---|---|---|---|---|
| exact (E=49), seeds 1/2 | 42 / 43 | 0* / 41 | 42 / 41 | 43 / 44 |
| random (E=130), seeds 1/2 | 43 / 44 | 43 / 43 | 43 / 42 | 42 / 43 |

\* The t=6 s `isl_e_min=0` sample (exact, seed 1) is a telemetry sample coinciding with a snapshot
`best_m=72` reset; no M=73 record was produced (`record_paths=[]`, `zero_e_record_hits=0`).

Mode B erases a 2.6× difference in starting energy within 2 s (~1.3e8 moves). The exact augmentation is
correct and cheap, so keep it, but better starting points are not a lever for this pipeline.

### D2 — Cohort reallocation: melt-only init (NEUTRAL)

Production A31 M=73, 30 s, 3 seeds each, `--init-mode mixed` (4 cohorts) vs `melt`:

| Init | e_min | p10 | p50 | p90 | greedy_pack best_e | moves/s |
|---|---|---|---|---|---|---|
| mixed (3 seeds) | 6 / 6 / 6 | 16 / 17 / 14 | 100–101 | 171–175 | 61 / 64 / 62 | 6.48–6.51e7 |
| melt (3 seeds) | 6 / 6 / 6 | 10 / 10 / 10 | 92 | 170–175 | — | 6.21–6.29e7 |

The `greedy_pack` cohort never gets near the frontier (best E 61–64 vs 6). Removing it tightens the
low-E tail (p10 14–17 → 10) but leaves e_min unchanged. Moves/s is 3–4 % lower with melt-only;
cause not isolated, plausibly more conflict-heavy states. Optional config change with no demonstrated
record effect.

### D3 — Exact "teleport" moves from low-E islands (REFUTED; diagnostic result)

`mb_dump` (B1+B2+B3 kernel) ran 768 A31 islands for 40,000 steps and dumped the states. Energy histogram:
E=6: 16 islands, E=7: 92, E=8: 77, …

The 1-word teleport uses `rbench_gpu`:
- for each word u with conflict, remove u and run the production exact `scan_min_e_cavities` over all
  C(31,15) words;
- take the best re-insertion.

| Experiment | Result |
|---|---|
| 1-word exact teleport, 64 lowest-E distinct states | E=7 → 6 in 51/51; E=6 → <6 in 0/13; 21 ms GPU per state |
| 2-word exact-greedy re-insertion on E=6 states (all pairs) | 0/13 improve; each state has 417 pairs that return exactly to E=6 (plateau); 22 s total |
| Structure of E=6 states | 9 distinct sets, **every one = the 72 record-seed words + 1 extra word** |

Since the 1-word exact search over every u, including the extra word, finds nothing below 6, the
minimum cavity energy of the A(31,14,15) M=72 record is exactly 6. Mode B's best islands at M=73 are
therefore the trivial lift (seed + one best cavity word), and local exact moves of size ≤2 cannot
improve them.

**Implication:** throughput gains (B1) make Mode B reach this floor faster, but they do not move it.
Escaping needs moves that remove several seed words at once. D&R with larger k does this, which is
where A1 helps. Larger-radius changes of the cohort design could also. This is a hypothesis; it was not
tested here.

---

## 4. Stacking analysis and roadmap

**Stacking (measured where stated).**
- Mode B: B1+B2 is the whole win.
  - B3, B4 and B6 do not stack positively (B3 within ±1 %, B4 ±4 % depending on M, B6 −3 to −4 %).
  - B5 stacks only at small M (+9–15 % at M=73).
  - B7 and B8 stack multiplicatively at the throughput level (+9–17 %, +5 %), but they change search
    dynamics.
  - Measured E2E B1+B2: 1.56–1.92×. Projected B1+B2+B5(M≤113)+B8: ≈1.75× (M=73) and ≈2.0× (M=442/647),
    with B5 off at large M.
- D&R: A1 is projected to give ≈4× holes/s (scan share 85 % → ~35 %). After A1 the non-scan host part
  (~0.1 ms/hole) becomes the next bottleneck.
- Mode B + scans: Mode B runs about 2× more snaps per second after B1 (+22–34 % snaps measured), so scan
  GPU share rises. Batching snap scans across islands (A1 reuse) would stop that from eating into Mode B
  SM time. Projected impact ≤10 %, unmeasured.
- CPU (C1–C3): only C1 has an E2E effect, and only for orbit-search.

**Phase A (low risk, bit-exact, immediate):**
1. Port B1+B2 into `cuda/mode_b.cu` (`logs/hoist_patch.diff` is a verified starting point: production
   parity suites and 18 tests pass). Keep the old `eval_swap_deltas_*` helpers only for the CPU
   oracle.
2. Port C1 (LUT `permute_word`) into `rs/orbit_search.rs` with the existing parity harness. Zero
   external crates.

**Phase B (design work, measurable):**
1. A1 batched scan, with D&R generating B holes per state. Measure holes/s and record-level search
   quality against the current D&R, in time-equal runs.
2. B5 block-size dispatch (128 for M ≲ 150, 256 otherwise). Pin the crossover with an M sweep.
3. Re-tune `--steps-per-round` (B8) and the island count (B7) after B1, judged by time-to-target-E,
   not moves/s.
4. Address the post-B1 barrier stall. This needs a Step A/B/C restructuring, e.g. warp-per-island for
   M ≤ 128, because removing individual barriers (B3) does not help.

**Deferred / rejected:**
- Deferred: C3 (fused BBMC preprocessing, only for large-hole A31 D&R); D2 (melt-only init, optional).
- Rejected with evidence: B2 alone, B3, B4, B6, C2, D1 (as a lever), D3 (≤2-word exact moves cannot
  leave the A31 E=6 floor).

---

## 5. Reproducibility log

**Environment.**
- GPU: NVIDIA GeForce RTX 4090, driver 615.71.09, max SM clock 3165 MHz, 24,564 MiB.
- CPU: AMD Ryzen 9 7950X3D, 16 cores / 32 threads, Linux 7.3.0-1005-aws.
- CUDA: nvcc 13.4.92, `CUDA_HOME=/home/user/DEV/rad/matrix-multiplication-flip-graph/work/envs/cuda-13.4.3`
  (the build.rs default); ncu from the same toolkit.
- Rust: rustc 1.100.1 (2026-11-25), `.cargo/config.toml` `target-cpu=native` (copied from repo).
- Idle check: GPU utilisation 0 % at 09:30 between experiments. The start-of-session pre-flight
  output was not retained in the scratch logs.
- Repository: `caf1dc109` (clean). Nothing in it was modified except this file.

**Scratch layout (`/tmp/cwc_opt_research/`, not persisted, regenerable).**

| Path | Contents |
|---|---|
| `base/` | rsync copy of `constant-weight-codes/` (excl. `target`, `work`, `dashboard`), built `--release` |
| `e2e/` | copy of `base/` with B1+B2 ported into `cuda/mode_b.cu` (`logs/hoist_patch.diff`) |
| `proto/mode_b_base.cu` | exact copy of production kernel |
| `proto/mode_b_prefix_2a0bc33.cu` | pre-M-1-fix kernel (ptxas reference only) |
| `proto/mode_b_var.cu` | variant kernel, macros `V_HOIST V_ALU V_RED V_MINB V_B128 V_WAGG` |
| `bench/modeb_bench.cu`, `bench/run_t1.sh` | Mode B harness (`DUMP=` env dumps island states) |
| `bench/scan_bench.cu` | batched vs sequential scan harness (`DUMPH=` dumps holes + candidates) |
| `rbench/` | Rust crate depending on `cwc` (path, `default-features=false`): modes `orbit`, `strip`, `bbmc` |
| `rbench_gpu/` | Rust crate depending on `cwc` (GPU): 1-word / 2-word teleport |
| `ncu/*.ncu-repz` | Mode B base / hoistalu / hoistalu_red (A31, A(32,12,13)); scan + scan_batch |
| `logs/` | all raw outputs referenced above (`t1_*.txt`, `t3_*.txt`, `e2e_*`, `spr_*`, `ptxas_*`, `dr_base.log`, `orbit_*.log`) |
| `t4/` | Track 4 inputs and outputs (augmented seeds, runs, state dumps, hole dumps) |
| `runs/` | campaign outputs (orbit-search `work/orbits` landed here because cwd was `runs/`) |

**Build commands.**
```bash
R=/tmp/cwc_opt_research
export CUDA_HOME=/home/user/DEV/rad/matrix-multiplication-flip-graph/work/envs/cuda-13.4.3
rsync -a --exclude target --exclude work --exclude dashboard /home/user/DEV/rad/constant-weight-codes/ $R/base/
(cd $R/base && TMPDIR=$R/logs cargo build --release --target-dir $R/base/target)
# Mode B variants (example: B1+B2)
cd $R/bench && $CUDA_HOME/bin/nvcc -O3 --std=c++17 -arch=sm_89 -lineinfo -Xptxas -v \
  -DVARIANT_FILE='"../proto/mode_b_var.cu"' -DV_HOIST -DV_ALU modeb_bench.cu -o mb_hoistalu 2> $R/logs/ptxas_hoistalu.txt
$CUDA_HOME/bin/nvcc -O3 --std=c++17 -arch=sm_89 scan_bench.cu -o scan_bench
(cd $R/rbench && TMPDIR=$R/logs cargo build --release --target-dir $R/rbench/target)
(cd $R/rbench_gpu && TMPDIR=$R/logs cargo build --release --target-dir $R/rbench_gpu/target)
```

**Run commands (representative).**
```bash
S=$R/base/seeds
./mb_hoistalu $S/a31_14_15_72.hex 31 14 15 768 200 3000 5     # seed n d w islands warm timed reps
./scan_bench $S/a32_12_13_441.hex 32 12 13 16 4 5               # seed n d w B k reps
$R/rbench/target/release/rbench orbit 31 14 15 dihedral:31 16 5
$R/rbench/target/release/rbench strip $S/a32_12_13_441.hex 32 12 13 5
PHASES=1 $R/rbench/target/release/rbench bbmc $R/t4/holes_a31_k24.txt 8 8 5
DUMP=$R/t4/states_a31.txt $R/bench/mb_dump $S/a31_14_15_72.hex 31 14 15 768 0 40000 1 1
$R/rbench_gpu/target/release/rbench_gpu $R/t4/states_a31.txt 31 14 15 64 [pair]
# E2E: identical flags for base/ and e2e/ binaries
cwc mode-b --n 32 --d 12 --w 13 --seed-file $S/a32_12_13_441.hex --seconds 15 --seed 5 \
  --out-dir ... --records-dir ... --run-dir ... --metrics-sec 5
(cd $R/e2e && ./target/release/cwc parity-mode-b && ./target/release/cwc parity && cargo test --release)
ncu --kernel-name regex:cwc_mode_b_kernel --section SpeedOfLight --section Occupancy \
    --section WarpStateStats --section LaunchStats -o <name> -f <bench cmd>
```

**Binary SHA-256.**

| Binary | SHA-256 |
|---|---|
| `base/target/release/cwc` (baseline) | `5fc7ce36e77c7255f48c9bfdeb01df0e4569393997f067482ef01e1b2722ad85` |
| `e2e/target/release/cwc` (B1+B2 port) | `bb5fb215a79eeeab36eb0688d20ef4efa637e60aaa38e7355eb269300525a149` |
| `bench/mb_base` | `25ff00c962a18827f0bb84a123ca7b5636fdfd6c51d44942b8046fe06fab9c11` |
| `bench/mb_var0` | `73d5e8e9c55b5ca248bc13931b924e8b35c6d202d2529aff44d7588a0835fc0a` |
| `bench/mb_alu` | `ce5c4b2cb9a7f1b0707de564b6b2fd9bcee8a11d94c2268e7771344a00fc3ac7` |
| `bench/mb_hoist` | `9a72cf57aec7b0d975289028a71a5c8b5e269ace422e3b8609bbd21f0ae9d697` |
| `bench/mb_hoistalu` | `5cd4b58ecc151d8ba918bbb373f9c303a26c7d947c8ffdb7a85388a019d9c4c5` |
| `bench/mb_hoistalu_red` | `6524917d085f028c8ebee9276696c1a3fe09ad6276a7afc2953f8954c2d54580` |
| `bench/mb_red` | `9b6ed2bf84138b832f80cebe2322480da750bc18a766b2f083b6b43882d9be82` |
| `bench/mb_minb6` | `cc62e49ab59a766769ae85eab15fce9265cc91f8baa9f951c595a62a165033d7` |
| `bench/mb_b128` | `e3efa56d79be5fd4532e820ef0e39acbcd6f83c81bdef929fe4edc7bdff2a743` |
| `bench/mb_hoistalu_b128` | `92196148dc622e0fdda80d518e47ac519fbdbc3989a4b7babdf3a0281d079771` |
| `bench/mb_all6` | `f67569d505e5657d2404636bba81784b8866cb676d04777a11aeacce71ac720b` |
| `bench/mb_hoistalu_wagg` | `2bb75188db3bd12487fba982e34e17df501290782ce6684438f1ca6262aae121` |
| `bench/mb_hoistalu_red_wagg` | `c6d28d844c8377a79dadedc0088c97afbc5a48b2c3552f4a2ffa292f4d592571` |
| `bench/mb_hoistalu_wagg_b128` | `57854474e0c7c445c734641c63a0d04206207ba027f9e49bc4c55626d0cd0735` |
| `bench/mb_dump` | `4355dd2435ebf4f21b0c1d422d4dce45d5b59a434ee00638eff5eacd903683a4` |
| `bench/scan_bench` | `80b39408355029e9598554b1f089fccb979b71c9186395263aa917cbd50870e7` |
| `rbench/target/release/rbench` | `157c4e64bc550c79fe5fbeca2dc551fa25c6ddec7c5c20dbc3de69bcf9903ac1` |
| `rbench_gpu/target/release/rbench_gpu` | `2b4e8438d40c644256f2ac1a67a38882eab75bffb434a775b6de1c4bdc7e32b4` |

**ptxas (`cwc_mode_b_kernel`).**
- base / var0 / alu / hoist / hoistalu / hoistalu_red / red: 48 regs, 0 spill.
- minb6 / all6: 40 regs, 8 B spill.
- b128 / hoistalu_b128 / hoistalu_wagg_b128: 56 regs, 0 spill.
- hoistalu_wagg / hoistalu_red_wagg: 48 regs, 20 B spill.
- Production scan kernel: 22 regs; `scan_batch_kernel`: 40 regs.
- Pre-fix kernel (`2a0bc33`): 40 regs.

**Methodology notes and limitations.**
- Every timed configuration ran warm-up steps, then ≥5 reps; medians are reported with min/max in the
  raw logs.
- Inter-process noise is 5–6 %: base M=73 ranged 6.54e7–6.95e7 between processes. Rankings within
  ±5 % therefore come only from interleaved ABAB rounds, and differences below ~2 % are treated as
  neutral.
- Every A/B was time-boxed to ≤5 min. E2E campaign runs are 15–30 s and measure throughput and short-
  horizon energy statistics, not record discovery rates.
- Projected figures (A1 E2E, C1 E2E, stacked estimates) are arithmetic on measured components and
  are labelled as such.
- The scratch directory is in `/tmp` and will not survive a reboot. Everything in it is regenerable
  from the commands above plus `caf1dc109`. The only non-trivial authored sources are
  `proto/mode_b_var.cu`, the bench harnesses and the two Rust bench crates. If those are needed long
  term, they should be moved into a tracked research directory, which was outside this task's
  write-scope.

## Phase C: follow-up to the 30-min A(32,12,13) run (2026-12-09)

30-min `cwc mode-b` A(32,12,13), seed 42: 51.77M mv/s, 77,996 snaps (50,448 barrier-breaker),
best coherent E=1 from minute ~8 on, max out-of-hull 4, no M=442. Best M=441 code VERIFIED.
PT acceptance 3.5 %, the whole-ladder scale tuner pinned at its 2.5 clamp.

Three candidate fixes were implemented and A/B-tested (seed 42; 480 s and 120-240 s isolation runs):

| Variant | snaps / 120 s | PT acc | isl_e_min (2nd half) | Verdict |
|---|---|---|---|---|
| Baseline (86d6a00bb), seeds 42 / 7 | 14,831 / 9,838 | 9 % | 7-12 | reference |
| Pinned T_min + per-pair gap tuner (compress to 0.5x) | 3,459 | 18.9 % | 2 | rejected as default |
| Same, design ladder (no compression) | ~3,300 | 11.6 % | 3-4 | - |
| Same, ladder heated x2.5 like baseline | 11,747 | 6.3 % | - | heat drives snap flow |
| + (cohort, regime) snap buckets, seeds 42 / 7 | 11,185 / 12,994 | 9 % | - | mixed; r2_margin tries unchanged (~270-300) |
| + batched barrier-breaker scans vs not | 3,459 vs 3,352 | - | - | no GPU-time gain (20.0 vs 18.9 s scan) |

Conclusions:
- The heated ladder trades island depth for ~3.5x more snap candidates (fresh states). The cold
  pinned ladder fixes PT acceptance and island energy but cuts novel/escape hits 4-5x;
  in 8 min both reached E=1. Not adopted.
- Batching the nested barrier-breaker bases gives no measurable gain: the largest hole dominates
  the batched kernel cost. My Phase B note ("0 sweeps") was wrong - barrier sweeps are 65 % of
  snaps in long runs - but the batching conclusion (no gain) holds for a different reason.
- r2_margin starvation is not a selection-bucket problem: its islands rarely produce new eligible
  best states. Open question.
- Kept: telemetry fix (spectrum island `regime` was (idx/4)%4, wrong for PT ladders), summary
  `gpu_scan_ms`, nested-hole {0,4,8,12} batched-scan parity case.

### Phase C follow-ups

**Second 30-min run (same command, seed 42):** 52.2M mv/s, 69,609 snaps, 8,846 novel / 820
escape hits, max out-of-hull 5, best coherent E_p1 = 2, no M=442. Within run-to-run variance of
the first run, as expected (the search code was unchanged).

**Spurious `isl_e_min = 0` (fixed):** injected/re-seeded islands carry a `cur_strict_e = 0`
placeholder in the host meta until the GPU re-initializes them (`initialized == 0`). The
timeseries counted them, producing `isl_e_min = 0` in 29/359 rows of that run. These islands are
now excluded from the energy and stall statistics. The per-regime `share_pct` / `mean_e` stats
also used `(isl / 4) % 4` and now use the real PT regime.

**Why r2_margin (and r3_paws) starve.** A snap candidate needs at most `3 x snap_k_max = 60`
conflict words. At the end of the run:

| Regime | Islands eligible | Conflict words p50 |
|---|---|---|
| r2 | 0/64 | 152 |
| r3 | 0/65 | 159 |
| r0 / r1 | 24/64 each | about 110–122 |

r2 made 234 snap tries in minute 1 and only 55 in the remaining 29 minutes; r3 behaves the same.

The cause for r2: its soft energy is `16 x strict + 1 per kissing pair (distance exactly d)`. A
valid A(32,12,13) code has ~31,400 distance-12 pairs, so the margin term dominates and the
dynamics trade kissing pairs for conflicts. Its islands sit at a mean strict E of ~240.

Test: raising the strict scale 16 -> 64 (kernel + CPU; parity passes):

| Seed | r2 eligibility | r2 tries | r2 novel | Total novel | Total escape |
|---|---|---|---|---|---|
| 42 | 0/64 -> 54/64 | 280 -> 1,206 | 55 -> 268 | -5 % | -26 % |
| 7 | — | 242 -> 1,694 | — | -18 % | -32 % |

r2 then takes snap slots from the more productive r1. The default stays 16. Scale 256 behaves
similarly to 64. Open question: a margin schedule (e.g. margin only after reaching low E), or
re-assigning r2/r3 islands.

**`--pt-ladder scale|pinned` (new, opt-in):** `scale` (default) is the unchanged whole-ladder
tuner. `pinned` keeps the cold rung at the design T_min with per-pair gap tuning:
- PT acceptance is about 19 % and islands are colder.
- It yields about 3x fewer snaps.
- It is meant for depth-oriented runs.

Checkpoints store either layout. The validator accepts both, and resume works pinned->pinned,
pinned->scale and pinned->pinned->resume, with 0 duplicates.

**30-min `--pt-ladder pinned` resume of the second run (A(32,12,13), seed 42):**

| Run (30 min session) | PT acc | snaps | novel / escape | E_p1 / E_p2 | max ooh | isl E p10 / p50 (2nd half) |
|---|---|---|---|---|---|---|
| scale #1 | 3.5 % | 77,996 | 7,833 / 690 | 1 / 1 | 4 | 40 / 165 |
| scale #2 | 3.5 % | 69,609 | 8,846 / 820 | 2 / 1 | 5 | 40 / 166 |
| pinned (resume of #2) | ~19 % in-session | 17,903 | 2,304 / 229 | 2 / 1 | 5 | 36 / 109 |

The cold ladder lowered the median island energy (166 -> 109) but not the best energy or the
out-of-hull count. It produced ~4x fewer snaps and novel/escape states, and no M=442. For this
target `pinned` has no observed benefit; `scale` stays the default.

**Batched D&R from the Mode B ooh-5 code (2026-12-09, `scripts/analysis/dr_batch_sweep.sh`):**
- **Setup:** A(32,12,13) start = Mode B best M=441 ooh5 code. Hull reference = original 441
  seed (`--orig-seed-file`). k ∈ {14,16,18,20}, `--surgical --adaptive-policy --prefer-escape`,
  120 s per run, seed 2026.

| `--batch-holes` | holes/min | unique states | escape accepts | in-hull rejects | max ooh (time) | gpu_busy |
|---|---|---|---|---|---|---|
| 4 | 204,234 | 3,351 | 16 | 59,433 | 7 (10 s) | 74.2 % |
| 8 | 348,838 | 3,791 | 19 | 97,923 | 7 (5 s) | 67.3 % |
| 16 | 518,949 | 4,101 | 18 | 142,014 | 7 (5 s) | 58.6 % |

- **Outcome:** all runs reached out-of-hull 7 within 5–10 s (Mode B: 5 after 30 min) and then
  plateaued. B=8 and B=16 ended on the same canonical code, B=4 on a different one. No size
  upgrade. All final codes VERIFIED.
- **Batch size:** it changes throughput, not the plateau.
- **What limits progress:** `--prefer-escape` rejects >99.9 % of candidate moves as in-hull.

**Same start without `--prefer-escape`** (B=16, 120 s): 540,538 holes/min, **66,763 unique
states** (16x the prefer-escape run), 5,879 escape accepts. Max out-of-hull 6, reached at ~25 s.
The final code has ooh 4 and is VERIFIED. No size upgrade.

Free exploration covers far more states but does not climb out of the hull. `--prefer-escape`
climbs to ooh 7 in seconds and then freezes, rejecting >99.9 % of moves. An intermediate
acceptance rule is the untested next idea, e.g. alternating phases or accepting in-hull moves
with some probability.

## One-hour option sweep (2026-12-09 13:20–14:13 UTC, 26 runs x 120 s)

- **Runner:** `scripts/analysis/option_sweep.sh <plan> <out>`. Plans are in
  `reports/option_sweep_20261209/plan{1..4}.txt`; raw outputs are in
  `work/option_sweep_20261209/` (ignored).
- **Outcome:** all 26 final codes VERIFIED, no size upgrade anywhere.
- **New option `cwc dr --escape-relax <pct>`:** with `--prefer-escape`, lifts the escape filter on
  pct % of island steps. Default 0, which keeps the old path (no RNG draw). It works on the
  batched and the single-hole paths.

D&R, A(32,12,13), start = ooh-7 M=441 code (`work/phase2/a32_12_13_M441_ooh7_dr.hex`), orig-hull
reference, B=16:

| Variant | Unique states | Escape accepts | Max / final ooh |
|---|---|---|---|
| prefer-escape, k 18–24 / k 8–12 / 64 islands / shell-decay 50 | 46–58 | 0 | 7 / 7 (frozen) |
| prefer-escape + `--dip-max 3` | 12,004 | 753 | 7 / 7 |
| free + `--dip-max 3` | 59,601 | 5,798 | 7 / 1 |
| `--escape-relax 5 / 20 / 50` | 49,577 / 62,346 / 67,570 | 1,755 / 5,240 / 7,995 | 7 / 7 |
| `--escape-relax 20 --dip-max 3` | 38,695 | 4,243 | 7 / 7 |

The ooh-7 code is a strict local maximum for prefer-escape. Relaxation and dips restore broad
exploration while keeping the ooh-7 best, but nothing exceeded ooh 7 in 2 min.

Mode B, A(32,12,13), 120 s (snaps / novel / escape; best E p1/p2; max ooh 3 everywhere):

| Variant | seed 42 | seed 7 |
|---|---|---|
| reference | 11,966 / 2,222 / 191; 2/1 | 15,206 / 2,423 / 201; 1/1 |
| `--snap-k-max 30` | 14,676 / 2,446 / 246; 1/1 | 12,557 / 2,271 / 214; 1/1 |
| `--snap-extra-k 4` | 16,121 / 2,340 / 210; 1/1 | – |
| `--snap-k-max 30 --snap-extra-k 4` | 16,004 / 2,681 / 263; 1/1 | – |
| `--snap-k-max 40` | 14,909 / 2,241 / 199; 1/1 | – |
| `--pt-rungs 16` | 2,570 / 622 / 61; 2/1 (PT acc 30 %) | – |

Snap-parameter effects (±20 %) are within the seed-to-seed spread. `--snap-k-max 30` helped on
seed 42 and not on seed 7, so no default changes. `--pt-rungs 16` repeats the cold-ladder effect
(-79 % snaps).

D&R `--dip-max 3`, B=16, 120 s on other Brouwer seeds: no upgrades, and almost all are rigid:

| Seed | Unique states | Max ooh |
|---|---|---|
| A(27,10,11) 243 | 243 | 0 |
| A(28,10,11) 308 | 60 | 0 |
| A(28,12,12) 119 | 84 | 0 |
| A(30,14,15) 62 | 24 | 0 |
| A(32,14,15) 96 | 57 | 0 |
| A(32,14,16) 122 | 425 | 2 |
| A(27,12,13) 87 | 2,266 | 2 |
| A(31,14,14) 75 | 58,067 | 0 |

Conclusion: within 2-min budgets no option combination moves A(32,12,13) beyond M=441 / ooh 7.
The limit is the landscape (rigid records, ooh-7 local maximum), not throughput.

Final two runs (plan5):

| Run | Unique states | Escape accepts | Max ooh | Size |
|---|---|---|---|---|
| `--escape-relax 20` from the second ooh-7 code (B=4 sweep) | 62,048 | 5,264 | 7 | 441 |
| A(27,12,13) prefer-escape + `--escape-relax 20` | 2,212 | 137 | 2 | 87 |

Same picture as above: in total 28 runs, all VERIFIED, no upgrades.

---

## Phase E implementation status (2026-12-09)

Phase E introduces three major algorithmic and architectural speedups across both engines — Mode B
and Mode A / D&R — all verified 100 % bit-exact with 0 register spills on RTX 4090 (`sm_89`):

1. **D&R host producer optimizations + CPU/GPU scan pipelining** (`rs/dr.rs`, `rs/gpu.rs`,
   `cuda/cwc_gpu.cu`, `rs/main.rs`).
2. **Bit-transposed second-difference Mode B CUDA kernel** (`cuda/mode_b.cu`, `rs/mode_b.rs`).
3. **Warp-level 2-stage register-prefilter Mode A scanners** (`cuda/cwc_gpu.cu`, both batched
   `cwc_scan_batch_kernel` and single-hole `cwc_scan_kernel`).

### E1: D&R producer optimizations & CPU/GPU scan pipelining (`rs/dr.rs`, `rs/gpu.rs`, `rs/main.rs`)

- **Host-side hole selection** (`rs/dr.rs`):
  - `top_k_by` partial selection + precomputed `core_flags` mask per island batch (avoids repeated
    full sorts and hash lookups across `batch_holes` slots).
  - `ReservoirGuide` cached across batches (rebuilt only when `best_drifted_code` changes) plus
    `ClusterMap` with `MulHasher` for `ReservoirCluster` (60 µs → 27 µs per cluster hole).
  - Unit tests `top_k_hole_selection_matches_full_sort` and `cluster_hole_fast_path_matches_reference`
    verify exact equivalence.
- **CPU/GPU scan pipelining** (`cuda/cwc_gpu.cu`, `rs/gpu.rs`, `rs/dr.rs`, `rs/main.rs`):
  - Split `cwc_gpu_scan_batch` into `cwc_gpu_scan_batch_launch` / `cwc_gpu_scan_batch_finish`
    (exposed as `GpuScanner::scan_batch_launch` / `scan_batch_finish` with `PendingBatch`).
  - Producer overlaps batch N+1 hole preparation and previous batch worker dispatch behind the
    in-flight GPU scan of batch N (CLI `--scan-pipeline on|off`, default `on`).

### E2: Bit-transposed second-difference Mode B kernel (`cuda/mode_b.cu`, `rs/mode_b.rs`)

- **Exact algebraic identity:** for a single bit-swap $b_1 \to b_0$ of word $u$, every neighbor
  $w_k$ changes overlap by $\Delta o_k = \text{bit}_{b_0}(w_k) - \text{bit}_{b_1}(w_k) \in \{-1, 0, +1\}$.
  Expanding each neighbor's penalty change gives the exact second-difference decomposition:
  $$\Delta \text{pen}(b_1, b_0) = F[b_1] + G[b_0] - H(b_1, b_0),$$
  where $F[b_1], G[b_0]$ are $O(n)$ per-bit first-difference tables and
  $H(b_1, b_0) = \sum_k \text{bit}_{b_1}(w_k)\,\text{bit}_{b_0}(w_k)\,C(o_k)$ with
  $C(o) = p(o-1) - 2p(o) + p(o+1)$ piecewise-constant per overlap bucket ($B_0$: $o=\text{max\_ov}$,
  $B_{-1}$: $o=\text{max\_ov}-1$, $B_{>0}$: $o>\text{max\_ov}$, $B_1$: $o=\text{max\_ov}+1$, plus
  3-bit bit-sliced PAWS weights $\text{wt}-1 \in 0..7$).
- **GPU realization:**
  - Step A1 performs warp-aggregated compaction of `uint16_t` neighbor indices (`s_idx0`, `s_idx_c`)
    and computes an $O(1)$ duplicate-ban bitmask `s_dup_mask[b1] >> b0` whenever $o = w - 1$.
  - Step A2 packs each bucket into 32-word transposed bitplanes in a unified 22-chunk SMEM pool
    (`s_plane[22 * 32]`) via a 5-stage warp XOR bit-matrix transpose (`warp_transpose32_xor`,
    ~20 ops vs 192 for 32 ballots), fused with `s_fg_str` / `s_fg_soft` accumulation.
  - Step B evaluates each swap in **2–8 `__popc` instructions** (down from 140–250 scalar popcounts),
    with a 100 %-exact scalar overflow fallback (`modeb_eval_extra_overflow`, verified by forced
    `cap=1` parity testing) if an adversarial step ever exceeds 22 bitplane chunks.
  - Relative `uint16_t` `s_word_tabu_rel[m]` (host chunks launches to `<= 60000` steps) cuts
    total SMEM to **<= 15.8 KiB even at $M = 647$**, achieving **6 blocks/SM (1 single wave for
    768 islands on RTX 4090)**; Step 0 hoists `do_core_move` to skip ~95 % of non-conflicting
    words, and Step C guards penalty updates with `if (o_old > max_ov || o_new > max_ov)`.
  - `cwc_mode_b_eval_step_b_kernel` uses the exact same bit-transposed Step A/B math so
    `cwc parity-mode-b` directly verifies it against CPU brute force.
  - Because `128T` beats `256T` by 1.36×–1.63× isolated (+23 % E2E even at $M=647$),
    `AUTO_BLOCK128_MAX_M` in `rs/mode_b.rs` is updated from `200` to `1024`.

Isolated Mode B kernel microbenchmark (`modeb_bench`, 768 islands, 3000 steps, 4-regime mix,
100 % identical FNV-1a final-state hashes across all 4 targets):

| Target | Pre-Phase A | Phase A+B | **Phase E (128T)** | vs Phase A+B | vs Pre-Phase A | FNV-1a parity hash |
|---|---:|---:|---:|---:|---:|---|
| `A(31,14,15)` M=73 | 65.5M | 118.9M | **176.9M** | **1.49×** | **2.70×** | `d55dd9d70819c263` EXACT |
| `A(28,12,13)` M=113 | 60.9M | 91.4M | **176.6M** | **1.93×** | **2.90×** | `9a3bd3efdaa29794` EXACT |
| `A(32,12,13)` M=442 | 26.8M | 53.7M | **133.1M** | **2.48×** | **4.97×** | `5479b99878bb1eb5` EXACT |
| `A(32,12,15)` M=647 | 22.0M | 45.4M | **122.3M** | **2.69×** | **5.56×** | `f1bf61f13ac7a30a` EXACT |

End-to-end production `cwc mode-b` (768 islands, seed 5, `--block-threads auto`, 10–15 s,
0 duplicates, 0 overflows, all emitted codes `VERIFIED` by `scripts/verify_cwc.py`):

| Target | Pre-Phase A | Phase B (`auto`) | **Phase E (`auto`=128T)** | vs Phase B | vs Pre-Phase A | `gpu_busy` | Notes |
|---|---:|---:|---:|---:|---:|---:|---|
| `A(31,14,15)` M=73 (10 s) | ~65M | 118.6M | **166.0M mv/s** | **1.40×** | ~2.55× | 95.7 % | 890 snaps |
| `A(28,12,13)` M=113 (10 s) | ~60M | 101.1M | **158.1M mv/s** | **1.56×** | ~2.63× | 95.5 % | 635 snaps |
| `A(32,12,13)` M=442 (15 s) | 26.47M | 50.65M | **105.38M mv/s** | **2.08×** | **3.98×** | 93.6 % | 1,808 snaps (+87 %), 357 novel / 44 escape (+57 %) |
| `A(32,12,15)` M=647 (10 s) | ~20M | 41.9M | **96.84M mv/s** | **2.31×** | ~4.84× | 96.5 % | 128T vs 256T: 96.84M vs 78.69M (+23 %) |

### E3: Warp-level 2-stage register-prefilter Mode A scanners (`cuda/cwc_gpu.cu`)

- **Measured bottleneck:** `clock64()` + warp-divergence profiling of `cwc_scan_batch_kernel` showed
  that the average candidate dies after `avg_k = 1.58–3.41` codewords, while warp lockstep forces
  `warp_max_k = 3.65–10.31` (**2.26×–3.66× warp-divergence tax**), and tile prologue bucket-sorting
  consumed 14.5–21.9 % of runtime on $L = 441, 646$.
- **Optimization (`cwc_scan_batch_kernel` and `cwc_scan_kernel`):**
  - **Zero-stack register-cached prologue:** caches up to 3 codewords/thread ($L \le 768$) in scalar
    registers (with an unbounded tail fallback for $L > 768$) + warp `__shfl_up_sync` prefix sum;
    drops `s_packed` and `s_bin` from dynamic SMEM (13×L → 8×L bytes batched, 9×L → 4×L single)
    and eliminates the second global read of `pres[j]`.
  - **Warp-level 2-stage register prefilter:** loads the top $K_1$ core codewords ($K_1 = 4$ batched
    with $K_1 = 2$ fallback, $K_1 = 3$ single-hole) into registers once per tile; every warp screens
    32 candidates in registers with zero SMEM reads and compacts the ~4–15 % survivors via
    `__ballot_sync` into a per-warp 64-slot SMEM queue (`s_wsurv[8][64]`, with formal `__syncwarp()`
    Independent Thread Scheduling barriers), draining 32 survivors at a time into the deep scan at
    full warp convergence.
  - **Split 4× core-kill / 4× partial-kill deep scan** in `cwc_scan_batch_kernel`: bins `0..n_full-1`
    run 4× unrolled without `s_apres` loads (`x_lo & p0`, since upper 16 bits of `x_lo` are zero);
    bins `n_full..n_active-1` run 4× unrolled with mask accumulation.

Isolated Mode A kernel microbenchmarks (`scan_opt_v6`, median of 7 reps, 100 % EXACT parity):

| Target ($B=32$) | Batch V0 (Phase B) | **Batch Phase E ($K_1=4$)** | Batch speedup | Single Phase B | **Single Phase E ($K_1=3$)** | Single speedup |
|---|---:|---:|---:|---:|---:|---:|
| `A(31,14,15)` L=72, k=5 | 1.361 ms | **0.703 ms** | **1.94×** | 0.432 ms | **0.334 ms** | **1.29×** |
| `A(28,12,13)` L=112, k=6 | 0.231 ms | **0.089 ms** | **2.60×** | 0.063 ms | **0.050 ms** | **1.26×** |
| `A(32,12,13)` L=441, k=6 | 1.009 ms | **0.504 ms** | **2.00×** | 0.573 ms | **0.449 ms** | **1.28×** |
| `A(32,12,15)` L=646, k=6 | 1.695 ms | **0.792 ms** | **2.14×** | 0.952 ms | **0.727 ms** | **1.31×** |

End-to-end `cwc dr` (15 s, seed 2026, `--surgical --adaptive-policy`, 16 islands, 8 workers;
0 overflows, 0 timeouts, all emitted codes `VERIFIED` by `scripts/verify_cwc.py`):

| Target (k-list) | Config | Phase B holes/min | **Phase E holes/min** | vs Phase B | Unique states | Escape accepts | GPU p50 ms/hole | `gpu_busy` |
|---|---|---:|---:|---:|---:|---:|---:|---:|
| `A(32,12,13)` (14..20) | `B=1` (single) | 84,448 | **103,152** | **1.22×** | 7,742 | 540 | 0.468 | 80.6 % |
| `A(32,12,13)` (14..20) | `B=16`, pipeline `off` | 545,014 | **1,114,558** | **2.05×** | 17,263 | 1,651 | 0.034 | 64.1 % |
| `A(32,12,13)` (14..20) | `B=16`, pipeline `on` (default) | 545,014 | **1,369,636** | **2.51×** (16.2× vs B=1) | **21,261** | **2,031** | 0.034 | 78.9 % |
| `A(32,12,13)` (14..20) | `B=32`, pipeline `on` | 576,184 | **1,902,451** | **3.30×** (22.5× vs B=1) | 14,859 | 1,556 | 0.026 | 82.1 % |
| `A(31,14,15)` (10..16) | `B=16`, pipeline `on` | — | **944,841** | — | 1 | 0 | 0.056 | 85.5 % |

### E4: Rejected / negative experiments (recorded for future work)

- **1-warp-per-island (32T) Mode B kernel** (`work/phase_e_opt/mode_b_warp.cu`): bit-exact, 0
  barriers, but 3–6× slower (28–31M moves/s) due to 128 registers/thread and 15 serial SFU
  `__logf` passes per warp.
- **Uncompacted Step A bitplanes at large M** (`mode_b_bitslice_v3.cu`): beaten by compacted `v4`–`v7`
  at every M, including M=73 (136.6M vs 176.9M).
- **`__noinline__` overflow helper + forced `__launch_bounds__(128, 10)`** (`v6`/`v7`): ABI stack
  frame + artificial 48-reg rematerialization cost ~10 % throughput for 10 blocks/SM occupancy
  that 768 islands (6 blocks/SM) cannot utilize; inlining with natural 56 regs (`0` stack, `0` spills)
  won everywhere.
- **Warp-local persistent refill** (`scan_batch_v3`) in Mode A: slower than `V0` at L=72 (1.694 ms)
  and far behind 2-stage compaction (`0.703 ms`) because mixed `k` indices broke uniform SMEM broadcast.
- **`__match_any_sync` warp-aggregated SMEM atomics on Ada (`sm_89`)**: added ~75 µs (+12–14 %) vs
  native SMEM `atomicAdd` at $L=441, 646$.
- **`r=0`-only shortcut for 16+16 Mode A** and **finer top `d_kill_bin` thresholds**: `r=0` occurs
  with ~0.00 avg count at $w_{\text{hi}} \in \{5,6\}$; retuning `d_kill_bin` top thresholds was neutral
  (±0.001 ms).

### E5: Production `ptxas -v` & verification summary

| Kernel | Registers | Stack frame | Spill stores/loads | Static SMEM |
|---|---:|---:|---:|---:|
| `cwc_mode_b_kernel<128>` | 56 | 0 B | 0 / 0 | 1,792 B |
| `cwc_mode_b_kernel<256>` | 64 | 0 B | 0 / 0 | 1,936 B |
| `cwc_mode_b_eval_step_b_kernel` | 40 | 0 B | 0 / 0 | 768 B |
| `cwc_scan_batch_kernel` | 37 | 0 B | 0 / 0 | 1,296 B |
| `cwc_scan_kernel` | 29 | 0 B | 0 / 0 | 1,168 B |
| `cwc_reservoir_kernel` / `cwc_cavity_scan_kernel` | 39 / 22 | 32 B / 0 B | 0 / 0 | 176 / 144 B |

All verification gates passed with 0 compiler warnings:
- `cargo test --release`: root 21/21, `dashboard/` 5/5;
- `cargo check --release --no-default-features` (CPU-only): pass, 0 warnings;
- `cwc parity`: all single-hole, reservoir, cavity, and batched/nested/overflow checks 100 % bit-exact;
- `cwc parity-mode-b`: all 4 targets (Step-B, Step-C, PAWS, 256T & 128T bit-identical, 256→128 resume) 100 % bit-exact, 0 duplicates;
- `scripts/verify_cwc.py`: 10/10 E2E emitted codes `VERIFIED`.

### E6: 30-minute `A(32,12,13)` Mode B campaign comparison (2026-12-09 15:51–16:21 UTC)

Exact reproduction of the two prior 30-min `scale` campaigns (`seed 42`, 768 islands,
`--block-threads auto`, `run_id`: `20261209T155055Z-mode-b-modeb_a32_12_13_M442`, checkpoint
`work/ckpt/mb_a32_12_13_30m_phase_e.ckpt`):

| Run (30 min, seed 42) | Engine | Avg mv/s | Total moves | Snaps (barrier) | Novel / Escape | Best E p1/p2 | Max ooh | 2nd-half isl E p10/p50 | PT acc |
|---|---|---:|---:|---:|---:|---|---:|---|---:|
| `scale #1` | Phase B (256T) | 51.77M | ~93.2B | 77,996 (50,448) | 7,833 / 690 | 1 / 1 (~8 min) | 4 | 40 / 165 | 3.5 % |
| `scale #2` | Phase B (256T) | 52.20M | ~94.0B | 69,609 | 8,846 / 820 | 2 / 1 | 5 | 40 / 166 | 3.5 % |
| **`scale #3` (Phase E)** | **Phase E (128T)** | **114.30M** | **205.74B** | **98,608 (67,405)** | **8,051 / 749** | **1 / 1 (5 s)** | **4** | **42.9 / 163.8** | **3.08 %** |

- **Health & verification:** average `gpu_busy = 92.75 %`, 0 overflows, 0 timeouts, 0 duplicates;
  final best M=441 code (`work/phase2/modeb_a32_12_13_M442_modeb_best_M441_ooh4_drift13.hex`,
  canonical SHA-256 `0f18cd924fce9e22...`) `VERIFIED` by `scripts/verify_cwc.py`. No M=442 upgrade.
- **Key finding:** sustained 30-min throughput jumped **2.20×** (52M → **114.3M mv/s**, **205.7B moves**
  vs ~93.5B) and coherent `E=1` was reached in 5 s instead of ~8 min, while snap production
  decelerated in the second half (64,588 snaps in the first 12.5 min vs 34,020 in the remaining
  17.5 min; `isl_stall_p50` climbed to 266M steps; `r2_margin` and `r3_paws` remained starved at
  295 and 415 tries total). This confirms at 2.2× scale that `A(32,12,13)` M=442 progress is now
  strictly search-dynamics/landscape-limited rather than GPU-throughput-limited.
