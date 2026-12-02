#!/usr/bin/env python3
"""Deterministic frozen-snapshot exporter for the structured MM scheme catalog.

For the live index updated after every GPU cycle, see `../SCORECARD.md`,
`../rank-catalog.json`, and `code/build_scorecard.py`.

This tool scans tracked result directories for exact characteristic-0 structured
matrix multiplication schemes across the 19 ISSAC '26 (`khoruzhii/flip-cpd`)
formats, verifies every candidate with `fmm verify-struct` (or pure-Python
fallback via `catalog/verify.py`), selects the winning overall, integer (`Z`),
and ternary (`Z_T`) schemes per `(fmt, n)`, and exports a clean, self-contained
ISSAC '26-style release snapshot containing only the winning schemes, standalone
`verify.py`, `manifest.json`, `SCORECARD.md`, `SHA256SUMS`, and `README.md`
(suitable for versioned Zenodo / GitHub releases: v1.0.0, v1.1.0, ...).

Usage:
  python3 code/build_catalog.py --export-dir work/tmp/catalog-v1.0.0 --version v1.0.0
  python3 code/build_catalog.py --export-dir work/tmp/catalog-v1.0.0 --version v1.0.0 --export-format both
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
DEFAULT_TITLE = "Structured Matrix Multiplication Schemes Catalog (n = 4..10)"
LIVE_SCORECARD_URL = "https://github.com/hipotures/rad/blob/main/matrix-multiplication-flip-graph/SCORECARD.md"
LIVE_JSON_URL = "https://raw.githubusercontent.com/hipotures/rad/main/matrix-multiplication-flip-graph/rank-catalog.json"
LIVE_VIZ_URL = "https://hipotures.github.io/machina-visualis/bilinear/live-catalog.html"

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
    title: str = DEFAULT_TITLE,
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
                for slot in ("best_overall", "best_int", "best_zt"):
                    sa, sb = ea.get(slot), eb.get(slot)
                    if sa and sb and sa["rank"] == sb["rank"] and sa["nnz"] != sb["nnz"]:
                        iso_notes.append(
                            f"- `{a}{n}` / `{b}{n}` {slot} rank {sa['rank']}: nnz {sa['nnz']} vs {sb['nnz']} "
                            "(the sparser scheme transfers through the isomorphism)."
                        )
                    elif bool(sa) != bool(sb):
                        have, miss = (a, b) if sa else (b, a)
                        iso_notes.append(f"- `{have}{n}` has a {slot} scheme but `{miss}{n}` does not.")
            elif ea and not eb:
                iso_notes.append(f"- `{a}{n}` (r={ea['best_overall']['rank']}) present without isomorphic twin `{b}{n}`.")
            elif eb and not ea:
                iso_notes.append(f"- `{b}{n}` (r={eb['best_overall']['rank']}) present without isomorphic twin `{a}{n}`.")

    def rel_link(file_path: str) -> str:
        return f"{link_prefix}{file_path}"

    heading = (
        f"# {title} — {version}"
        if version
        else "# Structured Matrix Multiplication Schemes — Live Scorecard"
    )
    lines: List[str] = [
        heading,
        "",
        "Exact characteristic-0 bilinear decompositions for the 19 structured $n \\times n$ matrix multiplication",
        "formats of Khoruzhii, Gelß, Pokutta (ISSAC '26, [`khoruzhii/flip-cpd`](https://github.com/khoruzhii/flip-cpd),",
        f"commit `{issac['commit'][:8]}`), extended across $n = {min_n}..{max_n}$.",
        "",
        f"- **Generated (UTC):** `{generated_at}`" + (f" (git `{git_sha}`)" if not is_snapshot else f" (source commit `{git_sha}`)"),
        f"- **Verified candidate files scanned:** `{total_scanned}` (every winning entry independently verified with `mismatches = 0` over $\\mathbb{{Q}}$)",
        f"- **Covered `(format, n)` cells:** `{n_covered}` (`{n_new_ge6}` cells at $n \\ge 6$, outside ISSAC '26's $n \\le 5$ scope)",
        f"- **Coefficient rings (overall best):** `{n_zt}` pure ternary $\\mathbb{{Z}}_T = \\{{-1,0,1\\}}$, `{n_int - n_zt}` other integer $\\mathbb{{Z}}$, `{n_covered - n_int}` with denominators ($\\mathbb{{Z}}[1/d] \\subset \\mathbb{{Q}}$)",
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
        "Exact characteristic-0 tensor isomorphisms: **`uu ≅ ut`** (mode $0 \\leftrightarrow 2$ swap) and **`ug ≅ gt`** (also the mode $0 \\leftrightarrow 2$ swap; schemes obtained from their twin by this swap carry `isotwin` in `source_file`),",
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

    # Section 3: comparison with literature and block/peeling baselines
    if any(e.get("baseline") for e in entries_map.values()):
        lines.extend(render_baseline_section(entries_map, link_prefix, ns_cols))

    # Section 4: Detailed per-n tables
    lines.append("## 4. Detailed Records by Dimension $n$")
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
            "## 5. Independent Exact Verification",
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
            "## 5. Verification & Snapshot Export",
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


def load_baselines(path: Path) -> Dict[Tuple[str, int], Dict[str, Any]]:
    data = json.loads(path.read_text(encoding="utf-8"))
    return {(e["fmt"], int(e["n"])): e for e in data["entries"]}


def load_claims(path: Path) -> Dict[Tuple[str, int], List[Dict[str, Any]]]:
    out: Dict[Tuple[str, int], List[Dict[str, Any]]] = defaultdict(list)
    if path.is_file():
        for c in json.loads(path.read_text(encoding="utf-8"))["claims"]:
            out[(c["fmt"], int(c["n"]))].append(c)
    return out


def classify_rank(ours: Optional[int], base: Optional[int]) -> str:
    if ours is None or base is None:
        return "n/a"
    if ours < base:
        return "below"
    if ours == base:
        return "equal"
    return "above"


def baseline_record(
    baselines: Dict[Tuple[str, int], Dict[str, Any]],
    claims: Dict[Tuple[str, int], List[Dict[str, Any]]],
    fmt: str,
    n: int,
    se: Dict[str, Any],
) -> Optional[Dict[str, Any]]:
    b = baselines.get((fmt, n))
    if b is None:
        return None
    oq = int(se["best_overall"]["rank"])
    oz = int(se["best_int"]["rank"]) if se.get("best_int") else None
    cl = claims.get((fmt, n), [])
    char0 = [c for c in cl if c.get("char0", True)]
    return {
        "Q": b["baseline_Q"],
        "Z": b["baseline_Z"],
        "construction_Q": b["how_Q"],
        "construction_Z": b["how_Z"],
        "delta_Q": oq - b["baseline_Q"],
        "delta_Z": (oz - b["baseline_Z"]) if oz is not None else None,
        "status_Q": classify_rank(oq, b["baseline_Q"]),
        "status_Z": classify_rank(oz, b["baseline_Z"]),
        "announced_claims_without_files": [
            {k: c.get(k) for k in ("rank", "ring", "char0", "source_short", "source", "status")} for c in cl
        ],
        "below_all_announced_char0_claims": (all(oq < c["rank"] for c in char0) if char0 else None),
    }


def baseline_stats(entries_map: Dict[Tuple[str, int], Dict[str, Any]]) -> Dict[str, Any]:
    rows = [(k, e["baseline"]) for k, e in sorted(entries_map.items(), key=lambda kv: (kv[0][1], kv[0][0])) if e.get("baseline")]
    cnt_q: Dict[str, int] = defaultdict(int)
    cnt_z: Dict[str, int] = defaultdict(int)
    for _, b in rows:
        cnt_q[b["status_Q"]] += 1
        cnt_z[b["status_Z"]] += 1
    return {
        "cells": len(rows),
        "Q": dict(cnt_q),
        "Z": dict(cnt_z),
        "below_Q_and_Z": sum(1 for _, b in rows if b["status_Q"] == "below" and b["status_Z"] == "below"),
        "below_any": sum(1 for _, b in rows if "below" in (b["status_Q"], b["status_Z"])),
        "not_below_Q": [f"{f}{n}" for (f, n), b in rows if b["status_Q"] != "below"],
        "not_below_Z": [f"{f}{n}" for (f, n), b in rows if b["status_Z"] not in ("below",)],
    }


def render_baseline_section(entries_map: Dict[Tuple[str, int], Dict[str, Any]], link_prefix: str, ns_cols: List[int]) -> List[str]:
    stats = baseline_stats(entries_map)
    lines = [
        "## 3. Best Known / Block Baseline Comparison",
        "",
        "**Best known / block baseline** = the smallest rank obtainable *without any scheme of this catalog*:",
        "the published ISSAC '26 value ($n \\le 5$), the naive algorithm, general $n \\times n \\times n$ multiplication",
        "(Lille catalog / Perminov), and recursive $2 \\times 2$ block splits $n = a + b$ (every $a$, including peeling",
        "$(n-1) + 1$) whose block products are bounded by these values, by best known general $\\langle p,q,r \\rangle$",
        "ranks, and by explicit structured matrix-vector constructions. Values are computed separately over",
        "$\\mathbb{Q}$ and over $\\mathbb{Z}$ (file `baselines/structured_baselines.json`, generator `code/compute_baselines.py`",
        "in `hipotures/rad`). Ranks announced in text without a published scheme file are shown in *italics* and are",
        "not part of the baseline.",
        "",
        "Status: `below` = strictly below the baseline, `equal` = matches it, `above` = above it (Q: best scheme of",
        "this catalog over any ring vs the rational baseline; Z: best integer scheme vs the integer baseline).",
        "",
        f"- **Cells:** `{stats['cells']}`; over $\\mathbb{{Q}}$: `{stats['Q'].get('below', 0)}` below, "
        f"`{stats['Q'].get('equal', 0)}` equal, `{stats['Q'].get('above', 0)}` above; over $\\mathbb{{Z}}$: "
        f"`{stats['Z'].get('below', 0)}` below, `{stats['Z'].get('equal', 0)}` equal, `{stats['Z'].get('above', 0)}` above, "
        f"`{stats['Z'].get('n/a', 0)}` without an integer scheme.",
        "",
        "| Cell | Naive (nnz) | ISSAC '26 / Lit. | Best Known / Block Baseline (Q / Z) | Ours (Overall + Ring) | Ours (Z / Z_T) | Δ vs Baseline (Q / Z) | Status (Q / Z) |",
        "|---|---:|---|---:|---|---|---:|---|",
    ]
    order = {spec["fmt"]: i for i, spec in enumerate(TYPE_SPECS)}
    for (fmt, n) in sorted(entries_map, key=lambda k: (k[1], order[k[0]])):
        e = entries_map[(fmt, n)]
        b = e.get("baseline")
        if not b:
            continue
        ie = e.get("issac26")
        lit: List[str] = []
        if ie:
            z_r, q_r = ie.get("z_rank"), ie.get("q_rank")
            if q_r is not None and (z_r is None or q_r < z_r):
                lit.append(f"{q_r} Q / {z_r} Z" if z_r is not None else f"{q_r} Q")
            elif z_r is not None:
                lit.append(f"{z_r} Z")
        for c in b["announced_claims_without_files"]:
            lit.append(f"*{c['rank']} {c['ring']} ({c['source_short']}, no file)*")
        bo, bi, bz = e["best_overall"], e.get("best_int"), e.get("best_zt")
        ours = f"[**{bo['rank']}**]({link_prefix}{bo['file']}) `{bo['ring']}`"
        if bi:
            oz = f"[{bi['rank']}]({link_prefix}{bi['file']}) `{bi['ring']}`"
            if bz and bz["rank"] != bi["rank"]:
                oz += f" / [{bz['rank']}]({link_prefix}{bz['file']}) `Z_T`"
        else:
            oz = "—"
        dz = f"{b['delta_Z']:+d}" if b["delta_Z"] is not None else "—"
        lines.append(
            f"| `{fmt}{n}` | {e['naive']} | {'; '.join(lit) if lit else '—'} | {b['Q']} / {b['Z']} | {ours} | {oz} | "
            f"{b['delta_Q']:+d} / {dz} | {b['status_Q']} / {b['status_Z']} |"
        )
    lines.append("")
    return lines


def render_readme(
    *,
    title: str,
    version: str,
    generated_at: str,
    git_sha: str,
    issac: Dict[str, Any],
    export_format: str,
    n_entries: int,
    n_files: int,
    stats: Optional[Dict[str, Any]],
) -> str:
    L: List[str] = [
        f"# {title} — {version}",
        "",
        "Frozen, independently verified snapshot of exact characteristic-0 bilinear algorithms (tensor rank upper",
        "bounds) for the 19 structured $n \\times n$ matrix multiplication formats defined by Khoruzhii, Gelß and",
        "Pokutta (ISSAC 2026), extended from the published range $n \\le 5$ to $n = 4..10$.",
        "",
        f"- **Entries:** `{n_entries}` `(format, n)` cells; `{n_files}` scheme files (every file listed in `SHA256SUMS`).",
        f"- **Generated (UTC):** `{generated_at}` from source commit `{git_sha}` of `hipotures/rad`.",
        "- **Reference catalog:** ISSAC '26 `khoruzhii/flip-cpd` `data/schemes_paper` at commit "
        f"`{issac['commit'][:8]}` ($n = 2..5$).",
    ]
    if stats:
        L += [
            f"- **Against the best known / block baseline** (no scheme of this catalog used): over $\\mathbb{{Q}}$ "
            f"`{stats['Q'].get('below', 0)}` cells strictly below, `{stats['Q'].get('equal', 0)}` equal, "
            f"`{stats['Q'].get('above', 0)}` above; over $\\mathbb{{Z}}$ `{stats['Z'].get('below', 0)}` below, "
            f"`{stats['Z'].get('equal', 0)}` equal, `{stats['Z'].get('above', 0)}` above "
            "(see `SCORECARD.md`, section 3).",
        ]
    L += [
        "",
        "## Formats",
        "",
        "Matrix classes ($T_n = n(n+1)/2$, $K_n = n(n-1)/2$ free parameters): `g` general ($n^2$),",
        "`u` upper triangular ($T_n$), `l` lower triangular ($T_n$), `s` symmetric ($T_n$), `k` skew-symmetric",
        "($K_n$, zero diagonal), `w` skew-symmetric off-diagonal part with a free diagonal ($T_n$).",
        "`XY` is the bilinear map $(X, Y) \\mapsto XY$ with full $n \\times n$ output; `Xt` is",
        "$(X_1, X_2) \\mapsto \\mathrm{triu}(X_1 X_2^T)$ with two independent inputs of class `X` and the upper triangle",
        "(including the diagonal) as output; `uu` is the upper triangular algebra $(U_1, U_2) \\mapsto U_1 U_2$.",
        "All maps are bilinear in two independent inputs; quadratic maps such as $A \\mapsto AA^T$ are a different model.",
        "",
        "| Code | Group | Bilinear map | Mode dimensions (A x B x C) | Notes |",
        "|---|---|---|---|---|",
    ]
    for spec in TYPE_SPECS:
        L.append(f"| `{spec['fmt']}` | {spec['group']} | `{spec['formula']}` | `{spec['dims']}` | {spec['iso']} |")
    L += [
        "",
        "Exact isomorphisms over every ring: `uu ≅ ut` and `ug ≅ gt` (so 17 distinct tensors per $n$).",
        "Over $\\mathbb{F}_2$ several pairs coincide (`st/wt`, `us/uw`, `sg/wg`, `ss/sw/ww`); this catalog is",
        "characteristic 0 only.",
        "",
        "## Contents",
        "",
        "- `SCORECARD.md` — tables: overview, comparison with ISSAC '26 and with the best known / block baseline, per-$n$ records.",
        "- `manifest.json` — machine-readable metadata per cell (`best_overall`, `best_int`, `best_zt`: rank, ring,",
        "  `nnz`, `maxden`, `lcmden`, file paths, SHA-256; `baseline`: Q/Z baseline, construction, status).",
        "- `schemes/` — schemes in the `fmm` text format (one term per line: three factor vectors, ternary `+ - 0`",
        "  strings or `|`-separated comma lists of exact fractions; header lines start with `#`).",
    ]
    if export_format in ("flip-cpd", "both"):
        L.append("- `schemes_flipcpd/` — the same schemes in the ISSAC '26 `flip-cpd` text format (`m1 = (a1 + a2)(b3)`, `c1 = m1 - m2`).")
    L += [
        "- `verify.py` — standalone exact verifier (Python 3 standard library only); builds every tensor from the matrix",
        "  definitions and checks every scheme file over $\\mathbb{Q}$ together with its SHA-256.",
        "- `issac26_baseline.json` — ISSAC '26 reference ranks (read from the scheme file names of `flip-cpd`).",
        "- `baselines/` — `structured_baselines.json` (literature-only baselines over Q and Z with their constructions),",
        "  `general_mm_ranks.json` (best known general ranks $\\langle a,b,c\\rangle$, $a,b,c \\le 10$, with source commits),",
        "  `announced_claims.json` (ranks announced without scheme files; annotation only).",
        "- `SHA256SUMS`, `CITATION.cff`, `LICENSE`.",
        "",
        "## Verify",
        "",
        "```bash",
        "python3 verify.py --manifest manifest.json      # exact rational check + SHA-256 of every scheme file",
        "sha256sum -c SHA256SUMS                          # integrity only",
        "python3 verify.py <format> <n> <scheme file>      # one file, either text format",
        "```",
        "",
        "## Rings",
        "",
        "`Z_T` = coefficients in $\\{-1, 0, 1\\}$; `Z` = integers; `Z[1/p]` = denominators are powers of the listed",
        "primes; `Q` = general rationals. Every scheme is exact (no approximation) and is valid over every field",
        "of characteristic 0, and over every commutative ring in which its denominators are invertible.",
        "",
        "## Versioning",
        "",
        f"- `{version}` is a frozen snapshot: its files, ranks and checksums do not change.",
        "- Improvements are released as `v1.1.0`, `v1.2.0`, ... under the same Zenodo Concept DOI (which always",
        "  resolves to the latest version); cite the Version DOI of the snapshot you used.",
        "- Between releases the catalog is updated continuously:",
        f"  - live scorecard: <{LIVE_SCORECARD_URL}>",
        f"  - live machine-readable feed: <{LIVE_JSON_URL}>",
        f"  - interactive live catalog (Machina Visualis): <{LIVE_VIZ_URL}>",
        "",
        "## Citation",
        "",
        "See `CITATION.cff`. The formats and the $n \\le 5$ reference values are those of",
        "K. Khoruzhii, P. Gelß, S. Pokutta, *Faster Algorithms for Structured Matrix Multiplication via Flip Graph",
        "Search*, ISSAC 2026, doi:10.1145/3815436.3815455, arXiv:2511.10786; please cite it as well.",
        "Related preprints with Lean certificates for part of these entries:",
        "*Bilinear algorithms for structured 6×6 matrix products* (doi:10.5281/zenodo.24662710) and",
        "*Bilinear algorithms for structured matrix products of sizes 4 to 10* (doi:10.5281/zenodo.24688884).",
        "",
        "## License",
        "",
        "MIT (see `LICENSE`), with the MIT notice of `khoruzhii/flip-cpd` for the format definitions, the `flip-cpd`",
        "text format and the reference ranks.",
        "",
    ]
    return "\n".join(L)


def render_citation(*, title: str, version: str, generated_at: str) -> str:
    date = generated_at[:10]
    return "\n".join([
        "cff-version: 1.2.0",
        'message: "If you use these schemes, please cite this catalog (the Version DOI of the snapshot you used) and the ISSAC 2026 paper that defines the formats."',
        f'title: "{title}"',
        "type: dataset",
        f'version: "{version}"',
        f'date-released: "{date}"  # set to the actual release date at publication',
        "# doi: assigned by Zenodo at release (Version DOI; the Concept DOI covers all versions)",
        "authors:",
        '  - family-names: "Marszałek"',
        '    given-names: "Andrzej"',
        '    affiliation: "Independent Researcher"',
        '    orcid: "https://orcid.org/0009-0006-6148-2965"',
        "license: MIT",
        'repository-code: "https://github.com/hipotures/structured-mm-catalog"  # planned release repository',
        f'url: "{LIVE_VIZ_URL}"',
        "keywords:",
        "  - matrix multiplication",
        "  - structured matrices",
        "  - bilinear algorithms",
        "  - tensor rank",
        "  - triangular matrices",
        "  - symmetric matrices",
        "  - skew-symmetric matrices",
        "  - flip graphs",
        "abstract: >-",
        "  Exact characteristic-0 bilinear algorithms (tensor rank upper bounds) for the 19",
        "  structured n x n matrix multiplication formats of Khoruzhii, Gelss and Pokutta",
        "  (ISSAC 2026) for n = 4..10, each with an independent exact verifier, SHA-256",
        "  checksums, and a comparison against published values and block/peeling baselines.",
        "references:",
        "  - type: conference-paper",
        '    title: "Faster Algorithms for Structured Matrix Multiplication via Flip Graph Search"',
        "    authors:",
        '      - family-names: "Khoruzhii"',
        '        given-names: "Kirill"',
        '      - family-names: "Gelß"',
        '        given-names: "Patrick"',
        '      - family-names: "Pokutta"',
        '        given-names: "Sebastian"',
        "    year: 2026",
        '    collection-title: "Proceedings of the 2026 International Symposium on Symbolic and Algebraic Computation (ISSAC \'26)"',
        '    doi: "10.1145/3815436.3815455"',
        "    identifiers:",
        "      - type: other",
        '        value: "arXiv:2511.10786"',
        "  - type: software",
        '    title: "flip-cpd"',
        "    authors:",
        '      - family-names: "Khoruzhii"',
        '        given-names: "Kirill"',
        '    repository-code: "https://github.com/khoruzhii/flip-cpd"',
        '    commit: "9eeb17f487f14103d7128cf290ae61535d8983b1"',
        "    license: MIT",
        "",
    ])


def render_license() -> str:
    third = (TOPIC_ROOT / "catalog" / "LICENSE-flip-cpd.txt").read_text(encoding="utf-8")
    lines = third.splitlines()
    body_start = next(i for i, l in enumerate(lines) if l.startswith("Permission is hereby granted"))
    mit_body = "\n".join(lines[body_start:]).rstrip() + "\n"
    return "\n".join([
        "MIT License",
        "",
        "Copyright (c) 2026 Andrzej Marszałek",
        "",
        mit_body,
        "-------------------------------------------------------------------------------",
        "Third-party notice",
        "",
        "The 19 structured format definitions, the flip-cpd scheme text format used in",
        "schemes_flipcpd/, and the reference ranks in issac26_baseline.json (read from",
        "the file names in data/schemes_paper at commit 9eeb17f487f14103d7128cf290ae61535d8983b1)",
        "come from khoruzhii/flip-cpd (https://github.com/khoruzhii/flip-cpd),",
        "distributed under the following license:",
        "",
        third.rstrip(),
        "",
    ])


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
    title: str = "",
    baselines: Optional[Dict[Tuple[str, int], Dict[str, Any]]] = None,
    claims: Optional[Dict[Tuple[str, int], List[Dict[str, Any]]]] = None,
) -> None:
    title = title or DEFAULT_TITLE
    claims = claims or {}
    if out_dir.exists():
        shutil.rmtree(out_dir)
    schemes_dir = out_dir / "schemes"
    schemes_dir.mkdir(parents=True, exist_ok=True)
    flip_dir = out_dir / "schemes_flipcpd"
    if export_format in ("flip-cpd", "both"):
        flip_dir.mkdir(parents=True, exist_ok=True)

    # Map (fmt, n, original relative path) -> exported file records
    exported_files: Dict[Tuple[str, int, str], Dict[str, str]] = {}
    sha_lines: List[str] = []
    snap_entries: List[Dict[str, Any]] = []
    snap_map: Dict[Tuple[str, int], Dict[str, Any]] = {}

    def export_one(fmt: str, n: int, rec: Dict[str, Any]) -> Dict[str, Any]:
        src_rel = rec["file"]
        key = (fmt, n, src_rel)
        if key not in exported_files:
            src_full = TOPIC_ROOT / src_rel
            slug = ring_slug(rec["ring"])
            info: Dict[str, str] = {}
            raw = src_full.read_bytes()
            if export_format in ("fmm", "both"):
                dst_rel = f"schemes/{fmt}-{n}{n}{n}-r{rec['rank']}-{slug}.scheme.txt"
                (out_dir / dst_rel).write_bytes(raw)
                info["file"] = dst_rel
                info["sha256"] = hashlib.sha256(raw).hexdigest()
                sha_lines.append(f"{info['sha256']}  {dst_rel}")
            if export_format in ("flip-cpd", "both"):
                fc_rel = f"schemes_flipcpd/{fmt}-{n}{n}{n}-rank{rec['rank']}-{slug}.txt"
                terms, _ = verifier.parse_scheme(raw.decode("utf-8"), fmt, n)
                fc_bytes = format_flip_cpd(terms).encode("utf-8")
                (out_dir / fc_rel).write_bytes(fc_bytes)
                fc_sha = hashlib.sha256(fc_bytes).hexdigest()
                sha_lines.append(f"{fc_sha}  {fc_rel}")
                if export_format == "flip-cpd":
                    info["file"], info["sha256"] = fc_rel, fc_sha
                else:
                    info["flipcpd_file"], info["flipcpd_sha256"] = fc_rel, fc_sha
            exported_files[key] = info

        copied = dict(rec)
        copied["source_file"] = src_rel
        copied.update(exported_files[key])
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
        if baselines is not None:
            se["baseline"] = baseline_record(baselines, claims, fmt, n, se)
        snap_entries.append(se)
        snap_map[(fmt, n)] = se

    manifest = {
        "schema_version": "1.1",
        "title": title,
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
        "baseline_reference": ({
            "file": "baselines/structured_baselines.json",
            "generator": "hipotures/rad: matrix-multiplication-flip-graph/code/compute_baselines.py",
            "model": "literature-only block/peeling/general-relaxation upper bounds over Q and Z (no scheme of this catalog used)",
        } if baselines is not None else None),
        "types": TYPE_SPECS,
        "entries": snap_entries,
    }
    (out_dir / "manifest.json").write_text(json.dumps(manifest, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")
    shutil.copy2(TOPIC_ROOT / "catalog" / "verify.py", out_dir / "verify.py")
    shutil.copy2(TOPIC_ROOT / "catalog" / "issac26_baseline.json", out_dir / "issac26_baseline.json")
    if baselines is not None:
        (out_dir / "baselines").mkdir(exist_ok=True)
        for name in ("structured_baselines.json", "general_mm_ranks.json", "announced_claims.json"):
            src = TOPIC_ROOT / "catalog" / name
            if src.is_file():
                shutil.copy2(src, out_dir / "baselines" / name)

    scorecard = render_scorecard(
        snap_map,
        issac,
        version=version,
        generated_at=generated_at,
        git_sha=git_sha,
        total_scanned=total_scanned,
        link_prefix="",
        is_snapshot=True,
        title=title,
    )
    (out_dir / "SCORECARD.md").write_text(scorecard, encoding="utf-8")
    (out_dir / "SHA256SUMS").write_text("\n".join(sorted(sha_lines)) + "\n", encoding="utf-8")

    stats = baseline_stats(snap_map) if baselines is not None else None
    (out_dir / "README.md").write_text(
        render_readme(title=title, version=version, generated_at=generated_at, git_sha=git_sha,
                      issac=issac, export_format=export_format, n_entries=len(snap_map),
                      n_files=len(sha_lines), stats=stats),
        encoding="utf-8",
    )
    (out_dir / "CITATION.cff").write_text(render_citation(title=title, version=version, generated_at=generated_at),
                                          encoding="utf-8")
    (out_dir / "LICENSE").write_text(render_license(), encoding="utf-8")


def main(argv: Sequence[str]) -> int:
    ap = argparse.ArgumentParser(description="Export a frozen ISSAC '26-style structured MM catalog snapshot.")
    ap.add_argument("--export-dir", type=Path, required=True, help="Output directory for the frozen snapshot")
    ap.add_argument("--version", default="v1.0.0", help="Snapshot version label (e.g. v1.0.0)")
    ap.add_argument("--export-format", choices=("fmm", "flip-cpd", "both"), default="both", help="Scheme file format in snapshot")
    ap.add_argument("--dirs", nargs="+", default=DEFAULT_RESULT_DIRS, help="Result directories to scan (relative to topic root)")
    ap.add_argument("--fmm", default=DEFAULT_FMM_BIN, help="Path to fmm binary (relative to topic root); falls back to pure Python if missing")
    ap.add_argument("--workers", type=int, default=min(8, os.cpu_count() or 1), help="Parallel verification workers")
    ap.add_argument("--title", default=DEFAULT_TITLE, help="Catalog title (README, SCORECARD, CITATION.cff)")
    ap.add_argument("--baselines", default="catalog/structured_baselines.json",
                    help="Literature-only baselines from code/compute_baselines.py (relative to topic root; '' to skip)")
    ap.add_argument("--claims", default="catalog/announced_claims.json", help="Announced ranks without scheme files")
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
        title=args.title,
        baselines=load_baselines(TOPIC_ROOT / args.baselines) if args.baselines else None,
        claims=load_claims(TOPIC_ROOT / args.claims) if args.claims else None,
    )
    print(
        f"Exported frozen snapshot ({args.version}, format={args.export_format}): "
        f"{len(verified)}/{len(jobs)} verified candidates -> {len(entries_list)} (fmt, n) entries in {out_dir}"
    )

    return 0


if __name__ == "__main__":
    raise SystemExit(main(sys.argv[1:]))
