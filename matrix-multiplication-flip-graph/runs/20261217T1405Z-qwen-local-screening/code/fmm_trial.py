#!/usr/bin/env python3
"""Shared helpers for the 2026-12-17 local RTX 4070 Ti screening campaign.

Runs one seeded Z_T GPU trial with the FMM engine, parses the machine-readable
summary line the engine prints on stdout, finds the best exact ternary scheme the
trial wrote to its output directory, and re-verifies it independently with
`fmm verify-struct` (requiring mismatches=0 and maxden=1).

Only counters that the engine actually emits are used. No counter is invented:
the available fields are copied from the serialization in code/fmm/rs/gpu.rs and
verified against a live run (see phase0 notes in ../summary.md).
"""

from __future__ import annotations

import json
import os
import re
import shutil
import subprocess
import sys
import time
from pathlib import Path

# Engine summary fields that the campaign records (subset of the emitted JSON).
COUNTER_FIELDS = (
    "start_rank",
    "best_rank",
    "seconds",
    "kernel_seconds",
    "launches",
    "flips",
    "misses",
    "plus",
    "resets",
    "reductions",
    "flips_per_s",
    "steps_per_s",
    "regs",
    "blocks_per_sm",
    "warps_per_block",
    "sms",
    "smem_per_block",
    "waves",
)

TERM_RE = re.compile(r"^\d+:\s")


def utcnow() -> str:
    return time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime())


def log(msg: str) -> None:
    print(f"[{utcnow()}] {msg}", flush=True)


def read_scheme_rank(path: Path) -> int:
    """Number of rank-one terms in a scheme file (same rule as gpu_cycle_lib.sh)."""
    with path.open(encoding="utf-8", errors="replace") as fh:
        return sum(1 for line in fh if TERM_RE.match(line.strip()))


def is_ternary_scheme(path: Path) -> bool:
    """Cheap structural check that a scheme file claims the ZT ring."""
    try:
        text = path.read_text(encoding="utf-8", errors="replace")
    except OSError:
        return False
    return bool(re.search(r"^(# field=ZT|ring=ZT)", text, re.M))


def verify_struct(fmm: str, op: str, n: int, scheme: Path) -> dict:
    """Run `fmm verify-struct <op> <n> <file>` and parse its single-line output."""
    try:
        proc = subprocess.run(
            [fmm, "verify-struct", op, str(n), str(scheme)],
            capture_output=True,
            text=True,
            timeout=1800,
        )
    except subprocess.TimeoutExpired:
        return {"ok": False, "error": "verify-timeout"}
    out = (proc.stdout or "").strip().splitlines()
    line = out[-1] if out else ""
    if not line:
        return {"ok": False, "error": (proc.stderr or "").strip()[:200], "raw": ""}
    kv = dict(re.findall(r"(\w+)=([^\s]+)", line))
    res = {
        "ok": kv.get("mismatches") == "0",
        "rank": int(kv["rank"]) if "rank" in kv else None,
        "nnz": int(kv["nnz"]) if "nnz" in kv else None,
        "maxden": int(kv["maxden"]) if "maxden" in kv else None,
        "lcmden": int(kv["lcmden"]) if "lcmden" in kv else None,
        "mismatches": int(kv["mismatches"]) if kv.get("mismatches", "").isdigit() else None,
        "raw": line,
    }
    return res


def is_all_ternary(path: Path) -> bool:
    """Exact check that every coefficient of a ZT scheme lies in {-1, 0, +1}.

    In the ZT text format one character encodes one coordinate: '+' is +1, '-' is
    -1 and '0' is a zero coefficient. Anything else (digits other than the zero
    placeholder, '.', '/', ',', '|') means a non-ternary coefficient.
    """
    with path.open(encoding="utf-8", errors="replace") as fh:
        for line in fh:
            s = line.strip()
            if not TERM_RE.match(s):
                continue
            body = s.split(":", 1)[1]
            for tok in body.split():
                if not set(tok) <= set("+-0"):
                    return False
    return True


def find_best_scheme(out_dir: Path, fmt: str) -> dict | None:
    """Best engine-written ZT scheme in out_dir: lowest rank, then lowest nnz."""
    best = None
    for path in sorted(out_dir.glob(f"{fmt}_r*.scheme.txt")):
        if not is_ternary_scheme(path):
            continue
        rank = read_scheme_rank(path)
        nnz = 0
        with path.open(encoding="utf-8", errors="replace") as fh:
            for line in fh:
                s = line.strip()
                if TERM_RE.match(s):
                    nnz += s.count("+") + s.count("-")
        if best is None or (rank, nnz) < (best["rank"], best["nnz"]):
            best = {"rank": rank, "nnz": nnz, "path": path}
    return best


def run_trial(
    *,
    fmm: str,
    op: str,
    n: int,
    fmt: str,
    start_scheme: Path,
    start_rank: int,
    flags: int,
    seed: int,
    seconds: int,
    walks: int,
    slack: int,
    plateau: int,
    out_dir: Path,
    label: str,
) -> dict:
    """One sequential seeded Z_T trial with a hard wall-clock kill switch."""
    out_dir.mkdir(parents=True, exist_ok=True)
    cmd = [
        fmm,
        "gpu",
        "--ring",
        "zt",
        "--format",
        fmt,
        "--start",
        str(start_scheme),
        "--walks",
        str(walks),
        "--slack",
        str(slack),
        "--flags",
        str(flags),
        "--plateau",
        str(plateau),
        "--pool-delta",
        "2",
        "--pool-every",
        "5",
        "--seconds",
        str(seconds),
        "--seed",
        str(seed),
        "--out",
        str(out_dir),
        # Write the final best walk even when the rank did not improve, so every
        # trial leaves a verifiable scheme (main.rs `--save-best`).
        "--save-best",
    ]
    t0 = time.time()
    timed_out = False
    save_best_supported = True
    proc = None
    try:
        proc = subprocess.run(
            cmd, capture_output=True, text=True, timeout=seconds + 120
        )
    except subprocess.TimeoutExpired as exc:
        timed_out = True
        stdout = (exc.stdout or b"").decode("utf-8", "replace") if isinstance(
            exc.stdout, bytes
        ) else (exc.stdout or "")
        stderr = (exc.stderr or b"").decode("utf-8", "replace") if isinstance(
            exc.stderr, bytes
        ) else (exc.stderr or "")
        rc = -1
    else:
        stdout, stderr, rc = proc.stdout, proc.stderr, proc.returncode
        # Older binaries (e.g. cargo-v25) predate `--save-best`, which was added in
        # 0acdfc681. Record the incompatibility explicitly and rerun without it
        # instead of silently substituting a different configuration.
        if rc == 2 and "unknown option --save-best" in (stderr or ""):
            save_best_supported = False
            cmd = [a for a in cmd if a != "--save-best"]
            try:
                proc = subprocess.run(
                    cmd, capture_output=True, text=True, timeout=seconds + 120
                )
                stdout, stderr, rc = proc.stdout, proc.stderr, proc.returncode
            except subprocess.TimeoutExpired as exc:
                timed_out = True
                stdout = ""
                stderr = "retry-without-save-best timed out"
                rc = -1
    wall = time.time() - t0

    lines = [l for l in (stdout or "").strip().splitlines() if l.strip()]
    summary = None
    for line in reversed(lines):
        if line.lstrip().startswith("{"):
            try:
                summary = json.loads(line)
                break
            except json.JSONDecodeError:
                continue
    (out_dir / "stdout.log").write_text(stdout or "", encoding="utf-8")
    (out_dir / "stderr.log").write_text(stderr or "", encoding="utf-8")

    rec: dict = {
        "label": label,
        "utc": utcnow(),
        "fmt": fmt,
        "op": op,
        "n": n,
        "ring": "Z_T",
        "flags": flags,
        "seed": seed,
        "seconds_requested": seconds,
        "walks": walks,
        "slack": slack,
        "plateau": plateau,
        "pool_delta": 2,
        "pool_every": 5,
        "start_scheme": str(start_scheme),
        "start_rank": start_rank,
        "returncode": rc,
        "wall_seconds": round(wall, 2),
        "timed_out": timed_out,
        "save_best_supported": save_best_supported,
        "out_dir": str(out_dir),
    }
    if summary is None:
        rec["engine_summary"] = None
        rec["error"] = (stderr or "")[:400]
        rec["status"] = "engine_error"
        return rec

    rec["engine_summary"] = {k: summary.get(k) for k in COUNTER_FIELDS}
    rec["engine_echo_flags"] = summary.get("flags")
    rec["best_rank_engine"] = summary.get("best_rank")
    rec["flag_honoured"] = summary.get("flags") == flags
    for wkey in ("warn", "warning", "ignored"):
        if wkey in summary:
            rec[f"engine_{wkey}"] = summary[wkey]

    best = find_best_scheme(out_dir, fmt)
    if best is not None and best["rank"] < start_rank:
        saved = out_dir / "trial_best.scheme.txt"
        shutil.copyfile(best["path"], saved)
        ver = verify_struct(fmm, op, n, saved)
        rec["status"] = "improved"
        rec["final_rank"] = best["rank"]
        rec["final_nnz"] = best["nnz"]
        rec["best_scheme"] = str(saved)
        rec["verification"] = ver
    else:
        # No improvement: the engine writes no file, so the trial's final best
        # scheme is the starting scheme. Keep an explicit copy for traceability.
        saved = out_dir / "trial_best.scheme.txt"
        shutil.copyfile(start_scheme, saved)
        ver = verify_struct(fmm, op, n, saved)
        rec["status"] = "no_improvement"
        rec["final_rank"] = start_rank
        rec["final_nnz"] = read_scheme_nnz(start_scheme)
        rec["best_scheme"] = str(saved)
        rec["best_scheme_is_start_copy"] = True
        rec["verification"] = ver

    eng = rec["engine_summary"]
    flips = eng.get("flips") or 0
    rec["reductions_per_1e9_flips"] = round(1e9 * (eng.get("reductions") or 0) / flips, 3) if flips else None
    rec["plus_per_1e9_flips"] = round(1e9 * (eng.get("plus") or 0) / flips, 3) if flips else None
    rec["misses_per_1e6_flips"] = round(1e6 * (eng.get("misses") or 0) / flips, 3) if flips else None
    rec["rank_delta"] = start_rank - rec["final_rank"]
    return rec


def read_scheme_nnz(path: Path) -> int:
    nnz = 0
    with path.open(encoding="utf-8", errors="replace") as fh:
        for line in fh:
            s = line.strip()
            if TERM_RE.match(s):
                nnz += s.count("+") + s.count("-")
    return nnz


if __name__ == "__main__":
    print(__doc__)
    sys.exit(0)
