"""Independent finite checks for the 32 archived Rust records (no solver)."""
import argparse
import gzip
import json
from collections import Counter
from itertools import combinations, product
from pathlib import Path

from verify_ring51 import check_model, replay, require, verify


def rank(rows):
    basis = {}
    for v in rows:
        while v:
            p = v.bit_length()
            if p not in basis:
                basis[p] = v
                break
            v ^= basis[p]
    return len(basis)


def dimension(bits):
    # For each equation the parity of the number of negative monomials
    # is fixed. The difference of any two solutions is in this kernel.
    rows = []
    for m in range(46):
        rows.append(1 << bits.index("1", 9*m, 9*m+9))
    for a, b, c in product(range(9), repeat=3):
        mask = 0
        for m in range(23):
            indices = (9*m+a, 207+9*m+b, 414+9*m+c)
            if all(bits[i] == "1" for i in indices):
                for i in indices:
                    mask ^= 1 << i
        rows.append(mask)
    return bits.count("1") - rank(rows)


def gauge_masks(bits):
    # Fix one sign on each axis. Constant flips of an entire axis cancel
    # under the per-product normalization of the first A and B entries.
    masks = set()
    for a, b, c, d, e, f in product((0, 1), repeat=6):
        p, q, r = (0, a, b), (0, c, d), (0, e, f)
        flips = [[i ^ j for i in x for j in y] for x, y in ((p, q), (q, r), (p, r))]
        mask = 0
        for m in range(23):
            offsets = [207*l+9*m for l in range(3)]
            u, v = [flips[l][bits[o:o+9].index("1")] for l, o in enumerate(offsets[:2])]
            for o, flip, correction in zip(offsets, flips, (u, v, u ^ v)):
                for k, x in enumerate(flip):
                    if bits[o+k] == "1" and x ^ correction:
                        mask |= 1 << (o+k)
        masks.add(mask)
    return masks


def pairs(forms):
    result = {}
    for i, j in combinations(range(len(forms)), 2):
        for s in (-1, 1):
            z = tuple(x+s*y for x, y in zip(forms[i], forms[j]))
            result.setdefault(max(z, tuple(-x for x in z)), []).append((1 << i) | (1 << j))
    return result


def relations(forms, table):
    return {pair | (1 << k) for k, z in enumerate(forms) for pair in table.get(z, ())}


def exclude(rows, leg):
    # In production order every addition contributes a relation with a
    # fresh output coordinate. Thus their incidence masks are independent.
    t = sorted(set(map(tuple, rows)))
    require(len(t) == 20, "unexpected target count")
    table = pairs(t)
    base = rank(relations(t, table))
    require(base < 11, "zero helpers not excluded")
    if leg == 0:
        return base
    require(leg == 1, "unexpected negative leg")
    maxima = [0, 0]
    for h in table.keys() - set(t):
        extended = t + [h]
        p = pairs(extended)
        rel = relations(extended, p)
        maxima[0] = max(maxima[0], rank(rel))
        for k in p.keys() - set(extended):
            # A second helper must be produced and then used. A single
            # pair gives at most one additional independent relation.
            if len(p[k]) < 2:
                continue
            extra = {mask | (1 << 21) for mask in p[k]}
            maxima[1] = max(maxima[1], rank(rel | extra))
    require(maxima[0] < 12 and maxima[1] < 13, "helper rank bound inconclusive")
    return base, *maxima


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("bits", type=Path)
    parser.add_argument("directory", type=Path)
    args = parser.parse_args()
    bits = args.bits.read_text().strip()
    dim = dimension(bits)
    masks = gauge_masks(bits)
    require((dim, len(masks)) == (11, 64), "unexpected dimensions")
    seen = set()
    negatives = Counter()
    wins = []
    for i in range(32):
        path = args.directory / f"orbit-{i:04}.json.gz"
        with gzip.open(path, "rt") as stream:
            record = json.load(stream)
        require(record["version"] == 1 and record["orbit"] == i, "record ID")
        model = record["model"]
        check_model(model, bits)
        require(all(next(x for x in row if x) == 1 for leg in model[:2] for row in leg),
                "unnormalized model")
        key = sum(1 << j for j, x in enumerate(x for leg in model for row in leg for x in row) if x < 0)
        orbit = {key ^ mask for mask in masks}
        require(seen.isdisjoint(orbit), "repeated diagonal orbit")
        seen.update(orbit)
        failed = record["failed_leg"]
        if failed is None:
            print(verify(record, bits))
            wins.append(i)
        else:
            require(len(record["legs"]) == failed, "bad prefix")
            if failed == 1:
                replay("A", record["legs"][0], model[0], 11)
            negatives[failed, exclude(model[failed], failed)] += 1
    require(len(seen) == 1 << dim, "incomplete sign coverage")
    print(f"{len(seen)} normalized models, 32 disjoint gauge orbits, winners {wins}")
    for (leg, ranks), count in sorted(negatives.items()):
        print(f"{'AB'[leg]} excluded: {count} orbits, relation ranks {ranks}")


if __name__ == "__main__":
    main()
