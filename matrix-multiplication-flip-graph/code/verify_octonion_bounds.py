#!/usr/bin/env python3
"""Independent exact-rational (fractions.Fraction) verifier for:
  Theorem A: R_{Z[1/2]}(O) <= 25 (explicit dyadic rational scheme)
  Theorem B: R_R(O) <= 24        (S3-equivariant 88x88 Krawczyk / Banach certificate)

Zero external dependencies (Python 3 standard library only).
Zero floating-point arithmetic in any proof step (100% exact int / Fraction).

Constructs the 8x8x8 Cayley-Dickson octonion multiplication tensor T_O from
scratch, proves unitality, alternativity, and Hurwitz norm-multiplicativity
||x*y||^2 == ||x||^2 ||y||^2 symbolically on all 8^4 basis quadruples, then
verifies both Theorem A and Theorem B completely independently of the Rust code.
"""

from __future__ import annotations

import argparse
from collections import defaultdict
from fractions import Fraction
from pathlib import Path
import sys
import time


# ---------------------------------------------------------------------------
# 1. Independent Cayley-Dickson construction of the octonions O
# ---------------------------------------------------------------------------

def cd_conj(x: list[int]) -> list[int]:
    """Cayley-Dickson conjugation: (a, b)* = (a*, -b), base R: a* = a."""
    n = len(x)
    if n == 1:
        return [x[0]]
    half = n // 2
    return cd_conj(x[:half]) + [-v for v in x[half:]]


def cd_mul(x: list[int], y: list[int]) -> list[int]:
    """Cayley-Dickson doubling: (a, b)(c, d) = (a c - d* b, d a + b c*)."""
    n = len(x)
    if n == 1:
        return [x[0] * y[0]]
    half = n // 2
    a, b = x[:half], x[half:]
    c, d = y[:half], y[half:]
    ac = cd_mul(a, c)
    ds_b = cd_mul(cd_conj(d), b)
    da = cd_mul(d, a)
    b_cs = cd_mul(b, cd_conj(c))
    left = [ac[i] - ds_b[i] for i in range(half)]
    right = [da[i] + b_cs[i] for i in range(half)]
    return left + right


def build_and_verify_octonions() -> tuple[list[list[list[int]]], list[list[int]], list[list[int]]]:
    """Build T_O[a][b][c] = coeff of e_c in e_a * e_b and verify octonion axioms."""
    T = [[[0] * 8 for _ in range(8)] for _ in range(8)]
    idx_tab = [[0] * 8 for _ in range(8)]
    sgn_tab = [[0] * 8 for _ in range(8)]

    for a in range(8):
        ea = [1 if i == a else 0 for i in range(8)]
        for b in range(8):
            eb = [1 if i == b else 0 for i in range(8)]
            prod = cd_mul(ea, eb)
            nz = [(c, v) for c, v in enumerate(prod) if v != 0]
            assert len(nz) == 1 and nz[0][1] in (-1, 1), f"Non-basis product at ({a},{b}): {prod}"
            c, s = nz[0]
            T[a][b][c] = s
            idx_tab[a][b] = c
            sgn_tab[a][b] = s

    # Axiom 1: e_0 is two-sided identity
    for i in range(8):
        assert idx_tab[0][i] == i and sgn_tab[0][i] == 1
        assert idx_tab[i][0] == i and sgn_tab[i][0] == 1

    # Axiom 2: e_i^2 = -e_0 and e_i e_j = -e_j e_i for distinct 1 <= i, j <= 7
    for i in range(1, 8):
        assert idx_tab[i][i] == 0 and sgn_tab[i][i] == -1
        for j in range(i + 1, 8):
            assert idx_tab[i][j] == idx_tab[j][i]
            assert sgn_tab[i][j] == -sgn_tab[j][i]

    # Axiom 2b: Alternativity (left & right): (e_a e_a) e_b == e_a (e_a e_b) and (e_a e_b) e_b == e_a (e_b e_b)
    # Plus linearized alternativity on all 8^3 triples (e_a, e_b, e_c):
    #   (e_a e_b + e_b e_a) e_c == e_a (e_b e_c) + e_b (e_a e_c)
    #   e_c (e_a e_b + e_b e_a) == (e_c e_a) e_b + (e_c e_b) e_a
    basis = [[1 if k == i else 0 for k in range(8)] for i in range(8)]
    for a in range(8):
        for b in range(8):
            ab = cd_mul(basis[a], basis[b])
            ba = cd_mul(basis[b], basis[a])
            ab_plus_ba = [ab[i] + ba[i] for i in range(8)]
            for c in range(8):
                lhs_l = cd_mul(ab_plus_ba, basis[c])
                rhs_l1 = cd_mul(basis[a], cd_mul(basis[b], basis[c]))
                rhs_l2 = cd_mul(basis[b], cd_mul(basis[a], basis[c]))
                assert lhs_l == [rhs_l1[i] + rhs_l2[i] for i in range(8)], f"Left alternativity failed at ({a},{b},{c})"
                lhs_r = cd_mul(basis[c], ab_plus_ba)
                rhs_r1 = cd_mul(cd_mul(basis[c], basis[a]), basis[b])
                rhs_r2 = cd_mul(cd_mul(basis[c], basis[b]), basis[a])
                assert lhs_r == [rhs_r1[i] + rhs_r2[i] for i in range(8)], f"Right alternativity failed at ({a},{b},{c})"

    # Axiom 3: Exact Hurwitz norm-multiplicativity ||x y||^2 == ||x||^2 ||y||^2
    # Equivalently, the coefficient of x_a x_b y_c y_d in ||x y||^2 - ||x||^2 ||y||^2
    # vanishes identically for all a <= b and c <= d.
    for a in range(8):
        for b in range(a, 8):
            for c in range(8):
                for d in range(c, 8):
                    # Sum over distinct permutations of (a,b) and (c,d)
                    a_pairs = [(a, b)] if a == b else [(a, b), (b, a)]
                    c_pairs = [(c, d)] if c == d else [(c, d), (d, c)]
                    lhs = 0
                    for a1, a2 in a_pairs:
                        for c1, c2 in c_pairs:
                            if idx_tab[a1][c1] == idx_tab[a2][c2]:
                                lhs += sgn_tab[a1][c1] * sgn_tab[a2][c2]
                    # RHS: ||x||^2 ||y||^2 has coefficient 1 iff a==b and c==d
                    rhs = 1 if (a == b and c == d) else 0
                    assert lhs == rhs, f"Norm multiplicativity failed at ({a},{b},{c},{d}): {lhs} != {rhs}"

    # Extract the 7 oriented Fano triples (i, j, k) with i < j, i < k, e_i e_j = +e_k
    fano = []
    for i in range(1, 8):
        for j in range(i + 1, 8):
            k = idx_tab[i][j]
            s = sgn_tab[i][j]
            if i < k:
                triple = (i, j, k) if s == 1 else (i, k, j)
                if triple not in fano:
                    fano.append(triple)
    assert len(fano) == 7, f"Expected 7 Fano lines, got {fano}"
    print(f"[OCT] Cayley-Dickson 8x8x8 tensor verified: unital, alternative, Hurwitz ||xy||^2=||x||^2||y||^2 (all 4096 quartic terms exact).")
    print(f"[OCT] Oriented Fano lines (e_i * e_j = +e_k): {fano}")
    return T, idx_tab, sgn_tab


# ---------------------------------------------------------------------------
# 2. Theorem A: Verify explicit R_{Z[1/2]}(O) <= 25 scheme
# ---------------------------------------------------------------------------

def is_power_of_two(n: int) -> bool:
    return n > 0 and (n & (n - 1)) == 0


def verify_rank25_z12(path: Path, T: list[list[list[int]]]) -> None:
    t0 = time.perf_counter()
    terms: list[tuple[list[Fraction], list[Fraction], list[Fraction]]] = []
    max_den = 1
    max_num = 0
    nnz = 0

    for raw_line in path.read_text().splitlines():
        line = raw_line.strip()
        if not line or line.startswith("#") or line.startswith("shape="):
            continue
        _, body = line.split(":", 1)
        parts = [p.strip() for p in body.split("|")]
        assert len(parts) == 3, f"Expected 3 factor vectors, got {len(parts)}: {line}"
        vecs = []
        for p in parts:
            v = [Fraction(tok.strip()) for tok in p.split(",")]
            assert len(v) == 8, f"Expected 8 entries, got {len(v)}"
            for frac in v:
                assert is_power_of_two(frac.denominator), f"Non-Z[1/2] denominator {frac} in {path}"
                max_den = max(max_den, frac.denominator)
                max_num = max(max_num, abs(frac.numerator))
                if frac != 0:
                    nnz += 1
            vecs.append(v)
        terms.append((vecs[0], vecs[1], vecs[2]))

    assert len(terms) == 25, f"Expected 25 terms, got {len(terms)}"

    mismatches = 0
    for a in range(8):
        for b in range(8):
            for c in range(8):
                val = sum(u[a] * v[b] * w[c] for u, v, w in terms)
                if val != T[a][b][c]:
                    mismatches += 1
    assert mismatches == 0, f"Rank-25 Z[1/2] verification FAILED with {mismatches}/512 mismatches!"
    dt = time.perf_counter() - t0
    print(
        f"[THM A PASS] {path.name}: exact rank=25 over Z[1/2] "
        f"(all 512/512 Brent equations exact, max_den={max_den}, max_num={max_num}, nnz={nnz}, {dt:.3f}s)."
    )
    print(
        "             Corollary: R_F(O_F) <= 25 over every field F with char(F) != 2."
    )


# ---------------------------------------------------------------------------
# 3. Theorem B: Verify S3-equivariant 88x88 exact Krawczyk certificate
# ---------------------------------------------------------------------------

def parse_int_list_bracket(text: str, key: str) -> list[int]:
    idx = text.index(key + "=")
    rest = text[idx + len(key) + 1:]
    end = rest.index("]")
    inner = rest[1:end]
    return [int(tok.strip()) for tok in inner.split(",")]


def parse_cert(path: Path) -> dict:
    lines = path.read_text().splitlines()
    pi3 = s3 = pi2 = s2 = None
    shift_x = shift_y = shift_r = None
    free_mask = None
    x0_num = None
    y_rows: dict[int, list[int]] = {}

    for line in lines:
        s = line.strip()
        if not s:
            continue
        if s.startswith("#"):
            if "PI3=" in s:
                pi3 = parse_int_list_bracket(s, "PI3")
                s3 = parse_int_list_bracket(s, "S3")
            elif "PI2=" in s:
                pi2 = parse_int_list_bracket(s, "PI2")
                s2 = parse_int_list_bracket(s, "S2")
            elif "shift_x=" in s:
                for tok in s[1:].split():
                    if "=" in tok:
                        k, v = tok.split("=", 1)
                        if k == "shift_x":
                            shift_x = int(v)
                        elif k == "shift_y":
                            shift_y = int(v)
                        elif k == "shift_r":
                            shift_r = int(v)
            continue
        if s.startswith("FREE_MASK:"):
            bits = s.split(":", 1)[1].strip()
            free_mask = [ch == "1" for ch in bits]
        elif s.startswith("X0_NUM:"):
            x0_num = [int(tok) for tok in s.split(":", 1)[1].strip().split(",")]
        elif s.startswith("Y"):
            head, body = s.split(":", 1)
            row_idx = int(head[1:])
            y_rows[row_idx] = [int(tok) for tok in body.strip().split(",")]

    assert pi3 and s3 and pi2 and s2, "Missing P3/P2 definitions in certificate"
    assert shift_x is not None and shift_y is not None and shift_r is not None, "Missing shifts"
    assert free_mask is not None and len(free_mask) == 108
    assert x0_num is not None and len(x0_num) == 108
    free_vars = [i for i, f in enumerate(free_mask) if f]
    n_free = len(free_vars)
    assert n_free == 88, f"Expected 88 free variables, got {n_free}"
    assert len(y_rows) == 88
    Y_num = [y_rows[i] for i in range(88)]
    for row in Y_num:
        assert len(row) == 88

    return {
        "pi3": pi3,
        "s3": s3,
        "pi2": pi2,
        "s2": s2,
        "shift_x": shift_x,
        "shift_y": shift_y,
        "shift_r": shift_r,
        "free_mask": free_mask,
        "free_vars": free_vars,
        "x0_num": x0_num,
        "Y_num": Y_num,
    }


def compose_signed_perm(
    p1: tuple[list[int], list[int]],
    p2: tuple[list[int], list[int]],
) -> tuple[list[int], list[int]]:
    """Return P1 o P2 where (P1 o P2)(e_i) = P1(P2(e_i))."""
    pi1, s1 = p1
    pi2, s2 = p2
    pi = [pi1[pi2[i]] for i in range(8)]
    s = [s2[i] * s1[pi2[i]] for i in range(8)]
    return pi, s


def verify_s3_automorphisms(
    pi3: list[int],
    s3: list[int],
    pi2: list[int],
    s2: list[int],
    idx_tab: list[list[int]],
    sgn_tab: list[list[int]],
) -> list[tuple[list[int], list[int]]]:
    """Verify P3, P2 generate S3 < Aut(O) on our independently constructed octonions."""
    ident = (list(range(8)), [1] * 8)
    P3 = (pi3, s3)
    P2 = (pi2, s2)

    # Check group relations: P3^3 == I, P2^2 == I, P2 P3 P2 == P3^2
    P3_2 = compose_signed_perm(P3, P3)
    P3_3 = compose_signed_perm(P3, P3_2)
    P2_2 = compose_signed_perm(P2, P2)
    P2_P3_P2 = compose_signed_perm(P2, compose_signed_perm(P3, P2))
    assert P3_3 == ident, "P3^3 != I"
    assert P2_2 == ident, "P2^2 != I"
    assert P2_P3_P2 == P3_2, "P2 P3 P2 != P3^2"

    # Build all 6 elements g = P2^q o P3^p
    elems = [ident, P3, P3_2, P2, compose_signed_perm(P2, P3), compose_signed_perm(P2, P3_2)]
    assert len({(tuple(pi), tuple(sg)) for pi, sg in elems}) == 6, "Group does not have order 6"

    # Check P(e_a * e_b) == P(e_a) * P(e_b) for ALL 6 group elements and ALL 64 basis pairs
    for g_idx, (pi, sg) in enumerate(elems):
        for a in range(8):
            for b in range(8):
                c = idx_tab[a][b]
                sab = sgn_tab[a][b]
                # LHS: P(sab * e_c) = (sab * sg[c]) * e_{pi[c]}
                lhs_c = pi[c]
                lhs_s = sab * sg[c]
                # RHS: (sg[a] e_{pi[a]}) * (sg[b] e_{pi[b]})
                rhs_c = idx_tab[pi[a]][pi[b]]
                rhs_s = sg[a] * sg[b] * sgn_tab[pi[a]][pi[b]]
                assert lhs_c == rhs_c and lhs_s == rhs_s, (
                    f"Element g={g_idx} fails automorphism check at ({a},{b}): "
                    f"({lhs_s}, e_{lhs_c}) != ({rhs_s}, e_{rhs_c})"
                )

    print("[S3 ] Verified P3^3=I, P2^2=I, P2*P3*P2=P3^2, |S3|=6, and all 6 elements are exact automorphisms of O (6*64=384 checks).")
    return elems


def build_s3_ansatz_maps(
    elems: list[tuple[list[int], list[int]]],
    pi2: list[int],
    s2: list[int],
) -> list[tuple[list[list[int]], list[list[int]]]]:
    """Return 24 rank-1 terms: each term is (var[3][8], sgn[3][8]) meaning
    factor m coordinate a is sgn[m][a] * x[var[m][a]]."""
    # Fix(P3) basis: e_0, e_1, e_2+e_4+e_6, e_3+e_5-e_7
    fix_off = [0, 1, 2, 3, 2, 3, 2, 3]
    fix_sgn = [1, 1, 1, 1, 1, 1, 1, -1]

    # Precompute inverse action g^{-1}: if g(e_i) = sg * e_j then (g v)[j] = sg * v[i]
    inv_src = [[0] * 8 for _ in range(6)]
    inv_sgn = [[0] * 8 for _ in range(6)]
    for g_idx, (pi, sg) in enumerate(elems):
        for i in range(8):
            inv_src[g_idx][pi[i]] = i
            inv_sgn[g_idx][pi[i]] = sg[i]

    terms = []
    # 3 P2-pairs in Fix(P3) -> 6 terms, vars 0..35
    for j in range(3):
        base = j * 12
        v0 = [[base + m * 4 + fix_off[a] for a in range(8)] for m in range(3)]
        s0 = [[fix_sgn[a] for a in range(8)] for m in range(3)]
        v1 = [[base + m * 4 + fix_off[pi2[a]] for a in range(8)] for m in range(3)]
        s1 = [[s2[pi2[a]] * fix_sgn[pi2[a]] for a in range(8)] for m in range(3)]
        terms.append((v0, s0))
        terms.append((v1, s1))

    # 3 full S3-orbits of size 6 -> 18 terms, vars 36..107
    for k in range(3):
        base = 36 + k * 24
        for g_idx in range(6):
            v = [[base + m * 8 + inv_src[g_idx][a] for a in range(8)] for m in range(3)]
            s = [[inv_sgn[g_idx][a] for a in range(8)] for m in range(3)]
            terms.append((v, s))

    assert len(terms) == 24
    return terms


def canonical_poly_for_triple(
    terms: list[tuple[list[list[int]], list[list[int]]]],
    a: int,
    b: int,
    c: int,
    target_val: int,
) -> dict[tuple[int, ...], int]:
    """Exact multivariate polynomial P_{a,b,c}(x) - T_{a,b,c} in Z[x_0..x_107].
    Keys are sorted tuples of variable indices (empty tuple () for constant term)."""
    poly: dict[tuple[int, ...], int] = defaultdict(int)
    if target_val != 0:
        poly[()] -= target_val
    for var, sgn in terms:
        coeff = sgn[0][a] * sgn[1][b] * sgn[2][c]
        mon = tuple(sorted((var[0][a], var[1][b], var[2][c])))
        poly[mon] += coeff
    return {k: v for k, v in poly.items() if v != 0}


def verify_512_to_88_symbolic_reduction(
    terms: list[tuple[list[list[int]], list[list[int]]]],
    elems: list[tuple[list[int], list[int]]],
    T: list[list[list[int]]],
) -> list[tuple[int, int, int, int]]:
    """Symbolically expand ALL 512 cubic Brent polynomials in Z[x_0..x_107] and prove
    WITHOUT group-theory black boxes that:
      - 32 polynomials are identically 0 in Z[x_0..x_107],
      - the remaining 480 polynomials are each identically equal to +/- one of
        the 88 canonical representative polynomials in Z[x_0..x_107].
    Therefore F_88(x) = 0  <==>  all 512 Brent equations hold identically!"""
    # Build the 88 canonical orbit representatives in lexicographic order
    seen = [[[False] * 8 for _ in range(8)] for _ in range(8)]
    reps: list[tuple[int, int, int, int]] = []
    anti_fixed_count = 0

    for a in range(8):
        for b in range(8):
            for c in range(8):
                if seen[a][b][c]:
                    continue
                anti_fixed = False
                for pi, sg in elems:
                    aa, bb, cc = pi[a], pi[b], pi[c]
                    ss = sg[a] * sg[b] * sg[c]
                    if aa == a and bb == b and cc == c and ss == -1:
                        anti_fixed = True
                    seen[aa][bb][cc] = True
                if anti_fixed:
                    anti_fixed_count += 1
                else:
                    reps.append((a, b, c, T[a][b][c]))

    assert len(reps) == 88, f"Expected 88 active reps, got {len(reps)}"
    assert anti_fixed_count == 32, f"Expected 32 sign-canceling orbits, got {anti_fixed_count}"

    # Precompute exact symbolic polynomial for each of the 88 representatives
    rep_polys: dict[tuple[tuple[tuple[int, ...], int], ...], int] = {}
    for idx, (a, b, c, tv) in enumerate(reps):
        p = canonical_poly_for_triple(terms, a, b, c, tv)
        key_pos = tuple(sorted(p.items()))
        key_neg = tuple(sorted((k, -v) for k, v in p.items()))
        assert key_pos, f"Representative {idx} ({a},{b},{c}) is identically zero!"
        rep_polys[key_pos] = idx
        rep_polys[key_neg] = idx

    # Now check ALL 512 Brent polynomials directly as exact polynomials in Z[x_0..x_107]!
    identically_zero = 0
    matched_rep = 0
    for a in range(8):
        for b in range(8):
            for c in range(8):
                p = canonical_poly_for_triple(terms, a, b, c, T[a][b][c])
                if not p:
                    identically_zero += 1
                else:
                    key = tuple(sorted(p.items()))
                    assert key in rep_polys, (
                        f"Brent polynomial ({a},{b},{c}) is NOT equal to +/- any of the 88 reps!"
                    )
                    matched_rep += 1

    assert identically_zero + matched_rep == 512
    print(
        f"[SYM] Symbolic polynomial check over Z[x_0..x_107] PASSED for ALL 512 Brent equations: "
        f"{identically_zero} identically 0, {matched_rep} identically +/- one of the 88 reps."
    )
    return reps


def verify_krawczyk_exact_rational(
    cert: dict,
    terms: list[tuple[list[list[int]], list[list[int]]]],
    reps: list[tuple[int, int, int, int]],
    T: list[list[list[int]]],
) -> None:
    """100% exact rational (Fraction / unbounded int) Krawczyk / Banach proof on B_inf(z0, r)."""
    t0 = time.perf_counter()
    sx = cert["shift_x"]
    sy = cert["shift_y"]
    sr = cert["shift_r"]
    free_mask: list[bool] = cert["free_mask"]
    free_vars: list[int] = cert["free_vars"]
    x0_num: list[int] = cert["x0_num"]
    Y_num: list[list[int]] = cert["Y_num"]

    # Map global var 0..107 -> free index 0..87 or -1 if pinned
    var_to_free = [-1] * 108
    for fi, gv in enumerate(free_vars):
        var_to_free[gv] = fi

    # Verify pinned variables are exact integers (12 ones, 8 zeros)
    den_x = 1 << sx
    den_y = 1 << sy
    r = Fraction(1, 1 << sr)
    x0 = [Fraction(v, den_x) for v in x0_num]
    pinned_ones = sum(1 for i in range(108) if not free_mask[i] and x0[i] == 1)
    pinned_zeros = sum(1 for i in range(108) if not free_mask[i] and x0[i] == 0)
    assert pinned_ones + pinned_zeros == 20, (
        f"Expected 20 pinned {{0,1}} vars, got {pinned_ones} ones and {pinned_zeros} zeros"
    )
    print(f"[CFG] 108 vars -> {len(free_vars)} free, {pinned_ones} pinned to 1, {pinned_zeros} pinned to 0; r = 2^(-{sr}).")

    # 1. Direct full 512-equation residual at x0 (exact Fraction)
    max_res512 = Fraction(0)
    for a in range(8):
        for b in range(8):
            for c in range(8):
                val = Fraction(-T[a][b][c])
                for var, sgn in terms:
                    val += (
                        (sgn[0][a] * sgn[1][b] * sgn[2][c])
                        * x0[var[0][a]]
                        * x0[var[1][b]]
                        * x0[var[2][c]]
                    )
                aval = abs(val)
                if aval > max_res512:
                    max_res512 = aval
    print(f"[512] Direct exact residual at x0 over all 512 Brent eqs: ||F_512(x0)||_inf = {float(max_res512):.6e}")

    # 2. Exact F(z0) in integer scaled units: F_num[e] = F_e(z0) * 2^(3*sx)
    #    Exact J(z0) in integer scaled units: J_num[e][j] = dF_e/dz_j(z0) * 2^(2*sx)
    #    Exact Taylor expansion of J_e,j(z0 + delta) - J_e,j(z0) for |delta_k| <= r:
    #      Each monomial s * x_i * x_j * x_k contributes to dF_e/dx_p:
    #        for each slot m in {0,1,2} where var_m == p:
    #          s * x_{other1} * x_{other2}
    #      Substituting x_a = x0_a + delta_a, x_b = x0_b + delta_b:
    #        x_a x_b - x0_a x0_b = x0_a * delta_b + x0_b * delta_a + delta_a * delta_b
    #      Notice that we collect exact integer coefficients of:
    #        - linear terms H_num[e][j][k] (coeff of delta_k in J_{e,j}(z0+delta), scaled by 2^sx)
    #        - quadratic terms Q_num[e][j][(k,l)] (coeff of delta_k*delta_l, exact int!)
    #      AND we do exact cancellation inside each (e, j) BEFORE taking absolute values!
    F_num = [0] * 88
    J_num = [[0] * 88 for _ in range(88)]

    # To compute exact tight Lipschitz bound on Y * (J(z0+delta) - J(z0)),
    # we can store sparse H[e][j]: dict[k -> int (scaled by 2^sx)]
    # and sparse Q[e][j]: dict[(k,l) -> int (exact int, k <= l)].
    H_sparse: list[list[dict[int, int]]] = [[defaultdict(int) for _ in range(88)] for _ in range(88)]
    Q_sparse: list[list[dict[tuple[int, int], int]]] = [[defaultdict(int) for _ in range(88)] for _ in range(88)]

    # Also compute simpler conservative elementwise bound B_num[e][j] (scaled by 2^(sx + 2*sr))
    # directly from each monomial without even cancelling across terms (as a sanity cross-check!).
    for e, (a, b, c, tv) in enumerate(reps):
        f_acc = -tv * (1 << (3 * sx))
        for var, sgn in terms:
            co = sgn[0][a] * sgn[1][b] * sgn[2][c]
            i0, i1, i2 = var[0][a], var[1][b], var[2][c]
            v0, v1, v2 = x0_num[i0], x0_num[i1], x0_num[i2]
            f_acc += co * v0 * v1 * v2

            # Differentiate co * x_{i0} * x_{i1} * x_{i2} with respect to each free slot
            for p_var, o1, o2 in ((i0, i1, i2), (i1, i0, i2), (i2, i0, i1)):
                j = var_to_free[p_var]
                if j < 0:
                    continue
                J_num[e][j] += co * x0_num[o1] * x0_num[o2]
                k1 = var_to_free[o1]
                k2 = var_to_free[o2]
                if k1 >= 0:
                    H_sparse[e][j][k1] += co * x0_num[o2]
                if k2 >= 0:
                    H_sparse[e][j][k2] += co * x0_num[o1]
                if k1 >= 0 and k2 >= 0:
                    pair = (k1, k2) if k1 <= k2 else (k2, k1)
                    Q_sparse[e][j][pair] += co
        F_num[e] = f_acc

    # 3. Exact eta = ||Y F(z0)||_inf (denominator = 2^(sy + 3*sx))
    eta_den = 1 << (sy + 3 * sx)
    eta_max_num = 0
    for i in range(88):
        yrow = Y_num[i]
        acc = sum(yrow[e] * F_num[e] for e in range(88))
        if abs(acc) > eta_max_num:
            eta_max_num = abs(acc)
    eta = Fraction(eta_max_num, eta_den)

    # 4. Exact kappa = ||I - Y J(z0)||_inf (denominator = 2^(sy + 2*sx))
    kap_den = 1 << (sy + 2 * sx)
    kap_max_num = 0
    for i in range(88):
        yrow = Y_num[i]
        row_sum = 0
        for j in range(88):
            acc = sum(yrow[e] * J_num[e][j] for e in range(88))
            if i == j:
                acc = kap_den - acc
            else:
                acc = -acc
            row_sum += abs(acc)
        if row_sum > kap_max_num:
            kap_max_num = row_sum
    kappa = Fraction(kap_max_num, kap_den)

    # 5. Exact conservative upper bound omega(r) >= sup_{z in B_inf(z0, r)} ||Y (J(z) - J(z0))||_inf
    #    Method A (conservative, zero cancellation across equations e):
    #      For every (e, j), |J_{e,j}(z0+delta) - J_{e,j}(z0)|
    #        <= sum_k |H_{e,j,k}| * 2^{-sx} * r  +  sum_{k<=l} |Q_{e,j,(k,l)}| * r^2.
    #      Then ||Y (J(z)-J(z0))||_inf <= max_i sum_e |Y_{i,e}| * (sum_j B_{e,j}).
    #    Let's compute this in exact integers with common denominator 2^(sx + 2*sr)!
    #      H term scaled by 2^(sx + 2*sr): |H_num| * 2^sr
    #      Q term scaled by 2^(sx + 2*sr): |Q_num| * 2^sx
    B_row_sum_num = [0] * 88  # B_row_sum_num[e] = sum_j B_{e,j} * 2^(sx + 2*sr)
    for e in range(88):
        s_e = 0
        for j in range(88):
            h_part = sum(abs(v) for v in H_sparse[e][j].values()) << sr
            q_part = sum(abs(v) for v in Q_sparse[e][j].values()) << sx
            s_e += h_part + q_part
        B_row_sum_num[e] = s_e

    om_den = 1 << (sy + sx + 2 * sr)
    om_cons_max = 0
    for i in range(88):
        yrow = Y_num[i]
        acc = sum(abs(yrow[e]) * B_row_sum_num[e] for e in range(88))
        if acc > om_cons_max:
            om_cons_max = acc
    omega_conservative = Fraction(om_cons_max, om_den)

    #    Method B (still 100% exact by triangle inequality, cancelling across e inside Y*H and Y*Q):
    #      (Y (J(z0+delta) - J(z0)))_{i,j} = sum_k (sum_e Y_{i,e} H_{e,j,k}) delta_k
    #                                      + sum_{k<=l} (sum_e Y_{i,e} Q_{e,j,(k,l)}) delta_k delta_l
    #      This gives an even tighter valid upper bound! Let's compute Method B ONLY if needed,
    #      or always as a cross-check. Wait: let's check if Method A already gives K < 1!
    K_cons = kappa + omega_conservative
    assert kappa < 1, f"kappa >= 1 ({float(kappa)}); invertibility of Y not proved!"

    if K_cons < 1 and eta <= (1 - K_cons) * r:
        omega = omega_conservative
        K = K_cons
        method = "conservative |Y|*|J(z)-J(z0)|"
    else:
        # Compute tighter Method B (exact triangle inequality after multiplying by Y)
        # Pre-index nonzero (e, val) per (j, k) and (j, (k, l))
        om_tight_max = 0
        # For each j, collect which e have nonzero H[e][j] / Q[e][j]
        for i in range(88):
            yrow = Y_num[i]
            row_bound = 0
            for j in range(88):
                yh: dict[int, int] = defaultdict(int)
                yq: dict[tuple[int, int], int] = defaultdict(int)
                for e in range(88):
                    ye = yrow[e]
                    if ye == 0:
                        continue
                    for k, hv in H_sparse[e][j].items():
                        if hv:
                            yh[k] += ye * hv
                    for kl, qv in Q_sparse[e][j].items():
                        if qv:
                            yq[kl] += ye * qv
                row_bound += (sum(abs(v) for v in yh.values()) << sr) + (
                    sum(abs(v) for v in yq.values()) << sx
                )
            if row_bound > om_tight_max:
                om_tight_max = row_bound
        omega = Fraction(om_tight_max, om_den)
        K = kappa + omega
        method = "exact contracted Y*(J(z)-J(z0))"

    assert K < 1, f"Krawczyk contraction FAILED: K = {float(K)} >= 1!"
    rhs_self_map = (1 - K) * r
    assert eta <= rhs_self_map, f"Self-map FAILED: eta={float(eta)} > (1-K)r={float(rhs_self_map)}!"
    margin = rhs_self_map / eta if eta > 0 else Fraction(0)

    dt = time.perf_counter() - t0
    print(f"[THM B PASS] Independent exact-rational Krawczyk / Banach proof SUCCEEDED ({method}, {dt:.2f}s)!")
    print(f"             r       = 2^(-{sr}) = {float(r):.6e}")
    print(f"             eta     = {float(eta):.6e}  (exact Fraction bits: {eta.numerator.bit_length()}/{eta.denominator.bit_length()})")
    print(f"             kappa   = {float(kappa):.6e}  (< 1  ==>  Y is invertible)")
    print(f"             omega   = {float(omega):.6e}  (exact upper bound over entire box B_inf(z0, r))")
    print(f"             K       = {float(K):.6e}  (< 1  ==>  strict contraction)")
    print(f"             (1-K)r  = {float(rhs_self_map):.6e} >= eta  (safety margin = {float(margin):.2f}x)")
    print("             Q.E.D.: There exists a unique exact z* in B_inf(z0, r) with F_88(z*) = 0,")
    print("                     and by symbolic equivariance all 512 Brent equations vanish at x(z*).")
    print("                     Therefore R_R(O) <= 24.")


def main() -> int:
    root = Path(__file__).resolve().parent.parent
    ap = argparse.ArgumentParser(description="Independent exact-rational verifier for R(O) <= 25 (Z[1/2]) and <= 24 (R).")
    ap.add_argument(
        "--r25",
        type=Path,
        default=root / "runs/20261129T0855Z-octonion-r25-z12/results/octonion_r25_z12.txt",
        help="Path to rank-25 Z[1/2] octonion scheme",
    )
    ap.add_argument(
        "--cert24",
        type=Path,
        default=root / "runs/20261202T0830Z-octonion-r24-real-cert/results/oct_r24_s3_krawczyk.cert.txt",
        help="Path to rank-24 S3 Krawczyk certificate",
    )
    args = ap.parse_args()

    T, idx_tab, sgn_tab = build_and_verify_octonions()
    verify_rank25_z12(args.r25, T)

    cert = parse_cert(args.cert24)
    elems = verify_s3_automorphisms(cert["pi3"], cert["s3"], cert["pi2"], cert["s2"], idx_tab, sgn_tab)
    terms = build_s3_ansatz_maps(elems, cert["pi2"], cert["s2"])
    reps = verify_512_to_88_symbolic_reduction(terms, elems, T)
    verify_krawczyk_exact_rational(cert, terms, reps, T)
    return 0


if __name__ == "__main__":
    sys.exit(main())
