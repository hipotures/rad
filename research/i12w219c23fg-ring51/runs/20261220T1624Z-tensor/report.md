# Tensor verification of the full 32-orbit sweep

On 2026-12-20 the two original server witnesses passed exact replay and
Lean verification for arbitrary rings. Within the fixed support, normalized
diagonal action and target-basis search below, exactly two of 32 orbits
attain the core budgets (11, 13, 13). Orbit numbers are Rust enumeration
indices. They do not identify SAT enumeration positions.

| Rust orbit | Python SLP | Lean theorem | Products | Core A/B/C | Unary negations, all phases | Input/output conversion adds |
|---|---|---|---:|---|---:|---|
| 4 | [source](Ring51Orbit0004.py) | [correct](Ring51Orbit0004.lean) | 23 | 11/13/27 | 0 | 21/10 |
| 16 | [source](Ring51Orbit0016.py) | [correct](Ring51Orbit0016.lean) | 23 | 11/13/27 | 0 | 23/12 |

Both original basis determinant triples are (−1, −1, +1). Counting
binary subtractions as additions gives 51 per recursive core, or 82 and
86 respectively with these unoptimized conversions. C transposition adds
14 operations. The independent Python verifier checks the 729 integer
coefficients, signed wire coverage, determinants, explicit transpose
and all nine ordered-word outputs. Operation counts refer to the emitted
programs. Lean proves the matrix identities, while the counts and orbit
classification are computational checks outside Lean.

## Provenance and repeat

The [complete archive](../../evidence/20261220T1624Z-tensor/) contains the
32 original work/sweep JSON records from tensor, plus a gzip manifest.
The server initially had f6f99e8c7 checked out. The solver source dates to
ef9dd2c04. The original CLI used 16 threads and --all. The exact original
binary build flags were not recorded. The [input](../../fixtures/i12w219c23fg.bits)
is pinned in the [manifest](../../input-manifest.json). Original SHA-256 values:

- orbit 4 `eb74ef3b7c077013b297549f5849be159e2048f9ffc8266d24687e256d455bc1`
- orbit 16 `95d21c64eed5cb46a975dfeb0f4ebfe15cf225b385ba2e9947a86d673c5478b6`

A fresh run on tensor with the existing release executable, 16 threads,
31 GiB visible RAM and a new output directory took 2.209 s wall time
(2.297 s user, 0.006 s system). All 32 signed tensors and failed-leg
fields matched exactly. Both fresh winners passed Python verification.
The basis chosen for B in orbit 4 changed determinant sign, as allowed by
parallel discovery. This timing is a single observation. No controlled
speedup versus the historical search was measured. The retained original
records suffice to replay all claims about the original sweep. The repeat
directory is disposable and its precise parallel schedules can differ.

## Independent finite exclusion check

[The audit](../../code/audit_sweep.py) checks every tensor over the integers.
After fixing the first sign in each A and B row, parity of the number of
negative monomials in each Brent equation gives a kernel of dimension 11
for differences of solutions. Thus at most 2048 normalized solutions exist.
Constant flips of an axis cancel upon normalization. Fixing one coordinate
on each of the three axes leaves six binary choices. The resulting 64
distinct diagonal actions preserve every equation by cancellation of
paired coordinate signs. The 32 representatives generate disjoint sets
of size 64, attaining the upper bound. This distinguishes orbits under
this action only.

For the negative legs there are 20 distinct targets up to sign. With
nine free target rows and h additional non-target wires, a minimal chain
needs 11+h operations. Distinct signed forms are taken up to global sign,
and repeated forms can be reused. Each operation gives an incidence row
over F₂ on its two distinct operands and its result. These rows are
independent since the last operation in any nonempty subset introduces
a new result. Hence even the rank of *all* available signed sum relations
must reach 11+h. The test allows any target basis, relaxing unimodularity.

- A fails in 28 cases. With no helper allowed, relation ranks 4, 6, 7,
  8 and 9 occurred 4, 8, 4, 4 and 8 times respectively.
- B fails in orbits 0 and 20. For zero, one and two helpers the maximum
  ranks are 9, 11 and 12, below 11, 12 and 13. The first helper is a
  signed pair sum of targets. The second can also use the first. Every
  relation involving the last helper corresponds to a pair of earlier
  forms or targets. A single such pair adds at most one to the previous
  rank and cannot close the deficit.

The bound applies to the solver's distinct-operand target-basis model.
It does not exclude arbitrary non-target bases or determine equivalence
under larger symmetry groups. It does not explain the earlier preprint's
negative observation.

## Formal verification and reproduction

Python 3.14.4 and rustc 1.100.1 were used on tensor. All five Rust tests
including the opt-in search and all seven Python tests passed. For the
Rust commands see [the CPU instructions](../../code/ring51/README.md).
Use a new directory for the timed repeat.

```bash
time work/target/release/ring51 solve fixtures/i12w219c23fg.bits work/recheck-1624 --threads 16 --all
cargo test --manifest-path code/ring51/Cargo.toml --release --locked -- --include-ignored
```

From this topic directory with Python 3.10+, Git, elan and network access
for the initial Mathlib cache, run either or both commands.

```bash
bash code/check_tensor.sh 4.37.1
bash code/check_tensor.sh 4.36.0
```

The script audits the archived records, regenerates and compares the two
server programs, then checks the Lean files individually. The additional
local orbit 4 proof and server proof use separate Lean processes. The
historical Model 12 source also checks independently. Verified versions:

| Lean | Lean commit | Mathlib commit |
|---|---|---|
| 4.37.1 | 6be762c4573d467cf3159beda61a8e74cc269a36 | 58f6e1abecd1dd1ec62c854c5c1d0aa266502bcf |
| 4.36.0 | 611c117bfaf7b7ae1cfcf246ce6fba31e8f509e9 | fc4f59e577feb1a4956671bc04ac18aaaf8cd842 |

On both versions all four matrix theorems report exactly
`[propext, Classical.choice, Quot.sound]` via `#print axioms`.
The historical scalar theorem reports only `[propext]`. No theorem uses
`sorryAx`. The two server proofs directly expand the concrete unsigned
wire names, binary operations and ordered products under `[Ring R]`.
