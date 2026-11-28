#!/usr/bin/env python3
"""Exhaustive F2 flip-orbit (connected component under flips only) of a scheme.

  code/flip_orbit.py SCHEME.txt [MAX_STATES]

A flip on terms x, y sharing the mode-d factor replaces x[e] by x[e]+y[e] and y[f] by y[f]+x[f]
({d,e,f} = {0,1,2}, both orientations). Flips that create a zero factor or two terms agreeing in
two modes (a reduction, i.e. a lower-rank neighbour) are counted and reported as exits, not
followed. Prints one JSON line: orbit size, edges, reductions reachable, whether the BFS closed.
"""
import json
import sys
from collections import deque


def load(path):
    terms = []
    for line in open(path):
        line = line.strip()
        if line and not line.startswith("#") and not line.startswith("shape=") and ":" in line:
            terms.append(tuple(int(h, 16) for h in line.split(":", 1)[1].split()))
    return terms


def key(terms):
    return tuple(sorted(terms))


def neighbours(terms):
    n = len(terms)
    for i in range(n):
        for j in range(n):
            if i == j:
                continue
            x, y = terms[i], terms[j]
            for d in range(3):
                if x[d] != y[d]:
                    continue
                for e, f in (((d + 1) % 3, (d + 2) % 3), ((d + 2) % 3, (d + 1) % 3)):
                    nx = list(x); ny = list(y)
                    nx[e] ^= y[e]
                    ny[f] ^= x[f]
                    t = list(terms)
                    t[i], t[j] = tuple(nx), tuple(ny)
                    yield t


def reducible(terms):
    if any(0 in t for t in terms):
        return True
    seen = set()
    for t in terms:
        for k in ((t[0], t[1], None), (t[0], None, t[2]), (None, t[1], t[2])):
            if k in seen:
                return True
            seen.add(k)
    return False


def main():
    path = sys.argv[1]
    cap = int(sys.argv[2]) if len(sys.argv) > 2 else 2_000_000
    start = load(path)
    seen = {key(start)}
    q = deque([start])
    edges = exits = 0
    while q and len(seen) < cap:
        s = q.popleft()
        for t in neighbours(s):
            edges += 1
            if reducible(t):
                exits += 1
                continue
            k = key(t)
            if k not in seen:
                seen.add(k)
                q.append(t)
    print(json.dumps({"file": path, "rank": len(start), "orbit_size": len(seen), "closed": not q,
                      "flip_edges": edges, "reducing_flips": exits}))


if __name__ == "__main__":
    main()
