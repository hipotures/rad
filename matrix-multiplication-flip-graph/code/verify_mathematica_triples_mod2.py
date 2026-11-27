#!/usr/bin/env python3
"""Verify a Mathematica list {{A,B,C},...} of 0/1 matrices as an F2 scheme.

A is n x m, B is m x p and C is p x n (transposed output convention), so the
scheme must satisfy sum_t A_t[i][j] B_t[j'][k] C_t[k'][i'] = [j=j'][k=k'][i=i'] mod 2.
Usage: verify_mathematica_triples_mod2.py FILE
"""
import ast
import sys
from itertools import product

text = open(sys.argv[1]).read().replace('{', '[').replace('}', ']')
terms = ast.literal_eval(text)
A0, B0, C0 = terms[0]
n, m, p = len(A0), len(B0), len(C0)
assert len(A0[0]) == m and len(B0[0]) == p and len(C0[0]) == n
ok = True
for i, j, j2, k, k2, i2 in product(range(n), range(m), range(m), range(p), range(p), range(n)):
    s = sum(A[i][j] & B[j2][k] & C[k2][i2] for A, B, C in terms) & 1
    if s != (j == j2 and k == k2 and i == i2):
        ok = False
        break
print(f'{sys.argv[1]}: format <{n},{m},{p}> rank {len(terms)} valid_mod2 {ok}')
