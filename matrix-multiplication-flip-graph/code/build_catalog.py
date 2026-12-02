#!/usr/bin/env python3
"""Deterministic builder and snapshot exporter for the structured MM scheme catalog.

Scans tracked result directories for exact characteristic-0 structured matrix
multiplication schemes across the 19 ISSAC '26 (khoruzhii/flip-cpd) formats,
verifies every candidate with `fmm verify-struct` (or pure-Python fallback),
selects the best overall, best integer (Z), and best ternary (Z_T) schemes per
`(fmt, n)`, and writes:
  - catalog/manifest.json
  - catalog/SCORECARD.md

With `--export-dir <DIR>`, also exports a clean, self-contained ISSAC '26-style
release snapshot containing only the winning schemes, standalone `verify.py`,
`manifest.json`, `SCORECARD.md`, `SHA256SUMS`, and `README.md` (suitable for
versioned Zenodo / GitHub releases: v1.0.0, v1.1.0, ...).

Usage:
  python3 code/build_catalog.py
  python3 code/build_catalog.py --export-dir work/tmp/catalog-v1.0.0 --version v1.0.0
  python3 code/build_catalog.py --export-dir work/tmp/catalog-v1.0.0 --export-format both
"""

from __future__ import annotations

import argparse
import concurrent.futures
import hashlib
import json
import math
import os
import re
import shutil
import subprocess
import sys
from collections import defaultdict
from datetime import datetime, timezone
from fractions import Fraction
from pathlib import Path
from typing import Any, Dict, List, Optional, Sequence, Tuple

TOPIC_ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(TOPIC_ROOT / "catalog"))
import verify as verifier  # noqa: E402

GITHUB_BASE = "https://github.com/hipotures/rad/blob/main/matrix-multiplication-flip-graph"
ISSAC_GITHUB_BASE = "https://github.com/khoruzhii/flip-cpd/blob/9eeb17f487f14103d7128cf290ae61535d8983b1/data/schemes_paper"

DEFAULT_RESULT_DIRS = [
    "runs/20261129T1003Z-structured-formats-n6/results",
    "runs/20261129T0925Z-structured-uu6/results",
]

DEFAULT_FMM_BIN = "work/builds/fmm-dev/release/fmm"

# Exact definitions verified against code/fmm/rs/structcheck.rs and khoruzhii/flip-cpd
TYPE_SPECS: List[Dict[str, str]] = [
    # Group 1: Upper-triangular output / packed X X^T (all modes <= n(n+1)/2)
    {"fmt": "uu", "group": "Upper-triangular / packed XX^T", "formula": "U_1 U_2 (upper tri)", "dims": "T_n x T_n x T_n", "iso": "uu ≅ ut (mode 0↔2)"},
    {"fmt": "ut", "group": "Upper-triangular / packed XX^T", "formula": "triu(U_1 U_2^T)", "dims": "T_n x T_n x T_n", "iso": "ut ≅ uu (mode 0↔2)"},
    {"fmt": "st", "group": "Upper-triangular / packed XX^T", "formula": "triu(S_1 S_2^T)", "dims": "T_n x T_n x T_n", "iso": "F2-sibling: wt"},
    {"fmt": "kt", "group": "Upper-triangular / packed XX^T", "formula": "triu(K_1 K_2^T)", "dims": "K_n x K_n x T_n", "iso": ""},
    {"fmt": "wt", "group": "Upper-triangular / packed XX^T", "formula": "triu(W_1 W_2^T)", "dims": "T_n x T_n x T_n", "iso": "F2-sibling: st"},
    # Group 2: Triangular x structured
    {"fmt": "ul", "group": "Triangular x structured", "formula": "U L", "dims": "T_n x T_n x n^2", "iso": ""},
    {"fmt": "us", "group": "Triangular x structured", "formula": "U S", "dims": "T_n x T_n x n^2", "iso": "F2-sibling: uw"},
    {"fmt": "uw", "group": "Triangular x structured", "formula": "U W", "dims": "T_n x T_n x n^2", "iso": "F2-sibling: us"},
    {"fmt": "uk", "group": "Triangular x structured", "formula": "U K", "dims": "T_n x K_n x n^2", "iso": ""},
    # Group 3: With general matrix (BLAS: TRMM / SYRK / SYMM)
    {"fmt": "ug", "group": "With general matrix (BLAS)", "formula": "U G (TRMM)", "dims": "T_n x n^2 x n^2", "iso": "ug ≅ gt (cyclic)"},
    {"fmt": "gt", "group": "With general matrix (BLAS)", "formula": "triu(G_1 G_2^T) (SYRK)", "dims": "n^2 x n^2 x T_n", "iso": "gt ≅ ug (cyclic)"},
    {"fmt": "sg", "group": "With general matrix (BLAS)", "formula": "S G (SYMM)", "dims": "T_n x n^2 x n^2", "iso": "F2-sibling: wg"},
    {"fmt": "wg", "group": "With general matrix (BLAS)", "formula": "W G", "dims": "T_n x n^2 x n^2", "iso": "F2-sibling: sg"},
    {"fmt": "kg", "group": "With general matrix (BLAS)", "formula": "K G", "dims": "K_n x n^2 x n^2", "iso": ""},
    # Group 4: Symmetric / skew-symmetric pairs
    {"fmt": "ss", "group": "Symmetric / skew pairs", "formula": "S_1 S_2", "dims": "T_n x T_n x n^2", "iso": "F2-sibling: sw, ww"},
    {"fmt": "sw", "group": "Symmetric / skew pairs", "formula": "S W", "dims": "T_n x T_n x n^2", "iso": "F2-sibling: ss, ww"},
    {"fmt": "ww", "group": "Symmetric / skew pairs", "formula": "W_1 W_2", "dims": "T_n x T_n x n^2", "iso": "F2-sibling: ss, sw"},
    {"fmt": "sk", "group": "Symmetric / skew pairs", "formula": "S K", "dims": "T_n x K_n x n^2", "iso": ""},
    {"fmt": "kk", "group": "Symmetric / skew pairs", "formula": "K_1 K_2", "dims": "K_n x K_n x n^2", "iso": ""},
]

VALID_OPS = {spec["fmt"] for spec in TYPE_SPECS}
ISO_PAIRS = [("uu", "ut"), ("ug", "gt")]
FILENAME_RE = re.compile(r"^([a-z]{2})(\d+)_r(\d+)_([a-z0-9_]+)\.scheme\.txt$")


def git_head_sha() -> str:
    try:
        out = subprocess.check_output(
            ["git", "rev-parse", "--short", "HEAD"], cwd=TOPIC_ROOT, text=True
        ).strip()
        return out
    except Exception:
        return "unknown"


def ring_slug(ring: str) -> str:
    if ring == "Z_T":
        return "zt"
    if ring == "Z":
        return "z"
    if ring == "Z[1/2]":
        return "z12"
    return "q"


def ring_priority(rec: Dict[str, Any]) -> Tuple[int, int, int]:
    """Lower is better: Z_T (0) < Z (1) < Z[1/2] (2) < other Q (3), then lcmden, maxden."""
    if rec["is_zt"]:
        tier = 0
    elif rec["is_int"]:
        tier = 1
    elif rec["ring"] == "Z[1/2]":
        tier = 2
    else:
        tier = 3
    return (tier, int(rec["lcmden"]), int(rec["maxden"]))


def scheme_sort_key(rec: Dict[str, Any]) -> Tuple[Any, ...]:
    return (int(rec["rank"]), ring_priority(rec), int(rec["nnz"]), rec["file"])


def inspect_candidate(args: Tuple[str, int, str, Optional[str]]) -> Optional[Dict[str, Any]]:
    op, n, rel_path, fmm_bin = args
    full_path = TOPIC_ROOT / rel_path
    raw = full_path.read_bytes()
    text = raw.decode("utf-8")

    # Skip finite-field-only schemes
    if any(l.strip() in ("# field=F2", "# field=F3") for l in text.splitlines()):
        return None

    # Verify tensor equality: fast Rust binary when available, pure-Python fallback otherwise
    if fmm_bin:
        proc = subprocess.run(
            [fmm_bin, "verify-struct", op, str(n), str(full_path)],
            capture_output=True,
            text=True,
            check=False,
        )
        if proc.returncode != 0 or " mismatches=0 " not in proc.stdout:
            return None
        m_naive = re.search(r"\bnaive=(\d+)\b", proc.stdout)
        naive = int(m_naive.group(1)) if m_naive else len(verifier.build_tensor(op, n))
        # Parse terms in Python for exact ring/is_zt/maxabs/nnz classification
        terms, _ = verifier.parse_scheme(text, op, n)
        nnz = 0
        maxden = 1
        lcmden = 1
        maxabs = Fraction(0)
        is_zt = True
        for u, v, w in terms:
            for vec in (u, v, w):
                for val in vec:
                    if not val:
                        continue
                    nnz += 1
                    d = val.denominator
                    if d > maxden:
                        maxden = d
                    if d != 1:
                        lcmden = math.lcm(lcmden, d)
                        is_zt = False
                    elif abs(val.numerator) != 1:
                        is_zt = False
                    av = abs(val)
                    if av > maxabs:
                        maxabs = av
        return {
            "op": op,
            "n": n,
            "file": rel_path,
            "rank": len(terms),
            "naive": naive,
            "nnz": nnz,
            "is_zt": is_zt,
            "is_int": lcmden == 1,
            "maxden": maxden,
            "lcmden": lcmden,
            "maxabs": str(maxabs),
            "ring": verifier.classify_ring(is_zt, lcmden),
            "sha256": hashlib.sha256(raw).hexdigest(),
        }

    res = verifier.verify_scheme(op, n, full_path)
    if res["mismatches"] != 0:
        return None
    res["file"] = rel_path
    res.pop("mismatches", None)
    return res


def format_flip_cpd(terms: List[Tuple[List[Fraction], List[Fraction], List[Fraction]]]) -> str:
    """Render exact scheme in ISSAC '26 flip-cpd text format (`m1 = (...)(...)`, `c1 = ...`)."""
    def fmt_lin(vec: List[Fraction], var: str) -> str:
        parts: List[str] = []
        for idx, val in enumerate(vec, start=1):
            if val == 0:
                continue
            neg = val < 0
            av = -val if neg else val
            coef = "" if av == 1 else (f"{av.numerator}" if av.denominator == 1 else f"{av.numerator}/{av.denominator}")
            atom = f"{coef}{var}{idx}"
            if not parts:
                parts.append(f"-{atom}" if neg else atom)
            else:
                parts.append(f" - {atom}" if neg else f" + {atom}")
        return "".join(parts) if parts else "0"

    lines: List[str] = []
    for r, (u, v, _) in enumerate(terms, start=1):
        lines.append(f"m{r} = ({fmt_lin(u, 'a')})({fmt_lin(v, 'b')})")
    if terms:
        out_dim = len(terms[0][2])
        for g in range(out_dim):
            vec = [t[2][g] for t in terms]
            lines.append(f"c{g + 1} = {fmt_lin(vec, 'm')}")
    return "\n".join(lines) + "\n"


def compact_ring_label(ring: str) -> str:
    if ring == "Z_T":
        return "Z_T"
    if ring == "Z":
        return "Z"
    if ring == "Z[1/2]":
        return "Z[1/2]"
    return "Q"


def render_scorecard(
    entries_map: Dict[Tuple[str, int], Dict[str, Any]],
    issac: Dict[str, Any],
    *,
    version: Optional[str],
    generated_at: str,
    git_sha: str,
    total_scanned: int,
    link_prefix: str,
    is_snapshot: bool,
) -> str:
    ns_present = sorted({n for (_, n) in entries_map})
    min_n = min(ns_present) if ns_present else 4
    max_n = max(ns_present) if ns_present else 10
    ns_cols = list(range(min_n, max_n + 1))

    issac_entries = issac.get("entries", {})
    n_covered = len(entries_map)
    n_zt = sum(1 for e in entries_map.values() if e["best_overall"]["is_zt"])
    n_int = sum(1 for e in entries_map.values() if e["best_overall"]["is_int"])
    n_new_ge6 = sum(1 for (_, n) in entries_map if n >= 6)

    improved_vs_issac_best = 0
    improved_vs_issac_z = 0
    for (fmt, n), e in entries_map.items():
        ie = issac_entries.get(f"{fmt}{n}")
        if not ie:
            continue
        if ie["best_rank"] is not None and e["best_overall"]["rank"] < ie["best_rank"]:
            improved_vs_issac_best += 1
        if ie["z_rank"] is not None and e.get("best_int") and e["best_int"]["rank"] < ie["z_rank"]:
            improved_vs_issac_z += 1

    # Check isomorphic twins for any asymmetry
    iso_notes: List[str] = []
    for n in ns_cols:
        for a, b in ISO_PAIRS:
            ea, eb = entries_map.get((a, n)), entries_map.get((b, n))
            if ea and eb:
                ra, rb = ea["best_overall"]["rank"], eb["best_overall"]["rank"]
                if ra != rb:
                    iso_notes.append(f"- `{a}{n}` (r={ra}) vs `{b}{n}` (r={rb}): exact isomorphic pair differs; sync recommended.")
            elif ea and not eb:
                iso_notes.append(f"- `{a}{n}` (r={ea['best_overall']['rank']}) present without isomorphic twin `{b}{n}`.")
            elif eb and not ea:
                iso_notes.append(f"- `{b}{n}` (r={eb['best_overall']['rank']}) present without isomorphic twin `{a}{n}`.")

    def rel_link(file_path: str) -> str:
        return f"{link_prefix}{file_path}"

    title = (
        f"# Structured Matrix Multiplication Schemes Catalog ({version})"
        if version
        else "# Structured Matrix Multiplication Schemes — Live Scorecard"
    )
    lines: List[str] = [
        title,
        "",
        "Exact characteristic-0 bilinear decompositions for the 19 structured $n \\times n$ matrix multiplication",
        "formats of Khoruzhii, Gelß, Pokutta (ISSAC '26, [`khoruzhii/flip-cpd`](https://github.com/khoruzhii/flip-cpd),",
        f"commit `{issac['commit'][:8]}`), extended across $n = {min_n}..{max_n}$.",
        "",
        f"- **Generated (UTC):** `{generated_at}`" + (f" (git `{git_sha}`)" if not is_snapshot else f" (source commit `{git_sha}`)"),
        f"- **Verified candidate files scanned:** `{total_scanned}` (every winning entry independently verified with `mismatches = 0` over $\\mathbb{{Q}}$)",
        f"- **Covered `(format, n)` cells:** `{n_covered}` (`{n_new_ge6}` cells at $n \\ge 6$, outside ISSAC '26's $n \\le 5$ scope)",
        f"- **Coefficient rings (overall best):** `{n_zt}` pure ternary $\\mathbb{{Z}}_T = \\{{-1,0,1\\}}$, `{n_int}` integer $\\mathbb{{Z}}$, `{n_covered - n_int}` rational $\\mathbb{{Q}}$",
        f"- **Improvements over ISSAC '26 ($n = 4, 5$):** `{improved_vs_issac_best}` overall rank improvements; `{improved_vs_issac_z}` integer ($\\mathbb{{Z}}$) rank improvements",
        "",
    ]

    if iso_notes:
        lines.append("> [!NOTE]")
        lines.append("> Isomorphic-pair consistency check (`uu ≅ ut`, `ug ≅ gt`):")
        for note in iso_notes:
            lines.append(f"> {note}")
        lines.append("")

    # Section 1: Exact definitions of all 19 types
    lines.extend([
        "## 1. Format Definitions (19 Structured Types)",
        "",
        "Matrix parameterizations ($n \\times n$, with $T_n = n(n+1)/2$, $K_n = n(n-1)/2$):",
        "`g` general ($n^2$), `u` upper triangular ($T_n$), `l` lower triangular ($T_n$),",
        "`s` symmetric $A^T=A$ ($T_n$), `w` skew-off-diagonal + free diagonal ($T_n$), `k` skew-symmetric $A^T=-A$ ($K_n$).",
        "Exact characteristic-0 tensor isomorphisms: **`uu ≅ ut`** (mode $0 \\leftrightarrow 2$ swap) and **`ug ≅ gt`** (cyclic mode permutation),",
        "giving **17 distinct non-isomorphic tensors** per $n$. Over $\\mathbb{F}_2$ (where $-1 = +1$), `ss/sw/ww`, `st/wt`, `us/uw`, and `sg/wg` collapse to the same tensor.",
        "",
        "| Code | Group | Bilinear Map | Mode Dims | Notes / Isomorphisms |",
        "|------|-------|--------------|-----------|----------------------|",
    ])
    for spec in TYPE_SPECS:
        lines.append(f"| `{spec['fmt']}` | {spec['group']} | `{spec['formula']}` | `{spec['dims']}` | {spec['iso']} |")
    lines.append("")

    # Section 2: Compact 19 x n overview matrix
    lines.extend([
        f"## 2. Overview Matrix (19 Formats × $n = {min_n}..{max_n}$)",
        "",
        "Each cell shows **`best_rank` (`ring`)**, followed by `/ best_int` when an integer/$\\mathbb{Z}_T$ scheme exists at a higher rank.",
        "For $n = 4, 5$, `▼Δ` marks a strict improvement over the ISSAC '26 best rank (or `▼Δ_Z` over ISSAC '26 integer rank).",
        "",
    ])
    header = "| Format | ISSAC n=4 | ISSAC n=5 | " + " | ".join(f"n = {n}" for n in ns_cols) + " |"
    sep = "|---|---:|---:|" + "|".join("---" for _ in ns_cols) + "|"
    lines.append(header)
    lines.append(sep)

    for spec in TYPE_SPECS:
        fmt = spec["fmt"]
        row = [f"**`{fmt}`**"]
        for in_n in (4, 5):
            ie = issac_entries.get(f"{fmt}{in_n}")
            if not ie:
                row.append("—")
            else:
                z_r, q_r = ie["z_rank"], ie["q_rank"]
                if q_r is not None and (z_r is None or q_r < z_r):
                    row.append(f"{q_r} Q / {z_r} Z" if z_r else f"{q_r} Q")
                elif z_r is not None:
                    row.append(f"{z_r} Z")
                else:
                    row.append("—")
        for n in ns_cols:
            e = entries_map.get((fmt, n))
            if not e:
                row.append("—")
                continue
            bo = e["best_overall"]
            bi = e.get("best_int")
            r_lbl = compact_ring_label(bo["ring"])
            cell = f"[**{bo['rank']}** `{r_lbl}`]({rel_link(bo['file'])})"
            if bi and bi["file"] != bo["file"]:
                i_lbl = compact_ring_label(bi["ring"])
                cell += f" / [{bi['rank']} `{i_lbl}`]({rel_link(bi['file'])})"
            ie = issac_entries.get(f"{fmt}{n}")
            if ie:
                if ie["best_rank"] is not None and bo["rank"] < ie["best_rank"]:
                    cell += f" (▼{ie['best_rank'] - bo['rank']})"
                elif ie["z_rank"] is not None and bi and bi["rank"] < ie["z_rank"]:
                    cell += f" (▼{ie['z_rank'] - bi['rank']} Z)"
            row.append(cell)
        lines.append("| " + " | ".join(row) + " |")
    lines.append("")

    # Section 3: Detailed per-n tables
    lines.append("## 3. Detailed Records by Dimension $n$")
    lines.append("")
    for n in ns_cols:
        n_rows = [(spec["fmt"], entries_map[(spec["fmt"], n)]) for spec in TYPE_SPECS if (spec["fmt"], n) in entries_map]
        if not n_rows:
            continue
        lines.append(f"### $n = {n}$ ({len(n_rows)} / 19 formats)")
        lines.append("")
        if n <= 5:
            lines.append("| Format | Naive | ISSAC '26 (Best / Z) | Best Overall | Ring | NNZ | Best Integer / Z_T | Ring | NNZ | Δ vs ISSAC |")
            lines.append("|---|---:|---:|---:|---|---:|---:|---|---:|---:|")
        else:
            lines.append("| Format | Naive | Best Overall | Ring | NNZ | Best Integer / Z_T | Ring | NNZ | Savings vs Naive |")
            lines.append("|---|---:|---:|---|---:|---:|---|---:|---:|")

        for fmt, e in n_rows:
            bo = e["best_overall"]
            bi = e.get("best_int")
            naive = e["naive"]
            bo_link = f"[**{bo['rank']}**]({rel_link(bo['file'])})"
            if bi:
                bi_link = f"[{bi['rank']}]({rel_link(bi['file'])})"
                bi_ring = f"`{bi['ring']}`"
                bi_nnz = str(bi["nnz"])
            else:
                bi_link, bi_ring, bi_nnz = "—", "—", "—"

            if n <= 5:
                ie = issac_entries.get(f"{fmt}{n}")
                if ie:
                    issac_best = ie["best_rank"]
                    issac_z = ie["z_rank"]
                    if ie["best_ring"] == "Q" and issac_z is not None:
                        issac_str = f"[{issac_best} Q]({ISSAC_GITHUB_BASE}/{ie['best_file']}) / {issac_z} Z"
                    else:
                        issac_str = f"[{issac_best} {ie['best_ring']}]({ISSAC_GITHUB_BASE}/{ie['best_file']})"
                    diffs = []
                    if issac_best is not None and bo["rank"] != issac_best:
                        diffs.append(f"{bo['rank'] - issac_best:+d}")
                    elif issac_best is not None:
                        diffs.append("0")
                    if issac_z is not None and bi and bi["rank"] < issac_z:
                        diffs.append(f"{bi['rank'] - issac_z:+d} Z")
                    delta_str = ", ".join(diffs)
                else:
                    issac_str, delta_str = "—", "new"
                lines.append(
                    f"| `{fmt}{n}` | {naive} | {issac_str} | {bo_link} | `{bo['ring']}` | {bo['nnz']} | "
                    f"{bi_link} | {bi_ring} | {bi_nnz} | {delta_str} |"
                )
            else:
                saved = naive - bo["rank"]
                pct = 100.0 * saved / naive if naive else 0.0
                lines.append(
                    f"| `{fmt}{n}` | {naive} | {bo_link} | `{bo['ring']}` | {bo['nnz']} | "
                    f"{bi_link} | {bi_ring} | {bi_nnz} | -{saved} ({pct:.1f}%) |"
                )
        lines.append("")

    # Section 4: Verification & Regeneration
    if is_snapshot:
        lines.extend([
            "## 4. Independent Exact Verification",
            "",
            "Verify every scheme file in this snapshot (SHA-256 + exact rational tensor equality over $\\mathbb{Q}$,",
            "zero third-party dependencies):",
            "",
            "```bash",
            "python3 verify.py --manifest manifest.json",
            "```",
            "",
        ])
    else:
        lines.extend([
            "## 4. Verification & Snapshot Export",
            "",
            "```bash",
            "# Rebuild manifest.json and SCORECARD.md from tracked results/",
            "python3 code/build_catalog.py",
            "",
            "# Independently verify every winning scheme in pure Python (exact Q arithmetic + SHA-256)",
            "python3 catalog/verify.py --manifest catalog/manifest.json",
            "",
            "# Export a frozen ISSAC '26-style release snapshot (e.g. for Zenodo v1.0.0)",
            "python3 code/build_catalog.py --export-dir work/tmp/catalog-v1.0.0 --version v1.0.0 --export-format both",
            "```",
            "",
        ])

    return "\n".join(lines)


def export_snapshot(
    out_dir: Path,
    entries_map: Dict[Tuple[str, int], Dict[str, Any]],
    issac: Dict[str, Any],
    *,
    version: str,
    generated_at: str,
    git_sha: str,
    total_scanned: int,
    export_format: str,
) -> None:
    if out_dir.exists():
        shutil.rmtree(out_dir)
    schemes_dir = out_dir / "schemes"
    schemes_dir.mkdir(parents=True, exist_ok=True)
    flip_dir = out_dir / "schemes_flipcpd"
    if export_format in ("flip-cpd", "both"):
        flip_dir.mkdir(parents=True, exist_ok=True)

    # Map original relative path -> exported relative path
    exported_files: Dict[Tuple[str, int, str], Tuple[str, str]] = {}
    sha_lines: List[str] = []
    snap_entries: List[Dict[str, Any]] = []
    snap_map: Dict[Tuple[str, int], Dict[str, Any]] = {}

    def export_one(fmt: str, n: int, rec: Dict[str, Any]) -> Dict[str, Any]:
        src_rel = rec["file"]
        key = (fmt, n, src_rel)
        if key not in exported_files:
            src_full = TOPIC_ROOT / src_rel
            slug = ring_slug(rec["ring"])
            if export_format == "flip-cpd":
                dst_name = f"{fmt}-{n}{n}{n}-rank{rec['rank']}-{slug}.txt"
                dst_rel = f"schemes_flipcpd/{dst_name}"
                terms, _ = verifier.parse_scheme(src_full.read_text(encoding="utf-8"), fmt, n)
                content = format_flip_cpd(terms).encode("utf-8")
                (out_dir / dst_rel).write_bytes(content)
                sha = hashlib.sha256(content).hexdigest()
                sha_lines.append(f"{sha}  {dst_rel}")
                exported_files[key] = (dst_rel, sha)
            else:
                dst_name = f"{fmt}-{n}{n}{n}-r{rec['rank']}-{slug}.scheme.txt"
                dst_rel = f"schemes/{dst_name}"
                raw = src_full.read_bytes()
                (out_dir / dst_rel).write_bytes(raw)
                sha = hashlib.sha256(raw).hexdigest()
                sha_lines.append(f"{sha}  {dst_rel}")
                exported_files[key] = (dst_rel, sha)
                if export_format == "both":
                    fc_name = f"{fmt}-{n}{n}{n}-rank{rec['rank']}-{slug}.txt"
                    fc_rel = f"schemes_flipcpd/{fc_name}"
                    terms, _ = verifier.parse_scheme(raw.decode("utf-8"), fmt, n)
                    fc_bytes = format_flip_cpd(terms).encode("utf-8")
                    (out_dir / fc_rel).write_bytes(fc_bytes)
                    fc_sha = hashlib.sha256(fc_bytes).hexdigest()
                    sha_lines.append(f"{fc_sha}  {fc_rel}")

        dst_rel, sha = exported_files[key]
        copied = dict(rec)
        copied["source_file"] = src_rel
        copied["file"] = dst_rel
        copied["sha256"] = sha
        return copied

    for (fmt, n) in sorted(entries_map, key=lambda k: (k[1], k[0])):
        e = entries_map[(fmt, n)]
        se: Dict[str, Any] = {
            "fmt": fmt,
            "n": n,
            "naive": e["naive"],
            "issac26": e["issac26"],
            "best_overall": export_one(fmt, n, e["best_overall"]),
            "best_int": export_one(fmt, n, e["best_int"]) if e.get("best_int") else None,
            "best_zt": export_one(fmt, n, e["best_zt"]) if e.get("best_zt") else None,
        }
        snap_entries.append(se)
        snap_map[(fmt, n)] = se

    manifest = {
        "schema_version": "1.0",
        "catalog_version": version,
        "path_base": "manifest_parent",
        "generated_at": generated_at,
        "source_repo": "https://github.com/hipotures/rad",
        "source_commit": git_sha,
        "export_format": export_format,
        "issac26_reference": {
            "repo": issac["source_repo"],
            "commit": issac["commit"],
            "citation": issac["citation"],
        },
        "types": TYPE_SPECS,
        "entries": snap_entries,
    }
    (out_dir / "manifest.json").write_text(json.dumps(manifest, indent=2) + "\n", encoding="utf-8")
    shutil.copy2(TOPIC_ROOT / "catalog" / "verify.py", out_dir / "verify.py")
    shutil.copy2(TOPIC_ROOT / "catalog" / "issac26_baseline.json", out_dir / "issac26_baseline.json")

    scorecard = render_scorecard(
        snap_map,
        issac,
        version=version,
        generated_at=generated_at,
        git_sha=git_sha,
        total_scanned=total_scanned,
        link_prefix="",
        is_snapshot=True,
    )
    (out_dir / "SCORECARD.md").write_text(scorecard, encoding="utf-8")
    (out_dir / "SHA256SUMS").write_text("\n".join(sorted(sha_lines)) + "\n", encoding="utf-8")

    readme = "\n".join([
        f"# Structured Matrix Multiplication Schemes Catalog — {version}",
        "",
        "Frozen, independently verified release snapshot of exact characteristic-0 bilinear",
        "decompositions for the 19 structured $n \\times n$ matrix multiplication formats",
        "(ISSAC '26 `flip-cpd` convention).",
        "",
        "## Contents",
        "",
        "- `SCORECARD.md` — human-readable summary tables comparing all records against naive bounds and ISSAC '26.",
        "- `manifest.json` — machine-readable metadata (`rank`, `ring`, `nnz`, `maxden`, `lcmden`, `sha256`).",
        "- `schemes/` — winning decompositions in compact `fmm` format (ternary `+/-/0` or rational `|`-separated).",
        ("- `schemes_flipcpd/` — identical winning decompositions in ISSAC '26 `flip-cpd` (`m1 = (...)(...)`, `c1 = ...`) text format." if export_format in ("flip-cpd", "both") else ""),
        "- `verify.py` — standalone Python 3 exact rational verifier (standard library only, zero external dependencies).",
        "- `SHA256SUMS` — cryptographic checksums of all exported scheme files.",
        "",
        "## Verify All Schemes",
        "",
        "```bash",
        "python3 verify.py --manifest manifest.json",
        "```",
        "",
    ])
    (out_dir / "README.md").write_text(readme.replace("\n\n\n", "\n\n"), encoding="utf-8")


def main(argv: Sequence[str]) -> int:
    ap = argparse.ArgumentParser(description="Build structured MM catalog manifest and SCORECARD.md.")
    ap.add_argument("--dirs", nargs="+", default=DEFAULT_RESULT_DIRS, help="Result directories to scan (relative to topic root)")
    ap.add_argument("--fmm", default=DEFAULT_FMM_BIN, help="Path to fmm binary (relative to topic root); falls back to pure Python if missing")
    ap.add_argument("--workers", type=int, default=min(8, os.cpu_count() or 1), help="Parallel verification workers")
    ap.add_argument("--export-dir", type=Path, help="Optional directory for a clean ISSAC '26-style frozen snapshot export")
    ap.add_argument("--version", default="v1.0.0", help="Snapshot version label (used with --export-dir)")
    ap.add_argument("--export-format", choices=("fmm", "flip-cpd", "both"), default="fmm", help="Scheme file format in --export-dir")
    ap.add_argument("--no-write-live", action="store_true", help="Do not overwrite catalog/manifest.json and catalog/SCORECARD.md")
    args = ap.parse_args(argv)

    fmm_path = TOPIC_ROOT / args.fmm
    fmm_bin: Optional[str] = str(fmm_path) if fmm_path.is_file() and os.access(fmm_path, os.X_OK) else None

    issac_path = TOPIC_ROOT / "catalog" / "issac26_baseline.json"
    issac = json.loads(issac_path.read_text(encoding="utf-8"))
    issac_entries = issac.get("entries", {})

    jobs: List[Tuple[str, int, str, Optional[str]]] = []
    for d in args.dirs:
        pdir = TOPIC_ROOT / d
        if not pdir.is_dir():
            continue
        for p in sorted(pdir.glob("*.scheme.txt")):
            m = FILENAME_RE.match(p.name)
            if not m:
                continue
            op, n_str, _, _ = m.groups()
            if op not in VALID_OPS:
                continue
            rel = p.relative_to(TOPIC_ROOT).as_posix()
            jobs.append((op, int(n_str), rel, fmm_bin))

    verified: List[Dict[str, Any]] = []
    with concurrent.futures.ProcessPoolExecutor(max_workers=max(1, args.workers)) as ex:
        for res in ex.map(inspect_candidate, jobs):
            if res is not None:
                verified.append(res)

    grouped: Dict[Tuple[str, int], List[Dict[str, Any]]] = defaultdict(list)
    for rec in verified:
        grouped[(rec["op"], int(rec["n"]))].append(rec)

    entries_map: Dict[Tuple[str, int], Dict[str, Any]] = {}
    entries_list: List[Dict[str, Any]] = []
    for (fmt, n) in sorted(grouped, key=lambda k: (k[1], k[0])):
        cands = sorted(grouped[(fmt, n)], key=scheme_sort_key)
        best_overall = cands[0]
        int_cands = [c for c in cands if c["is_int"]]
        zt_cands = [c for c in cands if c["is_zt"]]
        ie = issac_entries.get(f"{fmt}{n}")
        entry = {
            "fmt": fmt,
            "n": n,
            "naive": best_overall["naive"],
            "issac26": {
                "best_rank": ie["best_rank"],
                "best_ring": ie["best_ring"],
                "z_rank": ie["z_rank"],
                "q_rank": ie["q_rank"],
                "best_file": ie["best_file"],
            } if ie else None,
            "best_overall": best_overall,
            "best_int": int_cands[0] if int_cands else None,
            "best_zt": zt_cands[0] if zt_cands else None,
        }
        entries_map[(fmt, n)] = entry
        entries_list.append(entry)

    generated_at = datetime.now(timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ")
    git_sha = git_head_sha()

    if not args.no_write_live:
        live_manifest = {
            "schema_version": "1.0",
            "path_base": "topic_root",
            "generated_at": generated_at,
            "source_commit": git_sha,
            "verified_candidates": len(verified),
            "issac26_reference": {
                "repo": issac["source_repo"],
                "commit": issac["commit"],
                "citation": issac["citation"],
            },
            "types": TYPE_SPECS,
            "entries": entries_list,
        }
        (TOPIC_ROOT / "catalog" / "manifest.json").write_text(
            json.dumps(live_manifest, indent=2) + "\n", encoding="utf-8"
        )
        scorecard = render_scorecard(
            entries_map,
            issac,
            version=None,
            generated_at=generated_at,
            git_sha=git_sha,
            total_scanned=len(verified),
            link_prefix="../",
            is_snapshot=False,
        )
        (TOPIC_ROOT / "catalog" / "SCORECARD.md").write_text(scorecard, encoding="utf-8")
        print(
            f"Built live catalog: {len(verified)}/{len(jobs)} verified candidates -> "
            f"{len(entries_list)} (fmt, n) entries in catalog/manifest.json and catalog/SCORECARD.md"
        )

    if args.export_dir:
        out_dir = args.export_dir if args.export_dir.is_absolute() else (TOPIC_ROOT / args.export_dir)
        export_snapshot(
            out_dir,
            entries_map,
            issac,
            version=args.version,
            generated_at=generated_at,
            git_sha=git_sha,
            total_scanned=len(verified),
            export_format=args.export_format,
        )
        print(f"Exported clean snapshot ({args.version}, format={args.export_format}) to {out_dir}")

    return 0


if __name__ == "__main__":
    raise SystemExit(main(sys.argv[1:]))
