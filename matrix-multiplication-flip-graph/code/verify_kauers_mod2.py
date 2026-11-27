#!/usr/bin/env python3
"""Verify a Kauers-style '.exp' matrix multiplication scheme over F2.

Each line is a rank-one term (sum a_ij)*(sum b_jk)*(sum c_ki); the scheme is valid
for <n,m,p> iff the sum of terms equals sum_{i,j,k} a_ij b_jk c_ki modulo 2.
Usage: verify_kauers_mod2.py N M P FILE...
"""
import re
import sys
from collections import Counter


def parse(path):
    terms = []
    for line in open(path):
        line = line.strip()
        if not line:
            continue
        factors = re.findall(r'\(([^)]*)\)', line)
        assert len(factors) == 3, line
        terms.append([[tuple(int(c) for c in v[1:]) for v in f.split('+')] for f in factors])
    return terms


def check(n, m, p, terms):
    # Count every monomial a_ij*b_kl*c_rs produced by the terms modulo 2.
    acc = Counter()
    for fa, fb, fc in terms:
        for a in fa:
            for b in fb:
                for c in fc:
                    acc[(a, b, c)] ^= 1
    got = {key for key, v in acc.items() if v}
    want = {((i, j), (j, k), (k, i)) for i in range(1, n + 1)
            for j in range(1, m + 1) for k in range(1, p + 1)}
    return got == want


if __name__ == '__main__':
    n, m, p = map(int, sys.argv[1:4])
    for path in sys.argv[4:]:
        t = parse(path)
        print(f'{path}: rank {len(t)} valid_mod2 {check(n, m, p, t)}')
