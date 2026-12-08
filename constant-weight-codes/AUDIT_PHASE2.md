# Independent Zero-Trust Audit — constant-weight-codes, Phase 2

- Date: 2026-12-08
- Scope: `cuda/cwc_gpu.cu`, `cuda/mode_b.cu`, `rs/{gpu,mode_b,maxclique,dr,lift,code,main}.rs`, `scripts/{verify_cwc,fetch_brouwer,run_phase2_campaign}.py`, `Cargo.toml`, `build.rs`, and `work/phase2/campaign_results.jsonl`.
- Rules followed: no project source, build or config file was changed, and nothing was committed. All checks ran against the unmodified crate through an **external harness** in the session scratchpad, which links `cwc` as a path dependency and builds into its own target directory. The GPU was idle (0 %) before any GPU job started. Total GPU/CPU verification time was about 1 minute.
- Notation: `max_ov = w - ceil(d/2)`. A pair conflicts iff `popc(x&y) > max_ov`.

---

## 1. Verdict summary

| Area | Verdict | One-line reason |
|---|---|---|
| (a) Correctness | **PASS** (with minor fixes) | No path emits an invalid code. Mode A coverage, the kill-bin pruning, overflow truncation, Mode B incremental energy and BBMC + kernelization were all **independently verified exact** (Section 6). Every emitted code passes `verify_code` and the Python verifier. Remaining issues are test tautologies and edge cases. |
| (b) Algorithmic health | **FAIL** | Four separate mechanisms make the Phase-2 "melting / near-miss" evidence largely an artifact (H1–H4). (1) Mode B has an exact-duplicate-word attractor. (2) The Snap-Back hit counter counts trivial reconstructions. (3) Every drifted word stays inside the seed's GF(2) affine hull, and D&R actively expelled the only out-of-hull words. (4) Scan overflow silently disabled about 90 % of the A(31,14,15) D&R holes. |
| (c) Hardware optimality | **PASS-with-fixes** | The GPU kernels are reasonable: no spills, Mode A at 100 % occupancy. The real losses are elsewhere: the Rust binary contains **zero `popcnt` instructions** (BBMC measured 1.5–2.0× faster with `target-cpu=native`), and the Mode B campaign leaves the GPU **idle 20–97 %** of wall time because Snap-Back runs serially between kernel launches. |

---

## 2. CRITICAL and HIGH findings

**No CRITICAL correctness bug was found.** No input produced an invalid code, silent memory corruption, or a falsely rejected survivor. The HIGH findings break the *experimental conclusions* of Phase 2, not code validity.

### H1 — Mode B: exact duplicate words are a low-energy attractor (HIGH, algorithmic)

- **Mechanism.** A bit-swap can produce `x_new == x_j` for an existing word. Nothing forbids that: `cuda/mode_b.cu:419-497` scores it like any other swap. A duplicate pair has overlap `w`, so its strict penalty is only `(w - max_ov)^p = ceil(d/2)^p`: **6** for d=12 and **7** for d=14 when p=1 (`mode_b.cu:249-259`). That is as cheap as, or cheaper than, the best genuine "seed + 1 word" states.
- **Evidence.** I computed the exact energy spectrum of every external word against each seed with the GPU reservoir R≤4 plus a CPU recompute:

  | Target | max_ov | Duplicate E (p=1, cw=2) | Best genuine seed+1 state E_p1 (c) | Phase-2 reported (minE_p1, min_cw) |
  |---|---|---|---|---|
  | A(28,12,13) | 7 | **6** | 8 (c=4), 168 words | (6, 2) |
  | A(31,14,15) | 8 | **7** | 7 (c=3), 18 words | (6, 4) |
  | A(32,12,13) | 7 | 6 | **1 (c=1), exactly 1 word**; E=2: 9 words | (3, 2) |
  | A(32,12,15) | 9 | 6 | 2 (c=1), 18 words | (4, 3) |

- **Direct check.** I ran 256 seed+1 islands for 40 k steps each with campaign-like regime-0 parameters and recomputed each island's *best snapshot* on the CPU. Duplicates were present in **3/256 (A28), 2/256 (A31), 7/256 (A32,13), 6/256 (A32,15)** of best snapshots. On A(28,12,13) the *only* best snapshots at (E=6, cw=2) were duplicates, which reproduces Phase-2's reported "E=6, cw=2" exactly. Under the lexicographic best rule (E, then cw) at `mode_b.cu:595-597`, a duplicate (7, 2) also beats the best genuine A(31,14,15) state (7, 4).
- **Consequence.** `strip_conflict_vertex_cover` (`rs/mode_b.rs:295-349`) deletes one copy, and the valid base is the seed itself (drift 0). This directly feeds the `min_vc = 1` signal and the drift-0 Snap-Back hits (H2).
- **Fix.** In Step B, a duplicate arises iff some active `x_j` has `ov(x_u, x_j) = w-1` and the swap makes it `w`. Add `if (no == w) is_dup = true` inside the delta loop and give that swap +inf. Or make `s_pen_strict[w]` prohibitive, but keep the Step-C bookkeeping consistent with whatever you choose.

### H2 — The Snap-Back "valid base hit" rate (86–94 %) measures trivial reconstruction (HIGH, misleading metric)

- `rs/mode_b.rs:994-1010` increments `snap_valid_base_hits` for *any* (k_hole−1)-clique. It has no novelty test against the island's own stripped words or against the seed. `solve_snap_back` uses a dummy hole of zeros (`rs/maxclique.rs:509-520`), so every clique counts as fully "novel".
- With `snap_extra_k = 6..20` (`scripts/run_phase2_campaign.py:102,120,138,156`), the hole consists of the stripped junk word plus the extra words removed around it. The removed words themselves are a valid (k_hole−1)-clique, so the hit is usually just re-adding them.
- **Evidence from Phase-2 data.** A(28,12,13) logged **38 389 hits with `max_valid_drift = 0`**: every hit returned the seed. A(32,12,15) logged 3 242 hits with max drift 9.
- In addition: (i) the alt result is **never written back** into any Mode B island. Only the bookkeeping code `best_valid_code` changes (`mode_b.rs:1004-1009`), so "snapping back" does not steer the search. (ii) `snapped_hashes.insert(base_hash)` runs **before** the scan (`mode_b.rs:933-936`), so bases whose scan overflowed or whose BBMC timed out are never retried.
- **Answer to the checklist question.** Yes. For seed+1 islands (mixed-mode cohort `isl%4==0 && (isl/4)%4==0`, `n_pert = 0`, `mode_b.rs:576-603`) the steady state is "frozen seed + 1 rattling (or duplicated) word". The best-snapshot histogram shows `drift = 1` (seed intact) for almost all non-duplicate islands. Snap-Back strips that word and rebuilds the seed.

### H3 — "Melting" stays inside the seed's GF(2) affine hull; D&R re-freezes (HIGH, algorithmic)

Rank test over GF(2), using the seed words, their linear span, and the affine hull `s0 + span{s_i ^ s0}`:

| Code | Size | Drift vs Brouwer seed | Drifted words in seed affine hull | non-mod-4 pairs |
|---|---|---|---|---|
| A(32,12,15) seed | 646 | — | hull dim 16 (span rank 17) | 59 |
| Mode B best (`p2_modeb_a32_12_15_60s…drift9`) | 646 | 9 | **9 / 9** | 57 |
| Surgical final (`p2_surg_a32_12_15_60s…cdrift17`) | 646 | 28 | **28 / 28** | **0** |
| A(32,12,13) seed | 441 | — | hull dim 22 (span rank 23) | 702 |
| Mode B best (`…drift13`) | 441 | 13 | 10 / 13 (**3 outside**) | 699 |
| Surgical final (`…cdrift31`) | 441 | 37 | **37 / 37** | 340 |

- **Interpretation.** The A(32,12,15) hull contains 25 888 weight-15 words out of C(32,15) = 565.7 M (a 4.6e-5 fraction). All 28 drifted words landing inside it is not chance: the search is confined to the seed's algebraic structure. On A(32,12,13), Mode B produced the **only** 3 out-of-hull words, and the surgical D&R that started from that code **removed all 3** (verified: 0 of the 3 survive in the final). The `non_mod4` drop (59 → 0, 702 → 340) is the same effect. D&R repacks into the doubly-even coset sub-structure; it does not escape it.
- **Why the code does this.**
  - Acceptance in `rs/dr.rs:943-999` takes any unvisited same-size alt clique and has no structural term.
  - In a rigid algebraic code, the maximum cliques of the scan candidates for a hole are overwhelmingly hull words.
  - `final_best_path` picks the code with maximal `core_drift` (`dr.rs:1227-1231`). `core_drift` is a set-difference count and is not isomorphism-invariant, so reshuffling inside the hull scores as "melting".
  - `CoreCavity`/`CoreBall2` sort *every* unmoved-core word ahead of every non-core word (`dr.rs:344-375`, `dr.rs:379-425`). So with k ≤ 140 < |core|, the Mode-B-introduced (rattled/shell) words never enter those holes. The `rattled` set only ever grows (`dr.rs:966-972`).
- **Fix.** Add hull-escape metrics (out-of-hull word count via a GF(2) rank test, distance distribution, non-mod-4 count) to every summary, and stop calling `core_drift` "melting". If escape is the goal, the acceptance rule must reward it: for example, prefer alt cliques with more out-of-hull words, or forbid replacing an out-of-hull word with a hull word.

### H4 — Scan / reservoir overflow: safe truncation, but it silently disables whole experiments (HIGH, experimental validity)

- **Kernel semantics are safe.** I verified: `slot < out_cap` guards the write (`cwc_gpu.cu:151-154`, `275-283`), the counter keeps counting, and the host copies `min(found, cap)` (`cwc_gpu.cu:404-408`). An independent test with cap=200 returned 200 distinct words, all inside the brute-force truth set, with `overflowed = true`. There is no memory corruption and nothing poisons BBMC. The truncated subset is in arbitrary atomic order, but it is never used because callers skip overflowed scans.
- **The policy is to skip.**
  - `dr.rs:1159-1168` drops the hole. Phase-2 A(31,14,15) D&R: `overflow_holes` **19 953 of 22 081 holes (90 %)** at `max_cands = 8192` (`main.rs:425`), with k = 22..34 on a 72-word code. That experiment barely ran.
  - Mode B Snap-Back (`mode_b.rs:945-949`, cap 16 384 at `mode_b.rs:741`): **762 of 1 696 attempts (45 %)** skipped on A(31,14,15). These are the deepest cavities, i.e. the most interesting ones, and they are permanently blacklisted by `snapped_hashes` (H2).
- **Reservoir overflow is never checked** in D&R (`dr.rs:657`, `dr.rs:1101`, cap 1.5 M). A truncated, tile-order-biased guide would be used silently. `dr.rs:1101` also swallows errors with `if let Ok(..)`.
- **Fix.** On overflow, regrow the cap (device buffers are already resizable) or reject/shrink k up front. Check `res.overflowed` and abort or regrow. Only insert into `snapped_hashes` after a completed attempt.

### H5 — Mode B on M_record+1 is dominated by exact enumeration (HIGH, algorithmic design)

- E counts **unordered** pairs, so there is no 2× confusion. The initial build halves the doubled row sum (`mode_b.cu:301`), the incremental path adds one Δ per pair (`mode_b.cu:563, 590`), and the CPU reference counts `i<j` (`mode_b.rs:244-253`). Parity confirms all three agree.
- So A(32,12,13) reporting min E = 3 means Mode B never reached the seed+ghost state. I confirmed with the reservoir that exactly **one** word in all C(32,13) = 347 M gives E=1 (c=1, d_H=10), and nine give E=2.
- Word selection is nearly deterministic: `boost = min(ce,63) << 18` sits on top of only 20 random bits (`mode_b.cu:371-372`), so any conf_e difference ≥ 4 overrides the randomness. A single-word wander over 347 M words therefore cannot compete with the R≤K reservoir, which enumerates all such states exactly in milliseconds. That is the job `cwc inspect` already does.
- **Recommendation.** Seed+1 states should come from exact reservoir enumeration (deterministic, complete). Reserve Mode B for genuinely melted populations, and only after H1 is fixed.

---

## 3. MEDIUM findings

- **M1 — Parity tests are partially tautological; Step-B exactness is untested.**
  - `main.rs:85-91` and the sampled A(32,12,15) test both feed the CPU reference (`gpu.rs:398-424`) the **same** `scanner.tiles` and `lo_words` the GPU uses. A coverage bug in `build_hi_tiles` or `build_lo16_table` (`gpu.rs:73-104`) would therefore be invisible. The large-n case covers only sampled tiles.
  - `run_mode_b_parity` (`mode_b.rs:353-443`) does cover p∈{1,2}, margin∈{0,2}, T∈{0,0.8}, reheat/hot-melt (stall 200, reheat 40) and core moves. But it only checks the Step-C bookkeeping (E, cw, conf_e, conf_deg, best snapshot). Step B's per-swap `delta_soft`/`delta_strict` (`mode_b.cu:423-456`), which drive selection and aspiration, are never compared to a reference. I proved them exact analytically (see Section 6, item 2), but no test enforces this.
  - My independent tests (Section 6) close these gaps and should be added to the repository.
- **M2 — Misleading summary metrics.** `min_strict_e_p1/p2` and `min_conf_words` are independent running minima over all islands and all rounds (`mode_b.rs:773-780`). "E=3, cw=2" may never have co-occurred in one state. `min_vc_size = 1` is reached by *any* seed+1 or duplicate island (`mode_b.rs:875-879`), so it carries no information.
- **M3 — BBMC drops valid alternatives after kernelization.** Inside `Solver::expand` the `novelty > 0` test uses only the residual clique (`maxclique.rs:169-170`, `182-183`). When forced (universal) vertices include non-hole words, a residual clique ⊆ H still yields a full clique ≠ H with novelty `forced_novelty > 0`, but it is discarded before `maxclique.rs:446-455` can add the forced part. This loses alternatives; it never produces invalid output.
- **M4 — BBMC timeouts.** I verified that timed-out calls never return an invalid or partial clique: under a forced node budget of 3, 35 217 calls gave 0 invalid outputs and 11 493 false negatives, as expected. The "exact k+1 detection" claim therefore holds **only for non-timed-out holes**. Phase-2 timeout rates: A28 3 632/132 271, A31 **8 723/22 081 (40 %)**, A32,13 467, A32,15 67.
- **M5 — Campaign provenance mismatch.** `run_phase2_campaign.py` sets `modeb_sec = 30` and `dr_sec = 30` with labels `p2_modeb_{name}` (lines 99-162, 187). The JSONL records `elapsed_sec` = 180 / 240 / 60 s for Mode B and 120 / 240 / 60 s for D&R, plus a label `p2_modeb_a32_12_15_60s`. The committed driver did not produce these results, and the actual command lines are not recorded.
- **M6 — `u01_open` can return exactly 1.0.** `mode_b.cu:57-60`: `(r>>8)+0.5f` rounds 16 777 215.5 to 2^24, which gives u = 1.0, then `__logf(-__logf(1)) = -inf`, then `sc = -inf`. That makes the swap win the argmin **and override its +1e15 tabu penalty** (`mode_b.cu:493-495`). Probability is 2^-24 per thread-step, about 1.5e-5 per step at 255 swaps, so it is frequent over billions of moves but harmless beyond a random tabu bypass. The comment "(1e-7, 1-1e-7)" is wrong. Fix: `((r >> 9) + 0.5f) * 0x1p-23f`.
- **M7 — The shell lock also locks the drift.** `rattled` is never pruned (`dr.rs:966-972`) and `core_set` is fixed at start (`dr.rs:670`), so the CoreCavity pivot pool shrinks monotonically and words added by Mode B are protected from removal (see H3).

## 3b. LOW findings / confirmed-OK items

- **Mode A coverage and pruning: exact.**
  - Tiles cover every `x_hi < 2^(n-16)` with `w-16 ≤ popc ≤ w` (`gpu.rs:89-104`), and the lo table lists every 16-bit value grouped by weight. Each word is scanned exactly once.
  - `r < 0` kills the tile; `min(w_lo, cl) ≤ r` drops the codeword (bin 255). Since `hypergeom_kill_prob > 0` iff `min(w_lo,cl) > r` (the t=min term is always positive), no survivor can be falsely rejected. Exhaustively verified (Section 6).
  - `r > 16` maps to 255 correctly (`cwc_gpu.cu:86`).
- **Reservoir kernel.** `base_confs` overflow of `s_base_idx` is guarded (`cwc_gpu.cu:214-216, 231`). `local_idx[16]` uses a 32-byte local-memory stack frame (ptxas); this is a performance note only.
- **Shared-memory ceiling.** None of the kernels calls `cudaFuncSetAttribute(MaxDynamicSharedMemorySize)`. Launches fail *loudly* (CK error) above 48 KiB: roughly code_len > 5 400 (scan), > 4 400 (reservoir), m > 2 600 (Mode B). That is fine for current targets.
- **`cudaSetDeviceFlags(BlockingSync)`** (`cwc_gpu.cu:333-334`) runs after the Mode B context already exists in `mode-b` (`mode_b.rs:740-741`), so it is silently ineffective and host waits spin. The events still block.
- **Mode B CUDA races: none found.**
  - Every shared write by thread 0 is followed by a `__syncthreads` before other threads read it: lines 245/247, 342/345, 386/398, 504-541/543, 586-613/614.
  - `s_red_i` is shared between argmax and argmin, but separated by barriers 398/416.
  - The `continue` path (545) and the `break` (323) are block-uniform. `block_sum4` results are used only in thread 0.
  - Step C writes `s_conf_e[j]` and `s_conf_deg[j]` from a unique thread per j (j ≠ u), and thread 0 updates u after the reduction barrier.
  - `n_swaps = w(n-w) ≤ 256 = kBBlock` for n ≤ 32. The tabu ring is masked; the `u<<16` key and `uint16_t conf_deg` assume m < 65 536.
  - Penalty tables have 34 entries and the maximum overlap index is w ≤ 31, so there is no out-of-bounds read.
  - Energies are integers with no floating-point accumulation, so there is no long-run drift (parity re-verified on 4 targets, 3 000 steps × 32 islands each).
- **RNG.** Per-island xorshift64* states are seeded from the host generator with `|1` (`mode_b.rs:718`). Per-thread values come from `mix32(seed32 ^ tid*K)`. Different islands use different 32-bit step seeds; I found no structural cross-island correlation.
- **FFI.** `ModeBIslandMeta` is 80 bytes with an identical field order in `#[repr(C)]` and in C++. A `static_assert(sizeof==80)` plus a Rust `const` size check would make that permanent. `GpuScanner` holds a raw pointer, so it is `!Send`/`!Sync`; it is used only by the producer thread.
- **Canonical hash** (`code.rs:93-105`) is order-independent for set equality and 64-bit, so collisions are negligible at about 10^5 states. It is *not* isomorphism-invariant, which is relevant to H3.
- **`verify_cwc.py` is a sound gatekeeper.** It rejected duplicates, width overflow, negative values, inline comments, d < 4 pairs and empty files in my adversarial tests. It checks all C(M,2) pairs by direct XOR, sharing no code with the engine. Nits:
  - Python `int(...,16)` accepts `_` separators (`0FF_F` verified). The value is unambiguous, so this is harmless.
  - `min_distance` reports the sentinel n+1 when M = 1.
  - `--min-size` is a ≥ check, not ==.
- **`fetch_brouwer.py`.**
  - `parse_raw_seed` dedupes silently (`sorted(set(...))`, line 264), so source duplicates are invisible.
  - No payload hash or provenance is recorded.
  - Orbit expansion uses only the generators (sufficient for finite groups), but the bit-order convention is asserted, not proven.
  - All 8 seeds re-verified at **exactly** their expected sizes (112, 72, 441, 646, 309, 119, 496, 75).
- **Lift (`lift.rs`).** The conflict rule at lines 97-98 is exact. With `ov(x_a,x_b) ≤ t0`, lifted overlap is `ov + [i_a∈x_b] + [i_b∈x_a] + [i_a=i_b]`. When `i_a = i_b` both cross terms are 0, so a violation (> t0+1) requires `ov = t0` and both cross bits, as claimed. `target_m` is silently clamped to `m0` (`lift.rs:659`).

---

## 4. Performance and optimality

### Measured resources (`nvcc -O3 -arch=sm_89 -Xptxas -v`, CUDA 13.4.3)

| Kernel | Regs | Spills | Static smem | Dynamic smem | Blocks/SM (limiter) | Occupancy |
|---|---|---|---|---|---|---|
| `cwc_scan_kernel` | 22 | 0 | 144 B | 9·code_len + 64 (≈5.9 KB @646) | 6 (threads) | 100 % |
| `cwc_reservoir_kernel` | 39 | 0 (32 B stack) | 176 B | 11·code_len + 64 | 6 (threads/regs) | 100 % |
| `cwc_mode_b_kernel` | 48 | 0 | 2 992 B | ≈19·m (≈12.4 KB @647) | 5 (regs) | 512 islands → 4 resident/SM → 67 % |

### Real ≥ 2× wins (evidence-backed)

1. **CPU codegen: no hardware popcount at all.** No `target-cpu` is set anywhere (no `.cargo/config`, no `RUSTFLAGS`, `build.rs` only drives nvcc). `objdump` of `target/release/cwc` finds **0 `popcnt`, 0 `vpopcnt`, and 147 SWAR popcount constant sites**. Every `count_ones` in BBMC degree and adjacency builds, kernelization, `verify_code` and lift is emulated. Identical BBMC workloads (12 Ball holes each), native vs baseline:

   | Target / k | Mean \|V\| | Baseline ms/hole | Native ms/hole | Speedup |
   |---|---|---|---|---|
   | A(32,12,15) k=125 | 2697 | 54.06 | 26.51 | **2.04×** |
   | A(32,12,13) k=100 | 861 | 8.01 | 4.56 | 1.76× |
   | A(28,12,13) k=42 | 930 | 2.77 | 1.88 | 1.47× |
   | A(31,14,15) k=26 | 2531 | 31.48 (3 720 nodes) | 23.32 (7 560 nodes) | 2.0× nodes per budget |

   Fix: `.cargo/config.toml` with `rustflags = ["-C", "target-cpu=native"]`, or `x86-64-v4` for a portable AVX-512 baseline. The CPU does report `avx512_vpopcntdq`.

2. **Mode B campaign leaves the GPU idle.** `run_mode_b_campaign` runs kernel → Snap-Back (scan + BBMC up to 50 ms × `snap_per_round`) → kernel strictly in series (`mode_b.rs:768-1012`). GPU-busy fraction from the Phase-2 JSONL (`gpu_modeb_ms / elapsed`):

   | Target | GPU busy |
   |---|---|
   | A28 | 80 % |
   | A32,13 | 70 % |
   | A32,15 | 71 % |
   | **A31** | **3 %** (5.4 s of 180 s) |

   Running Snap-Back on CPU worker threads against a copied best-snapshot buffer gives 1.25–1.4× on three targets and roughly 30× more Mode B moves on A31.

3. **Mode B kernel is latency/barrier-bound, not occupancy-bound.** Measured on A(32,12,15), M=647, p=1:

   | Islands | Tabu len | M moves/s | µs per island-step |
   |---|---|---|---|
   | 512 | 60 | 22.8 | 22.4 |
   | 512 | 1 | 27.1 | 18.9 |
   | 1024 | 60 | 27.6 | 37.1 |
   | 2048 | 60 | 30.7 | 66.8 |

   - The linear tabu-ring scan per swap thread (`mode_b.cu:459-473`, up to 60 shared reads) costs **16 % of kernel time**. Replacing it with two per-step 32-bit forbidden masks (bits of u that may not be re-added or dropped), built by one warp, gives a cheap ~1.2×.
   - Quadrupling islands gives only +35 %, which points to per-step serial work: 8+ barriers; thread-0 loops at `mode_b.cu:390-396`, `106-118`, `141-152`, `175-186`; and Step B's `n_act`-long loop with data-dependent `s_pen_*` table indexing (bank conflicts).
   - A **bit-sliced Step B** is a *plausible* ≥2× on Step B, but *unproven*. It would transpose the active neighbors into per-bit word-bitsets with `__ballot_sync`, then compute each swap's Δ per overlap level as `popc(col[b0] & ~col[b1] & level_mask)`. Profile with Nsight Compute before investing. Also, after H1/H5, Mode B's throughput matters less than its objective.

### Bottlenecks that are not ≥ 2× (do not prioritize)

- **D&R is GPU-producer-bound, not CPU-bound.** A(32,12,13): 1 095 holes/s × 0.596 ms kernel ≈ 65 % of the single producer thread in kernels, plus sync and copies. CPU BBMC p50 is 0.08–0.14 ms, so the 8 workers are mostly idle. Async streams, pinned buffers and overlapping hole selection with the kernel would give about 1.2–1.4×.
- **Mode A sweep (1.0 ms, 565.7 M words).** Rough roof: ~1.7 G popc at about 5 T popc/s is ~0.35 ms. Per-block preamble: 65 536 blocks × 646-word load + contended shared atomics into 16 bins (`cwc_gpu.cu:75-115`), ≈85 waves × a few µs ≈ 0.3 ms. Headroom is ≤ 2–3× and would need deeper restructuring (e.g. amortizing the preamble across tiles with equal `x_hi` popcount classes). Not worth it while D&R throughput is ~1 k holes/s and capped by H4.
- **Reservoir build (22–62 ms).** It has no early exit below `rem_k+1` conflicts by design and runs once per 2 500 holes. Not worth touching.
- **BBMC allocations.** Six `Vec` allocations per `expand` node (`maxclique.rs:79-80, 126-127, 131-132`), plus O(n) popcount recompute per removed vertex in kernelization (`maxclique.rs:276-281, 313-318`; O(n²) per pass at \|V\| ≈ 2.5–7 k). A reusable per-depth arena and a precomputed bitset adjacency with row popcounts would give an estimated 1.2–1.5×, in addition to item 1.
- **`verify_code` under the pool mutex.** O(M²) at `dr.rs:961` and `dr.rs:795` costs about 0.1–0.3 ms per accepted move at M=441–646. That is serializing but small at current accept rates (~250/s).
- **CCD placement on the 7950X3D cannot be verified.** The guest exposes 16 vCPUs, 1 thread per core, and 16 single-core "L3 instances" (`lscpu`), so the V-cache CCD mapping is hidden. `taskset -c 0-8` (9 vCPUs) may straddle CCDs on the host. Pin on bare metal, or ask the hypervisor for topology passthrough.

---

## 5. Prioritized pre-Phase-3 action list (minimal fixes)

1. **Ban duplicate words in Mode B.** In Step B, give any swap where some active neighbor reaches `no == w` a score of +inf (`mode_b.cu:439-455`). Add a CPU duplicate assertion before `strip_conflict_vertex_cover` (H1).
2. **Replace the seed+1 Mode B cohort** with exact R≤K reservoir enumeration of seed+1 states. Run Mode B only on genuinely melted populations (H5).
3. **Fix Snap-Back accounting.**
   - Count a hit only if the produced code is new (hash not seen) **and** its drift exceeds the island base's drift.
   - Write successful alt codes back into the islands, or stop calling it "snap-back".
   - Move `snapped_hashes.insert` after a completed, non-overflowed, non-timed-out attempt (H2, M2).
4. **Overflow policy.** Regrow `scan_cap` on overflow, up to a memory budget, and retry. Check `Reservoir::overflowed` in `dr.rs:657/1101` and fail loudly. Report the skip fraction prominently, and treat any campaign with > 5 % skipped holes as invalid (H4).
5. **Add structural escape metrics** to every summary: out-of-hull count (GF(2) affine rank test vs the seed), non-mod-4 pairs, and distance distribution. Stop reporting `core_drift` as melting (H3). Decide whether D&R acceptance should reward hull escape.
6. **Build flags.** Add `-C target-cpu=native` (or `x86-64-v4`) for 1.5–2× on BBMC (P1).
7. **Pipeline Mode B Snap-Back** onto CPU worker threads (P2).
8. **Make the independent tests permanent:**
   - full-space coverage counts `C(n,w)` (empty code) and `Σ_t C(w,t)C(n-w,w-t)` (one-word code) for n ∈ {28,30,31,32};
   - full 2^n brute-force parity on real seeds with holes;
   - overflow-subset semantics;
   - BBMC + kernelization vs an exhaustive reference;
   - a CPU reference for Step-B per-swap deltas (M1).
9. **Provenance.** Have `run_phase2_campaign.py` write the exact argv, git revision and config into each JSONL record. Regenerate Phase-2 results, or annotate the current ones as produced by an unrecorded variant (M5).
10. **Small fixes:**
    - `u01_open` strict upper bound (M6);
    - BBMC novelty filter after re-adding forced vertices (M3);
    - `static_assert(sizeof(ModeBIslandMeta)==80)`;
    - `cudaFuncSetAttribute` for large codes;
    - record payload SHA-256 in `fetch_brouwer.py`.

---

## 6. Independent verification evidence

All checks ran on the RTX 4090 with an external harness. The crate was linked unmodified as a path dependency; the harness and its binary live in the session scratchpad and are ephemeral. The harness code is summarized here so it can be rebuilt.

1. **Mode A full-space coverage via closed-form counts.** These are exact.

   | (n,d,w) | Empty-code `total_found` = C(n,w) | One-word `total_found` = Σ_{t≤max_ov} C(w,t)C(n-w,w-t) |
   |---|---|---|
   | (28,12,13) | 37 442 160 | 32 462 808 |
   | (30,12,15) | 155 117 520 | 144 018 010 |
   | (31,14,15) | 300 540 195 | 244 591 110 |
   | (32,12,13) | 347 373 600 | 329 346 304 |
   | (32,12,15) | 565 722 720 | 543 567 520 |
   | (32,8,16) | 601 080 390 | 600 752 133 |
   | (17,2,1) | 17 | 16 |
   | (16,4,8) | 12 870 | 12 805 |

   Returned truncated words were distinct and valid.
2. **Kill-bin table.** For all 17³ combinations of (w_lo, cl, r), checked by integer enumeration of all 65 536 x_lo: `bin == 255 ⇔ max popc(x_lo & c_lo) ≤ r`. **0 inconsistencies.** This proves no false drop is possible, independent of the floating-point thresholds.
3. **Independent 2^n brute-force parity.** Every n-bit integer was tested; no tile or lo-table code is shared with the engine. All matched set-for-set:

   | Code | M_rem | Survivors |
   |---|---|---|
   | A(28,12,13) | 82 | 39 |
   | A(31,14,15) | 50 | 85 |
   | A(30,12,15) | 269 | 63 |
   | A(32,12,15) | 561 | 116 |
   | A(32,12,13) | 371 | 94 |

4. **Overflow semantics.** With cap=200: `returned = 200`, distinct, a subset of the truth set, `overflowed = true`.
5. **BBMC + kernelization vs an independent exhaustive max clique.**
   - 3 000 random CW instances (n=16–20, w=3–5, max_ov 0–2, \|V\| 10–39), every k from 1 to ω+1: **35 217 calls, 0 failures** in upgrade existence, clique validity, alt-clique size and validity, and `solve_snap_back`.
   - With node budget 3: 0 invalid outputs (timeouts produce only false negatives).
6. **Mode B parity** (`run_mode_b_parity`) passed on A(28,12,13), A(31,14,15), A(32,12,13) and A(32,12,15), covering n<32 and n_swaps=255.
7. **Mode B duplicate-attractor run.** Reported in H1.
8. **Mode B throughput.** Reported in Section 4, item 3.
9. **GF(2) hull analysis.** Reported in H3.
10. **Adversarial `verify_cwc.py` inputs and exact seed sizes.** Reported in Section 3b.

**Confidence.** High for the correctness verdicts (exhaustive or closed-form checks) and for H1–H4 (direct measurements on project data). Medium for the ≥2× kernel-rewrite estimates in Section 4; they need Nsight Compute profiling before they can be treated as established.

**Not verified.**
- Brouwer orbit bit-order provenance beyond "the expansion yields a valid code of the exact expected size".
- Behaviour for code sizes above the 48 KiB shared-memory limit.
- Host CCD topology.
