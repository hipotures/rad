#!/usr/bin/env python3
"""Numerical rank probe for structured matrix-product tensors (real field) by regularized ALS.

Usage: als_struct.py OP N RANK [--restarts K] [--iters I] [--seed S] [--procs P] [--save DIR]
  OP, N as in verify_struct_zt.py (tensor built by its build()).
For each restart: random Gaussian start, ALS with Tikhonov term lambda (decays geometrically
from 1e-2 to 1e-13), stops when the relative Frobenius residual < 1e-12 or after I iterations.
Prints one JSON line per restart (residual, max |factor entry| after balancing) and a summary.
A residual near machine precision with bounded factors is numerical evidence of a real
decomposition of that rank; diverging factors with small residual indicate a border-rank
approximation, not a decomposition. Not a proof in either direction."""
import argparse, json, os, sys, time
os.environ.setdefault("OMP_NUM_THREADS", "1")
os.environ.setdefault("OPENBLAS_NUM_THREADS", "1")
import numpy as np
from multiprocessing import Pool

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from verify_struct_zt import build  # noqa: E402

def dims(op, n):
    s = n * (n + 1) // 2
    return {"ut": (s, s, s), "st": (s, s, s), "wt": (s, s, s), "uu": (s, s, s),
            "kt": (n * (n - 1) // 2, n * (n - 1) // 2, s), "gt": (n * n, n * n, s)}[op]

def dense(op, n):
    T = np.zeros(dims(op, n))
    for (a, b, c), v in build(op, n).items():
        T[a, b, c] = v
    return T

def balance(U, V, W):
    nu, nv, nw = (np.linalg.norm(X, axis=0) + 1e-300 for X in (U, V, W))
    g = np.cbrt(nu * nv * nw)
    return U * (g / nu), V * (g / nv), W * (g / nw)

def run(args):
    op, n, R, iters, seed = args
    T = dense(op, n)
    nT = np.linalg.norm(T)
    rng = np.random.default_rng(seed)
    A, B, C = T.shape
    U, V, W = (rng.standard_normal((d, R)) / np.sqrt(R) for d in (A, B, C))
    lam, res, t0 = 1e-2, 1.0, time.time()
    I = np.eye(R)
    for it in range(1, iters + 1):
        U = np.einsum("abc,br,cr->ar", T, V, W) @ np.linalg.inv((V.T @ V) * (W.T @ W) + lam * I)
        V = np.einsum("abc,ar,cr->br", T, U, W) @ np.linalg.inv((U.T @ U) * (W.T @ W) + lam * I)
        W = np.einsum("abc,ar,br->cr", T, U, V) @ np.linalg.inv((U.T @ U) * (V.T @ V) + lam * I)
        U, V, W = balance(U, V, W)
        lam = max(lam * 0.97, 1e-13)
        if it % 25 == 0 or it == iters:
            res = np.linalg.norm(T - np.einsum("ar,br,cr->abc", U, V, W)) / nT
            if res < 1e-12:
                break
    mx = float(max(np.abs(U).max(), np.abs(V).max(), np.abs(W).max()))
    return {"op": op, "n": n, "rank": R, "seed": seed, "iters": it, "rel_residual": float(res),
            "max_abs_factor": mx, "seconds": round(time.time() - t0, 2)}, (U, V, W)

def main():
    p = argparse.ArgumentParser()
    p.add_argument("op"); p.add_argument("n", type=int); p.add_argument("rank", type=int)
    p.add_argument("--restarts", type=int, default=16); p.add_argument("--iters", type=int, default=3000)
    p.add_argument("--seed", type=int, default=0); p.add_argument("--procs", type=int, default=os.cpu_count())
    p.add_argument("--save", default=None, help="directory for .npz factors of restarts with residual < 1e-9")
    a = p.parse_args()
    jobs = [(a.op, a.n, a.rank, a.iters, a.seed + k) for k in range(a.restarts)]
    best = None
    with Pool(a.procs) as pool:
        for rec, fac in pool.imap_unordered(run, jobs):
            print(json.dumps(rec), flush=True)
            if a.save and rec["rel_residual"] < 1e-9:
                os.makedirs(a.save, exist_ok=True)
                np.savez(os.path.join(a.save, f"{a.op}{a.n}_r{a.rank}_s{rec['seed']}.npz"), U=fac[0], V=fac[1], W=fac[2])
            if best is None or rec["rel_residual"] < best["rel_residual"]:
                best = rec
    print(json.dumps({"summary": True, "op": a.op, "n": a.n, "rank": a.rank, "restarts": a.restarts,
                      "best_rel_residual": best["rel_residual"], "best_seed": best["seed"],
                      "best_max_abs_factor": best["max_abs_factor"]}), flush=True)

if __name__ == "__main__":
    main()
