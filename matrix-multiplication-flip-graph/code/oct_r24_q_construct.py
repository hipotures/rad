#!/usr/bin/env python3
r"""Exact algebraic construction of a rank-24 bilinear octonion multiplication
scheme over Z[1/30] subset Q (5-smooth denominators: primes 2, 3, 5 only).

Mathematical construction (on the 89-dimensional component M_89 discovered via
the Moufang involution M_{e1} = (L_{e1}, R_{e1}, B_{e1}) in Spin(8) \ G2):
  1. D16(p, q): 8 <M_{e1}>-orbits (16 rank-1 terms) satisfying v_k = +-J4 u_k,
     where J4(a, b) = (-b, conj(a)) obeys J4 L_{e1} = R_{e1} J4 and guarantees
     <u_k * (J4 u_k), e_c> = 0 for c in {5, 6, 7}. For every rational (p, q)
     with r = (p+1)/(p-1), s = p*q, D16(p, q) exactly decomposes the first five
     8x8 slices T[:, :, 0..5] of the Cayley-Dickson octonion tensor T_O.
  2. Slice splitting for T[:, :, 5..8]:
     - Subtracting a rational linear combination w7 of D16's M_plus matrices from
       T[:, :, 7] yields an exact rational rank-4 matrix A7 (two <M_{e1}>-orbits).
     - Subtracting a rational linear combination w6(x, y) from T[:, :, 6] yields
       an exact rational rank-4 matrix A6 iff (x, y) lies on the unit hyperbola
       x^2 - y^2 = 1, parameterized rationally by x = (t^2+1)/(2t), y = (t^2-1)/(2t).
     - Solving T[:, :, 5] = M_plus w5 + X7 + X6 uniquely determines two <M_{e1}>-
       equivariant operators Op7 = X7 A7^+ and Op6 = X6 A6^+ on the 4D column spaces
       of A7 and A6. At (p, t) = (3, 1/2) (equivalently (2, 1/3)), BOTH Op7 and Op6
       have exact rational eigenvalues:
         Op7: +-25/18 (at p=3, t=1/2),  Op6: rational for every rational t.
     - Primitive 2D Gauss lattice reduction on each rational 2D eigenspace extracts
       the remaining 4 <M_{e1}>-orbits (8 rank-1 terms) over Z[1/30].
  3. All 512 Cayley-Dickson tensor entries are verified in exact Fraction arithmetic.
"""

from fractions import Fraction
import argparse
import math
import os


def cd_conj(x):
    if len(x) == 1:
        return x[:]
    h = len(x) // 2
    return cd_conj(x[:h]) + [-v for v in x[h:]]


def cd_mul(x, y):
    if len(x) == 1:
        return [x[0] * y[0]]
    h = len(x) // 2
    a, b, c, d = x[:h], x[h:], y[:h], y[h:]
    ac = cd_mul(a, c)
    dsb = cd_mul(cd_conj(d), b)
    da = cd_mul(d, a)
    bcs = cd_mul(b, cd_conj(c))
    return [ac[i] - dsb[i] for i in range(h)] + [da[i] + bcs[i] for i in range(h)]


def mv(M, v):
    return [sum(M[i][j] * v[j] for j in range(len(v))) for i in range(len(M))]


def mm(A, B):
    m, k, n = len(A), len(B), len(B[0])
    return [[sum(A[i][p] * B[p][j] for p in range(k)) for j in range(n)] for i in range(m)]


def mt(A):
    return [[A[i][j] for i in range(len(A))] for j in range(len(A[0]))]


def lcm(a, b):
    return a * b // math.gcd(a, b)


def rref(mat):
    m, n = len(mat), len(mat[0])
    A = [[Fraction(x) for x in row] for row in mat]
    pivots = []
    r = 0
    for c in range(n):
        p = None
        for i in range(r, m):
            if A[i][c] != 0:
                p = i
                break
        if p is None:
            continue
        A[r], A[p] = A[p], A[r]
        inv = Fraction(1) / A[r][c]
        A[r] = [x * inv for x in A[r]]
        for i in range(m):
            if i != r and A[i][c] != 0:
                fac = A[i][c]
                A[i] = [A[i][j] - fac * A[r][j] for j in range(n)]
        pivots.append(c)
        r += 1
    return A, pivots


def nullspace(mat):
    m, n = len(mat), len(mat[0])
    R, pivs = rref(mat)
    piv_set = set(pivs)
    free = [c for c in range(n) if c not in piv_set]
    basis = []
    for f in free:
        v = [Fraction(0)] * n
        v[f] = Fraction(1)
        for row_idx, pcol in enumerate(pivs):
            v[pcol] = -R[row_idx][f]
        basis.append(v)
    return basis


def solve_exact(A, y):
    m, n = len(A), len(A[0])
    aug = [A[i][:] + [y[i]] for i in range(m)]
    R, pivs = rref(aug)
    if n in pivs:
        raise ValueError("Inconsistent linear system")
    sol = [Fraction(0)] * n
    for row_idx, pcol in enumerate(pivs):
        sol[pcol] = R[row_idx][n]
    return sol


def inv_mat(A):
    n = len(A)
    aug = [A[i][:] + [Fraction(1 if i == j else 0) for j in range(n)] for i in range(n)]
    R, pivs = rref(aug)
    assert len(pivs) == n
    return [row[n:] for row in R]


def clear_vec(v):
    d = 1
    for x in v:
        d = lcm(d, x.denominator)
    ints = [int(x * d) for x in v]
    g = 0
    for x in ints:
        g = math.gcd(g, abs(x))
    if g == 0:
        return ints, Fraction(0)
    return [x // g for x in ints], Fraction(g, d)


def primitive_2d_lattice_basis(v1, v2):
    R, pivs = rref([v1, v2])
    assert len(pivs) == 2

    def egcd(x, y):
        if y == 0:
            return (x, 1, 0)
        g, s, t = egcd(y, x % y)
        return (g, t, s - (x // y) * t)

    def intersect_congruence(B, a, b, m):
        c1 = (a * B[0][0] + b * B[1][0]) % m
        c2 = (a * B[0][1] + b * B[1][1]) % m
        g, u, v = egcd(c1, c2)
        if g == 0:
            return B
        gm = math.gcd(g, m)
        step = m // gm
        k1a, k2a = -c2 // g, c1 // g
        k1b, k2b = step * u, step * v
        return [
            [B[0][0] * k1a + B[0][1] * k2a, B[0][0] * k1b + B[0][1] * k2b],
            [B[1][0] * k1a + B[1][1] * k2a, B[1][0] * k1b + B[1][1] * k2b],
        ]

    B = [[1, 0], [0, 1]]
    for j in range(8):
        d = lcm(R[0][j].denominator, R[1][j].denominator)
        if d == 1:
            continue
        B = intersect_congruence(B, int(R[0][j] * d), int(R[1][j] * d), d)
    w1 = [int(B[0][0] * R[0][j] + B[1][0] * R[1][j]) for j in range(8)]
    w2 = [int(B[0][1] * R[0][j] + B[1][1] * R[1][j]) for j in range(8)]

    def dot(x, y):
        return sum(a * b for a, b in zip(x, y))

    while True:
        if dot(w2, w2) < dot(w1, w1):
            w1, w2 = w2, w1
        mu = round(dot(w1, w2) / dot(w1, w1))
        if mu == 0:
            break
        w2 = [w2[i] - mu * w1[i] for i in range(8)]
    return w1, w2


def factor_primes(n):
    fac = []
    for p in range(2, 100000):
        if n % p == 0:
            e = 0
            while n % p == 0:
                n //= p
                e += 1
            fac.append((p, e))
    if n > 1:
        fac.append((n, 1))
    return fac


def construct_scheme(pf=Fraction(3), qf=Fraction(2, 3), tf=Fraction(1, 2), sgn_x=1, search_rot=12):
    I8 = [[Fraction(1 if i == j else 0) for j in range(8)] for i in range(8)]
    Tf = [[[Fraction(0) for _ in range(8)] for _ in range(8)] for _ in range(8)]
    for a in range(8):
        for b in range(8):
            prod = cd_mul(I8[a], I8[b])
            for c in range(8):
                Tf[a][b][c] = prod[c]

    e1 = I8[1]
    L1 = [[cd_mul(e1, I8[j])[i] for j in range(8)] for i in range(8)]
    R1 = [[cd_mul(I8[j], e1)[i] for j in range(8)] for i in range(8)]
    B1 = [[cd_mul(e1, cd_mul(I8[j], e1))[i] for j in range(8)] for i in range(8)]
    J4 = [[Fraction(0)] * 8 for _ in range(8)]
    for j in range(8):
        ej = I8[j]
        col = [-v for v in ej[4:]] + cd_conj(ej[:4])
        for i in range(8):
            J4[i][j] = col[i]

    rf = (pf + 1) / (pf - 1)
    sf = pf * qf
    a, b, c, d = Fraction(1), pf, pf * qf, pf * pf * qf
    e, f, g, h = Fraction(1), sf, rf, rf * sf
    U16 = [
        [-c, +d, -b, +a, -b, -a, +c, -d],
        [+e, -g, -f, -h, +h, +f, -g, -e],
        [-g, +e, +h, +f, +f, +h, -e, -g],
        [+c, +d, -b, -a, +b, -a, +c, +d],
        [-a, +a, -c, -c, -d, +d, -b, +b],
        [-d, 0, 0, -b, -a, 0, 0, +c],
        [-b, +b, +d, +d, +c, -c, -a, +a],
        [0, -c, -a, 0, 0, +b, +d, 0],
    ]
    U16 = [[Fraction(x) for x in clear_vec([Fraction(y) for y in row])[0]] for row in U16]
    signs16 = [-1, +1, -1, +1, +1, +1, +1, +1]
    V16 = [[Fraction(signs16[k]) * x for x in mv(J4, U16[k])] for k in range(8)]

    M_minus = [[Fraction(0)] * 8 for _ in range(64)]
    M_plus = [[Fraction(0)] * 8 for _ in range(64)]
    for k in range(8):
        lu = mv(L1, U16[k])
        rv = mv(R1, V16[k])
        for i in range(8):
            for j in range(8):
                M_minus[8 * i + j][k] = U16[k][i] * V16[k][j] - lu[i] * rv[j]
                M_plus[8 * i + j][k] = U16[k][i] * V16[k][j] + lu[i] * rv[j]

    W16_cols = [
        solve_exact(
            M_minus if sl < 2 else M_plus,
            [Tf[i][j][sl] for i in range(8) for j in range(8)],
        )
        for sl in range(5)
    ]
    w2, w4 = W16_cols[2], W16_cols[4]
    w7 = [-w2[0], w2[1], w2[2], -w2[3], Fraction(0), Fraction(0), Fraction(0), Fraction(0)]
    va = [w2[0], -w2[1], w2[2], -w2[3], Fraction(0), Fraction(0), Fraction(0), Fraction(0)]
    vb = [Fraction(0), Fraction(0), Fraction(0), Fraction(0), -w4[4], w4[5], w4[6], -w4[7]]

    def lin_comb(M, w):
        return [sum(M[r][k] * w[k] for k in range(len(w))) for r in range(len(M))]

    def mat_from_vec(v):
        return [[v[8 * i + j] for j in range(8)] for i in range(8)]

    Pa_v, Pb_v = lin_comb(M_plus, va), lin_comb(M_plus, vb)
    Sp_v = [Pa_v[r] + Pb_v[r] for r in range(64)]
    Sm_v = [Pa_v[r] - Pb_v[r] for r in range(64)]
    c1 = next(abs(x) for x in Sp_v if x != 0)
    c2 = next(abs(x) for x in Sm_v if x != 0)
    T6_v = [Tf[i][j][6] for i in range(8) for j in range(8)]
    chosen = None
    for (vA, cA, vB, cB, wA, wB) in [
        (Sp_v, c1, Sm_v, c2, [va[k] + vb[k] for k in range(8)], [va[k] - vb[k] for k in range(8)]),
        (Sm_v, c2, Sp_v, c1, [va[k] - vb[k] for k in range(8)], [va[k] + vb[k] for k in range(8)]),
    ]:
        for sgn in [1, -1]:
            A6_t = mat_from_vec([T6_v[r] - Fraction(sgn, 1) / cA * vA[r] for r in range(64)])
            _, pivs = rref(A6_t)
            if len(pivs) == 4:
                chosen = ([Fraction(sgn) * x / cA for x in wA], [x / cB for x in wB])
                break
        if chosen:
            break
    assert chosen is not None
    wA_unit, wB_unit = chosen
    xf = sgn_x * (tf * tf + 1) / (2 * tf)
    yf = (tf * tf - 1) / (2 * tf)
    w6 = [xf * wA_unit[k] + yf * wB_unit[k] for k in range(8)]

    A7 = mat_from_vec([Tf[i][j][7] - lin_comb(M_plus, w7)[8 * i + j] for i in range(8) for j in range(8)])
    A6 = mat_from_vec([Tf[i][j][6] - lin_comb(M_plus, w6)[8 * i + j] for i in range(8) for j in range(8)])

    def col_row_bases(A):
        _, pivs = rref(A)
        assert len(pivs) == 4
        C = [[A[i][p] for p in pivs] for i in range(8)]
        R_rref, _ = rref(A)
        R = mt(R_rref[:4])
        Y_cols = [solve_exact(C, [A[i][j] for i in range(8)]) for j in range(8)]
        Y = [[Y_cols[j][i] for j in range(8)] for i in range(4)]
        Ac = [solve_exact(R, Y[i]) for i in range(4)]
        return C, R, Ac

    C7, R7, A7c = col_row_bases(A7)
    C6, R6, A6c = col_row_bases(A6)

    def inv_basis_exact(C, R):
        Lc_cols = [solve_exact(C, mv(L1, [C[i][k] for i in range(8)])) for k in range(4)]
        Lc = [[Lc_cols[k][i] for k in range(4)] for i in range(4)]
        Rc_cols = [solve_exact(R, mv(R1, [R[i][k] for i in range(8)])) for k in range(4)]
        Rc = [[Rc_cols[k][i] for k in range(4)] for i in range(4)]
        K = [[Fraction(0)] * 16 for _ in range(16)]
        for i in range(4):
            for j in range(4):
                r = 4 * i + j
                for a_i in range(4):
                    for b_i in range(4):
                        K[r][4 * a_i + b_i] = Lc[i][a_i] * Rc[j][b_i]
                K[r][r] -= 1
        ns = nullspace(K)
        B_cols, mats_c = [], []
        for v in ns:
            Mc = [[v[4 * i + j] for j in range(4)] for i in range(4)]
            mats_c.append(Mc)
            X = mm(mm(C, Mc), mt(R))
            B_cols.append([X[i][j] for i in range(8) for j in range(8)])
        return [[B_cols[k][r] for k in range(8)] for r in range(64)], mats_c

    B7, M7c_list = inv_basis_exact(C7, R7)
    B6, M6c_list = inv_basis_exact(C6, R6)
    B_all = [M_plus[r] + B7[r] + B6[r] for r in range(64)]
    sol5 = solve_exact(B_all, [Tf[i][j][5] for i in range(8) for j in range(8)])
    w5, c7, c6 = sol5[:8], sol5[8:16], sol5[16:24]

    X7c = [[sum(c7[k] * M7c_list[k][i][j] for k in range(8)) for j in range(4)] for i in range(4)]
    X6c = [[sum(c6[k] * M6c_list[k][i][j] for k in range(8)) for j in range(4)] for i in range(4)]
    Op7_L = mm(X7c, inv_mat(A7c))
    Op6_L = mm(X6c, inv_mat(A6c))

    def quad_eigs(Op):
        tr = sum(Op[i][i] for i in range(4)) / 2
        Op2 = mm(Op, Op)
        prod = -(Op2[0][0] - tr * Op[0][0])
        disc = tr * tr - 4 * prod
        rn = math.isqrt(disc.numerator)
        rd = math.isqrt(disc.denominator)
        assert rn * rn == disc.numerator and rd * rd == disc.denominator
        sd = Fraction(rn, rd)
        return (tr + sd) / 2, (tr - sd) / 2

    l7a, l7b = quad_eigs(Op7_L)
    m6a, m6b = quad_eigs(Op6_L)

    def get_es(Op, lam):
        return nullspace([[Op[i][j] - (lam if i == j else 0) for j in range(4)] for i in range(4)])

    E7a, E7b = get_es(Op7_L, l7a), get_es(Op7_L, l7b)
    E6a, E6b = get_es(Op6_L, m6a), get_es(Op6_L, m6b)

    def extract(C, R, Ac, Ea, Eb):
        w1a, _ = primitive_2d_lattice_basis(mv(C, Ea[0]), mv(C, Ea[1]))
        w1b, _ = primitive_2d_lattice_basis(mv(C, Eb[0]), mv(C, Eb[1]))
        ua, ub = [Fraction(x) for x in w1a], [Fraction(x) for x in w1b]
        lua, lub = mv(L1, ua), mv(L1, ub)
        S = [
            [solve_exact(C, ua)[i], solve_exact(C, lua)[i], solve_exact(C, ub)[i], solve_exact(C, lub)[i]]
            for i in range(4)
        ]
        Sinv = inv_mat(S)
        D1 = [[Fraction(1 if i == j and i < 2 else 0) for j in range(4)] for i in range(4)]
        D2 = [[Fraction(1 if i == j and i >= 2 else 0) for j in range(4)] for i in range(4)]
        Ma = mm(mm(C, mm(mm(mm(S, D1), Sinv), Ac)), mt(R))
        Mb = mm(mm(C, mm(mm(mm(S, D2), Sinv), Ac)), mt(R))
        va = [solve_exact([[ua[i], lua[i]] for i in range(8)], [Ma[i][j] for i in range(8)])[0] for j in range(8)]
        vb = [solve_exact([[ub[i], lub[i]] for i in range(8)], [Mb[i][j] for i in range(8)])[0] for j in range(8)]
        return (ua, va), (ub, vb)

    def optimize_orbit(ua, va, wb):
        lua, rva = mv(L1, ua), mv(R1, va)
        best = None
        for a_i in range(-search_rot, search_rot + 1):
            for b_i in range(-search_rot, search_rot + 1):
                if (a_i == 0 and b_i == 0) or math.gcd(abs(a_i), abs(b_i)) != 1:
                    continue
                un = [a_i * ua[i] + b_i * lua[i] for i in range(8)]
                vn = [(a_i * va[i] - b_i * rva[i]) / (a_i * a_i + b_i * b_i) for i in range(8)]
                ui, su = clear_vec(un)
                vi, sv = clear_vec(vn)
                wn = [w * su * sv for w in wb]
                dl = 1
                for w in wn:
                    dl = lcm(dl, w.denominator)
                # Prefer 5-smooth denominators first, then smallest LCM, then smallest max|u,v|!
                pmax = max((p for p, _ in factor_primes(dl)), default=1)
                mx = max(max(abs(x) for x in ui), max(abs(x) for x in vi))
                nnz_uv = sum(1 for x in ui if x != 0) + sum(1 for x in vi if x != 0)
                score = (pmax, mx, dl, nnz_uv)
                if best is None or score < best[0]:
                    best = (score, ui, vi, wn)
        return best[1], best[2], best[3]

    (u7a, v7a), (u7b, v7b) = extract(C7, R7, A7c, E7a, E7b)
    (u6a, v6a), (u6b, v6b) = extract(C6, R6, A6c, E6a, E6b)

    W16_all = [[W16_cols[sl][k] for sl in range(5)] + [w5[k], w6[k], w7[k]] for k in range(8)]
    U12 = [[int(x) for x in row] for row in U16]
    V12 = [[int(x) for x in row] for row in V16]
    W12 = W16_all[:]

    for (u, v, wb) in [
        (u7a, v7a, [Fraction(0)] * 5 + [l7a, Fraction(0), Fraction(1)]),
        (u7b, v7b, [Fraction(0)] * 5 + [l7b, Fraction(0), Fraction(1)]),
        (u6a, v6a, [Fraction(0)] * 5 + [m6a, Fraction(1), Fraction(0)]),
        (u6b, v6b, [Fraction(0)] * 5 + [m6b, Fraction(1), Fraction(0)]),
    ]:
        ui, vi, wn = optimize_orbit(u, v, wb)
        U12.append(ui)
        V12.append(vi)
        W12.append(wn)

    U24 = [[Fraction(x) for x in row] for row in U12] + [mv(L1, [Fraction(x) for x in row]) for row in U12]
    V24 = [[Fraction(x) for x in row] for row in V12] + [mv(R1, [Fraction(x) for x in row]) for row in V12]
    W24 = W12 + [mv(B1, w) for w in W12]

    # Exact 512/512 verification
    for a_i in range(8):
        for b_i in range(8):
            for c_i in range(8):
                val = sum(U24[r][a_i] * V24[r][b_i] * W24[r][c_i] for r in range(24))
                assert val == Tf[a_i][b_i][c_i], f"Mismatch at ({a_i},{b_i},{c_i})"

    return U24, V24, W24


def format_vec(v):
    return ", ".join(str(x) for x in v)


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--p", default="3")
    ap.add_argument("--q", default="2/3")
    ap.add_argument("--t", default="1/2")
    ap.add_argument("--out", default="")
    args = ap.parse_args()
    pf, qf, tf = Fraction(args.p), Fraction(args.q), Fraction(args.t)
    U24, V24, W24 = construct_scheme(pf, qf, tf)

    max_u = max(abs(int(x)) for row in U24 for x in row)
    max_v = max(abs(int(x)) for row in V24 for x in row)
    lcm_w = 1
    for row in W24:
        for x in row:
            lcm_w = lcm(lcm_w, x.denominator)
    max_num_w = max(abs(x.numerator) for row in W24 for x in row)
    nnz = sum(1 for mat in (U24, V24, W24) for row in mat for x in row if x != 0)
    primes = [p for p, _ in factor_primes(lcm_w)]
    print(f"Constructed EXACT rank-24 octonion scheme at (p={pf}, q={qf}, t={tf}):")
    print(f"  512/512 exact Cayley-Dickson check: PASS (0 mismatches)")
    print(f"  max|U|={max_u}, max|V|={max_v}, max|num(W)|={max_num_w}, nnz={nnz}")
    print(f"  LCM(denoms(W)) = {lcm_w} = {factor_primes(lcm_w)} (primes: {primes})")

    if args.out:
        os.makedirs(os.path.dirname(args.out), exist_ok=True)
        with open(args.out, "w") as f:
            f.write(f"# name=octonion_r24_z30\n")
            f.write(f"# rank=24\n")
            f.write(f"# field=Z[1/30]\n")
            f.write(f"# source=exact Moufang-involution M1_12o2 (M_89) algebraic construction (p={pf}, q={qf}, t={tf})\n")
            f.write(f"# symmetry=<M_e1> (order 2, 12 orbits: 8 D16 orbits with v=+-J4*u + 4 D8 orbits)\n")
            f.write(f"# nnz={nnz} max_uv={max(max_u, max_v)} lcm_den={lcm_w} primes={primes}\n")
            f.write("shape=oct\n")
            for r in range(24):
                f.write(f"{r}: {format_vec(U24[r])} | {format_vec(V24[r])} | {format_vec(W24[r])}\n")
        print(f"Wrote {args.out}")


if __name__ == "__main__":
    main()
