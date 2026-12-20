# Explicit sign audit for Rust orbit 4

The [local witness](../../evidence/20261220T1617Z-signs/orbit-0004.json.gz)
from the Rust solver at f6f99e8c7 has determinants (−1, +1, +1).
The reported server witness had (−1, −1, +1), so its exact schedule remains
to be checked separately. Both use the same topic input and orbit label.
The parallel solver can choose a different basis on each invocation.

The [emitted Python SLP](orbit-0004_slp.py) takes the nine entries of A
followed by the nine entries of B, each in row-major order. It uses 23
ordered products, 11 + 13 + 27 = 51 core additions or subtractions,
21 input conversion operations and 10 output conversion operations.
There are zero unary negations across all phases. The full straight-line
program therefore uses 82 binary additions or subtractions including
conversions. No conversion minimization was attempted.

Wire orientations are tracked during emission. Sums start from a positive
operand when possible. All-negative intermediate sums retain reversed
orientation until consumed. An unavoidable negative orientation at the
chosen output is materialized and counted. The emitter also tries single
orientation changes if needed. This heuristic does not prove a minimum.
The verifier evaluates the resulting instructions as ordered word
coefficients. The regression test also counts syntax nodes and runs
the generated function on all 81 pairs of matrix units.

From the topic directory, replay the exact retained witness with Python 3.10+.

```bash
python3 code/verify_ring51.py fixtures/i12w219c23fg.bits \
  evidence/20261220T1617Z-signs/orbit-0004.json.gz --slp-dir work/audit
diff runs/20261220T1617Z-signs/orbit-0004_slp.py work/audit/orbit-0004_slp.py
python3 code/test_verify_ring51.py
```

The original local generation used the release binary built as in
[the Rust instructions](../../code/ring51/README.md) with default compiler flags.

```bash
work/target/release/ring51 solve fixtures/i12w219c23fg.bits work/signs.sNC5Uo --orbit 4 --threads 2
```
