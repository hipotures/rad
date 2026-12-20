"""Independently replay a signed addition certificate using exact integers."""
import json
import sys
from itertools import product


def det(matrix):
    """Exact integer determinant via Bareiss algorithm (no floating point)."""
    n = len(matrix)
    a = [row[:] for row in matrix]
    den = 1
    sign = 1
    for k in range(n):
        pivot = next((i for i in range(k, n) if a[i][k] != 0), None)
        if pivot is None:
            return 0
        if pivot != k:
            a[k], a[pivot] = a[pivot], a[k]
            sign = -sign
        for i in range(k + 1, n):
            for j in range(k + 1, n):
                num = a[i][j] * a[k][k] - a[i][k] * a[k][j]
                assert num % den == 0
                a[i][j] = num // den
        den = a[k][k]
    return sign * den


def canon(v):
    s = next(x for x in v if x)
    return tuple(x if s > 0 else -x for x in v)


def check(mode, path):
    with open(path) as f:
        d = json.load(f)
    assert mode in ('one-shot', 'core')
    assert all(len(d[k]) == 3 for k in ('model', 'bases', 'steps'))
    identity = [[int(i == j) for j in range(9)] for i in range(9)]
    for leg, b, steps in zip(d['model'], d['bases'], d['steps']):
        assert len(b) == 9 and len(leg) == 23
        assert all(len(r) == 9 and all(type(x) is int for x in r) for r in leg + b)
        assert abs(det(b)) == 1, f'non-unimodular basis: det={det(b)}'
        if mode == 'one-shot':
            assert b == identity, 'one-shot requires the standard identity basis'
        wires = list(map(canon, b))
        for i, j, s in steps:
            assert all(type(x) is int for x in (i, j, s))
            assert 0 <= i < len(wires) and 0 <= j < len(wires) and abs(s) == 1
            wires.append(canon([x + s * y for x, y in zip(wires[i], wires[j])]))
        assert set(map(canon, leg)) <= set(wires)
    for i, j, k in product(range(9), repeat=3):
        value = sum(a[i] * b[j] * c[k] for a, b, c in zip(*d['model']))
        assert value == int(i % 3 == j // 3 and k == 3 * (i // 3) + j % 3)
    costs = list(map(len, d['steps']))
    print('PASS', mode, path, costs, '+ 14 =', sum(costs) + 14)


if __name__ == '__main__':
    if not __debug__:
        sys.exit('Run without -O')
    for file in sys.argv[2:]:
        check(sys.argv[1], file)
