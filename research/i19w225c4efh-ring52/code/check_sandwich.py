"""Verify the orbit link, exact program, costs and correspondence to Lean."""
import ast
import gzip
import json
import tempfile
from collections import Counter
from pathlib import Path

from emit_tensor_lean import translate
from verify_ring52 import require, verify


def dual(rows):
    # Solve M D^T = I by integer elimination with rational pivots.
    from fractions import Fraction
    a = [[Fraction(x) for x in row] + [Fraction(i == j) for j in range(3)]
         for i, row in enumerate(rows)]
    for i in range(3):
        j = next(j for j in range(i, 3) if a[j][i])
        a[i], a[j] = a[j], a[i]
        a[i] = [x / a[i][i] for x in a[i]]
        for j in range(3):
            if i != j:
                a[j] = [x - a[j][i]*y for x, y in zip(a[j], a[i])]
    require(all(x.denominator == 1 for row in a for x in row), "axis determinant")
    return [list(col) for col in zip(*(row[3:] for row in a))]


run = "20261220T1726Z-sandwich"
out = Path("runs") / run / "results"
with gzip.open(Path("evidence") / run / "lift-7.json.gz") as stream:
    record = json.load(stream)
with gzip.open("evidence/20261220T1719Z-baseline/sweep/orbit-0007.json.gz") as stream:
    original = json.load(stream)
require(record["orbit"] == original["orbit"] == 7, "parent label")
p, q, r = record["axes"]
for leg, (left, right) in enumerate([(p, dual(q)), (q, dual(r)), (dual(p), r)]):
    for i, v in enumerate(record["model"][leg]):
        restored = [sum(x*left[k//3][j//3]*right[k%3][j%3] for k, x in enumerate(v))
                    for j in range(9)]
        require(restored == original["model"][leg][i], "inverse sandwich mismatch")
name = "Ring52OneShot55Orbit0007"
with tempfile.TemporaryDirectory() as tmp:
    path = Path(tmp) / "slp.py"
    print(verify(record, (out / "lift-7.bits").read_text().strip(), path))
    source = path.read_text()
require(source == (out / (name + ".py")).read_text(), "SLP mismatch")
require(translate(source, name) == (out / (name + ".lean")).read_text(), "Lean mismatch")
nodes = list(ast.walk(ast.parse(source)))
require(not any(isinstance(n, ast.UnaryOp) for n in nodes), "unary operation")
require(sum(isinstance(n, ast.Mult) for n in nodes) == 23, "rank")
require(sum(isinstance(n, (ast.Add, ast.Sub)) for n in nodes) == 55, "one-shot")
counts = Counter(line.split("# ")[1] for line in source.splitlines() if "# " in line)
require(counts == {"in": 2, "A": 13, "B": 13, "mul": 23, "C": 26, "out": 1}, "sections")
for cert in record["legs"]:
    require(sum(bool(x) for row in cert["basis"] for x in row) == 10, "basis cost")
print("PASS inverse sandwich, 23 products, 52 core + 3 conversions, zero unary operations")
