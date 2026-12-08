# Independent Zero-Trust Re-Audit — constant-weight-codes, Phase 2.5

- Date: 2026-12-08
- Scope: `cuda/{mode_b.cu,cwc_gpu.cu}`, `rs/{mode_b,gpu,dr,maxclique,checkpoint,telemetry,code,main}.rs`, `scripts/run_phase2_campaign.py`, `build.rs`, `.cargo/config.toml`, `work/phase2_5/*`, and the saved `work/*.nsys-rep|*.sqlite|*.ncu-repz` profiles.
- Rules followed: no project source, build, config or script file was modified, and nothing was committed or pushed. The only file written inside the project is this report.
  - The release binary was rebuilt with the project's own config (`cargo build --release --target-dir <scratchpad>`). Sources were untouched; the output went to a session scratchpad.
  - An external harness links `cwc` unmodified as a path dependency and builds into its own scratchpad target dir.
  - `cargo test` ran with `TMPDIR` set to the scratchpad.
  - All run outputs, checkpoints and records went to the scratchpad. Nothing was written to `work/`.
- Pre-flight: GPU 0 % utilization, 1 MiB used. No `cwc`, `cargo`, `nsys` or `ncu` processes were running.
- Runtime budget:
  - About 100 s of GPU/CPU execution in total.
  - The D&R SIGINT test alone took 74 s instead of the planned ~15 s. That overrun is itself finding **N1**.
- Notation:
  - `max_ov = w - ceil(d/2)`.
  - "pre-extra base" is the island's conflict-free part right after vertex-cover stripping, before `--snap-extra-k` words are removed.
  - "reduced base" is that set after the extra words are removed.

---

## 1. Verdict summary

| Area | Verdict | One-line reason |
|---|---|---|
| (a) Correctness & concurrency | **PASS-with-fixes** | The Mode B duplicate ban is exact: 0 duplicates in 77 M stress island-steps plus all campaign runs. No CUDA races were found. GPU handles are touched only by the main thread. Every emitted code verified. The D&R worker shutdown is effectively **not interruptible**: 36 s SIGINT latency and a ≥26 s `--seconds` overrun (N1). |
| (b) Algorithmic health | **PASS-with-fixes** | H1, H3 (hull math), H4 (no silent overflow) and H5 are genuinely fixed. Snap-Back hit accounting is still inflated: **43 % of counted "novel hits" show no drift or hull gain over the island's own valid base** (N2). Feedback injection repeatedly overwrites the **same** island (38/40 rounds, N3). On A(31,14,15), the regrown candidate sets turn ~90 % overflow-skips into ~57 % BBMC timeouts (N1). |
| (c) Checkpoint/Resume & Telemetry | **PASS-with-fixes** | Mode B: atomic save, CRC rejection and exact resume all work end-to-end (0.135 s SIGINT exit, rc 130, no `.tmp`, counters continue, codes verify). D&R: same framing, but resume silently **recomputes `core_set` differently** (N5), and shutdown is slow (N1). Campaign provenance (`git_rev`, `git_dirty`) is meaningless because the whole directory is gitignored (N4). |
| (d) Hardware optimality | **PASS** (P1, P3), **PARTIAL** (P2) | Hardware `popcnt`/`vpopcntq` are emitted and SWAR is gone. Mode B kernel: 40 regs, 0 spills. GPU-busy rose from 3–80 % to **82–89 %**, short of the claimed "~90 %+": kernel launches are still synchronous with host-side Snap-Back preparation. Nsight Compute shows **0 shared-memory bank conflicts**. Step B accounts for **63 %** of stall samples. A ≥2× kernel speedup would require a ≥4.9× faster Step B. |

---

## 2. Phase-2 audit regression table

| Item | Status | Evidence (file:line, measurement) |
|---|---|---|
| **H1** Mode B duplicate attractor | **PASS** | See "H1 details" below the table. |
| **H2** Snap-Back accounting | **PARTIAL** | See "H2 details" below the table. |
| **M2** Coherent snapshots / misleading minima | **PASS** (minor nit) | The tuple `(E, cw)` comes from one island's `meta.best_*`. The words come from that island's `d_best_codes`, read synchronously after the step (`mode_b.rs:1272-1319`). Kernel-side coherence is enforced by the parity check (`mode_b.rs:749-763`). `vc`, `out_of_hull` and `non_mod4` are computed from those same words. Nit: the snapshot is only replaced on a strictly lower E (`mode_b.rs:1277`), so an equal E with lower cw is ignored. |
| **H3** GF(2) affine hull exactness | **PASS** | `gf2_insert_basis` (`code.rs:132-143`): reducing in descending-pivot order leaves zeros at every existing pivot, so a non-zero remainder's MSB is a new distinct pivot, and the sorted vector stays in echelon form. `contains` (`code.rs:173-183`) uses the same reduction. Basis is `s_i ^ s_0`; `M = 1` gives dim 0 and membership iff `x == s_0`; no off-by-one. Independent check: 400 random affine sets (16-bit universe, M = 1..12) against brute-force span closure, all 65 536 points each, gave **0 mismatches**. Seed dims 16/17 and 22/23 are reproduced. |
| **M7** `--prefer-escape`, `rattled` decay | **PARTIAL** | See "M7 details" below the table. |
| **H4** Overflow handling | **PASS** (mechanism) / **FAIL** (A31 effect) | `scan_full_regrow` (`gpu.rs:320-343`) regrows the cap to the next power of two ≤ `max_scan_cap` and retries. `build_reservoir_checked` (`gpu.rs:347-377`) fails loudly; D&R uses it at `dr.rs:719,1357`. Overflowed scans are counted, never silently used (`dr.rs:1422-1430`, `mode_b.rs:1552-1556`). Measured A(31,14,15): overflow 0 % (builder smoke and my run). But in my run (k = 18..34) **57 % of holes timed out**, p95 BBMC time was 28.5 s and throughput was 1.6 holes/s. The skip moved from "overflow" to "timeout" (**N1**). |
| **H5** Seed+1 cohort | **PASS** | No `n_pert = 0` path remains: every `init_mode` perturbs ≥ 8 words or ≥ 1 swap of a lifted code (`mode_b.rs:949-1062`). `seed-plus1` (`main.rs:1063-1161`) gives exact R≤6 enumeration. Two independent runs on A(32,12,13) were identical: `ext=21937, min_E=1, count=1, c=1`, histogram `{1:1, 2:9, 3:21, 4:113, ...}`. This matches the Phase-2 audit. Exact because any word with c > K has E > K ≥ min_E. |
| **M1** Non-tautological parity | **PARTIAL** | See "M1 details" below the table. |
| **M3** BBMC forced-novelty | **PASS** | `forced_novelty` enters the in-search novelty (`maxclique.rs:170-178,186-194`). The hole-hash test uses the full clique after re-adding forced vertices (`maxclique.rs:458-468`). Unit test `bbmc_m3_forced_non_hole_universal_vertex_counts_as_novelty` passes. |
| **M5** Provenance | **FAIL** | See "M5 details" below the table. |
| **M6** `u01_open < 1` | **PASS** | `((r>>9)+0.5f)*2^-23` (`mode_b.cu:57-60`): max = (2^23 − 0.5)·2^-23 = 1 − 2^-24, exactly representable. Checked numerically. |
| **FFI** `ModeBIslandMeta` size | **PASS** | `static_assert(sizeof == 80)` at `mode_b.cu:85` and a Rust `const` assert at `mode_b.rs:55`. Field order is identical. |
| **P1** CPU popcount | **PASS** | `.cargo/config.toml`: `target-cpu=native`. `objdump` of both the shipped and my rebuilt binary: **86 `popcnt`, 14 `vpopcnt[dq]`, 0 SWAR constants** (was 0 / 0 / 147). Present in `solve_hole_repair`, `verify_code`, `strip_conflict_vertex_cover`, `run_mode_b_campaign`, `select_hole_guided` and others. Caveat: the binary now requires AVX-512 hosts. |
| **P2** Pipelined Snap-Back | **PARTIAL** | BBMC runs on a 4-worker pool behind a bounded `sync_channel` with `try_send` (`mode_b.rs:1145-1201,1571-1582`). But `cwc_modeb_step` still blocks on `cudaEventSynchronize` (`mode_b.cu:836`). The main thread then serially does: candidate stripping (O(M²) per island), GPU scans, `verify_code` and hull checks on results, and injections (`mode_b.rs:1272-1584`). The GPU idles during all of that. Measured GPU busy: 86.2 % / 85.4 % (union of kernels and memcpy in the builder's own nsys traces, A32,15 / A31). Program-reported in my runs: 82.3–89 %. A31 improved from 3 %, but "~90 %+" is not reached. |
| **P3** Bitmask tabu | **PASS** | See "P3 details" below the table. |

H1 details:
- In Step B, a swap is flagged `is_dup` iff some active neighbor reaches overlap `no == w` (`mode_b.cu:471-473,485-487`). Such a swap never receives a finite score (`mode_b.cu:495-517`).
- Aspiration cannot override the ban: it is evaluated only inside `if (!is_dup)` (`mode_b.cu:499-502`).
- When every swap is a duplicate or tabu, all scores stay ≥ 1e14 and the move is skipped (`mode_b.cu:526`).
- Completeness: a duplicate requires current overlap w−1 ≥ `max_ov` ≥ `min_act_ov`, so every potential duplicate partner is in the active list (`mode_b.cu:331,424`). From overlap w, a swap can only reach w−1.
- Initial states and injections pass through `ensure_distinct_cw_set` (`mode_b.rs:446-464,1063,1416,1467`).
- Independent stress test: 256 islands × 100 k steps on each of A(32,12,13), A(28,12,13) and A(31,14,15).
  - Each island got +40 near-duplicates (one swap away from seed words).
  - Settings: T ∈ {0, 0.5, 4, 40}, tabu_len ∈ {1, 20, 60, 63}, core_pct up to 100 %, p ∈ {1, 2}, margin ∈ {0, 2}.
  - Result: **0 duplicate words in 15 360 current and best snapshots**. Campaign runs reported `total_duplicates_seen = 0`.

H2 details:
- **PASS:**
  - `completed_snapped` is inserted only after a non-timed-out completion (`mode_b.rs:1325-1330`).
  - Overflowed bases are never blacklisted (`mode_b.rs:1552-1556`).
  - Winning codes are fed back (`mode_b.rs:1404-1429`). This runs synchronously between kernel launches, so there is no device race.
- **FAIL — hits are still inflated (N2):**
  - The novelty and gain test compares against the *reduced* base (`mode_b.rs:1541-1542` vs `1372-1376`), so re-adding the island's own dropped extra words counts as a gain.
  - The `h == stripped_set_hash` filter is vacuous: it compares a (M−1)-word code with the M-word island hash (`mode_b.rs:1369,1509`).
  - Measured: 52/120 counted hits (43 %) and 5/13 escape hits had no gain versus the pre-extra base.
- **Feedback injection overwrites the same island (N3).**

M7 details:
- **PASS:**
  - In the standard alt path, cliques are ranked by out-of-hull count, and any move with `new_ooh < cur_ooh` is rejected (`dr.rs:1146-1178`).
  - Same-size moves in the dip path require `ooh ≥ cur_ooh` (`dr.rs:987`).
  - `rattled_until` decays: the expiry is `gstep + shell_decay` (`dr.rs:1194-1203`), and the hole selector filters expired words (`dr.rs:1327-1333`).
  - Builder smoke A32,13: out_of_hull rose 5 → 7, with 13 316 in-hull rejections.
- **Gaps:**
  - A controlled dip is accepted on `cdrift↑` even when `ooh↓` (`dr.rs:1031`), and the later upgrade back to `best_size` has no out-of-hull guard. So `--prefer-escape` is not monotone per island when `--dip-max > 0`.
  - `core_set` is still fixed at start and is recomputed differently on resume (N5).

M1 details:
- **Independent:**
  - closed-form full-space counts for 8 (n,d,w) (`main.rs:94-135`);
  - 2^n brute force sharing no tile code, but only for n = 20, 22 (`main.rs:61-74,141-170`);
  - overflow-subset and regrow semantics (`main.rs:173-196`);
  - Step-C O(M²) CPU recompute;
  - BBMC versus exhaustive search (unit tests).
- **Still partial:**
  - (i) The Step-B per-swap parity test targets a **separate copy** kernel `cwc_mode_b_eval_step_b_kernel` (`mode_b.cu:662-756`), not the production 4-way-unrolled loop (`mode_b.cu:457-490`). I verified the production loop by inspection only; Step-C parity can catch only state corruption, not mis-scored swaps.
  - (ii) Reservoir parity still uses `scanner.tiles` and `lo_words` (`main.rs:218-225`).
  - (iii) The tabu reference (`mode_b.rs:621-632`) encodes the *same* OR semantics as the GPU. It cannot show that those semantics equal the pre-2.5 linear scan, which no longer exists anywhere (the directory has no Git history).
- All 6 unit tests and `parity-mode-b` (4 targets) pass on my rebuild.

M5 details:
- `run_phase2_campaign.py:21-39` records `git rev-parse HEAD` of the **outer** `rad` repo.
- `constant-weight-codes/` is entirely ignored (`/.gitignore:57 "/*"`, confirmed by `git check-ignore`). So `git_dirty` is always `false`, and `git_rev` (`a9d343f…`) identifies no cwc source state.
- Builder evidence predates the final source edits:
  - smoke JSONL 18:31–18:33;
  - profiles 18:30;
  - edits to `mode_b.cu` 18:39:57, `mode_b.rs`/`dr.rs` 18:42 and `main.rs` 18:43.
- `work/phase2/campaign_results.jsonl` (17:55) is still unannotated.

P3 details:
- One pass of `tid < tabu_len` threads builds `s_forbid_add` / `s_forbid_drop` with shared `atomicOr`. These are reset by thread 0 before barrier 358 and read only after barrier 440 (`mode_b.cu:354-358,430-440,447-448`). There is no race.
- The O(1) lookup `(forbid_add>>b0 | forbid_drop>>b1) & 1` is equivalent to scanning the last `tabu_len` ring entries for the same word with `b0 == prev_b1 || b1 == prev_b0`:
  - per-swap reference `mode_b.rs:621-632`;
  - parity passes on 4 targets × 4 (p, margin) settings.
- Semantics are attribute-based: re-adding any recently dropped bit **or** dropping any recently added bit of the same word is forbidden. That is stricter than pure move-reversal, but it is not over-blocking relative to the documented intent.
- Registers 48 → **40**, 0 spills.

---

## 3. New findings

### CRITICAL
None. No path produced an invalid code. Every emitted file I generated passed `scripts/verify_cwc.py`: two A(32,12,13) M=441 codes and one A(31,14,15) M=72 code.

### HIGH

**N1 — BBMC time and memory budget not enforced before branch-and-bound. Combined with H4 regrowth, D&R becomes uninterruptible and mostly times out.**
- **Where:**
  - `solve_hole_repair` checks its deadline only inside `Solver::expand` (`maxclique.rs:121`, deadline set at `maxclique.rs:414`).
  - Before that it runs:
    - an O(n²) degree pass (`maxclique.rs:241-252`);
    - iterated O(n²·passes) kernelization (`maxclique.rs:267-330`);
    - an O(m²) adjacency build with an m²/8-byte allocation (`maxclique.rs:395-406`).
  - H4 now feeds up to `max_scan_cap = 262 144` candidates (`main.rs:547`, `gpu.rs:320-343`).
  - `--max-cands` (default 16 384) only sets the *initial* scan cap (`dr.rs:682`) and is not a hard limit.
  - D&R workers never poll `stop_requested()` (`dr.rs:905-1290`). The producer joins them on shutdown (`dr.rs:1548-1550`).
  - `solve_snap_back` (Mode B) shares the same code path.
- **Reproduction** (my rebuild): `dr-bench A(31,14,15) --surgical --prefer-escape --k-list 18,22,26,30,34 --islands 16 --workers 8 --max-scan-cap 262144`, then SIGINT at 9 s.
  - **Exit latency 35.9 s** (rc 130). The checkpoint was valid and no `.tmp` was left.
  - `--resume … --seconds 4` was still running at 30 s and was stopped by `timeout`; the summary showed cumulative time 44.4 → 74.7 s.
  - Holes/min: 94.6. `bbmc_timeouts`: 40/70, then 70/119 (**57–59 %**).
  - `cpu_p95`: **28 506 ms**. `cand_p95`: 96 401, which is a ~1.16 GB adjacency per worker; at 262 144 it would be 8.6 GB per worker.
  - With the builder's smaller k-list (18,22,26), timeouts were 1 476/5 874 = 25 %.
  - Phase 2 ran this target at about 92 holes/s, so throughput dropped about 57×. The "exact" detection claim holds for under half of the holes.
- **Fix:**
  - Treat `|cands| > max_bbmc_cands` as a counted skip.
  - Check the deadline (and `stop_requested()`) inside the degree, kernelization and adjacency loops.
  - Bound the adjacency allocation.
  - Report timeout % as a validity gate, like ovf %.

**N2 — Snap-Back "novel hit" and "escape hit" counts still include island self-reconstructions.**
- **Where:**
  - `base_drift` and `base_ooh` are computed on the reduced base, after `snap_extra_k` words are removed (`mode_b.rs:1511-1542`).
  - A hit requires `ooh > base_ooh || drift > base_drift` (`mode_b.rs:1372-1376`). Re-adding the island's own removed non-seed or out-of-hull words satisfies it.
  - The intended "distinct from island's stripped base" guard compares against the hash of the full M-word island (`mode_b.rs:1369,1509`). An (M−1)-word alt code can never match it, so the guard is vacuous.
- **Reproduction:** harness replica of `mode_b.rs:1483-1570` and `1360-1402` on A(32,12,13). Same init cohorts, extra_k = 12, 40 rounds × 2 000 steps, 160 attempts.
  - 120 counted hits: **52 (43 %) had neither drift nor out-of-hull gain over the pre-extra base**, and 10 contained the entire pre-extra base.
  - 13 escape hits, of which **5** had no out-of-hull gain over the pre-extra base.
  - The `stripped_set_hash` guard fired 0 times.
- **Consequence:** `snap_novel_hits` and `snap_escape_hits` (builder smoke: 1 086 and 281 in 20 s), and the codes chosen for feedback, are inflated by up to ~2×.
- **Fix:** compute `base_drift` and `base_ooh` (and a trivial-reconstruction hash) on the pre-extra valid base, and require strict gain against it.

### MEDIUM

**N3 — Feedback injection hits the same island repeatedly; the counter overstates feedback.**
- `worst_isl = argmax (cur_strict_e, stall)` (`mode_b.rs:1406-1410`). The reset copies the old `cur_strict_e` and zeroes only `stall` (`mode_b.rs:1417-1426`), so the same island usually stays the argmax.
- Every further feedback in the same drain loop overwrites the previous injection. Each one still increments `feedback_injections`.
- Harness, 40 real post-step meta vectors: the second pick equalled the first in **38/40** rounds.
- My 7 s run counted 190 injections; the builder's A32,13 smoke counted 517 in about 320 rounds, so multiple injections per round are routine.
- Fix: set `reset_m.cur_strict_e = 0` (or exclude already-injected islands this round), and count only surviving injections.

**N4 — Provenance is not meaningful (M5 FAIL).** See the M5 row. Recording the SHA-256 of `rs/*`, `cuda/*`, `build.rs`, `Cargo.*` and the binary, or tracking the topic in Git, would fix it. The builder's smoke and profile artifacts were produced by an earlier build than the current sources.

**N5 — D&R resume silently changes `core_set`.**
- Fresh runs build the reservoir and shell from `start_code`. Resume builds them from `ck.best_drifted_code` (`dr.rs:713-735`), so `init_shell` and therefore `core_set` differ.
- `core_set` is not checkpointed. After resume, `core_drift`, `max_core_drift_*`, the CoreCavity pivot pool and `best_drifted_key` use a different reference set.
- Also reset on resume, silently:
  - worker RNGs (`dr.rs:906`);
  - percentile sample vectors. Example: `cpu_p50` 51 → 116 ms after resume; that is session-only data reported as a run total.
  - `holes_since_res_refresh`.
- Fix: checkpoint `core_set` (or `init_shell`) and the reservoir input code.

**N6 — Overflowed and timed-out Snap-Back bases are retried forever.**
- Overflowed bases `continue` without any record (`mode_b.rs:1552-1556`), and timed-out ones are not inserted (`mode_b.rs:1325-1330`). The same base is rescanned or resubmitted every round it is selected.
- This inflates the `ovf%` denominator semantics (`mode_b.rs:1591-1596,1802-1807`) and can lock workers onto one hard base, as on A31-like targets.
- Use a bounded retry counter per base hash.

**N7 — "Pipelined" Mode B is still serial on the GPU side (P2 PARTIAL).**
- The kernel launch is synchronous (`mode_b.cu:829-842`). All host work between rounds runs while the GPU idles:
  - per-candidate O(M²) `strip_conflict_vertex_cover` for up to all 2×islands candidates when most bases are already done (`mode_b.rs:1498-1540`);
  - GPU scans;
  - `verify_code` and the hull checks on every alt code (`mode_b.rs:1364-1373`).
- nsys inter-kernel gap: p50 0.75 ms, p90 3.9 ms, max 9.8 ms (A32,15).
- Fix: launch the next `cwc_modeb_step` asynchronously (separate stream and event; copy back meta after) and do the host work while it runs.

### LOW
- **L1 — Final drain** (`mode_b.rs:1686-1740`):
  - a record found during shutdown is saved with `let _ = save_canonical_hex(...)`, so a write error silently loses an M+1 code;
  - there is no banner;
  - completions are not added to `completed_snapped` before the final checkpoint.
- **L2 — Mode B restore and checkpoint parsing:**
  - Mode B restore does not validate the restored words (weight or duplicates); only CRC and dimensions are checked (`mode_b.rs:915-947`). D&R does `verify_code` on resume.
  - Trailing body bytes are not rejected.
  - `rename` is not followed by a parent-directory `fsync` (`checkpoint.rs:274-276`).
  - Other Mode B CLI parameters are not compared on resume.
- **L3 — Heartbeat `non_mod4`** shows the *invalid* best Mode B snapshot's value when no valid out-of-hull code exists (`mode_b.rs:1609-1613`), next to valid-code `hull_out` and `drift`.
- **L4 — All-forbidden moves:** when every swap on `u` is duplicate or tabu, the step neither moves nor advances `stall` (`mode_b.cu:526-562`), so such islands never trigger a reheat.
- **L5 — `cwc_gpu_ensure_scan_cap`** frees the old buffer before `cudaMalloc` (`cwc_gpu.cu:365-367`). On allocation failure it leaves a dangling pointer with the old `out_cap`.
- **L6 — Kernel efficiency:**
  - thread-0 serial bit split (`mode_b.cu:402-409`) takes **7.5 %** of warp-stall samples;
  - a grid of 512 islands is 0.67 waves at 6 blocks/SM, giving **51 %** achieved occupancy.
- **L7 — Signal handler** (`telemetry.rs:21-28`) is async-signal-safe: one relaxed `AtomicBool` store, plus `signal(sig, SIG_DFL)`, which is on the POSIX async-signal-safe list. There is no allocation, lock or I/O. Nits: `errno` is not saved, and glibc `signal()` gives `SA_RESTART` semantics, which is acceptable here.

### Confirmed-OK (new subsystems)
- **CUDA races (Phase-2.5 edits):** none found.
  - All thread-0 writes are separated from readers by barriers 250/281/326/358/411/440/564/635/642, or by the internal barriers of `block_argmax_u32`/`block_argmin_f32`.
  - `s_red_i` is reused across argmax and argmin with barriers between them.
  - The `continue` path is block-uniform.
- **GPU handle threading:** `GpuScanner` and `ModeBGpu` are only used by the main (Mode B) or producer (D&R) thread. Workers receive only host vectors (`mode_b.rs:1150-1200`, `dr.rs:905`). Both use the legacy default stream.
- **Mode B shutdown:** SIGINT gave **0.135 s** exit, rc 130, `snap_submitted == snap_completed` (all in-flight jobs drained), a valid checkpoint and no `.tmp`.
- **Mode B resume:** counters continued from the checkpoint values: moves 122.9 M → 204.8 M, elapsed 6.86 → 11.9 s, gpu_ms 5 600 → 9 322, novel hits 385 → 638. GPU state resumes bit-exact (`initialized = 2` rebuild path, `mode_b.cu:268-327`; parity test `mode_b.rs:766-788` passes).
- **Checkpoint rejection:** flipped byte → CRC-64 error. Truncated file → body-length error. Wrong `target_m`, `--islands` or `(n,d,w)` → explicit errors. All exit rc 1.
- **Telemetry:** an `Instant` check and a relaxed atomic load per round. The heartbeat `gpu%` uses the same formula as the end summary, and it is consistent with nsys (85–86 %). The ETA is a wall-clock budget only; no finite-progress fraction is invented. The D&R "full C(n,w) sweeps" count real exhaustive scans.

---

## 4. Hardware and profiling (independent)

| Kernel (current source, `-Xptxas -v`, sm_89) | Regs | Spills | Static smem |
|---|---|---|---|
| `cwc_mode_b_kernel` | 40 (was 48) | 0 | 2 992 B |
| `cwc_mode_b_eval_step_b_kernel` | 35 | 0 | 352 B |
| `cwc_scan_kernel` | 22 | 0 | 144 B |
| `cwc_reservoir_kernel` | 39 | 0 (32 B stack) | 176 B |

The builder's `prof_modeb_kern_a32.ncu-repz` was re-read with `ncu --import`. Its embedded source line numbers match the current file, and its register count (40) matches the current compile. It is still from a build that predates the 18:39 edit.

**Launch and occupancy:**
- Achieved occupancy 51.3 % against a theoretical 100 %.
- Grid 512 = **0.67 waves**.
- IPC 1.71.

**Warp-stall breakdown** (PC sampling, all samples):

| Stall reason | Share |
|---|---|
| `mio_throttle` | 26.2 % |
| barrier | 21.0 % |
| `short_scoreboard` | 20.2 % |
| wait | 12.1 % |
| selected | 8.3 % |
| not_selected | 7.5 % |
| math | 2.5 % |
| `long_scoreboard` | 0.1 % |

**Memory:**
- `l1tex__data_bank_conflicts_pipe_lsu_mem_shared.sum = 0`.
- Excessive shared wavefronts: 0.
- The Phase-2 bank-conflict hypothesis is **refuted**. The bottleneck is LSU/MIO instruction pressure plus barrier and serial sections.

**Per-phase share of stall samples** (aggregated from SASS↔CUDA line correlation):

| Phase | Share |
|---|---|
| Step B | **63.0 %** |
| Reduction helpers (thread-0 serial reductions included) | 11.9 % |
| Thread-0 bit split | 7.5 % |
| argmin/accept | 3.7 % |
| Step C | 3.7 % |
| Step 0 | 2.8 % |
| Step A | 1.1 % |
| init | 0.9 % |

**nsys** (builder traces, recomputed from SQLite as the union of kernel and memcpy intervals):

| Target | GPU busy | Kernel launches | Inter-kernel gap p50 / p90 |
|---|---|---|---|
| A32,15 | 86.3 % | 111 Mode B + 442 scan | 0.75 ms / 3.9 ms |
| A31 | 85.8 % | — | 0.48 ms / 4.1 ms |

**Kernel-rewrite go/no-go (data-supported):**
- A bit-sliced Step B targets the right hotspot. By Amdahl:
  - 3× faster Step B → 1.72× kernel;
  - ≥2× kernel → **≥4.9×** faster Step B.
- At the campaign level, 14–18 % host idle (N7) caps any kernel gain further.
- Cheaper wins come first:
  - 768 islands (one full wave);
  - a warp-parallel bit split (`__ballot_sync` + `__fns`);
  - asynchronous kernel launch (N7).
- Together these address roughly 30 % of the time without a rewrite. **A Step-B rewrite is not justified as a Phase-3 priority** until those wins are taken and N1/N2 are fixed.

---

## 5. Go/No-Go readiness for Phase 3

- **Neighbor-seeded Mode B:** **GO after two small fixes.** Fix N2 (score against the pre-extra base) and N3 (feedback target). Otherwise the Phase-3 success metrics (novel and escape hits, feedback effect) are inflated from the start. The kernel itself (H1, P3, M6, parity) is sound.
- **Escape-guided D&R:** **NO-GO until N1 is fixed.** Add a hard BBMC candidate cap, check the deadline and stop flag in preprocessing, and gate on timeout %. Also fix N5 if runs will be resumed, and close the dip gap in `--prefer-escape` (M7). As it stands, large-k or loosely constrained holes (A31-like) produce mostly timeouts, multi-second uninterruptible stalls and GB-scale allocations.
- **Orbit MaxSAT:** not blocked by anything here. It is an independent path; reuse `verify_cwc.py` as the gatekeeper.
- **Provenance (N4):** fix before any Phase-3 campaign whose results will be cited.
- **CUDA kernel rewrite:** **not justified by the `ncu` data yet.** See Section 4.

---

## 6. Independent verification log (reproducible)

- **Build:** `cargo build --release --target-dir <scratch>` (9.7 s). Harness crate `audit25` (path dependency on `cwc`, `RUSTFLAGS=-C target-cpu=native`).
- **Harness `audit25 hull`:** 400 affine sets × 65 536 points; 0 mismatches. `u01_open` max < 1 confirmed.
- **Harness `audit25 dup`:** 3 targets × 256 islands × 100 k steps, near-duplicate-dense, hot/tabu-saturated; 0 duplicates (H1).
- **Harness `audit25 snap`:** replica of the Mode B Snap-Back pipeline on A(32,12,13), 40 rounds. 160 attempts, 120 hits, 52 without gain, feedback same-target in 38/40 rounds (N2, N3).
- **`cwc mode-b` A(32,12,13):**
  - the builder's smoke arguments plus `--checkpoint`, SIGINT at 7 s → 0.135 s exit, rc 130;
  - `--resume` 5 s → counters continue;
  - corrupt, truncated, `target_m`, `islands` and params checks → all rejected;
  - both output codes `VERIFIED` by `verify_cwc.py`.
- **`cwc dr-bench` A(31,14,15)** `--prefer-escape`, k-list 18..34: SIGINT latency 35.9 s, `--seconds 4` resume overran to >30 s, timeouts 57–59 %, output code `VERIFIED` (N1).
- **`cwc seed-plus1`** A(32,12,13) ×2: identical, min E = 1 with exactly one word (H5).
- **`cwc parity-mode-b`:** all 4 targets pass. `cargo test --release`: 6/6 pass.
- **`objdump`, `nvcc -Xptxas -v`, `ncu --import --page details|raw|source` and nsys SQLite queries:** Section 4.

**Not verified:**
- The semantics of the removed pre-2.5 linear tabu scan (no history).
- Exact-binary nsys/ncu for the current sources (I re-analysed the saved reports rather than re-profiling, to stay within budget).
- Mode B behaviour when M > ~2 600 (dynamic smem > 48 KiB; `cudaFuncSetAttribute` is now present at `mode_b.cu:823-826`, but that path was not exercised).

**Confidence:**
- High for H1, H3, H5, M6, the checkpoint findings, N1 and N3 (direct reproduction).
- High for N2's mechanism. Medium for the exact 43 % rate, which comes from one replica run that matches the campaign logic but not its full RNG stream.
- Medium for the kernel-speedup projections (sample-based attribution from a slightly older build).
