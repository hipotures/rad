# Matrix multiplication frontier
Seek cheaper one-shot and recursive circuits by flip-graph search from ring51 and ring52 witnesses. See [instructions](reproduce.md).

Run in a Herdr pane with Bash and Rust on Linux.

```bash
bash code/run.sh one-shot 54
```

The foreground process searches until a qualifying circuit costs at most the target. Repeating the command resumes from the atomic checkpoint and bounded deduplication table. Use a fresh seed for a separate search. See the [initial pilot](runs/20261220T1742Z-pilot/report.md) and the [v2 pilot](runs/20261220T1830Z-v2-pilot/report.md) for measured metrics.

## Completed milestones & census results

* **New `ring51` one-shot record (Lean 4.37.1 verified):** In [20261220T2328Z-ring51-sandwich-56](runs/20261220T2328Z-ring51-sandwich-56/report.md) (commit `1cba7a318`), sandwich-basis search reduced conversion overhead on `ring51` from `12` to `5` (`−7`), yielding two Lean 4.37.1 formally verified arbitrary-ring witnesses (`Ring51Core51Conv5OneShot56Idx17.lean` and `Idx7814.lean`, axioms `[propext, Classical.choice, Quot.sound]`) with **51 core + 5 conversions = 56 one-shot additions** and **0 unary negations** (previous `ring51` one-shot was 63; overall one-shot baseline remains 55 via `ring52` with 52 core + 3 conversions).
* **Large-scale `F_2` flip-graph census (`175,532` components):** Combining [20261220T2316Z-pure48k-15m-16c](runs/20261220T2316Z-pure48k-15m-16c/report.md) (`157,566` distinct components from `401,076` walks) with prior sweeps yields **`175,532` independent rank-23 `F_2` components** from trivial rank 27: `0` hits at `rank <= 22`, `0` components with `min_d_f2 <= 59` or `min_std_fl_f2 <= 51`, complete saturation at `52` component sizes, and all `d_F2 = 60` components (`26,619` in the closing sweep) restricted to sizes `{4096, 10560, 13248}`.
* **Direct `Z` closing sweep (`11,901` verified hits):** In [20261221T0000Z-z27-direct-15m](runs/20261221T0000Z-z27-direct-15m/report.md), a 15-minute 16-core direct `Z` (`{-1,0,1}` + bounded `[-2,2]`) sweep verified **`11,901` rank-23 integer schemes** (including `8` at `d_Z = 60` and `22` non-binary `[-2, 2]` hits) with `0` `rank <= 22` hits, `0` mod-2 collapses, and `0` escapes from the 52-size ceiling (`{4096, 10560, 13248}` at `d_F2 = 60`).

## Search scope (v3)

* **Target-capped solving:** Both modes derive the solver cap strictly from `min(target, best - 1)`. States whose lower bound exceeds `cap` are screened out before exact solving (and before lifting in `core` mode).
* **Global exploration & stagnation detection:** Each walk runs 1,024 proposals with adaptive uphill acceptance when stagnant. A bounded deterministic FIFO deduplication table (`dedup.bin`, up to 1,000,000 domain-separated 64-bit hashes) and diverse elite pools (up to 128 entries, capped at 16 per leg-count profile) commit at fixed 32-walk generation boundaries so checkpoint restarts remain byte-for-byte identical across thread counts. At every generation boundary `new_unique_last_gen` and `stale_gens` are updated.
* **`core` mode sequential escalation:** Exact BFS showed the pure `F_2` flip-graph closure of `{flat, core, alt}` has exactly 21,120 schemes (`10,560 + 10,560`, with `core == alt` mod 2). When `stale_gens >= max_stale_gens` (default `4`) while `dedup_len < dedup_cap`, `core` deterministically escalates through four stages (see [v3 escalation report](runs/20261220T1911Z-v3-escalation/report.md)):
  0. `f2_flips`: pure `F_2` flips from `{flat, core, alt}` with `ring51/lift.rs` and `core_solve.rs`.
  1. `f2_plus_reduce`: adds Kauers–Moosbauer `plus` (`23 -> 24`), warmup flips at rank 24, and `reduce` (`24 -> 23`) jumps to escape closed components.
  2. `extra_f2_seeds`: seeds from additional verified disjoint rank-23 `F_2` components in [extra_f2_seeds.txt](fixtures/extra_f2_seeds.txt) (`frontier_ring52`, `laderman_1976`) with `plus`/`reduce`.
  3. `z_nonbinary`: signed `Z` flips in `[-2, 2]` (preserving `±2` coefficients that vanish mod 2) solved directly with `core_solve.rs`. If stage 3 also exhausts while `dedup_len < dedup_cap`, the run stops cleanly with `exhausted=true`.
* **`one-shot` mode:** Walks the signed `Z` flip graph in `[-2, 2]` with the standard identity basis fixed, mixing in occasional elementary de Groote shears in `GL_3(Z)` on index spaces `P`, `Q`, `R` (keeping coefficients in `[-2, 2]`).

The certificate counts binary sums and differences with free wire signs. C uses the transposition principle with 23 products and 9 outputs, hence the extra 14. Every retained solution passes all 729 integer equations and forward leg replay. This is a heuristic upper-bound search and does not certify optimality or generate Lean proofs.
