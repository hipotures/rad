# Native Rust ring51 search

This executable searches rank-23 schemes for 3 by 3 matrix multiplication.
It uses free sign changes and free basis conversion, with leg budgets
11, 13 and 13. Transposing the output leg adds 23 − 9 operations, so
the total budget is 51 binary additions per recursive step. The result
does not include conversion costs or certify a negation-free schedule.

## CPU server

Run from the topic directory in a checkout of this repository. Use stable
Rust with edition 2024 support (tested with rustc 1.100.1). Cargo needs
registry access on the first build unless the locked crates are cached.
The executable needs only the input file at runtime. No Python, SAT
solver, upstream checkout or Lean installation is required.

```bash
export CARGO_TARGET_DIR="$PWD/work/target"
export RUSTFLAGS="-C target-cpu=native"
cargo build --manifest-path code/ring51/Cargo.toml --release --locked
cargo test --manifest-path code/ring51/Cargo.toml --release --locked
bin="$CARGO_TARGET_DIR/release/ring51"
bits=fixtures/i12w219c23fg.bits
"$bin" enumerate "$bits"
"$bin" solve "$bits" work/reference --orbit 16 --threads "$(nproc)"
"$bin" verify "$bits" work/reference/orbit-0016.json
```

Build on the destination CPU when using native instructions. Omit
`--threads` for Rust's available parallelism or set the allocated CPU count.
The two-helper search parallelizes over first helpers with Rayon. Setup,
basis generation, cheaper tiers and orbit traversal are serial.

For a fresh search in enumeration order, stopping at the first witness, run

```bash
"$bin" solve "$bits" work/sweep
```

To continue through all 32 orbits, run

```bash
"$bin" solve "$bits" work/sweep --all
```

Repeat the same command after interruption. Each completed orbit writes
one JSON record via a temporary file and rename. An unfinished orbit
restarts. Use one writer per directory. The solver checks the version,
model and every saved positive chain before reuse. It trusts recorded
failures, so use a fresh directory for an independent run. The separate
`verify` command rejects negative records. Inspect stderr on a nonzero
exit, which can indicate invalid data, an I/O error or no witness.
Parallel discovery can produce different valid chains.

## Method and evidence

The input contains 621 bits in A, B, C order, with 23 row-major nine-entry
forms per leg. C uses output coordinates. See the [input manifest](../../input-manifest.json)
for the support and upstream revision. The design follows the signed
target-basis search in [Sidebottom, Section 7](https://arxiv.org/html/2611.12907v1#S7)
and [fbsmin](https://github.com/gsidebottom/logic/blob/cf93ec591556faab6d5d651b8ddb3e800184a323/src/bin/fbsmin.rs).

* Fix the first supported A and B entry of each product positive.
  In a Brent equation with n supported terms and right side r, exactly
  (n − r) / 2 terms must be negative. Taking parity gives a linear
  equation in the coefficient sign bits. Eliminate the nine diagonal
  flip generators after restoring product normalization. Fixing their
  independent pivot bits to zero selects one point per orbit.
  Enumerate the remaining free bits (limit 20) and check all 729 integer
  coefficients exactly. On this fixture six independent flips give
  64 normalized assignments per representative.
* For each leg, identify forms up to sign. Enumerate unimodular bases
  of nine target forms. Close under signed target sums using bit masks.
  Bases with identical closures have the same continuation options and
  cost, so keep one. Try zero, one and two non-target helpers within
  budget. A final helper needs a pair that produces it and another pair
  that unlocks a missing target. Include the first helper as a vertex
  when building the second pair table. Only distinct operands are paired.
  A failure applies only to this search space.
* JSON stores the signed tensor and ordered leg certificates. Start with
  the nine basis rows. Each step [i, j, s] appends row i plus s times
  row j, normalized to positive first nonzero entry. Indices start at
  zero. Verification checks the input orbit, integer tensor, determinants,
  budgets, operand availability and coverage up to sign. The C certificate
  is the forward linear map before transposition.

Local validation on 2026-12-20 covered release build, Clippy, enumeration,
the retained witness and small examples requiring zero to two helpers.
The original Kissat representative 12 maps to Rust orbit 16 after gauge
normalization. Tests reconstructed chains of lengths 11, 13 and 13 from
the historical basis and helper rows. The full search and speedup remain
unmeasured. An optional server test searches the original signed rows
directly with `cargo test --manifest-path code/ring51/Cargo.toml --release --locked -- --ignored`.

## Independent Python check of saved witnesses

From the topic directory, run the standard-library checker on the two
positive files reported by the CPU server. This command only reads files.

```bash
python3 code/verify_ring51.py fixtures/i12w219c23fg.bits \
  work/sweep/orbit-0004.json work/sweep/orbit-0016.json
```

The checker validates support, all 729 integer equations, basis determinants,
wire operations and target coverage. It explicitly reverses the C chain,
counts binary accumulations and checks all nine outputs as polynomials in
ordered A and B variables. Any failure returns a nonzero exit status.
Orbit numbers are labels only. This check establishes the individual
witnesses under free signs and basis changes. It does not establish orbit
inequivalence, search completeness or a runtime comparison.

Run `python3 code/test_verify_ring51.py` for the local regression tests.
These use the archived model 12 converted to the JSON wire convention
and five invalid variants. The [archived sweep](../../runs/20261220T1624Z-tensor/report.md) includes all 32 records and the independent audit.

The checker also emits and replays explicit operations in memory. Add
`--slp-dir work/audit` to save a Python function for each record.
Check the separate unary counts for core, input and output. PASS indicates
correct multiplication even if an output negation was needed. See the
[orbit 4 sign audit](../../runs/20261220T1617Z-signs/report.md) for a
retained zero-negation example.

## Conversion minimization

After a successful search, run the following from the topic directory
with the variables set as above. Use a fresh output filename.

```bash
"$bin" minimize "$bits" work/sweep/orbit-0004.json work/converted-0004.json
"$bin" verify "$bits" work/converted-0004.json
```

The input is a verified positive record. The output uses version 2 to
allow up to two extra unit vectors in each basis. Version 1 search
checkpoints still require target rows throughout. This command supports
legs with zero to two operations above the distinct-target floor.
See the [conversion report](../../runs/20261220T1634Z-conversions/report.md)
for exact scores, independent lower bounds and reproducible commands.
