# Signed baseline, 20 December 2026

[Sidebottom v1](https://arxiv.org/html/2611.12907v1#S7) reports an obstruction for B and discusses sign-model dependence. We use row 112 of [frontier616.list](https://github.com/gsidebottom/logic/blob/cf93ec59/matmul/external/flat55/frontier616.list#L112), with C in output order. We search new signed chains. We make no assertion about the specific 301 chains tested upstream or the exact signing of the database entry.

## Binary control

Each leg has 20 distinct masks. Upstream fbmin found B = 13 with f = 0 and h = 2. Here is the first certificate (row-major). Our independent checker verifies basis rank, all XORs and coverage. The complete log is in binary.log.gz.

```text
  basis: 100000000 101000000 011000011 110110000 000010011 000101100 000011011 000000011 000101101
  add 000010011 ^ 000011011 = 000001000
  add 000101100 ^ 000101101 = 000000001
  add 000010011 ^ 000000001 = 000010010
  add 000101100 ^ 000001000 = 000100100
  add 110110000 ^ 000100100 = 110010100
  add 101000000 ^ 011000011 = 110000011
  add 000010011 ^ 110000011 = 110010000
  add 100000000 ^ 110010000 = 010010000
  add 000000011 ^ 110000011 = 110000000
  add 110010100 ^ 110010000 = 000000100
  add 000101100 ^ 000000100 = 000101000
  add 000000011 ^ 000101101 = 000101110
  add 000101000 ^ 000101110 = 000000110
```

The two non-target steps produce 110000011 and 000101110. The available slack is 22 − d for a 13-step chain with distinct nonzero wires up to sign. Any redundant steps may first be removed, giving f + h ≤ 22 − d.

## Sign sweep

The initial control used the sibling ring51 CLI with only LIMITS changed to [13,13,12]. The instrumented Rust driver repeats this calculation using the same modules. For each of 16 representatives we check the exact integer tensor and restrict the initial search to nine target rows with at most two helpers. The independent Python audit computes the dimension of the normalized parity constraints modulo four (10), verifies disjointness of all 64-element diagonal gauge orbits, and saturates the 1024-model upper bound. Orbit IDs refer only to this enumeration.

| IDs | Signed d_B | Slack | Outcome |
|---|---:|---:|---|
| even | 21 | 1 | B fails |
| 9, 11, 13, 15 | 20 | 2 | B fails |
| 1, 5 | 20 | 2 | B passes, C fails in target-basis search |
| 3, 7 | 20 | 2 | All legs pass |

A separate necessary condition on B uses the GF(2) rank of the incidence rows of signed integer relations. Every gate supplies an independent row by its fresh output, including doubling where the two input bits cancel. For d targets and k extra forms the rank must reach d + k − 9. Target-only rank is 8. An extra form incident to two targets must be their signed sum or difference, including a double. Halving a nonzero ternary target is impossible. With two extra forms x and y and no such anchor, the only other relations are x ± y equal to a target up to sign (at most two) and a doubling between x and y (at most one). These cannot reach 13. With an anchor, extend the target list by it and enumerate the second form by the same rules, including integral halves. A disconnected extra adds no rank. Thus the anchored maxima for one and two extras suffice here. The even orbits reach at most 11 with one extra, below 13. The last four odd orbits reach at most 10 and 12 respectively, below 12 and 13. No unrestricted negative claim is made for C.

## Positive certificates

The nine-target witnesses have determinants (−1,−1,−1). Both unit-completed variants have determinants (1,−1,−1) and conversion costs 2 + 4 + 4. The explicit programs contain 13 A additions, 13 B additions and 26 output additions after transposition, 23 ordered products and no unary minus. All four pass 729 integer equations and nine noncommutative output checks. Lean 4.37.1 on tensor confirmed all four matrix equalities with only propext, Classical.choice and Quot.sound. See lean.log.gz. The matching core lower bound relies on the published binary minima. No global conversion optimality or new flat record is claimed.

## Telemetry

The four-thread repeat took 3.406 s wall time including 56 ms for definition and measurement publication. One terminal snapshot records target counts, anchored two-extra rank (null if outside budget), B rank exclusion and target-basis outcome per orbit. The local protocol validator accepted the fixture and the renderer fixture checks passed. The live repeat used ring52-8cd86fe1-b179-4c80-9a12-7d7fb575d74f, took 19 ms to publish both files and matched the repeat summary. Its pending directory drained. Central display was not inspected.
