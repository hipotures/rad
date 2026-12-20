"""Check the first binary chain, sign coverage and the four published programs."""
import ast
import gzip
import json
import sys
import tempfile
from pathlib import Path

from emit_tensor_lean import translate
from verify_ring52 import check_model, require, verify
from audit_sweep import dimension, gauge_masks, rank

bits = Path("fixtures/frontier.bits").read_text().strip()
root = Path(sys.argv[1])
proofs = Path("runs/20261220T1719Z-baseline/results")


def read(path):
    with gzip.open(root / (path + ".gz"), "rt") as stream:
        return stream.read()


targets = {int(bits[i:i+9], 2) for i in range(207, 414, 9)}
lines = read("binary.log").splitlines()
basis = [int(x, 2) for x in lines[1].split()[1:]]
require(len(basis) == rank(basis) == 9 and set(basis) <= targets, "invalid basis")
have = set(basis)
for line in lines[2:15]:
    _, a, _, b, _, c = line.split()
    x, y, z = [int(v, 2) for v in (a, b, c)]
    require(x in have and y in have and x ^ y == z and z not in have, line)
    have.add(z)
require(targets <= have and len(have) == 22, "binary coverage")
print("Binary B helpers", sorted(f"{x:09b}" for x in have - targets))
gauges = gauge_masks(bits)
seen = set()
winners = []
for i in range(16):
    record = json.loads(read(f"sweep/orbit-{i:04}.json"))
    model = record["model"]
    check_model(model, bits)
    mask = sum(1 << j for j, v in enumerate(v for leg in model for row in leg for v in row) if v < 0)
    orbit = {mask ^ g for g in gauges}
    require(len(orbit) == 64 and seen.isdisjoint(orbit), "overlapping orbits")
    seen.update(orbit)
    if record["failed_leg"] is not None:
        continue
    winners.append(i)
    converted = json.loads(read(f"converted/orbit-{i:04}.json"))
    require(converted["model"] == model, "conversion changed signs")
    for kind, rec in [("Orbit", record), ("Converted", converted)]:
        name = f"Ring52{kind}{i:04}"
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / (name + ".py")
            print(verify(rec, bits, path))
            source = path.read_text()
        require(source == (proofs / (name + ".py")).read_text(), "program mismatch")
        require(translate(source, name) == (proofs / (name + ".lean")).read_text(), "Lean mismatch")
        nodes = list(ast.walk(ast.parse(source)))
        require(sum(isinstance(n, ast.Mult) for n in nodes) == 23, "product count")
        require(not any(isinstance(n, ast.UnaryOp) for n in nodes), "unary op")
        if kind == "Converted":
            require(sum(isinstance(n, (ast.Add, ast.Sub)) for n in nodes) == 62, "one-shot")
require(len(seen) == 1 << dimension(bits) == 1024, "incomplete sign coverage")
require(winners == [3, 7], "unexpected winners")
print("PASS 16 disjoint orbits, 1024 normalized models")
