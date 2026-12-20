"""Check the two upper bounds and rule out every cheaper basis directly."""
import argparse
import gzip
import json
from itertools import combinations
from pathlib import Path

from verify_ring51 import determinant, require, verify


def canonical(row):
    return max(tuple(row), tuple(-x for x in row))


def reachable(basis, targets):
    # All available operations must produce targets when no slack remains.
    have = set(basis)
    while targets - have:
        for x, y in combinations(have, 2):
            new = {canonical([a+s*b for a, b in zip(x, y)]) for s in (-1, 1)}
            if useful := (new & targets) - have:
                have.update(useful)
                break
        else:
            return False
    return True


def exclude_cheaper(rows, budget, price):
    targets = {canonical(row) for row in rows}
    missing = {tuple(int(i == k) for i in range(9)) for k in range(9)} - targets
    weight = {r: sum(map(abs, r))-1 for r in targets}
    total = invertible = 0
    for k in (7, 8, 9):
        slack = budget - (len(targets)-k)
        if slack < 0:
            continue
        for subset in combinations(targets, k):
            if sum(weight[x] for x in subset) >= price:
                continue
            for extra in combinations(missing, 9-k):
                total += 1
                basis = subset + extra
                if abs(determinant(basis)) != 1:
                    continue
                invertible += 1
                require(slack == 0, "inconclusive: cheaper basis has room for helpers")
                require(not reachable(basis, targets), "cheaper chain exists")
    return total, invertible


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("bits", type=Path)
    parser.add_argument("sweep", type=Path)
    parser.add_argument("results", type=Path)
    args = parser.parse_args()
    for i in (4, 16):
        name = f"orbit-{i:04}.json.gz"
        with gzip.open(args.sweep / name) as f:
            original = json.load(f)
        with gzip.open(args.results / name) as f:
            record = json.load(f)
        require(record["orbit"] == i and record["model"] == original["model"], "changed model")
        print(verify(record, args.bits.read_text().strip()))
        prices = []
        for label, rows, cert, limit in zip("ABC", record["model"], record["legs"], (11, 13, 13)):
            price = sum(sum(map(abs, r))-1 for r in cert["basis"])
            total, invertible = exclude_cheaper(rows, limit, price)
            print(f"{label}: cost {price}, cheaper bases {total}, unimodular {invertible}")
            prices.append(price)
        require(prices == [5, 4, 3], "unexpected conversion prices")


if __name__ == "__main__":
    main()
