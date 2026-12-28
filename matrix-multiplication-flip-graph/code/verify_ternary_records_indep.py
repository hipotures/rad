#!/usr/bin/env python3
"""Independent zero-dependency exact integer evaluator for the 6 ternary records.

Reads each serialized `.scheme.txt` file directly from disk with no shared code
with the Rust search engine or generator, enforces strict coefficient alphabet
{-1, 0, 1} ('0', '+', '-'), and verifies exact tensor equality over Z against
the direct matrix multiplication definitions:
  - uk_n: C = U * K, where U is n x n upper-triangular, K is n x n skew-symmetric
  - sk_n: C = S * K, where S is n x n symmetric,        K is n x n skew-symmetric

Every single entry (alpha, beta, gamma) in the full dA x dB x dC tensor
(both nonzero targets and all zeros) is checked over exact Python integers.
"""

from __future__ import annotations

import sys
from pathlib import Path

RECORDS = [
    ("uk", 8, 188, "uk8_r188_zt.scheme.txt"),
    ("uk", 9, 262, "uk9_r262_zt.scheme.txt"),
    ("uk", 10, 355, "uk10_r355_zt.scheme.txt"),
    ("sk", 6, 91, "sk6_r91_zt.scheme.txt"),
    ("sk", 7, 147, "sk7_r147_zt.scheme.txt"),
    ("sk", 8, 216, "sk8_r216_zt.scheme.txt"),
]

CHAR_TO_INT = {"0": 0, "+": 1, "-": -1}


def parse_strict_zt(path: Path, op: str, n: int, expected_rank: int):
    da = n * (n + 1) // 2
    db = n * (n - 1) // 2
    dc = n * n
    saw_shape = False
    terms = []
    alphabet_seen = set()
    nnz = 0

    for lineno, raw in enumerate(path.read_text(encoding="utf-8").splitlines(), start=1):
        s = raw.strip()
        if not s or s.startswith("#"):
            continue
        if s.startswith("shape="):
            got_shape = s[len("shape="):]
            if got_shape != f"{op}{n}":
                raise ValueError(f"{path}:{lineno}: shape={got_shape}, expected {op}{n}")
            saw_shape = True
            continue
        if ":" not in s:
            raise ValueError(f"{path}:{lineno}: malformed line")
        idx_str, body = s.split(":", 1)
        idx = int(idx_str.strip())
        if idx != len(terms):
            raise ValueError(f"{path}:{lineno}: term index {idx} != {len(terms)}")
        parts = body.split()
        if len(parts) != 3:
            raise ValueError(f"{path}:{lineno}: expected 3 space-separated factors, got {len(parts)}")
        parsed = []
        for tok, expected_len in zip(parts, (da, db, dc)):
            if len(tok) != expected_len:
                raise ValueError(f"{path}:{lineno}: factor length {len(tok)} != {expected_len}")
            vec = []
            for ch in tok:
                if ch not in CHAR_TO_INT:
                    raise ValueError(f"{path}:{lineno}: illegal non-ternary char {ch!r}")
                val = CHAR_TO_INT[ch]
                alphabet_seen.add(val)
                if val != 0:
                    nnz += 1
                vec.append(val)
            parsed.append(vec)
        terms.append((parsed[0], parsed[1], parsed[2]))

    if not saw_shape:
        raise ValueError(f"{path}: missing shape={op}{n}")
    if len(terms) != expected_rank:
        raise ValueError(f"{path}: rank {len(terms)} != expected {expected_rank}")
    if not alphabet_seen.issubset({-1, 0, 1}):
        raise ValueError(f"{path}: alphabet {alphabet_seen} not subset of {{-1, 0, 1}}")
    return terms, nnz, sorted(alphabet_seen)


def basis_matrix_a(op: str, n: int, alpha: int) -> list[list[int]]:
    """Construct the n x n matrix corresponding to basis coordinate alpha."""
    coords = [(r, c) for r in range(n) for c in range(r, n)]
    r, c = coords[alpha]
    mat = [[0] * n for _ in range(n)]
    mat[r][c] = 1
    if op == "sk" and r != c:
        mat[c][r] = 1
    return mat


def basis_matrix_k(n: int, beta: int) -> list[list[int]]:
    """Construct the n x n skew-symmetric matrix corresponding to basis coordinate beta."""
    coords = [(r, c) for r in range(n) for c in range(r + 1, n)]
    r, c = coords[beta]
    mat = [[0] * n for _ in range(n)]
    mat[r][c] = 1
    mat[c][r] = -1
    return mat


def matmul_int(a: list[list[int]], b: list[list[int]]) -> list[int]:
    """Direct exact integer matrix product flattened row-major."""
    n = len(a)
    out = [0] * (n * n)
    for i in range(n):
        row_a = a[i]
        base = i * n
        for j in range(n):
            s = 0
            for m in range(n):
                s += row_a[m] * b[m][j]
            out[base + j] = s
    return out


def verify_record(res_dir: Path, op: str, n: int, rank: int, filename: str) -> None:
    path = res_dir / filename
    terms, nnz, alphabet = parse_strict_zt(path, op, n, rank)
    da = n * (n + 1) // 2
    db = n * (n - 1) // 2
    dc = n * n

    # Precompute dense basis matrices directly from the algebraic matrix definitions.
    a_mats = [basis_matrix_a(op, n, alpha) for alpha in range(da)]
    b_mats = [basis_matrix_k(n, beta) for beta in range(db)]

    # Pre-index nonzero C entries per product for fast exact evaluation over Z.
    terms_c_nz = [
        (a, b, [(gamma, vc) for gamma, vc in enumerate(c) if vc != 0])
        for a, b, c in terms
    ]

    total_entries = da * db * dc
    nonzero_targets = 0
    mismatches = 0

    for alpha in range(da):
        # Active products on basis matrix E_alpha
        active_a = [(a[alpha], b, c_nz) for a, b, c_nz in terms_c_nz if a[alpha] != 0]
        for beta in range(db):
            want_c = matmul_int(a_mats[alpha], b_mats[beta])
            got_c = [0] * dc
            for va, b, c_nz in active_a:
                vb = b[beta]
                if vb != 0:
                    prod = va * vb
                    for gamma, vc in c_nz:
                        got_c[gamma] += prod * vc
            for gamma in range(dc):
                if want_c[gamma] != 0:
                    nonzero_targets += 1
                if got_c[gamma] != want_c[gamma]:
                    mismatches += 1

    if mismatches != 0:
        raise AssertionError(f"{filename}: {mismatches} mismatches out of {total_entries}")
    print(
        f"INDEP-PY OK {filename}: op={op} n={n} rank={len(terms)} nnz={nnz} "
        f"alphabet={alphabet} checked_entries={total_entries} nonzero_targets={nonzero_targets} mismatches=0"
    )


def main() -> int:
    topic_root = Path(__file__).resolve().parent.parent
    res_dir = topic_root / "runs/20261129T1003Z-structured-formats-n6/results"
    for op, n, rank, filename in RECORDS:
        verify_record(res_dir, op, n, rank, filename)
    return 0


if __name__ == "__main__":
    sys.exit(main())
