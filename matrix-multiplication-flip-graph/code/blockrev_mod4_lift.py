#!/usr/bin/env python3
"""Exact GF(2) linear mod-4 sign lift for F_2 `block-rev` outer schemes (ug, ul, uu).

Given an F_2 outer scheme in `small_fg` / `blockrev_f2_plus` pipe format (`u|v|w`),
solves the linear GF(2) mod-4 sign system:
    sign(x) = (-1)^s = 1 - 2s (mod 4)
via Gauss-Jordan RREF over GF(2), then searches the nullspace basis (free variables)
to clear any remaining +/-4 mismatches on multiplicity>=4 triples so the resulting
pure-Z_T ({-1, 0, +1}) scheme satisfies T_got == T_target identically over Z.

Verified win:
  - work/tmp/brf2p_ul_403.pipe (ul5 r=47, a_diag+b_diag=19) -> ul5_r47_d19_zt.scheme.txt
    -> fmm block-rev ul 5 -> ul10_r310_zt.scheme.txt (311 -> 310 Z_T, mismatches=0).
"""

from __future__ import annotations

import argparse
import random
from collections import defaultdict
from pathlib import Path
from typing import Dict, List, Optional, Tuple

Term = Tuple[List[int], List[int], List[int]]


def sym_coords(n: int) -> List[Tuple[int, int]]:
    return [(i, j) for i in range(n) for j in range(i, n)]


def build_target_tensor(op: str, n: int) -> Dict[Tuple[int, int, int], int]:
    sc = sym_coords(n)
    sm = {p: i for i, p in enumerate(sc)}
    T: Dict[Tuple[int, int, int], int] = defaultdict(int)
    if op == "ul":
        # fmm packing: U[r,k] -> sm[(r,k)], L[k,c] -> sm[(c,k)] (k>=c), C[r,c] -> r*n+c
        for r in range(n):
            for c in range(n):
                for k in range(max(r, c), n):
                    T[(sm[(r, k)], sm[(c, k)], r * n + c)] += 1
    elif op == "ug":
        for ai, (r, k) in enumerate(sc):
            for c in range(n):
                T[(ai, k * n + c, r * n + c)] += 1
    elif op == "uu":
        for r in range(n):
            for c in range(r, n):
                for k in range(r, c + 1):
                    T[(sm[(r, k)], sm[(k, c)], sm[(r, c)])] += 1
    else:
        raise ValueError(f"unsupported op {op!r}; expected ug|ul|uu")
    return {k: v for k, v in T.items() if v != 0}


def load_pipe(path: Path) -> List[Term]:
    terms: List[Term] = []
    for raw in path.read_text(encoding="utf-8").splitlines():
        line = raw.strip()
        if not line or "=" in line:
            continue
        u, v, w = [[int(x) for x in part.split(",")] for part in line.split("|")]
        terms.append((u, v, w))
    return terms


def lift_pipe_to_zt(
    terms: List[Term],
    target: Dict[Tuple[int, int, int], int],
    max_steps: int = 100000,
    seed: int = 42,
) -> Optional[List[Term]]:
    # 1. Verify exact F_2 match
    t2: Dict[Tuple[int, int, int], int] = defaultdict(int)
    for u, v, w in terms:
        for ai, av in enumerate(u):
            if not av:
                continue
            for bi, bv in enumerate(v):
                if not bv:
                    continue
                for ci, cv in enumerate(w):
                    if cv:
                        t2[(ai, bi, ci)] ^= 1
    mism2 = sum(1 for k in set(t2) | set(target) if (t2.get(k, 0) & 1) != (target.get(k, 0) & 1))
    if mism2 != 0:
        print(f"F2 mismatch: {mism2}")
        return None

    # 2. Build linear GF(2) mod-4 sign variables
    var_id: Dict[Tuple[int, int, int], int] = {}
    for t, vecs in enumerate(terms):
        for m, vec in enumerate(vecs):
            for i, x in enumerate(vec):
                if x:
                    var_id[(t, m, i)] = len(var_id)
    nvars = len(var_id)

    triples: Dict[Tuple[int, int, int], List[Tuple[int, int, int]]] = defaultdict(list)
    for t, (u, v, w) in enumerate(terms):
        us = [i for i, x in enumerate(u) if x]
        vs = [i for i, x in enumerate(v) if x]
        ws = [i for i, x in enumerate(w) if x]
        for a in us:
            va = var_id[(t, 0, a)]
            for b in vs:
                vb = var_id[(t, 1, b)]
                for c in ws:
                    vc = var_id[(t, 2, c)]
                    triples[(a, b, c)].append((va, vb, vc))

    full_mask = (1 << nvars) - 1
    rows: List[int] = []
    for k in set(triples) | set(target):
        ts = triples.get(k, [])
        tgt = target.get(k, 0)
        rhs = ((len(ts) - tgt) // 2) & 1
        mask = 0
        for va, vb, vc in ts:
            mask ^= (1 << va) ^ (1 << vb) ^ (1 << vc)
        if mask == 0:
            if rhs:
                print(f"mod-4 UNSAT at {k}: count={len(ts)} target={tgt}")
                return None
            continue
        rows.append(mask | (rhs << nvars))

    # 3. Gauss-Jordan RREF over GF(2)
    pivots: Dict[int, int] = {}
    for row in rows:
        r = row
        while r:
            body = r & full_mask
            if body == 0:
                if (r >> nvars) & 1:
                    print("mod-4 linear system UNSAT")
                    return None
                break
            p = (body & -body).bit_length() - 1
            if p in pivots:
                r ^= pivots[p]
            else:
                pivots[p] = r
                break

    piv_list = sorted(pivots.keys())
    for p in piv_list:
        rp = pivots[p]
        for q in piv_list:
            if q != p and ((pivots[q] >> p) & 1):
                pivots[q] ^= rp

    free_vars = [i for i in range(nvars) if i not in pivots]
    print(f"mod-4 CONSISTENT: vars={nvars} rank={len(piv_list)} free={len(free_vars)}")

    base_sol = 0
    for p, r in pivots.items():
        if (r >> nvars) & 1:
            base_sol |= 1 << p
    basis: List[int] = []
    for f in free_vars:
        bv = 1 << f
        for p, r in pivots.items():
            if (r >> f) & 1:
                bv |= 1 << p
        basis.append(bv)

    # 4. Only triples with multiplicity >= 4 can satisfy mod 4 yet fail over Z.
    cand_keys = [k for k, ts in triples.items() if len(ts) >= 4]
    print(f"high-multiplicity triples (len>=4): {len(cand_keys)}")

    def count_bad(sol_int: int) -> int:
        bad = 0
        for k in cand_keys:
            s = 0
            for va, vb, vc in triples[k]:
                bit = ((sol_int >> va) ^ (sol_int >> vb) ^ (sol_int >> vc)) & 1
                s += -1 if bit else 1
            if s != target.get(k, 0):
                bad += 1
        return bad

    cur = base_sol
    best_bad = count_bad(cur)
    if best_bad > 0:
        # Greedy single-basis-flip pass first
        improved = True
        while improved and best_bad > 0:
            improved = False
            for bv in basis:
                b = count_bad(cur ^ bv)
                if b < best_bad:
                    cur ^= bv
                    best_bad = b
                    improved = True
                    if best_bad == 0:
                        break

    if best_bad > 0 and basis:
        rng = random.Random(seed)
        best_sol = cur
        global_best = best_bad
        for step in range(max_steps):
            bv = basis[rng.randrange(len(basis))]
            nxt = cur ^ bv
            b = count_bad(nxt)
            if b <= best_bad or (b == best_bad + 1 and rng.random() < 0.08):
                cur = nxt
                best_bad = b
                if b < global_best:
                    global_best = b
                    best_sol = cur
                    print(f"  step={step} best_bad={global_best}")
                    if global_best == 0:
                        break
        cur = best_sol
        best_bad = global_best

    if best_bad != 0:
        print(f"failed to clear remaining {best_bad} high-multiplicity mismatches")
        return None

    zt: List[Term] = []
    for t, (u, v, w) in enumerate(terms):
        nu = [(-1 if ((cur >> var_id[(t, 0, i)]) & 1) else 1) if x else 0 for i, x in enumerate(u)]
        nv = [(-1 if ((cur >> var_id[(t, 1, i)]) & 1) else 1) if x else 0 for i, x in enumerate(v)]
        nw = [(-1 if ((cur >> var_id[(t, 2, i)]) & 1) else 1) if x else 0 for i, x in enumerate(w)]
        zt.append((nu, nv, nw))

    # Full exact verification over Z
    tz: Dict[Tuple[int, int, int], int] = defaultdict(int)
    for u, v, w in zt:
        for ai, av in enumerate(u):
            if not av:
                continue
            for bi, bv in enumerate(v):
                if not bv:
                    continue
                for ci, cv in enumerate(w):
                    if cv:
                        tz[(ai, bi, ci)] += av * bv * cv
    mism_z = sum(1 for k in set(tz) | set(target) if tz.get(k, 0) != target.get(k, 0))
    if mism_z != 0:
        raise RuntimeError(f"internal error: exact Z mismatch {mism_z}")
    print("FULL Z VERIFY: mismatches=0!")
    return zt


def save_zt(op: str, n: int, terms: List[Term], out_path: Path, name: str) -> None:
    ch = {1: "+", -1: "-", 0: "0"}
    lines = [
        f"# name={name}",
        "# field=ZT",
        f"# format={op}{n}",
        f"shape={op}{n}",
    ]
    for i, (u, v, w) in enumerate(terms):
        lines.append(f"{i}: {''.join(ch[x] for x in u)} {''.join(ch[x] for x in v)} {''.join(ch[x] for x in w)}")
    out_path.parent.mkdir(parents=True, exist_ok=True)
    out_path.write_text("\n".join(lines) + "\n", encoding="utf-8")


def main() -> None:
    ap = argparse.ArgumentParser()
    ap.add_argument("op", choices=["ug", "ul", "uu"])
    ap.add_argument("n", type=int)
    ap.add_argument("pipe_in", type=Path)
    ap.add_argument("zt_out", type=Path)
    ap.add_argument("--name", default=None)
    ap.add_argument("--max-steps", type=int, default=100000)
    ap.add_argument("--seed", type=int, default=42)
    args = ap.parse_args()

    terms = load_pipe(args.pipe_in)
    target = build_target_tensor(args.op, args.n)
    zt = lift_pipe_to_zt(terms, target, max_steps=args.max_steps, seed=args.seed)
    if zt is None:
        raise SystemExit(1)
    name = args.name or args.zt_out.stem.replace(".scheme", "")
    save_zt(args.op, args.n, zt, args.zt_out, name)
    print(f"wrote {args.zt_out}")


if __name__ == "__main__":
    main()
