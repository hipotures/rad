"""Translate the archived signed chains to Rust wire numbering without search."""
import ast
import gzip
import json
from pathlib import Path
from tempfile import TemporaryDirectory
import unittest

from verify_and_emit_lean import RES, ROOT, parse_cert_block
from verify_ring51 import verify


def normalized(row):
    flip = next(v for v in row if v) < 0
    return tuple(-v if flip else v for v in row), -1 if flip else 1


def reference():
    log = (RES / "run.log").read_text()
    model, legs = [], []
    for label in "ABC":
        lines = (RES / f"m12_{label}.slegs").read_text().splitlines()
        model.append([list(map(int, line.split())) for line in lines])
        basis, adds = parse_cert_block(log, label)
        wires = [normalized(r)[0] for r in basis]
        steps = []
        for x, y, s, z in adds:
            a, u = normalized(x)
            b, v = normalized(y)
            steps.append([wires.index(a), wires.index(b), s*u*v])
            wires.append(normalized(z)[0])
        legs.append(dict(basis=wires[:9], steps=steps))
    return json.loads(json.dumps(dict(version=1, orbit=16, failed_leg=None, model=model, legs=legs)))


class CheckWitness(unittest.TestCase):
    def setUp(self):
        self.bits = (ROOT / "fixtures/i12w219c23fg.bits").read_text().strip()
        self.r = reference()

    def test_reference(self):
        self.assertIn("[11, 13, 27] = 51", verify(self.r, self.bits))

    def test_explicit_orbit_four(self):
        with gzip.open(ROOT / "evidence/20261220T1617Z-signs/orbit-0004.json.gz") as f:
            record = json.load(f)
        with TemporaryDirectory() as tmp:
            path = Path(tmp) / "slp.py"
            summary = verify(record, self.bits, path)
            source = path.read_text()
        self.assertIn("unary negations core=0 input=0 output=0", summary)
        nodes = list(ast.walk(ast.parse(source)))
        self.assertFalse(any(isinstance(n, ast.UnaryOp) for n in nodes))
        self.assertEqual(sum(isinstance(n, ast.Mult) for n in nodes), 23)
        self.assertEqual(sum(isinstance(n, (ast.Add, ast.Sub)) for n in nodes), 51 + 21 + 10)
        namespace = {}
        exec(source, {"__builtins__": {}}, namespace)
        for i in range(9):
            for j in range(9):
                args = [int(k in (i, 9+j)) for k in range(18)]
                expected = tuple(int(i%3 == j//3 and k == 3*(i//3) + j%3) for k in range(9))
                self.assertEqual(namespace["multiply"](*args), expected)

    def test_converted(self):
        for orbit in (4, 16):
            path = ROOT / f"evidence/20261220T1634Z-conversions/orbit-{orbit:04}.json.gz"
            with gzip.open(path) as f:
                r = json.load(f)
            with TemporaryDirectory() as tmp:
                slp = Path(tmp) / "optimized.py"
                summary = verify(r, self.bits, slp)
                tree = ast.parse(slp.read_text())
            self.assertIn("core [11, 13, 27] = 51", summary)
            self.assertIn("conversion adds input=9 output=3", summary)
            self.assertEqual(sum(isinstance(n, (ast.Add, ast.Sub)) for n in ast.walk(tree)), 63)
            self.assertEqual(sum(isinstance(n, ast.Mult) for n in ast.walk(tree)), 23)
            self.assertFalse(any(isinstance(n, ast.UnaryOp) for n in ast.walk(tree)))
            r["version"] = 1
            with self.assertRaisesRegex(ValueError, "B: basis row"):
                verify(r, self.bits)

    def test_negative(self):
        self.r["failed_leg"] = 1
        with self.assertRaisesRegex(ValueError, "negative"):
            verify(self.r, self.bits)

    def test_wrong_sign(self):
        self.r["model"][0][0][0] *= -1
        with self.assertRaisesRegex(ValueError, "Brent"):
            verify(self.r, self.bits)

    def test_singular(self):
        basis = self.r["legs"][1]["basis"]
        basis[0] = basis[1]
        with self.assertRaisesRegex(ValueError, "determinant"):
            verify(self.r, self.bits)

    def test_bad_wire(self):
        self.r["legs"][2]["steps"][0][0] = -1
        with self.assertRaisesRegex(ValueError, "invalid step"):
            verify(self.r, self.bits)

    def test_missing_step(self):
        self.r["legs"][2]["steps"].pop()
        with self.assertRaisesRegex(ValueError, "missing target"):
            verify(self.r, self.bits)


if __name__ == "__main__":
    unittest.main()
