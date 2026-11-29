#!/usr/bin/env python3
"""Numerical rank probe for structured matrix-product tensors (real field) by Levenberg-Marquardt.

Usage: lm_struct.py OP N RANK [--restarts K] [--iters I] [--seed S] [--procs P] [--save DIR]
Same tensors as verify_struct_zt.py / als_struct.py. Each restart: random Gaussian start, damped
Gauss-Newton on the full parameter vector (normal equations built from Gram identities, no explicit
Jacobian), small ridge term (1e-9 * |x|^2) against diverging factors.  Stops at relative residual
< 1e-12.  Prints one JSON line per restart and a summary line.  Numerical evidence only."""
import argparse, json, os, sys, time
os.environ.setdefault("OMP_NUM_THREADS", "1")
os.environ.setdefault("OPENBLAS_NUM_THREADS", "1")
import numpy as np
from multiprocessing import Pool

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from als_struct import dense, balance  # noqa: E402

RIDGE = 1e-9

def normal_eq(T, U, V, W):
    A, B, C = T.shape
    R = U.shape[1]
    E = np.einsum("ar,br,cr->abc", U, V, W) - T
    gU = np.einsum("abc,br,cr->ar", E, V, W)
    gV = np.einsum("abc,ar,cr->br", E, U, W)
    gW = np.einsum("abc,ar,br->cr", E, U, V)
    Gu, Gv, Gw = U.T @ U, V.T @ V, W.T @ W
    nu, nv, nw = A * R, B * R, C * R
    H = np.zeros((nu + nv + nw,) * 2)
    H[:nu, :nu] = np.kron(np.eye(A), Gv * Gw)
    H[nu:nu + nv, nu:nu + nv] = np.kron(np.eye(B), Gu * Gw)
    H[nu + nv:, nu + nv:] = np.kron(np.eye(C), Gu * Gv)
    UV = np.einsum("as,br,rs->arbs", U, V, Gw).reshape(nu, nv)
    UW = np.einsum("as,cr,rs->arcs", U, W, Gv).reshape(nu, nw)
    VW = np.einsum("bs,cr,rs->brcs", V, W, Gu).reshape(nv, nw)
    H[:nu, nu:nu + nv] = UV; H[nu:nu + nv, :nu] = UV.T
    H[:nu, nu + nv:] = UW; H[nu + nv:, :nu] = UW.T
    H[nu:nu + nv, nu + nv:] = VW; H[nu + nv:, nu:nu + nv] = VW.T
    g = np.concatenate([gU.ravel(), gV.ravel(), gW.ravel()])
    return H, g, 0.5 * float((E * E).sum())

def run(args):
    op, n, R, iters, seed = args
    T = dense(op, n)
    nT = np.linalg.norm(T)
    A, B, C = T.shape
    rng = np.random.default_rng(seed)
    U, V, W = (rng.standard_normal((d, R)) / np.sqrt(R) ** (1 / 3) for d in (A, B, C))
    mu, t0 = 1e-2, time.time()
    split = lambda x: (x[:A * R].reshape(A, R), x[A * R:(A + B) * R].reshape(B, R), x[(A + B) * R:].reshape(C, R))
    cost_of = lambda U, V, W: 0.5 * float(((np.einsum("ar,br,cr->abc", U, V, W) - T) ** 2).sum()) \
        + 0.5 * RIDGE * float((U * U).sum() + (V * V).sum() + (W * W).sum())
    x = np.concatenate([U.ravel(), V.ravel(), W.ravel()])
    it = 0
    for it in range(1, iters + 1):
        U, V, W = balance(*split(x))
        x = np.concatenate([U.ravel(), V.ravel(), W.ravel()])
        H, g, c0 = normal_eq(T, U, V, W)
        g = g + RIDGE * x
        c0 += 0.5 * RIDGE * float(x @ x)
        dH = np.diag(H).copy()
        while True:
            try:
                step = np.linalg.solve(H + mu * np.diag(dH + 1e-12) + RIDGE * np.eye(len(x)), -g)
            except np.linalg.LinAlgError:
                mu *= 10; continue
            xn = x + step
            c1 = cost_of(*split(xn))
            if c1 < c0:
                x, mu = xn, max(mu / 3, 1e-15)
                break
            mu *= 4
            if mu > 1e12:
                break
        res = np.sqrt(2 * c0) / nT
        if res < 1e-12 or mu > 1e12:
            break
    U, V, W = balance(*split(x))
    res = float(np.linalg.norm(np.einsum("ar,br,cr->abc", U, V, W) - T) / nT)
    mx = float(max(np.abs(U).max(), np.abs(V).max(), np.abs(W).max()))
    return {"op": op, "n": n, "rank": R, "seed": seed, "iters": it, "rel_residual": res,
            "max_abs_factor": mx, "seconds": round(time.time() - t0, 2), "method": "lm"}, (U, V, W)

def main():
    p = argparse.ArgumentParser()
    p.add_argument("op"); p.add_argument("n", type=int); p.add_argument("rank", type=int)
    p.add_argument("--restarts", type=int, default=16); p.add_argument("--iters", type=int, default=500)
    p.add_argument("--seed", type=int, default=0); p.add_argument("--procs", type=int, default=os.cpu_count())
    p.add_argument("--save", default=None)
    a = p.parse_args()
    jobs = [(a.op, a.n, a.rank, a.iters, a.seed + k) for k in range(a.restarts)]
    best = None
    with Pool(min(a.procs, a.restarts)) as pool:
        for rec, fac in pool.imap_unordered(run, jobs):
            print(json.dumps(rec), flush=True)
            if a.save and rec["rel_residual"] < 1e-9:
                os.makedirs(a.save, exist_ok=True)
                np.savez(os.path.join(a.save, f"{a.op}{a.n}_r{a.rank}_s{rec['seed']}.npz"), U=fac[0], V=fac[1], W=fac[2])
            if best is None or rec["rel_residual"] < best["rel_residual"]:
                best = rec
    print(json.dumps({"summary": True, "op": a.op, "n": a.n, "rank": a.rank, "restarts": a.restarts,
                      "iters": a.iters, "best_rel_residual": best["rel_residual"], "best_seed": best["seed"],
                      "best_max_abs_factor": best["max_abs_factor"]}), flush=True)

if __name__ == "__main__":
    main()
