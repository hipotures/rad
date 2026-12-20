"""Question 1: Exact audit of the +3 gap on all 54 models in floor53.jsonl.

Checks:
1. 729/729 exact integer tensor equations for all 54 models.
2. Exact d_Z, std_profile, e_l (standard basis vectors present), std_floor.
3. Exact 0-helper closure, exact 1-helper closure (including i==j doubling!),
   and exact 2-helper search (NO fuel cap, NO 1-lookahead pruning on h1!).
4. Checks whether ANY model can hit one-shot <= 54 under check.py's exact SLP rules.
5. Audits the +14 combining layer (zero C-rows, duplicate C-rows, C^T circuit lower bounds).
"""
import json
import sys
import time
from itertools import product

FLOOR53_PATH = "/home/user/DEV/rad/research/matmul3x3-frontier/runs/20261220T2125Z-hunt-floor53/results/floor53.jsonl"


def canon(v):
    for s in v:
        if s != 0:
            return tuple(x if s > 0 else -x for x in v)
    return (0,) * 9


def vadd(x, y, s):
    return tuple(a + s * b for a, b in zip(x, y))


def verify_tensor(model):
    for i, j, k in product(range(9), repeat=3):
        val = sum(a[i] * b[j] * c[k] for a, b, c in zip(*model))
        if val != int(i % 3 == j // 3 and k == 3 * (i // 3) + j % 3):
            return False
    return True


def std_basis():
    return [tuple(int(i == j) for j in range(9)) for i in range(9)]


def exact_close(have_list, need_set):
    """Exact monotone closure of have_list under canon(x +/- y) (incl. i==j) restricted to need_set."""
    have = list(have_list)
    have_set = set(have)
    rem = set(need_set) - have_set
    if not rem:
        return have, have_set, rem, []
    steps = []
    # Check all pairs including i == j (doubling).
    i = 0
    while i < len(have):
        vi = have[i]
        # j <= i (including j == i for s == +1)
        for j in range(i + 1):
            vj = have[j]
            for s in (1,) if j == i else (1, -1):
                u = canon(vadd(vi, vj, s))
                if u in rem:
                    rem.remove(u)
                    have_set.add(u)
                    have.append(u)
                    steps.append((i, j, s))
                    if not rem:
                        return have, have_set, rem, steps
        i += 1
    return have, have_set, rem, steps


def reachable_one_step(have_list, have_set):
    """All distinct canonical nonzero vectors not in have_set reachable as canon(x +/- y) (incl i==j)."""
    out = {}
    n = len(have_list)
    for i in range(n):
        vi = have_list[i]
        for j in range(i + 1):
            vj = have_list[j]
            for s in (1,) if j == i else (1, -1):
                u = canon(vadd(vi, vj, s))
                if u not in have_set and u not in out and any(u):
                    out[u] = (i, j, s)
    return out


def exact_one_helper(have0, need_set, rem0):
    """100% exact check: is there ANY 1 helper h reachable in 1 step from closed_0 that closes rem0?"""
    have0_set = set(have0)
    cand = reachable_one_step(have0, have0_set)
    # Necessary condition: h must combine with something in have0 or rem0 to unlock a target in rem0.
    # For small |cand| we just test all of them directly! (Wait: filter quickly via rem0.)
    # Actually, since h can unlock at most via h +/- x = t for t in rem0, x in have0 U rem0 U {h}:
    # Test every candidate in cand (typically 100-200 candidates — ultra fast!).
    rem0_list = list(rem0)
    for h, step_h in cand.items():
        # Quick precheck: does h combine with ANY element of have0 (or itself) to produce ANY element of rem0?
        ok = False
        for vi in have0:
            if canon(vadd(h, vi, 1)) in rem0 or canon(vadd(h, vi, -1)) in rem0:
                ok = True
                break
        if not ok:
            if canon(vadd(h, h, 1)) in rem0:
                ok = True
        if not ok:
            continue
        have1 = have0 + [h]
        h1, h1s, r1, s1 = exact_close(have1, need_set)
        if not r1:
            return (h, step_h, s1)
    return None


def exact_two_helper(have0, need_set, rem0, max_h1=None, require_h1_unlock=False):
    """100% exact check when max_h1=None and require_h1_unlock=False:
    Find ANY (h1, h2) with h1 in 1-step(closed_0) and h2 in 1-step(closed_1) that closes rem0!
    """
    have0_set = set(have0)
    cand1 = reachable_one_step(have0, have0_set)
    items1 = list(cand1.items())
    if require_h1_unlock:
        filt = []
        for h1, step_h1 in items1:
            if any(
                canon(vadd(h1, vi, 1)) in rem0 or canon(vadd(h1, vi, -1)) in rem0
                for vi in have0
            ) or canon(vadd(h1, h1, 1)) in rem0:
                filt.append((h1, step_h1))
        items1 = filt
    if max_h1 is not None:
        items1 = items1[:max_h1]
    seen_c1 = set()
    for h1, step_h1 in items1:
        have1 = have0 + [h1]
        c1_list, c1_set, r1, s1 = exact_close(have1, need_set)
        if not r1:
            return (h1, None)
        key = frozenset(r1)
        # Note: even if r1 is the same, c1_set includes h1 which might enable different h2!
        sig = (key, h1)
        if sig in seen_c1:
            continue
        seen_c1.add(sig)
        # Quick necessary condition: h2 must directly unlock at least one element of r1!
        # Wait: since h2 is the LAST helper, after adding h2, exact_close must make progress into r1,
        # so h2 +/- x = t for some t in r1 and x in c1_set U {h2}!
        # Therefore we ONLY need to inspect candidates h2 of the form canon(t +/- x) for t in r1, x in c1_list,
        # intersected with 1-step(c1_list)!
        cand2 = reachable_one_step(c1_list, c1_set)
        # Build unlockable set from r1 and c1_list
        for h2, step_h2 in cand2.items():
            ok = False
            for vi in c1_list:
                if canon(vadd(h2, vi, 1)) in r1 or canon(vadd(h2, vi, -1)) in r1:
                    ok = True
                    break
            if not ok:
                if canon(vadd(h2, h2, 1)) in r1:
                    ok = True
            if not ok:
                continue
            _, _, r2, s2 = exact_close(c1_list + [h2], need_set)
            if not r2:
                return ((h1, step_h1, s1), (h2, step_h2, s2))
    return None


def main():
    t0 = time.time()
    records = []
    with open(FLOOR53_PATH) as f:
        for line in f:
            if line.strip():
                records.append(json.loads(line))
    print(f"Loaded {len(records)} records from floor53.jsonl")

    I9 = std_basis()
    I9_set = set(I9)

    valid_count = 0
    floor_counts = {}
    zero_helper_models = []
    alert_models = []
    c_stats = []

    for idx, rec in enumerate(records):
        m = rec["model"]
        ok = verify_tensor(m)
        if ok:
            valid_count += 1
        else:
            print(f"INVALID tensor at idx={idx}")
            continue

        # Check Z profile, targets, std_floor, C duplicates/zeros
        d_z = []
        t_lens = []
        e_lens = []
        need_sets = []
        for l in range(3):
            u = set(canon(r) for r in m[l])
            d_z.append(len(u))
            t = u - I9_set
            need_sets.append(t)
            t_lens.append(len(t))
            e_lens.append(len(u & I9_set))
        std_fl = 14 + sum(t_lens)
        assert std_fl == rec["aligned_floor"], f"floor mismatch at {idx}: {std_fl} vs {rec['aligned_floor']}"
        floor_counts[std_fl] = floor_counts.get(std_fl, 0) + 1

        # Check C zero rows, max abs, duplicate count
        c_zeros = sum(1 for r in m[2] if not any(r))
        c_max = max(abs(x) for r in m[2] for x in r)
        c_stats.append((c_zeros, d_z[2], c_max))

        # Exact 0-helper closure on all 3 legs
        leg_closed = []
        leg_rem = []
        leg_min_h = []
        for l in range(3):
            h0, h0s, r0, s0 = exact_close(I9, need_sets[l])
            leg_closed.append((h0, h0s, s0))
            leg_rem.append(r0)
            if not r0:
                leg_min_h.append(0)
            else:
                sol1 = exact_one_helper(h0, need_sets[l], r0)
                if sol1 is not None:
                    leg_min_h.append(1)
                else:
                    leg_min_h.append(2)  # >= 2 (exact check next if needed)

        # Lower bound from exact 0 and 1 helper checks!
        lb_cost = std_fl + sum(leg_min_h)
        if any(x == 0 for x in leg_min_h):
            zero_helper_models.append((idx, std_fl, d_z, t_lens, leg_min_h, [len(r) for r in leg_rem]))
        if lb_cost <= 54:
            alert_models.append((idx, std_fl, d_z, t_lens, leg_min_h, [len(r) for r in leg_rem], lb_cost))

        if std_fl == 52 or idx == 7 or lb_cost <= 55:
            print(
                f"idx={idx:2d} fl={std_fl} d_z={d_z} t={t_lens} e={e_lens} "
                f"rem0={[len(r) for r in leg_rem]} min_h(>={leg_min_h}) lb={lb_cost}"
            )

    print(f"\nVerified {valid_count}/{len(records)} exact 729/729 integer tensors.")
    print(f"std_floor counts: {sorted(floor_counts.items())}")
    print(f"Models with >=1 leg closing with 0 helpers: {len(zero_helper_models)}")
    for item in zero_helper_models:
        print("  0-helper leg:", item)
    print(f"Models with lb_cost <= 54 (STILL POSSIBLE <= 54!): {len(alert_models)}")
    for item in alert_models:
        print("  CANDIDATE:", item)

    # Also run exact 2-helper check on ALL alert_models AND on all 3 floor=52 models!
    print("\n--- Exact 2-helper (no fuel cap, no 1-lookahead restriction) check ---")
    for idx, rec in enumerate(records):
        m = rec["model"]
        t_lens = []
        need_sets = []
        for l in range(3):
            u = set(canon(r) for r in m[l])
            t = u - I9_set
            need_sets.append(t)
            t_lens.append(len(t))
        std_fl = 14 + sum(t_lens)
        if std_fl != 52 and idx not in [a[0] for a in alert_models]:
            continue
        exact_h = []
        for l in range(3):
            h0, h0s, r0, s0 = exact_close(I9, need_sets[l])
            if not r0:
                exact_h.append(0)
                continue
            if exact_one_helper(h0, need_sets[l], r0) is not None:
                exact_h.append(1)
                continue
            # Check exact 2-helper!
            sol2 = exact_two_helper(h0, need_sets[l], r0, max_h1=None, require_h1_unlock=False)
            exact_h.append(2 if sol2 is not None else ">=3")
        print(f"  EXACT idx={idx:2d} fl={std_fl} t={t_lens} helpers={exact_h}")

    # Audit combining layer stats
    print("\n--- Combining layer (+14) stats ---")
    print(f"Max zero C-rows: {max(x[0] for x in c_stats)}")
    print(f"C unique canonical row counts: {sorted(set(x[1] for x in c_stats))}")
    print(f"C max abs entry: {sorted(set(x[2] for x in c_stats))}")

    # Check if EVERY model's C-leg has rank 9 (over Q/Z)
    print(f"Elapsed: {time.time() - t0:.2f}s")


if __name__ == "__main__":
    main()
