# Matrix multiplication frontier
Seek cheaper one-shot and recursive circuits by flip-graph search from ring51 and ring52 witnesses. See [instructions](reproduce.md).

Run in a Herdr pane with Bash and Rust on Linux.

```bash
bash code/run.sh one-shot 54
```

The foreground process searches until a qualifying circuit costs at most the target. Repeating the command resumes from the atomic checkpoint and bounded deduplication table. Use a fresh seed for a separate search. See the [initial pilot](runs/20261220T1742Z-pilot/report.md) and the [v2 pilot](runs/20261220T1830Z-v2-pilot/report.md) for measured metrics. The known baselines remain 55 one-shot and 51 core. No record improvement was found in bounded pilots.

## Search scope (v2)

* **Target-capped solving:** Both modes derive the solver cap strictly from `min(target, best - 1)`. States whose lower bound exceeds `cap` are screened out before exact solving (and before lifting in `core` mode).
* **Global exploration:** Each walk runs 1,024 proposals with adaptive uphill acceptance when stagnant. A bounded deterministic FIFO deduplication table (`dedup.bin`, up to 1,000,000 canonical 64-bit hashes) and a diverse elite pool (up to 128 entries, capped at 16 per leg-count profile) are committed at fixed 32-walk generation boundaries so checkpoint restarts remain byte-for-byte identical across thread counts.
* **`core` mode:** Walks the denser binary `F_2` flip graph (pure bitmask XOR, zero coefficient blowup rejections). Novel schemes satisfying the basis-independent lower bound `d_A + d_B + d_C - 13 <= cap` are lifted into all sign-orbit representatives via `ring51/lift.rs`. Lifted signed orbits passing `d_A + d_B + d_C - 13 <= cap` enter `core_solve.rs`, a deterministic unimodular target-basis and 0/1/2-helper solver adapted from `ring51/search.rs` with F_2 triple-rank and mandatory-vertex pruning. `Hit::check` and `code/check.py` accept any unimodular basis (`|det(B)| == 1` via exact Bareiss determinant).
* **`one-shot` mode:** Walks the signed `Z` flip graph in `[-2, 2]` with the standard identity basis fixed, mixing in occasional elementary de Groote shears in `GL_3(Z)` on index spaces `P`, `Q`, `R` (keeping coefficients in `[-2, 2]`) to rotate coordinate frames toward lower standard-basis cost.

The certificate counts binary sums and differences with free wire signs. C uses the transposition principle with 23 products and 9 outputs, hence the extra 14. Every retained solution passes all 729 integer equations and forward leg replay. This is a heuristic upper-bound search and does not certify optimality or generate Lean proofs.
