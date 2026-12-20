"""Translate the audited straight-line assignments into Lean matrix definitions."""
import argparse
import ast
import gzip
import json
from pathlib import Path

from verify_ring52 import require, verify


def translate(source, name):
    tactic = "(first | noncomm_ring | exact add_right_comm _ _ _)" if name.startswith("Ring52OneShot55Orbit") else "noncomm_ring"
    statements = ast.parse(source).body[0].body
    bindings = []
    for stmt in statements[:-1]:
        require(isinstance(stmt, ast.Assign), "expected assignment")
        target, = stmt.targets
        expr = stmt.value
        if isinstance(expr, ast.Name):
            rhs = expr.id
        elif isinstance(expr, ast.BinOp):
            op = {ast.Add: "+", ast.Sub: "-", ast.Mult: "*"}[type(expr.op)]
            rhs = f"{expr.left.id} {op} {expr.right.id}"
        else:
            raise ValueError("unexpected expression or unary negation")
        bindings.append(f"  let {target.id} := {rhs}")
    require([x.id for x in statements[-1].value.elts] == [s.value.id for s in statements[-10:-1]],
            "unexpected output order")
    inputs = [f"  let {x}{k} := {x} {k//3} {k%3}" for x in "AB" for k in range(9)]
    body = "\n".join(inputs + bindings)
    return f"""import Mathlib.Data.Matrix.Mul
import Mathlib.LinearAlgebra.Matrix.Notation
import Mathlib.Tactic.FinCases
import Mathlib.Tactic.NoncommRing

-- Generated from the audited Python SLP by emit_tensor_lean.py.
namespace {name}

variable {{R : Type*}} [Ring R]

def scheme (A B : Matrix (Fin 3) (Fin 3) R) : Matrix (Fin 3) (Fin 3) R :=
{body}
  !![C0, C1, C2; C3, C4, C5; C6, C7, C8]

set_option maxHeartbeats 3200000 in
set_option linter.flexible false in
theorem correct (A B : Matrix (Fin 3) (Fin 3) R) : scheme A B = A * B := by
  simp only [scheme]
  ext i j
  fin_cases i <;> fin_cases j <;>
    simp [Matrix.mul_apply, Fin.sum_univ_three] <;>
    {tactic}

end {name}

#print axioms {name}.correct
"""


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("bits", type=Path)
    parser.add_argument("directory", type=Path)
    parser.add_argument("records", type=Path, nargs="+")
    args = parser.parse_args()
    args.directory.mkdir(parents=True, exist_ok=True)
    for path in args.records:
        opener = gzip.open if path.suffix == ".gz" else open
        with opener(path, "rt") as stream:
            record = json.load(stream)
        prefix = "Ring52Converted" if record["version"] == 2 else "Ring52Orbit"
        if "axes" in record:
            prefix = "Ring52OneShot55Orbit"
        name = f"{prefix}{record['orbit']:04}"
        slp = args.directory / f"{name}.py"
        print(verify(record, args.bits.read_text().strip(), slp))
        (args.directory / f"{name}.lean").write_text(translate(slp.read_text(), name))


if __name__ == "__main__":
    main()
