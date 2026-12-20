# A 52 + 3 witness for i19w225c4efh

The [program](results/Ring52OneShot55Orbit0007.py) computes the matrix product with 23 products, 52 core additions or subtractions (13 + 13 + 26), three conversions and no unary minus. This matches the flat count of 55 reported in [Sidebottom v1](https://arxiv.org/html/2611.12907v1#S4). The improvement over our earlier 62 is the combination with a core of 52.

The input conversions are A22 − A23 and B31 − B32 in one-based matrix notation. The output conversion adds wires w69 and w70 to form C21. Basis determinants are −1, 1, −1. The [Lean theorem](results/Ring52OneShot55Orbit0007.lean) proves matrix equality over any Ring. The independent Python check verifies the 729 integer equations, the 9 ordered-word outputs, all 69 original factor rows by inverse transformation, and the explicit operation counts.

## Binary screen

Each leg has 20 distinct nonzero target masks. Reduce any unimodular basis and chain modulo two, dropping zero and repeated wires. There are nine independent starting wires and at most 13, 13, 12 gates respectively. Therefore the sets of distinct nonzero wires contain at most 2, 2, 1 extra masks. We enumerate all subsets of that size or smaller from the 491 remaining masks. For n wires the XOR triples must have incidence rank at least n − 9, since each gate producing a fresh wire supplies an independent relation. This necessary condition leaves 48, 8, 7 sets.

For each axis an unordered independent triple gives 28 choices, removing only coordinate permutations. Write D(X) for inverse transpose. The old-coordinate unit grids are outer products of rows of (P,D(Q)), (Q,D(R)), (D(P),R) respectively. For each surviving wire set, at most its intersection with the grid can be unit basis rows. The number of missing grid entries lower bounds conversion cost because each distinct non-unit basis row costs at least one operation in the row model (transpose the C conversion). Take the minimum bound over sets separately on each leg. Among 21,952 triples exactly one has summed bound at most three, with bounds (1,1,1). This screen concerns the specified support, slots and budgets.

## Signed search and verification

For the surviving triple we vary signs of nonzero axis entries modulo row sign, retaining ternary transformed models from baseline orbits 3 and 7. The signed search uses target bases followed by unit completion. It found the following axes for orbit 7, stored as rows.

```text
P = [1 0 0; 0 1 0; 0 1  1]
Q = [1 0 0; 0 0 1; 0 1 -1]
R = [0 1 0; 0 0 1; 1 -1 -1]
```

The orbit ID always refers to the original support. Orbit 3 required two A conversions in this run. No impossibility claim is made for alternative integer lifts or orbit 3.

The first Lean attempt left a reordering of summands in entry (0,2). The final proof uses add_right_comm for that case. Both Lean 4.37.1 and 4.36.0 report only propext, Classical.choice and Quot.sound. Archived lean1726.log.gz contains the failed attempt and lean1726b.log.gz contains the accepted proofs. No circuit change was needed.

The live four-thread repeat took 1.013 s, including 19 ms of Machina Visualis file publication. Its histogram and witness were byte-identical to the first run. A single terminal snapshot records the number of triples for each summed lower bound. The protocol validator accepted the offline sample. The live queue drained for ring52-04173726-5c9e-4d89-be1e-3a14d0f4f38b. Central rendering was not inspected.
