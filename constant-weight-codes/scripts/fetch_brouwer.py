#!/usr/bin/env python3
"""Fetch and normalize Brouwer/TU/e constant-weight code seeds into canonical $BASE=16 hex.

Supports:
  - $BASE=16 hex files (e.g., a32.12.15.646H, a32.12.13.441H)
  - $EXEC orbit files (e.g., i28.13) expanded via BFS under permutation cycle generators
  - Raw binary 0/1 or raw hex files

All output files are written as canonical sorted $BASE=16 hex and immediately
checked by scripts/verify_cwc.py.
"""

import argparse
import hashlib
import json
import re
import subprocess
import sys
import urllib.request
from collections import deque
from pathlib import Path

BASE_URL = "https://www.win.tue.nl/~aeb/codes/"

DEFAULT_SEEDS = [
    # (n, d, w, expected_m, remote_rel_path, out_filename)
    (32, 12, 15, 646, "cwc/d12/a32.12.15.646H", "a32_12_15_646.hex"),
    (32, 12, 13, 441, "cwc/d12/a32.12.13.441H", "a32_12_13_441.hex"),
    (28, 12, 13, 112, "cwc/d12/i28.13", "a28_12_13_112.hex"),
    (30, 12, 15, 309, "cwc/d12/a30.12.15.309H", "a30_12_15_309.hex"),
    # Adjacent (w-1) seeds + A(31,14,15) reference for Phase-2 1-Bit Lift
    (28, 12, 12, 119, "cwc/d12/i28.12", "a28_12_12_119.hex"),
    (32, 12, 12, 496, "cwc/d12/a32.12.12.496H", "a32_12_12_496.hex"),
    (31, 14, 14, 75, "cwc/d14/a31.14.14.75H", "a31_14_14_75.hex"),
    (31, 14, 15, 72, "cwc/d14/i31.15", "a31_14_15_72.hex"),
]


def parse_cycle_perm(line: str, n: int) -> list[int]:
    perm = list(range(n))
    for cyc_str in re.findall(r"\(([^)]+)\)", line):
        elems = [int(x.strip()) for x in cyc_str.split(",") if x.strip()]
        for i in range(len(elems)):
            perm[elems[i]] = elems[(i + 1) % len(elems)]
    return perm


def apply_perm(word: int, perm: list[int], n: int) -> int:
    # Brouwer's $EXEC orbit indexes bit i from LSB (0..n-1) on the integer value of the word.
    out = 0
    for i in range(n):
        if (word >> i) & 1:
            out |= 1 << perm[i]
    return out


def expand_orbit(lines: list[str], n: int) -> list[int]:
    perms: list[list[int]] = []
    base_words: list[int] = []
    in_words = False
    for raw in lines[1:]:
        s = raw.strip()
        if not s:
            continue
        if s == "..":
            in_words = True
            continue
        if not in_words:
            if "(" in s:
                perms.append(parse_cycle_perm(s, n))
        else:
            if len(s) == n and set(s) <= {"0", "1"}:
                base_words.append(int(s, 2))
            else:
                base_words.append(int(s, 16))
    seen: set[int] = set(base_words)
    q = deque(base_words)
    while q:
        cur = q.popleft()
        for p in perms:
            nxt = apply_perm(cur, p, n)
            if nxt not in seen:
                seen.add(nxt)
                q.append(nxt)
    return sorted(seen)


def expand_cycle(lines: list[str], n: int) -> list[int]:
    """Expand Brouwer's `$EXEC cycle b0 b1 ...` simultaneous block-cyclic shift."""
    parts = lines[0].split()
    blocks = [int(x) for x in parts[2:]]
    if sum(blocks) != n:
        raise ValueError(f"$EXEC cycle blocks {blocks} sum to {sum(blocks)} != n={n}")
    # Build permutation on string positions 0..n-1 (left-to-right), then convert to LSB bit indices.
    perm = list(range(n))
    pos = 0
    for blen in blocks:
        for i in range(blen):
            src_str = pos + i
            dst_str = pos + ((i + 1) % blen)
            perm[n - 1 - src_str] = n - 1 - dst_str
        pos += blen
    base_words: list[int] = []
    for raw in lines[1:]:
        s = raw.strip()
        if not s:
            continue
        if len(s) == n and set(s) <= {"0", "1"}:
            base_words.append(int(s, 2))
        else:
            base_words.append(int(s, 16))
    seen: set[int] = set(base_words)
    q = deque(base_words)
    while q:
        cur = q.popleft()
        nxt = apply_perm(cur, perm, n)
        if nxt not in seen:
            seen.add(nxt)
            q.append(nxt)
    return sorted(seen)


def parse_raw_seed(text: str, n: int) -> list[int]:
    lines = [ln.strip() for ln in text.splitlines() if ln.strip()]
    if not lines:
        raise ValueError("Empty seed file")
    if lines[0].startswith("$EXEC") and "orbit" in lines[0]:
        return expand_orbit(lines, n)
    if lines[0].startswith("$EXEC") and "cycle" in lines[0]:
        return expand_cycle(lines, n)
    mode = "auto"
    words: list[int] = []
    for s in lines:
        if s.startswith("#") or s.startswith("//"):
            continue
        if s.startswith("$BASE="):
            mode = "hex" if int(s.split("=", 1)[1]) == 16 else "bin"
            continue
        if s.startswith("$"):
            raise ValueError(f"Unsupported directive: {s}")
        for tok in s.split():
            if mode == "hex" or tok.startswith(("0x", "0X")):
                words.append(int(tok, 16))
            elif mode == "bin" or (len(tok) == n and set(tok) <= {"0", "1"}):
                words.append(int(tok, 2))
            else:
                words.append(int(tok, 16))
    if len(words) != len(set(words)):
        raise ValueError(f"Source seed contains {len(words) - len(set(words))} duplicate word(s)")
    return sorted(words)


def write_canonical_hex(path: Path, words: list[int], n: int) -> None:
    hex_w = (n + 3) // 4
    body = ["$BASE=16"] + [f"{w:0{hex_w}X}" for w in sorted(words)]
    path.write_text("\n".join(body) + "\n", encoding="utf-8")


def main() -> int:
    ap = argparse.ArgumentParser(description="Fetch and verify Brouwer/TU/e CWC seeds.")
    ap.add_argument("--out-dir", type=Path, default=Path("seeds"))
    args = ap.parse_args()
    args.out_dir.mkdir(parents=True, exist_ok=True)
    verifier = Path(__file__).with_name("verify_cwc.py")

    manifest = []
    for n, d, w, exp_m, rel, fname in DEFAULT_SEEDS:
        out_path = args.out_dir / fname
        url = BASE_URL + rel
        print(f"Fetching {url} -> {out_path} ...", flush=True)
        with urllib.request.urlopen(url, timeout=15) as resp:
            raw_bytes = resp.read()
        raw_sha256 = hashlib.sha256(raw_bytes).hexdigest()
        text = raw_bytes.decode("utf-8")
        words = parse_raw_seed(text, n)
        write_canonical_hex(out_path, words, n)
        canon_sha256 = hashlib.sha256(out_path.read_bytes()).hexdigest()
        res = subprocess.run(
            [sys.executable, str(verifier), str(n), str(d), str(w), str(out_path), "--min-size", str(exp_m)],
            check=False,
            capture_output=True,
            text=True,
        )
        print(f"  verify: {res.stdout.strip()}", flush=True)
        if res.returncode != 0:
            print(f"ERROR verifying {out_path}: {res.stderr}", file=sys.stderr)
            return 1
        v_obj = json.loads(res.stdout.strip())
        if v_obj["size"] != exp_m:
            print(f"ERROR: {out_path} size {v_obj['size']} != expected {exp_m}", file=sys.stderr)
            return 1
        manifest.append(
            {
                "n": n,
                "d": d,
                "w": w,
                "size": v_obj["size"],
                "url": url,
                "file": str(out_path),
                "raw_sha256": raw_sha256,
                "file_sha256": canon_sha256,
                "canonical_sha256": v_obj["canonical_sha256"],
            }
        )
    (args.out_dir / "manifest.json").write_text(json.dumps(manifest, indent=2) + "\n", encoding="utf-8")
    return 0


if __name__ == "__main__":
    sys.exit(main())
