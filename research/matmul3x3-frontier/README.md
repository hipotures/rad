# Matrix multiplication frontier
Seek cheaper one-shot and recursive circuits by signed flips from ring51 and ring52 witnesses. See [instructions](reproduce.md).

Run in a Herdr pane with Bash and Rust on Linux.

```bash
bash code/run.sh one-shot 54
```

The foreground process searches until a non-starting candidate costs at most the target. Repeating the command resumes. Use a fresh seed for a separate search. See the [pilot](runs/20261220T1742Z-pilot/report.md) for the measured limits. The pilot reproduced the known 55 one-shot and 51 core baselines. No record improvement was found.

## Search scope

Each independent walk starts from a signed seed and proposes 128 tensor-preserving flips. Two product terms sharing one factor up to sign admit a shear of the other two factors. Coefficients stay in [-2,2]. Deduplication within a walk removes term permutations and paired sign changes. Different walks may revisit identical decompositions. Distinct signed forms missing from the basis, counted up to sign, give a lower bound after adding 14. Accept downhill and equal moves and one eighth of uphill moves.

One-shot uses the flat seed in standard coordinates. Core cycles over all three seeds, keeping each seed's unimodular bases fixed within a walk. Both modes try to close all reachable targets before adding helpers. Each helper must immediately unlock a target. Search tries up to four helpers per leg with 96 recursive nodes per depth budget. The main cost cap is 55, extended to 56 every eighth walk for diagnostics. The CLI target controls stopping, so running multiple targets with the same mode and seed repeats the same prefix. For a descending series just set the lowest desired target. Strict improvements are saved along the way.

The certificate counts binary sums and differences with free wire signs. C uses the transposition principle with 23 products and 9 outputs, hence the extra 14. Every retained solution passes all 729 integer equations and forward leg replay. This is a heuristic upper-bound search. It neither certifies optimality nor checks zero unary negations or generates Lean proofs. A new low cost merits explicit circuit emission and independent formal verification.
