#!/usr/bin/env python3
"""Reduce the raw Wave 2 transformation log to compact publishable artifacts.

The raw enumeration log stays in ignored `work/` storage. This script writes:
  * <out>/wave2_transforms_accepted.jsonl - only the candidates that are exact,
    verified, ternary and distinct (up to the term sign gauge);
  * <out>/wave2_transform_stats.json      - per format and transform kind:
    enumerated / ring-rejected / duplicate / verified-accepted counts, the
    coefficient-sparsity (nnz) range of accepted candidates, and the minimum
    number of ternarity violations observed over the group.

The raw file path is recorded in the stats so the reduced export links to the
original and states what was omitted.
"""

from __future__ import annotations

import argparse
import json
from collections import defaultdict
from pathlib import Path


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--raw", required=True)
    ap.add_argument("--out", required=True)
    args = ap.parse_args()

    rows = [json.loads(l) for l in Path(args.raw).read_text(encoding="utf-8").splitlines() if l.strip()]
    out = Path(args.out)
    out.mkdir(parents=True, exist_ok=True)

    accepted = [r for r in rows if r.get("accepted")]
    (out / "wave2_transforms_accepted.jsonl").write_text(
        "".join(json.dumps(r) + "\n" for r in accepted), encoding="utf-8"
    )

    cells = defaultdict(lambda: {
        "enumerated": 0,
        "ring_rejected": 0,
        "duplicate": 0,
        "verify_failed": 0,
        "accepted": 0,
        "accepted_nnz": [],
        "min_ring_violations": None,
    })
    for r in rows:
        c = cells[(r["fmt"], r.get("transform_kind", "shear1"))]
        c["enumerated"] += 1
        v = r.get("ring_violations")
        if v is not None and (c["min_ring_violations"] is None or v < c["min_ring_violations"]):
            c["min_ring_violations"] = v
        if r.get("accepted"):
            c["accepted"] += 1
            c["accepted_nnz"].append(r["candidate_nnz"])
        elif r.get("reject_reason") == "coefficients_outside_ternary":
            c["ring_rejected"] += 1
        elif r.get("reject_reason") == "duplicate_up_to_signed_permutation":
            c["duplicate"] += 1
        else:
            c["verify_failed"] += 1

    stats = {"raw_log": args.raw, "raw_records": len(rows), "accepted_records": len(accepted), "cells": {}}
    for (fmt, kind), c in sorted(cells.items()):
        nnz = c.pop("accepted_nnz")
        c["accepted_nnz_min"] = min(nnz) if nnz else None
        c["accepted_nnz_max"] = max(nnz) if nnz else None
        stats["cells"][f"{fmt}/{kind}"] = c

    (out / "wave2_transform_stats.json").write_text(json.dumps(stats, indent=2) + "\n", encoding="utf-8")
    print(json.dumps(stats["cells"], indent=2)[:1200])
    print(f"raw_records={len(rows)} accepted={len(accepted)} -> {out}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
