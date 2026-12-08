#!/usr/bin/env python3
"""Standalone zero-trust verifier for binary constant-weight codes A(n, d, w).

Pure Python 3 standard library, zero shared code with the Rust/CUDA engine.
Supports Brouwer $BASE=16 hex files, raw hex files, and binary 0/1 word files.

Usage:
  python3 scripts/verify_cwc.py <n> <d> <w> <code_file> [--min-size M]
"""

import argparse
import hashlib
import json
import sys
from pathlib import Path


def parse_code(path: Path, n: int) -> list[int]:
    lines = path.read_text(encoding="utf-8").splitlines()
    mode = "auto"
    words: list[int] = []
    for raw in lines:
        s = raw.strip()
        if not s or s.startswith("#") or s.startswith("//"):
            continue
        if s.startswith("$BASE="):
            base = int(s.split("=", 1)[1].strip())
            if base == 16:
                mode = "hex"
            elif base == 2:
                mode = "bin"
            else:
                raise ValueError(f"Unsupported $BASE={base}")
            continue
        if s.startswith("$"):
            raise ValueError(f"Unsupported directive in code file: {s}")
        for tok in s.split():
            if tok.startswith(("0x", "0X")):
                words.append(int(tok, 16))
            elif mode == "hex":
                words.append(int(tok, 16))
            elif mode == "bin":
                words.append(int(tok, 2))
            else:
                if len(tok) == n and set(tok) <= {"0", "1"}:
                    words.append(int(tok, 2))
                else:
                    words.append(int(tok, 16))
    return words


def verify(n: int, d: int, w: int, words: list[int]) -> dict:
    m = len(words)
    if m == 0:
        raise ValueError("Code is empty")
    limit = 1 << n
    for i, x in enumerate(words):
        if x < 0 or x >= limit:
            raise ValueError(f"Word {i} ({x:#x}) exceeds bit width n={n}")
        if x.bit_count() != w:
            raise ValueError(f"Word {i} ({x:#x}) has weight {x.bit_count()}, expected w={w}")
    unique = sorted(set(words))
    if len(unique) != m:
        raise ValueError(f"Duplicate codewords: {m} words, only {len(unique)} unique")

    min_dist = n + 1
    min_pair = None
    for i in range(m):
        xi = unique[i]
        for j in range(i + 1, m):
            dist = (xi ^ unique[j]).bit_count()
            if dist < min_dist:
                min_dist = dist
                min_pair = (xi, unique[j])
            if dist < d:
                raise ValueError(
                    f"Distance violation: d_H({xi:#x}, {unique[j]:#x}) = {dist} < d={d}"
                )

    hex_width = (n + 3) // 4
    canonical = "\n".join(f"{x:0{hex_width}X}" for x in unique) + "\n"
    sha256 = hashlib.sha256(canonical.encode("ascii")).hexdigest()
    return {
        "status": "VERIFIED",
        "n": n,
        "d": d,
        "w": w,
        "size": m,
        "pairs_checked": m * (m - 1) // 2,
        "min_distance": min_dist,
        "canonical_sha256": sha256,
    }


def main() -> int:
    ap = argparse.ArgumentParser(description="Zero-trust verifier for A(n, d, w) codes.")
    ap.add_argument("n", type=int)
    ap.add_argument("d", type=int)
    ap.add_argument("w", type=int)
    ap.add_argument("code_file", type=Path)
    ap.add_argument("--min-size", type=int, default=1)
    args = ap.parse_args()

    try:
        words = parse_code(args.code_file, args.n)
        receipt = verify(args.n, args.d, args.w, words)
        if receipt["size"] < args.min_size:
            raise ValueError(f"Size {receipt['size']} < required min-size {args.min_size}")
        receipt["file"] = str(args.code_file)
        print(json.dumps(receipt))
        return 0
    except Exception as exc:
        print(json.dumps({"status": "FAIL", "file": str(args.code_file), "error": str(exc)}))
        return 1


if __name__ == "__main__":
    sys.exit(main())
