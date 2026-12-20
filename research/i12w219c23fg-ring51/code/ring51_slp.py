"""Emit explicit wire operations and replay them without implicit sign changes."""
from collections import Counter


def emit(legs, choices=0):
    program = []
    branch = 0

    def op(section, symbol, left, right=None):
        name = f"w{len(program)}"
        program.append((section, name, symbol, left, right))
        return name

    def combine(section, terms):
        # The returned sign describes the desired value relative to a real wire.
        # Only a mixed sum permits both orientations without a unary operation.
        nonlocal branch
        if not terms:
            raise ValueError(f"unused wire in {section}")
        direction = max(s for _, s in terms)
        if section in ("A", "B", "C") and any(s != direction for _, s in terms):
            if choices >> branch & 1:
                direction *= -1
            branch += 1
        ordered = sorted(terms, key=lambda t: t[1] != direction)
        acc = ordered[0][0]
        for name, s in ordered[1:]:
            acc = op(section, "+" if s == direction else "-", acc, name)
        if section == "out" and direction < 0:
            acc = op(section, "neg", acc)
            direction = 1
        return acc, direction

    factors = []
    for label, (_, rows, edges, refs) in zip("AB", legs):
        values = [combine("in", [(f"{label}{k}", v) for k, v in enumerate(row) if v])
                  for row in rows[:9]]
        for edge in edges:
            values.append(combine(label, [(values[i][0], s * values[i][1]) for i, s in edge]))
        factors.append([(values[i][0], s * values[i][1]) for i, s in refs])

    _, rows, edges, refs = legs[2]
    adj = [[] for _ in rows]
    for (x, a), (y, b), (i, c) in zip(*factors, refs):
        adj[i].append((op("mul", "*", x, y), a*b*c))
    for n in reversed(range(len(edges))):
        wire, direction = combine("C", adj[9+n])
        for i, s in edges[n]:
            adj[i].append((wire, direction*s))
    basis = [combine("C", terms) for terms in adj[:9]]
    outputs = []
    for k in range(9):
        terms = [(w, s*rows[i][k]) for i, (w, s) in enumerate(basis) if rows[i][k]]
        outputs.append(combine("out", terms)[0])
    return program, outputs, branch


def audit(program, outputs):
    # Evaluate the concrete instructions only. Coefficients after multiplication
    # are indexed by ordered words A_i B_j, including for noncommuting inputs.
    env = {f"{label}{i}": tuple(int(i == j) for j in range(9))
           for label in "AB" for i in range(9)}
    counts = Counter()
    lines = []
    for section, name, symbol, left, right in program:
        x = env[left]
        if symbol == "neg":
            env[name] = tuple(-v for v in x)
            counts[section, "neg"] += 1
            expr = f"-{left}"
        else:
            y = env[right]
            if symbol == "*":
                env[name] = tuple(a*b for a in x for b in y)
                counts[section, "*"] += 1
            elif symbol in ("+", "-"):
                env[name] = tuple(a+b if symbol == "+" else a-b for a, b in zip(x, y, strict=True))
                counts[section, "add"] += 1
            else:
                raise ValueError("unknown instruction")
            expr = f"{left} {symbol} {right}"
        lines.append(f"{name} = {expr}  # {section}")
    if len(outputs) != 9 or counts["mul", "*"] != 23:
        raise ValueError("wrong SLP dimensions")
    for k, w in enumerate(outputs):
        expected = [0] * 81
        for t in range(3):
            expected[9*(3*(k//3)+t) + 3*t + k%3] = 1
        if tuple(expected) != env[w]:
            raise ValueError(f"incorrect SLP output {k}")
        lines.append(f"C{k} = {w}")
    args = [f"{label}{i}" for label in "AB" for i in range(9)]
    lines.append("return " + ", ".join(outputs))
    return counts, f"def multiply({', '.join(args)}):\n    " + "\n    ".join(lines) + "\n"
