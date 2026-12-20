# Matrix multiplication frontier
Seek cheaper one-shot and recursive circuits by flip-graph search from ring51 and ring52 witnesses. See [instructions](reproduce.md).

Run in a Herdr pane with Bash and Rust on Linux.

```bash
bash code/run.sh one-shot 54
```

The foreground process searches until a qualifying circuit costs at most the target. Repeating the command resumes from the atomic checkpoint and bounded deduplication table. Use a fresh seed for a separate search. See the [initial pilot](runs/20261220T1742Z-pilot/report.md) and the [v2 pilot](runs/20261220T1830Z-v2-pilot/report.md) for measured metrics. The known baselines remain 55 one-shot and 51 core. No record improvement was found in bounded pilots.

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
