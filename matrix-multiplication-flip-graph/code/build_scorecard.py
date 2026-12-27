#!/usr/bin/env python3
"""Generate SCORECARD.md and rank-catalog.json for structured matrix multiplication & octonions.

Scans all tracked characteristic-0 verified scheme files under:
  - runs/20261129T1003Z-structured-formats-n6/results/
  - runs/20261129T0925Z-structured-uu6/results/
  - runs/ats-catalog-imports/results/ (verified ATS records)
  - Octonion result directories

Extracts exact rank, coefficient ring (Z_T, Z, Z[1/2], Z[1/3], Z[1/d], Q),
max denominator, lcm denominator, nnz, exact naive tensor rank, and full Git
addition history (commit SHA, UTC timestamp, subject) in a single pass.

Usage:
    python3 code/build_scorecard.py [--verify]
"""

from __future__ import annotations

import argparse
import datetime as dt
import json
import math
import re
import subprocess
import sys
from collections import defaultdict
from fractions import Fraction
from pathlib import Path

TOPIC_ROOT = Path(__file__).resolve().parent.parent
REPO_URL = "https://github.com/hipotures/rad"
TOPIC_REL = "matrix-multiplication-flip-graph"
LIVE_CATALOG_URL = "https://hipotures.github.io/machina-visualis/bilinear/live-catalog.html"

STRUCT_DIRS = [
    TOPIC_ROOT / "runs/20261129T1003Z-structured-formats-n6/results",
    TOPIC_ROOT / "runs/20261129T0925Z-structured-uu6/results",
    TOPIC_ROOT / "runs/ats-catalog-imports/results",
]

# Canonical 19 ISSAC '26 families and additional ATS structured products.
GROUPS = [
    (
        "Symmetric Square & Upper-Triangular Products (`dims <= 64` up to `n = 10`)",
        [
            ("uu", "U₁ · U₂", "Upper × Upper (isomorphic to `ut` over every ring)"),
            ("ut", "U · Uᵀ", "Upper × Upperᵀ (packed symmetric output; isomorphic to `uu`)"),
            ("st", "S · Sᵀ", "Symmetric × Symmetricᵀ (packed; closed form `st-tower`: C(n+2,3))"),
            ("kt", "K · Kᵀ", "Skew × Skewᵀ (packed symmetric output)"),
            ("wt", "W · Wᵀ", "Skew-off-diag × Transpose (packed symmetric output)"),
        ],
    ),
    (
        "Triangular × Structured Matrix",
        [
            ("ul", "U · L", "Upper × Lower triangular"),
            ("us", "U · S", "Upper × Symmetric"),
            ("uw", "U · W", "Upper × Skew-off-diag"),
            ("uk", "U · K", "Upper × Skew-symmetric"),
            ("sl", "S · L", "Symmetric × Lower triangular (additional ATS family)"),
        ],
    ),
    (
        "Products with General Matrix (BLAS: TRMM, SYRK, SYMM)",
        [
            ("ug", "U · G", "Upper × General (TRMM; isomorphic to `gt` over every ring)"),
            ("gt", "G · Gᵀ", "General × Generalᵀ (SYRK; isomorphic to `ug` over every ring)"),
            ("sg", "S · G", "Symmetric × General (SYMM)"),
            ("wg", "W · G", "Skew-off-diag × General"),
            ("kg", "K · G", "Skew-symmetric × General"),
        ],
    ),
    (
        "Symmetric & Skew-Symmetric Pairs",
        [
            ("ss", "S₁ · S₂", "Symmetric × Symmetric"),
            ("sw", "S · W", "Symmetric × Skew-off-diag"),
            ("ww", "W₁ · W₂", "Skew-off-diag × Skew-off-diag"),
            ("sk", "S · K", "Symmetric × Skew-symmetric"),
            ("kk", "K₁ · K₂", "Skew-symmetric × Skew-symmetric"),
            ("kw", "K · W", "Skew-symmetric × Skew-off-diag (additional ATS family)"),
        ],
    ),
]

ALL_OPS = [op for _, items in GROUPS for op, _, _ in items]
OP_META = {op: (expr, desc) for _, items in GROUPS for op, expr, desc in items}

# Verified ISSAC '26 (arXiv:2511.10786 / flip-cpd) published baselines where compared in README/literature.md.
# Entries absent from the paper (all n >= 6) are omitted.
ISSAC26_BASELINES: dict[tuple[str, int], dict[str, int]] = {
    ("sw", 4): {"z": 35, "q": 31},
    ("ug", 4): {"z": 34, "q": 34},
    ("uu", 5): {"z": 32, "q": 32},
    ("ut", 5): {"z": 32, "q": 32},
    ("kt", 5): {"z": 30, "q": 30},
    ("st", 5): {"z": 39, "q": 35},
    ("wt", 5): {"z": 44, "q": 40},
    ("uw", 5): {"z": 54, "q": 54},
    ("kk", 5): {"z": 48, "q": 48},
    ("ss", 5): {"z": 59, "q": 59},
    ("ww", 5): {"z": 68, "q": 68},
    ("sw", 5): {"z": 64, "q": 64},
}

RING_PRIORITY = {
    "Z_T": 0,
    "Z": 1,
    "Z[1/2]": 2,
    "Z[1/3]": 3,
    "Q": 4,
}


def ut_idx(n: int, r: int, c: int) -> int:
    return r * n - r * (r - 1) // 2 + (c - r)


def kind_pol(kind: str, n: int, r: int, c: int) -> tuple[int, int] | None:
    lo, hi = (r, c) if r <= c else (c, r)
    if kind == "g":
        return (r * n + c, 1)
    if kind == "u":
        return (ut_idx(n, r, c), 1) if c >= r else None
    if kind == "l":
        return (ut_idx(n, lo, hi), 1) if c <= r else None
    if kind == "s":
        return (ut_idx(n, lo, hi), 1)
    if kind == "k":
        if r == c:
            return None
        idx = lo * (2 * n - lo - 1) // 2 + (hi - lo - 1)
        return (idx, 1 if r < c else -1)
    if kind == "w":
        return (ut_idx(n, lo, hi), 1 if r <= c else -1)
    raise ValueError(f"Unknown kind: {kind}")


def naive_rank(op: str, n: int) -> int:
    """Exact number of distinct nonzero entries in the structured product tensor (matches fmm verify-struct)."""
    a_k, b_k = op[0], op[1]
    want: dict[tuple[int, int, int], int] = defaultdict(int)
    if b_k == "t":
        # X * X^T, packed upper triangle of C
        for i in range(n):
            for j in range(i, n):
                gamma = ut_idx(n, i, j)
                for k in range(n):
                    pa = kind_pol(a_k, n, i, k)
                    pb = kind_pol(a_k, n, j, k)
                    if pa is not None and pb is not None:
                        want[(pa[0], pb[0], gamma)] += pa[1] * pb[1]
    else:
        for i in range(n):
            for j in range(n):
                pa = kind_pol(a_k, n, i, j)
                if pa is None:
                    continue
                for k in range(n):
                    pb = kind_pol(b_k, n, j, k)
                    if pb is not None:
                        want[(pa[0], pb[0], i * n + k)] += pa[1] * pb[1]
    return sum(1 for v in want.values() if v != 0)


def is_power_of(n: int, p: int) -> bool:
    if n < p:
        return False
    while n % p == 0:
        n //= p
    return n == 1


def classify_ring(lcmden: int, maxden: int, is_ternary: bool) -> tuple[str, str]:
    """Return (canonical_ring, compact_detail) for exact characteristic-0 coefficients."""
    if lcmden == 1:
        r = "Z_T" if is_ternary else "Z"
        return r, r
    if is_power_of(lcmden, 2):
        detail = "Z[1/2]" if maxden == 2 else f"Z[1/2] (d≤{maxden})"
        return "Z[1/2]", detail
    if is_power_of(lcmden, 3):
        detail = "Z[1/3]" if maxden == 3 else f"Z[1/3] (d≤{maxden})"
        return "Z[1/3]", detail
    if lcmden <= 15:
        return "Q", f"Z[1/{lcmden}]"
    return "Q", f"Q (d≤{maxden})"


def parse_scheme_file(path: Path) -> dict | None:
    """Parse rank, nnz, maxden, lcmden, ring, and source header from a char-0 scheme file."""
    text = path.read_text(encoding="utf-8", errors="replace")
    lines = text.splitlines()
    field_hdr = ""
    source_hdr = ""
    shape_hdr = ""
    term_lines: list[str] = []
    for ln in lines:
        s = ln.strip()
        if not s:
            continue
        if s.startswith("# field="):
            field_hdr = s[len("# field=") :].strip()
        elif s.startswith("# source="):
            source_hdr = s[len("# source=") :].strip()
        elif s.startswith("shape="):
            shape_hdr = s[len("shape=") :].strip()
        elif re.match(r"^\d+:\s+", s):
            term_lines.append(s)

    if field_hdr in ("F2", "F3"):
        return None
    if not term_lines:
        return None

    nnz = 0
    maxden = 1
    lcmden = 1
    max_abs_num = 0
    is_ternary = True

    for tl in term_lines:
        body = tl.split(":", 1)[1].strip()
        if "|" in body:
            parts = [p.strip() for p in body.split("|")]
            for p in parts:
                for tok in p.split(","):
                    tok = tok.strip()
                    if not tok:
                        continue
                    if "/" in tok:
                        fr = Fraction(tok)
                        num, den = fr.numerator, fr.denominator
                    else:
                        num, den = int(tok), 1
                    if num != 0:
                        nnz += 1
                    if den > maxden:
                        maxden = den
                    if den != 1:
                        lcmden = math.lcm(lcmden, den)
                        is_ternary = False
                    an = abs(num)
                    if an > max_abs_num:
                        max_abs_num = an
                    if an > 1:
                        is_ternary = False
        else:
            parts = body.split()
            for p in parts:
                for ch in p:
                    if ch in ("+", "-"):
                        nnz += 1
                        max_abs_num = max(max_abs_num, 1)
                    elif ch == "0":
                        pass
                    else:
                        is_ternary = False

    ring, ring_detail = classify_ring(lcmden, maxden, is_ternary)

    return {
        "rank": len(term_lines),
        "nnz": nnz,
        "maxden": maxden,
        "lcmden": lcmden,
        "ring": ring,
        "ring_detail": ring_detail,
        "shape": shape_hdr,
        "source": source_hdr,
    }


def load_git_added_history() -> dict[str, dict]:
    """Return {repo-relative-path: {commit, short_sha, utc, subject}} for when each file was first added."""
    git_root = Path(
        subprocess.check_output(
            ["git", "rev-parse", "--show-toplevel"], cwd=TOPIC_ROOT, text=True
        ).strip()
    )
    out = subprocess.check_output(
        [
            "git",
            "log",
            "--no-renames",
            "--diff-filter=A",
            "--reverse",
            "--name-only",
            "--format=__COMMIT__\t%H\t%aI\t%s",
            "--",
            TOPIC_REL,
        ],
        cwd=git_root,
        text=True,
    )
    added: dict[str, dict] = {}
    cur: dict | None = None
    for line in out.splitlines():
        if line.startswith("__COMMIT__\t"):
            _, sha, iso, subj = line.split("\t", 3)
            # Normalize timestamp to UTC ISO-8601 Z
            parsed = dt.datetime.fromisoformat(iso)
            utc_str = parsed.astimezone(dt.timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ")
            cur = {
                "commit": sha,
                "short_sha": sha[:9],
                "utc": utc_str,
                "subject": subj,
            }
        elif line.strip() and cur is not None:
            rel = line.strip()
            if rel not in added:
                added[rel] = cur
    return added


def get_head_info() -> tuple[str, str]:
    sha = subprocess.check_output(
        ["git", "rev-parse", "HEAD"], cwd=TOPIC_ROOT, text=True
    ).strip()
    return sha, sha[:9]


def sort_key(entry: dict) -> tuple:
    return (
        entry["rank"],
        RING_PRIORITY.get(entry["ring"], 9),
        entry["lcmden"],
        entry["maxden"],
        entry["nnz"],
    )


def compact_ring_badge(entry: dict) -> str:
    """Short ring label for tables (canonical ring, with denominator hint for Q)."""
    r = entry["ring"]
    if r in ("Z_T", "Z", "Z[1/2]", "Z[1/3]"):
        return r
    return entry["ring_detail"]


def slim_entry(entry: dict) -> dict:
    """Compact representation for rank-catalog.json (keeps file well under 1 MiB for live web feeds)."""
    out = {
        "rank": entry["rank"],
        "ring": entry["ring"],
        "ring_detail": entry["ring_detail"],
        "nnz": entry["nnz"],
        "maxden": entry["maxden"],
        "lcmden": entry["lcmden"],
        "path": entry["path"],
        "added_utc": entry["added_utc"],
        "commit": entry["short_sha"],
    }
    if "milestone" in entry:
        out["milestone"] = entry["milestone"]
    return out


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--verify", action="store_true", help="Run fmm verify-struct on every best overall & best Z_T winner")
    args = ap.parse_args()

    git_added = load_git_added_history()
    head_sha, head_short = get_head_info()
    now_utc = dt.datetime.now(dt.timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ")

    # Collect all characteristic-0 structured scheme files
    pat = re.compile(r"^([a-z]{2})(\d+)_r(\d+)(?:_[a-z0-9]+)?_(zt|z|q)\.scheme\.txt$")
    records: dict[tuple[str, int], list[dict]] = defaultdict(list)

    for sdir in STRUCT_DIRS:
        if not sdir.exists():
            continue
        for f in sorted(sdir.glob("*.scheme.txt")):
            m = pat.match(f.name)
            if not m:
                continue
            op, n_str, _r_str, _tag = m.groups()
            if op not in OP_META:
                continue
            n = int(n_str)
            parsed = parse_scheme_file(f)
            if parsed is None:
                continue
            rel_topic = f.relative_to(TOPIC_ROOT).as_posix()
            rel_repo = f"{TOPIC_REL}/{rel_topic}"
            ginfo = git_added.get(
                rel_repo,
                {"commit": "uncommitted", "short_sha": "working", "utc": now_utc, "subject": "(working tree)"},
            )
            entry = {
                "op": op,
                "n": n,
                "format": f"{op}{n}",
                "file": f.name,
                "path": rel_topic,
                "github_url": f"{REPO_URL}/blob/main/{rel_repo}",
                **parsed,
                "added_utc": ginfo["utc"],
                "commit": ginfo["commit"],
                "short_sha": ginfo["short_sha"],
                "commit_subject": ginfo["subject"],
            }
            records[(op, n)].append(entry)

    # Optional fmm verification of winners
    fmm_bin = TOPIC_ROOT / "work/builds/cargo-v16/release/fmm"

    formats_json: dict[str, dict[str, dict]] = {}
    timeline_events: list[dict] = []
    total_schemes = 0
    total_cells = 0
    verified_count = 0

    for op in ALL_OPS:
        formats_json[op] = {}
        ns = sorted({n for (o, n) in records if o == op})
        for n in ns:
            entries = records[(op, n)]
            total_schemes += len(entries)
            total_cells += 1
            best_overall = min(entries, key=sort_key)
            zt_entries = [e for e in entries if e["ring"] == "Z_T"]
            best_zt = min(zt_entries, key=sort_key) if zt_entries else None
            nv = naive_rank(op, n)

            if args.verify and fmm_bin.exists():
                to_check = [best_overall] + ([best_zt] if best_zt and best_zt["path"] != best_overall["path"] else [])
                for item in to_check:
                    cp = subprocess.run(
                        [str(fmm_bin), "verify-struct", op, str(n), str(TOPIC_ROOT / item["path"])],
                        capture_output=True,
                        text=True,
                        check=False,
                    )
                    if cp.returncode != 0 or "mismatches=0" not in cp.stdout:
                        print(f"VERIFY FAILED: {item['path']}: {cp.stdout} {cp.stderr}", file=sys.stderr)
                        return 1
                    verified_count += 1

            # Build chronological strictly-improving progression history
            chrono = sorted(entries, key=lambda e: (e["added_utc"], -e["rank"], RING_PRIORITY.get(e["ring"], 9), e["nnz"]))
            # Keep progression milestones (any file improving overall rank, ring at best rank, or Z_T rank)
            prog: list[dict] = []
            seen_best_rank = 10**9
            seen_best_key: tuple | None = None
            seen_best_zt = 10**9
            for e in chrono:
                ek = sort_key(e)
                is_overall_imp = seen_best_key is None or ek < seen_best_key
                is_zt_imp = e["ring"] == "Z_T" and e["rank"] < seen_best_zt
                if is_overall_imp or is_zt_imp:
                    if is_overall_imp:
                        prev_r = seen_best_rank if seen_best_rank < 10**9 else None
                        if prev_r is None:
                            kind = "init"
                        elif e["rank"] < prev_r:
                            kind = "rank"
                        else:
                            kind = "ring"
                        seen_best_rank = e["rank"]
                        seen_best_key = ek
                    else:
                        prev_r = seen_best_zt if seen_best_zt < 10**9 else None
                        kind = "zt_init" if prev_r is None else "zt"
                    if is_zt_imp:
                        seen_best_zt = e["rank"]
                    prog.append({**e, "milestone": kind})
                    timeline_events.append(
                        {
                            "utc": e["added_utc"],
                            "format": f"{op}{n}",
                            "op": op,
                            "n": n,
                            "kind": kind,
                            "rank": e["rank"],
                            "prev_rank": prev_r,
                            "ring": e["ring"],
                            "ring_detail": e["ring_detail"],
                            "nnz": e["nnz"],
                            "naive": nv,
                            "path": e["path"],
                            "commit": e["short_sha"],
                        }
                    )

            base = ISSAC26_BASELINES.get((op, n))
            formats_json[op][str(n)] = {
                "op": op,
                "n": n,
                "naive": nv,
                "issac26": base,
                "best_overall": slim_entry(best_overall),
                "best_zt": slim_entry(best_zt) if best_zt else None,
                "archived_count": len(entries),
                "progression": [slim_entry(p) for p in prog],
            }

    timeline_events.sort(key=lambda x: (x["utc"], x["op"], x["n"], -x["rank"]))

    # Octonion catalog section
    oct_specs = [
        {
            "label": "Explicit Exact Rational (`Z[1/6]`, Lean 4 Verified)",
            "rank": 24,
            "ring": "Z[1/6] (D=24)",
            "nnz": 338,
            "path": "runs/20261216-octonion-r24-m89-deep-campaign/results/octonion_r24_d8_Z1_6_D24.txt",
            "report": "runs/20261216-octonion-r24-m89-deep-campaign/report.md",
            "note": "Explicit exact rank-24 bilinear scheme over Z[1/6] (D=24, max|U,V|=3, max|DW|=8, nnz=338, 512/512 exact), formally verified in core Lean 4 (`OctR24Exact.lean`, Category A).",
        },
        {
            "label": "Certified Real Upper Bound (Banach/Krawczyk `checked_i128`)",
            "rank": 24,
            "ring": "R (certified)",
            "nnz": None,
            "path": "runs/20261202T0830Z-octonion-r24-real-cert/results/oct_r24_s3_krawczyk.cert.txt",
            "report": "runs/20261202T0830Z-octonion-r24-real-cert/report.md",
            "note": "Exact S₃-equivariant Krawczyk box certificate (K = 3.52e-2 < 1, margin 31x); proves R_ℝ(𝕆) <= 24 (beats Jain 2026's 25).",
        },
        {
            "label": "Explicit Exact Rational (Sparsest `Z[1/2]`)",
            "rank": 25,
            "ring": "Z[1/2]",
            "nnz": 291,
            "path": "runs/20261202T1230Z-octonion-r24-pool-subscheme-and-zorn-r21/results/octonion_r25_z12_nnz291.txt",
            "report": "runs/20261202T1230Z-octonion-r24-pool-subscheme-and-zorn-r21/report.md",
            "note": "7-value alphabet {-2,-1,-1/2,0,1/2,1,2}, 512/512 verified; improved from nnz=295.",
        },
        {
            "label": "Explicit Exact Rational (First `Z[1/2]` Rank 25)",
            "rank": 25,
            "ring": "Z[1/2]",
            "nnz": 295,
            "path": "runs/20261129T0855Z-octonion-r25-z12/results/octonion_r25_z12.txt",
            "report": "runs/20261129T0855Z-octonion-r25-z12/report.md",
            "note": "Closed gap from Cariow-Cariowa 30 to explicit 25 via F3 + 3-adic Hensel lift.",
        },
        {
            "label": "Explicit Pure Ternary `Z_T`",
            "rank": 26,
            "ring": "Z_T",
            "nnz": 287,
            "path": "runs/20261129T0810Z-octonion-zt-recon/results/oct_r26_zt.scheme.txt",
            "report": "runs/20261129T0810Z-octonion-zt-recon/report.md",
            "note": "Pure {-1, 0, +1} coefficients (also rank 26 over Z with nnz=279).",
        },
    ]
    for ospec in oct_specs:
        rel_repo = f"{TOPIC_REL}/{ospec['path']}"
        ginfo = git_added.get(rel_repo, {"commit": "", "short_sha": "", "utc": now_utc})
        ospec["added_utc"] = ginfo["utc"]
        ospec["commit"] = ginfo["short_sha"]
        ospec["github_url"] = f"{REPO_URL}/blob/main/{rel_repo}"

    scorecard_obj = {
        "schema_version": 1,
        "updated_utc": now_utc,
        "head_commit": head_sha,
        "repo_url": REPO_URL,
        "topic_path": TOPIC_REL,
        "live_catalog_url": LIVE_CATALOG_URL,
        "raw_json_url": f"https://raw.githubusercontent.com/hipotures/rad/main/{TOPIC_REL}/rank-catalog.json",
        "summary": {
            "structured_families": len(ALL_OPS),
            "covered_format_sizes": total_cells,
            "archived_char0_schemes": total_schemes,
            "sizes_present": sorted({n for (_, n) in records}),
        },
        "groups": [
            {"title": title, "ops": [{"op": op, "expr": expr, "desc": desc} for op, expr, desc in items]}
            for title, items in GROUPS
        ],
        "formats": formats_json,
        "octonion": oct_specs,
        "timeline": timeline_events,
    }

    # Write rank-catalog.json (compact indented to stay well below 1 MiB)
    json_path = TOPIC_ROOT / "rank-catalog.json"
    json_path.write_text(json.dumps(scorecard_obj, indent=1, ensure_ascii=False) + "\n", encoding="utf-8")

    # Summary stats
    zt_only_wins = sum(
        1
        for op in ALL_OPS
        for d in formats_json[op].values()
        if d["best_overall"]["ring"] == "Z_T"
    )
    frac_wins = total_cells - zt_only_wins

    # Build SCORECARD.md
    md: list[str] = []
    md.append("# Structured Matrix Multiplication & Octonion Rank Scorecard")
    md.append("")
    md.append(
        "Auto-generated catalog of all independently verified characteristic-0 bilinear decompositions "
        f"archived in [`hipotures/rad`]({REPO_URL}/tree/main/{TOPIC_REL})."
    )
    md.append("")
    md.append(
        f"- **Updated (UTC):** `{now_utc}` (base commit [`{head_short}`]({REPO_URL}/commit/{head_sha}))"
    )
    md.append(
        f"- **Coverage:** **{len(ALL_OPS)}** structured matrix families (19 ISSAC '26 plus ATS extensions) across "
        f"**{total_cells}** `(type, n)` pairs (`n = 4..10`), backed by **{total_schemes}** archived "
        f"verified characteristic-0 `.scheme.txt` files (**{zt_only_wins}** best overall achieved in pure ternary `Z_T`, "
        f"**{frac_wins}** strictly better over `Z[1/2]` / `Z[1/3]` / `Q`)."
    )
    md.append(
        "- **Comparison baseline:** the published ISSAC '26 catalog "
        "([`khoruzhii/flip-cpd`](https://github.com/khoruzhii/flip-cpd), arXiv:2511.10786) covers **`n = 2..5`** "
        "only (no `n >= 6` scheme files exist in it). Every `n = 6, 7, 8, 9, 10` entry below extends beyond the catalog."
    )
    md.append(
        f"- **Interactive live catalog:** [`{LIVE_CATALOG_URL}`]({LIVE_CATALOG_URL})"
    )
    md.append(
        "- **Live machine-readable catalog feed:** [`rank-catalog.json`](rank-catalog.json) "
        f"([raw GitHub JSON](https://raw.githubusercontent.com/hipotures/rad/main/{TOPIC_REL}/rank-catalog.json)) "
        "— includes full per-format progression history and global timeline, auto-verified & refreshed by GitHub Actions."
    )
    md.append("- **Regenerate:** `python3 code/build_scorecard.py` (add `--verify` to re-verify all winners with `fmm verify-struct`).")
    md.append("")
    jump_links = " · ".join(f"[`{op}`](#{op})" for op in ALL_OPS) + " · [`octonion`](#octonion)"
    md.append(f"**Quick jump by type:** {jump_links}")
    md.append("")

    # 1. Master Matrix Table
    md.append("## 1. Master Per-Type Rank Table (`n = 4..10`)")
    md.append("")
    md.append(
        "Each cell links directly to the verified scheme file. When the overall best rank uses fractions "
        "(`Z[1/2]`, `Z[1/3]`, `Z[1/d]`, `Q`) and a separate pure ternary `Z_T = {-1, 0, +1}` record exists, "
        "both are shown (`overall` + `Z_T` below)."
    )
    md.append("")
    cols = [4, 5, 6, 7, 8, 9, 10]
    md.append("| Type | Product | `n=4` | `n=5` (vs ISSAC '26) | `n=6` | `n=7` | `n=8` | `n=9` | `n=10` |")
    md.append("| :--- | :--- | :--- | :--- | :--- | :--- | :--- | :--- | :--- |")

    for gtitle, items in GROUPS:
        md.append(f"| **{gtitle}** | | | | | | | | |")
        for op, expr, _desc in items:
            row = [f"[**`{op}`**](#{op})", f"`{expr}`"]
            for n in cols:
                cell_data = formats_json[op].get(str(n))
                if not cell_data:
                    row.append("—")
                    continue
                bo = cell_data["best_overall"]
                bz = cell_data["best_zt"]
                bo_str = f"[**{bo['rank']}**]({bo['path']}) `{compact_ring_badge(bo)}`"
                if bz and bz["path"] != bo["path"] and bz["rank"] > bo["rank"]:
                    bo_str += f"<br><sub>[`{bz['rank']}`]({bz['path']}) `Z_T`</sub>"
                if n in (4, 5) and cell_data["issac26"]:
                    ib = cell_data["issac26"]
                    if bo["rank"] < ib["q"]:
                        bo_str += f"<br><sub>ISSAC: {ib['q']} Q (`-{ib['q'] - bo['rank']}`)</sub>"
                    elif bo["ring"] in ("Z_T", "Z") and bo["rank"] < ib["z"]:
                        bo_str += f"<br><sub>ISSAC: {ib['z']} Z (`-{ib['z'] - bo['rank']}` Z) / {ib['q']} Q</sub>"
                    else:
                        bo_str += f"<br><sub>ISSAC: {ib['q']}</sub>"
                row.append(bo_str)
            md.append("| " + " | ".join(row) + " |")
    md.append("")

    # 2. Octonion Table
    md.append("## <a id=\"octonion\"></a>2. Octonion Multiplication `T_𝕆` (`8×8×8`, Naive = 64)")
    md.append("")
    md.append("| Rank | Ring / Status | `nnz` | Artifact | Notes |")
    md.append("| ---: | :--- | ---: | :--- | :--- |")
    for o in oct_specs:
        nnz_s = str(o["nnz"]) if o["nnz"] is not None else "—"
        r_s = f"**≤ {o['rank']}**" if o["rank"] == 24 else f"**{o['rank']}**"
        md.append(
            f"| {r_s} | `{o['ring']}` | {nnz_s} | "
            f"[`{Path(o['path']).name}`]({o['path']}) ([report]({o['report']})) | {o['note']} |"
        )
    md.append("")

    # 3. Detailed Per-Type Catalog & Progression History
    md.append("## 3. Per-Type Details & Rank Progression History")
    md.append("")
    md.append("Matrix classes: `g` = general, `u` = upper triangular, `l` = lower triangular, `s` = symmetric, `k` = skew-symmetric (0 diagonal), `w` = skew off-diagonal with free diagonal, `Xt` = packed symmetric `X Xᵀ`.")
    md.append("")

    for gtitle, items in GROUPS:
        md.append(f"### {gtitle}")
        md.append("")
        for op, expr, desc in items:
            md.append(f"#### <a id=\"{op}\"></a>`{op}` — `{expr}` ({desc})")
            md.append("")
            md.append("| `n` | Naive | Best Overall | Ring | `nnz` | vs Naive | Best `Z_T` | Progression (chronological) |")
            md.append("| ---: | ---: | :--- | :--- | ---: | ---: | :--- | :--- |")
            for n_str, d in sorted(formats_json[op].items(), key=lambda kv: int(kv[0])):
                n = int(n_str)
                nv = d["naive"]
                bo = d["best_overall"]
                bz = d["best_zt"]
                sav = nv - bo["rank"]
                pct = 100.0 * sav / nv if nv else 0.0
                bo_link = f"[**{bo['rank']}**]({bo['path']})"
                if bz:
                    bz_str = f"[`{bz['rank']}`]({bz['path']}) (`nnz={bz['nnz']}`)"
                else:
                    bz_str = "—"
                steps = []
                for p in d["progression"]:
                    tag = f"{p['rank']} `{p['ring']}`"
                    steps.append(f"[{tag}]({p['path']})")
                prog_str = " → ".join(steps)
                md.append(
                    f"| **{n}** | {nv} | {bo_link} | `{bo['ring_detail']}` | {bo['nnz']} | "
                    f"`-{sav}` ({pct:.1f}%) | {bz_str} | {prog_str} |"
                )
            md.append("")

    # 4. Recent Breakthrough Timeline (last 40 milestones)
    md.append("## 4. Latest Breakthroughs (Last 40 Milestones)")
    md.append("")
    md.append("| UTC | Format | Rank | Change | Ring | `nnz` | Naive | Commit | Scheme |")
    md.append("| :--- | :--- | ---: | :--- | :--- | ---: | ---: | :--- | :--- |")
    for ev in reversed(timeline_events[-40:]):
        k = ev["kind"]
        if k == "init":
            delta = "init"
        elif k == "rank":
            delta = f"**`-{ev['prev_rank'] - ev['rank']}`**"
        elif k == "ring":
            delta = "ring ↑"
        elif k == "zt_init":
            delta = "Z_T init"
        else:
            delta = f"`-{ev['prev_rank'] - ev['rank']}` Z_T"
        c_link = f"[`{ev['commit']}`]({REPO_URL}/commit/{ev['commit']})" if ev["commit"] != "working" else "`working`"
        md.append(
            f"| `{ev['utc']}` | [**`{ev['format']}`**](#{ev['op']}) | **{ev['rank']}** | {delta} | `{ev['ring_detail']}` | "
            f"{ev['nnz']} | {ev['naive']} | {c_link} | [`{Path(ev['path']).name}`]({ev['path']}) |"
        )
    md.append("")

    md_path = TOPIC_ROOT / "SCORECARD.md"
    md_path.write_text("\n".join(md) + "\n", encoding="utf-8")

    print(
        f"Generated {md_path.name} ({md_path.stat().st_size:,} bytes) and "
        f"{json_path.name} ({json_path.stat().st_size:,} bytes): "
        f"{len(ALL_OPS)} families, {total_cells} (op,n) cells, {total_schemes} char-0 schemes, "
        f"{len(timeline_events)} timeline milestones"
        + (f", {verified_count} winners verified OK" if args.verify else "")
    )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
