#!/usr/bin/env python3
"""Independent exact verifier + Lean 4 Ring51 generator for i12w219c23fg Model 12.

Verifies over both exact Z Brent equations and the symbolic non-commutative word ring
Z<A,B> that Model 12 of class i12w219c23fg computes 3x3 matrix multiplication in
11 + 13 + 27 = 51 counted binary additions per recursive step with 0 unary negations
in the core circuit, and emits a Mathlib/noncomm_ring Lean 4 formalization.
"""
import pathlib
import re
from fractions import Fraction

ROOT = pathlib.Path(__file__).resolve().parents[1]
RES = ROOT / "runs/20261220T1535Z-model12-ring51/results"
OUT_LEAN = ROOT / "code/Ring51_i12w219c23fg.lean"


def read_rows(path):
    return [tuple(int(x) for x in ln.split()) for ln in open(path) if ln.strip()]


def parse_cert_block(text, leg_filter=None):
    seg = text.split(f"----- {leg_filter} -----")[1].split("-----")[0] if leg_filter else text
    basis = [
        tuple(int(x) for x in m.group(1).split())
        for m in re.finditer(r"basis: ([\d\- ]+)", seg)
    ]
    adds = []
    for m in re.finditer(
        r"add \[([\d\- ]+)\] ([+-]) \[([\d\- ]+)\] -> \[([\d\- ]+)\]", seg
    ):
        x = tuple(int(v) for v in m.group(1).split())
        y = tuple(int(v) for v in m.group(3).split())
        z = tuple(int(v) for v in m.group(4).split())
        s = 1 if m.group(2) == "+" else -1
        assert tuple(a + s * b for a, b in zip(x, y)) == z
        adds.append((x, y, s, z))
    assert len(basis) == 9
    return basis, adds


def det_int(mat):
    n = len(mat)
    A = [[Fraction(x) for x in r] for r in mat]
    det = Fraction(1)
    for col in range(n):
        piv = next((r for r in range(col, n) if A[r][col] != 0), None)
        if piv is None:
            return Fraction(0)
        if piv != col:
            A[col], A[piv] = A[piv], A[col]
            det = -det
        det *= A[col][col]
        for r in range(col + 1, n):
            fac = A[r][col] / A[col][col]
            for k in range(col, n):
                A[r][k] -= fac * A[col][k]
    return det


def neg(v):
    return tuple(-x for x in v)


def wire_map(blk, leg):
    basis, adds = blk
    names, order = {}, []
    for i, b in enumerate(basis):
        names[b] = f"{leg}b{i}"
        order.append((f"{leg}b{i}", None, b))
    for i, (x, y, s, z) in enumerate(adds):
        names[z] = f"{leg}w{i}"
        order.append((f"{leg}w{i}", (names[x], names[y], s), z))
    return names, order


def eps_of(blk, rows):
    fs = blk[0] + [z for (_, _, _, z) in blk[1]]
    out = []
    for r in rows:
        if r in fs:
            out.append(1)
        elif neg(r) in fs:
            out.append(-1)
        else:
            raise AssertionError("row not produced by chain")
    return out


def val_name(names, row):
    return (names[row], 1) if row in names else (names[neg(row)], -1)


def z_add(x, y, s=1):
    o = dict(x)
    for w, c in y.items():
        o[w] = o.get(w, 0) + s * c
        if o[w] == 0:
            del o[w]
    return o


def z_scale(k, x):
    return {w: k * c for w, c in x.items()} if k else {}


def z_mul(x, y):
    o = {}
    for w1, c1 in x.items():
        for w2, c2 in y.items():
            w = w1 + w2
            o[w] = o.get(w, 0) + c1 * c2
            if o[w] == 0:
                del o[w]
    return o


def main():
    rowsA = read_rows(RES / "m12_A.slegs")
    rowsB = read_rows(RES / "m12_B.slegs")
    rowsC = read_rows(RES / "m12_C.slegs")
    assert len(rowsA) == len(rowsB) == len(rowsC) == 23

    # Exact Z Brent check
    brent_errs = 0
    for a in range(3):
        for b in range(3):
            for c in range(3):
                for d in range(3):
                    for e in range(3):
                        for f in range(3):
                            val = sum(
                                rowsA[r][a * 3 + b]
                                * rowsB[r][c * 3 + d]
                                * rowsC[r][e * 3 + f]
                                for r in range(23)
                            )
                            exp = 1 if (b == c and a == e and d == f) else 0
                            if val != exp:
                                brent_errs += 1
    assert brent_errs == 0, f"Brent check failed: {brent_errs}"

    run_log = (RES / "run.log").read_text().split("*** MODEL 12: RING-VALID per-step 51 ***")[1]
    blkA = parse_cert_block((RES / "m12_A_minconv.log").read_text())
    blkB = parse_cert_block(run_log, "B")
    blkC = parse_cert_block((RES / "m12_C_minconv.log").read_text())

    for nm, blk in [("A", blkA), ("B", blkB), ("C", blkC)]:
        d = det_int(blk[0])
        assert abs(d) == 1, f"{nm} det={d}"
        print(f"{nm}: det(basis)={d}, chain_adds={len(blk[1])}")

    eu, ev, ew = eps_of(blkA, rowsA), eps_of(blkB, rowsB), eps_of(blkC, rowsC)
    sigma = [eu[i] * ev[i] * ew[i] for i in range(23)]
    print(f"sigma negative products: {sum(1 for s in sigma if s == -1)}/23")

    nA, oA = wire_map(blkA, "a")
    nB, oB = wire_map(blkB, "b")
    nC, _ = wire_map(blkC, "c")

    basisC, addsC = blkC
    cnodes = [nC[b] for b in basisC] + [nC[z] for (_, _, _, z) in addsC]
    seeds = {n: [] for n in cnodes}
    for m in range(23):
        nm, sgn = val_name(nC, rowsC[m])
        assert sgn == ew[m]
        seeds[nm].append((sigma[m], m))

    adj_terms = {n: list(seeds[n]) for n in cnodes}
    out_adds = []
    tmp_id = 0

    def emit_sum(terms):
        nonlocal tmp_id
        assert terms
        # Prefer starting with a +1 term when available so adjoint sign stays +1
        ordered = sorted(terms, key=lambda t: (0 if t[0] == 1 else 1))
        def term_expr(sg, m):
            return (f"m{m + 1}", sg) if isinstance(m, int) else (m, sg)
        acc, acc_sign = term_expr(*ordered[0])
        cnt = 0
        for sg, m in ordered[1:]:
            e, s = term_expr(sg, m)
            nm = f"z{tmp_id}"
            tmp_id += 1
            if acc_sign == 1:
                out_adds.append((nm, acc, e, s))
            else:
                out_adds.append((nm, acc, e, -s))
                acc_sign = -1
            acc = nm
            cnt += 1
        return acc, acc_sign, cnt

    total_out_adds = 0
    for x, y, s, z in reversed(addsC):
        zn = nC[z]
        terms = adj_terms[zn]
        if not terms:
            continue
        nm, sg, c = emit_sum(terms)
        total_out_adds += c
        adj_terms[nC[x]].append((sg, nm))
        adj_terms[nC[y]].append((s * sg, nm))

    ys = []
    for b in basisC:
        terms = adj_terms[nC[b]]
        assert terms
        nm, sg, c = emit_sum(terms)
        total_out_adds += c
        ys.append((nm, sg))

    assert len(blkA[1]) + len(blkB[1]) + total_out_adds == 51
    print(f"Core binary adds: {len(blkA[1])} + {len(blkB[1])} + {total_out_adds} = 51 (0 unary negations in core)")
    print(f"Output basis adjoint signs: {[sg for _, sg in ys]}")

    # Exact word-ring verification over Z<A,B>
    atomsA = [{(f"A{k//3}{k%3}",): 1} for k in range(9)]
    atomsB = [{(f"B{k//3}{k%3}",): 1} for k in range(9)]
    env = {}
    for (order, atoms) in ((oA, atomsA), (oB, atomsB)):
        for nm, parents, vec in order:
            if parents is None:
                v = {}
                for k, co in enumerate(vec):
                    if co:
                        v = z_add(v, z_scale(co, atoms[k]))
                env[nm] = v
            else:
                px, py, ps = parents
                env[nm] = z_add(env[px], env[py], ps)

    for m in range(23):
        na, sa = val_name(nA, rowsA[m])
        nb, sb = val_name(nB, rowsB[m])
        assert sa == eu[m] and sb == ev[m]
        env[f"m{m+1}"] = z_mul(env[na], env[nb])

    for nm, left, right, s in out_adds:
        env[nm] = z_add(env[left], env[right], s)

    for k in range(9):
        p, q = divmod(k, 3)
        got = {}
        for t, b in enumerate(basisC):
            if b[k]:
                ynm, ysg = ys[t]
                got = z_add(got, z_scale(b[k] * ysg, env[ynm]))
        exp = {}
        for mid in range(3):
            exp = z_add(exp, {(f"A{p}{mid}", f"B{mid}{q}"): 1})
        assert got == exp, f"word ring mismatch at C[{p}][{q}]"
    print("Word-ring Z<A,B> check: PASS (9/9 entries exact)")

    # Build Lean 4 proof (same style as Ring51.lean)
    def lin_lean(vec, var):
        terms = []
        for k, co in enumerate(vec):
            if not co:
                continue
            at = f"{var}{k // 3}{k % 3}"
            terms.append(("+", at) if co == 1 else ("-", at) if co == -1 else ("+", f"({co} : R) * {at}"))
        s, first = "", True
        for sign, t in terms:
            s = (t if sign == "+" else f"-{t}") if first else f"{s} {sign} {t}"
            first = False
        return s

    def lin_lean_M(vec, mat):
        terms = []
        for k, co in enumerate(vec):
            if not co:
                continue
            at = f"{mat} {k // 3} {k % 3}"
            terms.append(("+", at) if co == 1 else ("-", at) if co == -1 else ("+", f"({co} : R) * {at}"))
        s, first = "", True
        for sign, t in terms:
            s = (t if sign == "+" else f"-{t}") if first else f"{s} {sign} {t}"
            first = False
        return s

    hyps = []
    for order, var in ((oA, "a"), (oB, "b")):
        for nm, parents, vec in order:
            if parents is None:
                hyps.append((nm, lin_lean(vec, var)))
            else:
                px, py, s = parents
                hyps.append((nm, f"{px} {'+' if s == 1 else '-'} {py}"))
    for m in range(23):
        ua, _ = val_name(nA, rowsA[m])
        vb, _ = val_name(nB, rowsB[m])
        hyps.append((f"m{m+1}", f"{ua} * {vb}"))
    for nm, l, r, s in out_adds:
        hyps.append((nm, f"{l} {'+' if s == 1 else '-'} {r}"))

    couts = []
    for k in range(9):
        terms = []
        for t, (ynm, ysg) in enumerate(ys):
            co = basisC[t][k] * ysg
            if co == 1:
                terms.append(("+", ynm))
            elif co == -1:
                terms.append(("-", ynm))
        # Prefer starting with positive term in output conversion expression
        pos_first = sorted(terms, key=lambda x: (0 if x[0] == "+" else 1))
        s, first = "", True
        for sign, t in pos_first:
            s = (t if sign == "+" else f"-{t}") if first else f"{s} {sign} {t}"
            first = False
        couts.append((f"c{k // 3 + 1}{k % 3 + 1}", s))
    print("Output conversion expressions:")
    for nm, rhs in couts:
        print(f"  {nm} = {rhs}")
        hyps.append((nm, rhs))

    wires = [h[0] for h in hyps]
    def wrap(names, per=10, indent="     "):
        lines = [" ".join(names[i : i + per]) for i in range(0, len(names), per)]
        return ("\n" + indent).join(lines)

    hyp_lines = "\n".join(f"    (h{w} : {w} = {rhs})" for w, rhs in hyps)
    concl = " ∧\n".join(
        f"      c{i}{j} = a{i-1}{0} * b{0}{j-1} + a{i-1}{1} * b{1}{j-1} + a{i-1}{2} * b{2}{j-1}"
        for i in range(1, 4)
        for j in range(1, 4)
    )

    def_lines = ["  -- A-side basis change (UNCOUNTED, convA = 5)"]
    for nm, parents, vec in oA:
        if parents is None:
            def_lines.append(f"  let {nm} := {lin_lean_M(vec, 'A')}")
    def_lines.append("  -- A-side chain: 11 COUNTED additions")
    for nm, parents, vec in oA:
        if parents is not None:
            px, py, s = parents
            def_lines.append(f"  let {nm} := {px} {'+' if s == 1 else '-'} {py}")
    def_lines.append("  -- B-side basis change (UNCOUNTED, <=11 naive / <=9 CSE)")
    for nm, parents, vec in oB:
        if parents is None:
            def_lines.append(f"  let {nm} := {lin_lean_M(vec, 'B')}")
    def_lines.append("  -- B-side chain: 13 COUNTED additions")
    for nm, parents, vec in oB:
        if parents is not None:
            px, py, s = parents
            def_lines.append(f"  let {nm} := {px} {'+' if s == 1 else '-'} {py}")
    def_lines.append("  -- 23 products (A left, B right; valid over non-commutative Ring R)")
    for m in range(23):
        ua, _ = val_name(nA, rowsA[m])
        vb, _ = val_name(nB, rowsB[m])
        def_lines.append(f"  let m{m+1} := {ua} * {vb}")
    def_lines.append("  -- output stage: 27 COUNTED additions (13 + (23-9) Tellegen transpose)")
    for nm, l, r, s in out_adds:
        def_lines.append(f"  let {nm} := {l} {'+' if s == 1 else '-'} {r}")
    def_lines.append("  -- output basis change (UNCOUNTED, convC = 3)")
    for nm, rhs in couts:
        def_lines.append(f"  let {nm} := {rhs}")
    def_body = "\n".join(def_lines)
    mat_rows = ";\n     ".join(
        ", ".join(f"c{i}{j}" for j in range(1, 4)) for i in range(1, 4)
    )

    lean_src = f"""import Mathlib.Data.Matrix.Mul
import Mathlib.LinearAlgebra.Matrix.Notation
import Mathlib.Tactic.FinCases
import Mathlib.Tactic.NoncommRing

/-!
# 51 additions per recursive step for rank-23 3x3 multiplication (class i12w219c23fg, Model 12)

Closes the open `i12w219c23fg` row from arXiv:2611.12907v1 with a ring-valid witness
over any non-commutative ring `R`:
- A leg: 11 counted additions (d=20 floor-achieving leg; convA = 5)
- B leg: 13 counted additions (2 helpers)
- C leg (Tellegen transpose): 13 + (23 - 9) = 27 counted additions (convC = 3)
Total counted additions per recursive step: 11 + 13 + 27 = 51.

Generated and symbolically verified over Z<A,B> by `code/verify_and_emit_lean.py`.
Note: not compiled locally (no `lean`/`lake` toolchain installed on host).
-/

namespace Ring51I12w219c23fg

variable {{R : Type _}} [Ring R]

set_option maxHeartbeats 1600000 in
theorem correct
    (a00 a01 a02 a10 a11 a12 a20 a21 a22
     b00 b01 b02 b10 b11 b12 b20 b21 b22 : R)
    ({wrap(wires)} : R)
{hyp_lines} :
{concl} := by
  subst_vars
  refine ⟨?_, ?_, ?_, ?_, ?_, ?_, ?_, ?_, ?_⟩ <;> noncomm_ring

def rank23_add51_scheme (A B : Matrix (Fin 3) (Fin 3) R) :
    Matrix (Fin 3) (Fin 3) R :=
{def_body}
  !![{mat_rows}]

set_option maxHeartbeats 1600000 in
set_option linter.flexible false in
theorem rank23_add51_scheme_eq_mul (A B : Matrix (Fin 3) (Fin 3) R) :
    rank23_add51_scheme A B = A * B := by
  simp only [rank23_add51_scheme]
  ext i j
  fin_cases i <;> fin_cases j <;>
    simp [Matrix.mul_apply, Fin.sum_univ_three] <;>
    noncomm_ring

end Ring51I12w219c23fg

#print axioms Ring51I12w219c23fg.correct
#print axioms Ring51I12w219c23fg.rank23_add51_scheme_eq_mul
"""
    OUT_LEAN.write_text(lean_src)
    print(f"Wrote {OUT_LEAN} ({len(lean_src.splitlines())} lines, {len(wires)} wires)")


if __name__ == "__main__":
    main()
