#!/usr/bin/env python3
"""Run fast Phase-2.5 hardened smoke benchmarks (20s Mode B + 20s Surgical --prefer-escape D&R
per target, ~2 min total) with full provenance (exact argv, git rev, config JSON) and
independent verify_cwc.py verification on every emitted code."""

import hashlib
import json
import subprocess
import sys
import time
from datetime import datetime, timezone
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
BIN = ROOT / "target" / "release" / "cwc"
VERIFIER = ROOT / "scripts" / "verify_cwc.py"
OUT_DIR = ROOT / "work" / "phase2_5"
REC_DIR = ROOT / "work" / "records"
LOG_JSONL = OUT_DIR / "smoke_results.jsonl"


def compute_source_tree_sha256() -> tuple[str, list[str]]:
    """N4: Deterministic SHA-256 fingerprint over all CWC source/build files (independent of git)."""
    candidates = [
        *sorted((ROOT / "rs").glob("*.rs")),
        *sorted((ROOT / "cuda").glob("*.cu")),
        ROOT / "build.rs",
        ROOT / "Cargo.toml",
        ROOT / "Cargo.lock",
        ROOT / ".cargo" / "config.toml",
    ]
    h = hashlib.sha256()
    included = []
    for p in candidates:
        if p.is_file():
            rel = p.relative_to(ROOT).as_posix()
            data = p.read_bytes()
            h.update(rel.encode("utf-8"))
            h.update(b"\0")
            h.update(str(len(data)).encode("ascii"))
            h.update(b"\0")
            h.update(data)
            included.append(rel)
    return h.hexdigest(), included


def compute_file_sha256(path: Path) -> str | None:
    if not path.is_file():
        return None
    h = hashlib.sha256()
    with path.open("rb") as f:
        for chunk in iter(lambda: f.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()


def git_provenance() -> dict:
    rev = subprocess.run(
        ["git", "rev-parse", "HEAD"], cwd=ROOT, capture_output=True, text=True, check=False
    ).stdout.strip()
    dirty = bool(
        subprocess.run(
            ["git", "status", "--porcelain", "--", str(ROOT)],
            cwd=ROOT,
            capture_output=True,
            text=True,
            check=False,
        ).stdout.strip()
    )
    src_sha, src_files = compute_source_tree_sha256()
    return {
        "git_rev": rev,
        "git_dirty": dirty,
        "source_tree_sha256": src_sha,
        "source_file_count": len(src_files),
        "binary_sha256": compute_file_sha256(BIN),
        "utc": datetime.now(timezone.utc).isoformat(),
        "runner_argv": sys.argv,
    }


def verify_file(n: int, d: int, w: int, path: Path, min_size: int) -> dict:
    res = subprocess.run(
        [sys.executable, str(VERIFIER), str(n), str(d), str(w), str(path), "--min-size", str(min_size)],
        check=True,
        capture_output=True,
        text=True,
    )
    return json.loads(res.stdout.strip())


def run_cmd(cmd: list[str], stage_name: str, cfg_meta: dict) -> dict:
    print(f"\n==================== {stage_name} ====================", flush=True)
    print("CMD:", " ".join(cmd), flush=True)
    t0 = time.time()
    proc = subprocess.run(cmd, cwd=ROOT, check=True, stdout=subprocess.PIPE, text=True)
    dt = time.time() - t0
    lines = [ln.strip() for ln in proc.stdout.splitlines() if ln.strip()]
    parsed = json.loads(lines[-1])
    parsed["wall_sec"] = round(dt, 2)
    parsed["provenance"] = {
        **git_provenance(),
        "cmd_argv": cmd,
        "config": cfg_meta,
    }
    print(f"RESULT ({dt:.1f}s): {json.dumps(parsed)}", flush=True)
    return parsed


def main() -> int:
    OUT_DIR.mkdir(parents=True, exist_ok=True)
    REC_DIR.mkdir(parents=True, exist_ok=True)
    if LOG_JSONL.exists():
        LOG_JSONL.unlink()

    targets = [
        {
            "name": "a32_12_13",
            "n": 32,
            "d": 12,
            "w": 13,
            "base_m": 441,
            "seed": ROOT / "seeds" / "a32_12_13_441.hex",
            "lifted": ROOT / "work" / "lifted" / "a32_12_13_target_M442_E1006.hex",
            "modeb_sec": 20,
            "modeb_steps": 2000,
            "snap_k_max": 70,
            "snap_extra_k": 12,
            "snap_per_round": 4,
            "dr_sec": 20,
            "k_list": "70,85,100,115",
            "dip_stall": 20,
            "dip_recover": 150,
        },
        {
            "name": "a32_12_15",
            "n": 32,
            "d": 12,
            "w": 15,
            "base_m": 646,
            "seed": ROOT / "seeds" / "a32_12_15_646.hex",
            "lifted": None,
            "modeb_sec": 20,
            "modeb_steps": 1500,
            "snap_k_max": 85,
            "snap_extra_k": 15,
            "snap_per_round": 4,
            "dr_sec": 20,
            "k_list": "85,105,125",
            "dip_stall": 20,
            "dip_recover": 150,
        },
        {
            "name": "a31_14_15",
            "n": 31,
            "d": 14,
            "w": 15,
            "base_m": 72,
            "seed": ROOT / "seeds" / "a31_14_15_72.hex",
            "lifted": ROOT / "work" / "lifted" / "a31_14_15_target_M73_E67.hex",
            "modeb_sec": 20,
            "modeb_steps": 2500,
            "snap_k_max": 24,
            "snap_extra_k": 4,
            "snap_per_round": 4,
            "dr_sec": 20,
            "k_list": "18,22,26",
            "dip_stall": 20,
            "dip_recover": 120,
        },
    ]

    all_records = []
    for t in targets:
        n, d, w, base_m = t["n"], t["d"], t["w"], t["base_m"]
        name = t["name"]
        seed_path = t["seed"]
        cfg_meta = {k: (str(v) if isinstance(v, Path) else v) for k, v in t.items()}

        # Stage 0 (H5): Exact deterministic seed+1 enumeration via R_{<=6}(C)
        cmd_s1 = [
            str(BIN), "seed-plus1",
            "--n", str(n), "--d", str(d), "--w", str(w),
            "--seed-file", str(seed_path), "--max-k", "6",
        ]
        res_s1 = run_cmd(cmd_s1, f"Exact seed+1 R<=6: {name}", cfg_meta)
        with LOG_JSONL.open("a", encoding="utf-8") as f:
            f.write(json.dumps({"stage": "seed_plus1", "target": name, **res_s1}) + "\n")

        # Stage 1: Hardened Mode B (H1 dup-ban, H5 melted-only, P2 pipelined, P3 bitmask tabu)
        cmd_b = [
            str(BIN), "mode-b",
            "--n", str(n), "--d", str(d), "--w", str(w),
            "--seed-file", str(seed_path),
            "--target-m", str(base_m + 1),
            "--init-mode", "mixed",
            "--islands", "768",
            "--steps-per-round", str(t["modeb_steps"]),
            "--snap-k-max", str(t["snap_k_max"]),
            "--snap-extra-k", str(t["snap_extra_k"]),
            "--snap-per-round", str(t["snap_per_round"]),
            "--snap-workers", "4",
            "--max-scan-cap", "262144",
            "--seconds", str(t["modeb_sec"]),
            "--report-sec", "10",
            "--out-dir", str(OUT_DIR),
            "--records-dir", str(REC_DIR),
            "--label", f"p25_modeb_{name}",
        ]
        if t["lifted"] is not None and t["lifted"].is_file():
            cmd_b.extend(["--alt-target-file", str(t["lifted"])])

        res_b = run_cmd(cmd_b, f"Hardened Mode B + Pipelined Snap-Back: {name} ({t['modeb_sec']}s)", cfg_meta)
        best_b_path = ROOT / res_b["best_valid_path"]
        res_b["verified"] = verify_file(n, d, w, best_b_path, base_m)
        for rp in res_b.get("record_paths", []):
            v = verify_file(n, d, w, ROOT / rp, base_m + 1)
            all_records.append(v)
            print(f"  *** INDEPENDENTLY VERIFIED RECORD: {json.dumps(v)} ***", flush=True)
        with LOG_JSONL.open("a", encoding="utf-8") as f:
            f.write(json.dumps({"stage": "mode_b", "target": name, **res_b}) + "\n")

        # Stage 2: Surgical Mode A + Controlled Dip + --prefer-escape (H3/H4/M7)
        dr_seed = best_b_path if res_b["best_valid_size"] >= base_m else seed_path
        cmd_dr = [
            str(BIN), "dr-bench",
            "--n", str(n), "--d", str(d), "--w", str(w),
            "--seed-file", str(dr_seed),
            "--orig-seed-file", str(seed_path),
            "--k-list", t["k_list"],
            "--surgical",
            "--prefer-escape",
            "--res-k", "8",
            "--dip-max", "3",
            "--dip-stall", str(t["dip_stall"]),
            "--dip-recover", str(t["dip_recover"]),
            "--max-scan-cap", "262144",
            "--islands", "16",
            "--workers", "8",
            "--seconds", str(t["dr_sec"]),
            "--report-sec", "10",
            "--out-dir", str(OUT_DIR),
            "--records-dir", str(REC_DIR),
            "--label", f"p25_surg_{name}",
        ]
        res_dr = run_cmd(cmd_dr, f"Surgical Mode A (--prefer-escape): {name} ({t['dr_sec']}s)", cfg_meta)
        best_dr_path = ROOT / res_dr["final_best_path"]
        res_dr["verified"] = verify_file(n, d, w, best_dr_path, base_m)
        for rp in res_dr.get("record_paths", []):
            v = verify_file(n, d, w, ROOT / rp, base_m + 1)
            all_records.append(v)
            print(f"  *** INDEPENDENTLY VERIFIED RECORD: {json.dumps(v)} ***", flush=True)
        with LOG_JSONL.open("a", encoding="utf-8") as f:
            f.write(json.dumps({"stage": "surgical_dr", "target": name, **res_dr}) + "\n")

    print("\n==================== PHASE-2.5 SMOKE CAMPAIGN COMPLETE ====================", flush=True)
    print(f"Verified candidate records found: {len(all_records)}", flush=True)
    return 0


if __name__ == "__main__":
    sys.exit(main())
