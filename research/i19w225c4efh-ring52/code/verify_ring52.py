#!/usr/bin/env python3
"""Check positive ring52 JSON records using exact Python arithmetic only."""
import argparse
import gzip
import json
from fractions import Fraction
from itertools import product
from pathlib import Path

import sys
sys.path.append(str(Path(__file__).resolve().parents[2] / "i12w219c23fg-ring51" / "code"))
from ring51_slp import audit, emit


def require(condition, message):
    if not condition:
        raise ValueError(message)


def vector(x, n):
    return isinstance(x, list) and len(x) == n and all(type(v) is int for v in x)


def determinant(rows):
    a = [list(map(Fraction, row)) for row in rows]
    det = 1
    for i in range(9):
        pivot = next((k for k in range(i, 9) if a[k][i]), None)
        if pivot is None:
            return 0
        if pivot != i:
            a[i], a[pivot] = a[pivot], a[i]
            det = -det
        det *= a[i][i]
        for j in range(i + 1, 9):
            ratio = a[j][i] / a[i][i]
            a[j] = [x - ratio * y for x, y in zip(a[j], a[i])]
    return det


def sign(row):
    return -1 if next((x for x in row if x), 0) < 0 else 1


def scale(s, row):
    return tuple(s * x for x in row)


def check_model(model, bits):
    require(isinstance(model, list) and len(model) == 3, "expected three legs")
    for leg in model:
        require(isinstance(leg, list) and len(leg) == 23, "expected rank 23")
        for r in leg:
            require(vector(r, 9) and any(r) and max(map(abs, r)) == 1, "invalid signed row")
    support = "".join(str(abs(x)) for leg in model for row in leg for x in row)
    require(support == bits, "support differs from input")
    a, b, c = model
    for i, j, k in product(range(9), repeat=3):
        value = sum(a[m][i] * b[m][j] * c[m][k] for m in range(23))
        expected = i % 3 == j // 3 and k == 3 * (i // 3) + j % 3
        require(value == expected, f"Brent equation failed at {(i, j, k)}")


def replay(label, cert, rows, limit, units=False):
    basis, steps = cert["basis"], cert["steps"]
    targets = {scale(sign(r), r) for r in rows}
    require(isinstance(basis, list) and len(basis) == 9, f"{label}: basis size")
    allowed = targets.copy()
    if units:
        allowed.update(tuple(int(i == j) for j in range(9)) for i in range(9))
    require(all(vector(r, 9) and tuple(r) in allowed for r in basis), f"{label}: basis row")
    require(sum(tuple(r) in targets for r in basis) >= 7, f"{label}: too many extra units")
    det = determinant(basis)
    require(abs(det) == 1, f"{label}: determinant {det}")
    require(isinstance(steps, list) and len(steps) <= limit, f"{label}: over budget")
    wires = list(map(tuple, basis))
    edges = []
    for n, step in enumerate(steps):
        require(vector(step, 3), f"{label}: malformed step {n}")
        i, j, s = step
        require(0 <= i < len(wires) and 0 <= j < len(wires) and s in (-1, 1),
                f"{label}: invalid step {n}")
        z = tuple(x + s*y for x, y in zip(wires[i], wires[j]))
        u = sign(z)
        wires.append(scale(u, z))
        edges.append(((i, u), (j, u*s)))
    require(targets.issubset(wires), f"{label}: missing target")
    refs = [(wires.index(scale(sign(r), r)), sign(r)) for r in rows]
    return int(det), wires, edges, refs


def check_circuit(legs):
    # Each coordinate is the coefficient of an ordered word A_i B_j.
    _, wires, edges, refs = legs[2]
    adj = [None] * len(wires)
    adds = 0

    def accumulate(i, weight, terms):
        nonlocal adds
        if adj[i] is None:
            adj[i] = scale(weight, terms)
        else:
            adj[i] = tuple(x + weight*y for x, y in zip(adj[i], terms))
            adds += 1

    def form(leg, m):
        _, values, _, outputs = leg
        i, s = outputs[m]
        return scale(s, values[i])

    for m, (i, s) in enumerate(refs):
        a, b = form(legs[0], m), form(legs[1], m)
        accumulate(i, s, tuple(x*y for x in a for y in b))
    for n in reversed(range(len(edges))):
        require(adj[9+n] is not None, "unused C step")
        for i, s in edges[n]:
            accumulate(i, s, adj[9+n])
    require(all(x is not None for x in adj[:9]), "unused C basis row")
    require(adds == len(edges) + 14, "incorrect transpose count")
    for k in range(9):
        expected = [0] * 81
        for t in range(3):
            expected[9*(3*(k//3)+t) + 3*t + k%3] = 1
        actual = [sum(wires[i][k]*adj[i][j] for i in range(9)) for j in range(81)]
        require(actual == expected, f"wrong output {k}")
    return adds


def verify(record, bits, slp_path=None):
    require(type(record["version"]) is int and record["version"] in (1, 2), "unknown version")
    require(type(record["orbit"]) is int and record["orbit"] >= 0, "invalid orbit label")
    require(record["failed_leg"] is None, "negative checkpoint has no complete witness")
    require(isinstance(record["legs"], list) and len(record["legs"]) == 3, "incomplete record")
    check_model(record["model"], bits)
    legs = [replay(*args, units=record["version"] == 2) for args in zip("ABC", record["legs"], record["model"], (13, 13, 12))]
    counts = [len(legs[0][2]), len(legs[1][2]), check_circuit(legs)]
    program, outputs, branches = emit(legs)
    # Try individual orientation changes if a final sum needs a minus.
    def negatives(ops):
        return sum(op[2] == "neg" for op in ops)

    for bit in range(branches):
        if not negatives(program):
            break
        candidate, names, _ = emit(legs, 1 << bit)
        if negatives(candidate) < negatives(program):
            program, outputs = candidate, names
    tally, source = audit(program, outputs)
    require([tally[k, "add"] for k in "ABC"] == counts, "SLP count mismatch")
    core_neg = sum(tally[k, "neg"] for k in ("A", "B", "mul", "C"))
    if slp_path is not None:
        slp_path.write_text(source)
    return (f"PASS orbit label {record['orbit']}, Brent 729/729, outputs 9/9, "
            f"det {[leg[0] for leg in legs]}, core {counts} = {sum(counts)}, "
            f"unary negations core={core_neg} input={tally['in', 'neg']} output={tally['out', 'neg']}, "
            f"conversion adds input={tally['in', 'add']} output={tally['out', 'add']}")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("bits", type=Path)
    parser.add_argument("records", type=Path, nargs="+")
    parser.add_argument("--slp-dir", type=Path, help="write explicit straight-line assignments")
    args = parser.parse_args()
    if args.slp_dir:
        args.slp_dir.mkdir(parents=True, exist_ok=True)
    try:
        bits = args.bits.read_text().strip()
    except (OSError, UnicodeError) as error:
        parser.error(str(error))
    status = 0
    for path in args.records:
        try:
            slp = args.slp_dir / (path.name.removesuffix(".gz").removesuffix(".json") + "_slp.py") if args.slp_dir else None
            opener = gzip.open if path.suffix == ".gz" else open
            with opener(path, "rt") as stream:
                print(path, verify(json.load(stream), bits, slp))
        except (OSError, ValueError, KeyError, TypeError) as error:
            print(path, "FAIL", error)
            status = 1
    return status


if __name__ == "__main__":
    raise SystemExit(main())
