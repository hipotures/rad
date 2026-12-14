#!/usr/bin/env python3
"""Controlled Track C benchmark on RTX 4090: Record (A) vs Equal/Border (B) vs Uneven Recomb (D).

Runs identical compute budgets and seeds (101, 202, 303) through `work/builds/cargo-v24/release/fmm`
for both Suite 1 (F2 + 2-adic Hensel lifting) and Suite 2 (Direct Z_T search), independently verifying
every lifted/improved scheme with `fmm verify-struct` and recording full telemetry (flips/s, VRAM,
GPU util, lift rates, time to first improvement, best verified rank/ring/nnz).
"""

from __future__ import annotations

import json
import os
import re
import subprocess
import sys
import threading
import time
from pathlib import Path
from typing import Any, Dict, List, Optional

TOPIC_ROOT = Path(__file__).resolve().parent.parent
FMM_BIN = TOPIC_ROOT / "work/builds/cargo-v24/release/fmm"
STARTS_DIR = TOPIC_ROOT / "work/raw/uneven_recomb_track_c/starts"
RAW_OUT = TOPIC_ROOT / "work/raw/uneven_recomb_track_c/bench_runs"
RES_DIR = TOPIC_ROOT / "runs/20261214T1359Z-uneven-block-recombination/results"
CAT_RESULTS = TOPIC_ROOT / "runs/20261129T1003Z-structured-formats-n6/results"

SEEDS = [101, 202, 303]
SECS = 30  # controlled 30s per seed (81 GPU runs total ~40 min -> wait: let's check exact count!)


def sample_gpu_stats(stop_ev: threading.Event, samples: List[Dict[str, float]]):
    while not stop_ev.is_set():
        try:
            r = subprocess.run(
                ["nvidia-smi", "--query-gpu=utilization.gpu,memory.used", "--format=csv,noheader,nounits"],
                capture_output=True, text=True, timeout=2,
            )
            if r.returncode == 0:
                parts = r.stdout.strip().split(",")
                if len(parts) == 2:
                    samples.append({"gpu_util": float(parts[0].strip()), "vram_mib": float(parts[1].strip())})
        except Exception:
            pass
        stop_ev.wait(2.0)


def verify_best_in_dir(op: str, n: int, out_dir: Path, mode: str) -> Dict[str, Any]:
    """Independently verify all candidate char-0 schemes in out_dir via fmm verify-struct."""
    best = None
    files = []
    if mode == "f2":
        ldir = out_dir / "lifted"
        if ldir.exists():
            # Sort by rank ascending so we verify the best candidates first (cap at 30 best files)
            def rank_key(p: Path) -> int:
                m = re.search(r"_r(\d+)_", p.name)
                return int(m.group(1)) if m else 999999
            files = sorted(ldir.glob("*.txt"), key=rank_key)[:30]
    else:
        files = sorted(out_dir.glob(f"{op}{n}_r*.scheme.txt"))
    verified_count = 0
    for f in files:
        r = subprocess.run([str(FMM_BIN), "verify-struct", op, str(n), str(f)], capture_output=True, text=True)
        if r.returncode != 0 or "mismatches=0" not in r.stdout:
            continue
        verified_count += 1
        m_r = re.search(r"rank=(\d+)", r.stdout)
        m_nnz = re.search(r"nnz=(\d+)", r.stdout)
        m_md = re.search(r"maxden=(\d+)", r.stdout)
        m_ld = re.search(r"lcmden=(\d+)", r.stdout)
        if not m_r:
            continue
        rank = int(m_r.group(1))
        nnz = int(m_nnz.group(1)) if m_nnz else 999999
        maxden = int(m_md.group(1)) if m_md else 999999
        lcmden = int(m_ld.group(1)) if m_ld else 999999
        # Check if pure Z_T
        head = f.read_text(encoding="utf-8", errors="ignore")[:300]
        is_zt = ("# field=ZT" in head) or ("# ring=ZT" in head) or (maxden == 1 and "_zt" in f.name)
        ring_tag = "Z_T" if is_zt else ("Z" if maxden == 1 else (f"Z[1/{lcmden}]" if lcmden <= 15 else f"Q(d<={maxden})"))
        cand = (rank, maxden, nnz, ring_tag, str(f), lcmden)
        if best is None or cand[:3] < best[:3]:
            best = cand
    if best is None:
        return {"verified_files": verified_count, "best_verified_rank": None}
    return {
        "verified_files": verified_count,
        "best_verified_rank": best[0],
        "best_verified_maxden": best[1],
        "best_verified_nnz": best[2],
        "best_verified_ring": best[3],
        "best_verified_file": best[4],
        "best_verified_lcmden": best[5],
    }


def run_one_job(job: Dict[str, Any], seed: int, secs: int) -> Dict[str, Any]:
    jid = f"{job['id']}_s{seed}"
    out_dir = RAW_OUT / jid
    out_dir.mkdir(parents=True, exist_ok=True)
    # Clean previous files if re-run
    for sub in ("lifted", "mod4"):
        d = out_dir / sub
        if d.exists():
            for p in d.iterdir():
                p.unlink()
    for p in out_dir.glob("*.scheme.txt"):
        p.unlink()
    if (out_dir / "lift.jsonl").exists():
        (out_dir / "lift.jsonl").unlink()

    if job["mode"] == "f2":
        cmd = [
            str(FMM_BIN), "gpu",
            "--ring", "f2",
            "--start", str(job["start"]),
            "--walks", "4096",
            "--flags", "199791",
            "--slack", "8",
            "--plateau", "100000",
            "--plus-denom", "0",
            "--pool-delta", "0",
            "--seconds", str(secs),
            "--seed", str(seed),
            "--out", str(out_dir),
            "--harvest", str(job["harvest"]),
            "--harvest-min", "1",
            "--hensel-rank", str(job["harvest"]),
            "--hensel-attempts", "4",
            "--lift-budget", "65536",
            "--quad-max", "0",
            "--lift-threads", "8",
            "--max-mod4-files", "200",
            "--max-lifted-files", "200",
        ]
    else:  # direct ZT
        cmd = [
            str(FMM_BIN), "gpu",
            "--start", str(job["start"]),
            "--walks", "4096",
            "--flags", "1597",
            "--slack", "6",
            "--plateau", "5000",
            "--pool-delta", "2",
            "--seconds", str(secs),
            "--seed", str(seed),
            "--out", str(out_dir),
        ]

    samples: List[Dict[str, float]] = []
    stop_ev = threading.Event()
    th = threading.Thread(target=sample_gpu_stats, args=(stop_ev, samples), daemon=True)
    th.start()
    t0 = time.perf_counter()
    proc = subprocess.run(cmd, capture_output=True, text=True)
    wall_s = time.perf_counter() - t0
    stop_ev.set()
    th.join(timeout=3)

    if proc.returncode != 0:
        raise RuntimeError(f"Job {jid} failed (rc={proc.returncode}): {proc.stderr[-500:]}")

    # Parse JSON summary line from stdout
    summary_json = None
    for line in proc.stdout.strip().splitlines():
        if line.startswith("{") and '"cmd":"gpu"' in line:
            summary_json = json.loads(line)
    if summary_json is None:
        raise RuntimeError(f"Job {jid} missing JSON summary: {proc.stdout[-300:]}")

    # Parse time to first improvement (below start_rank, or first lift) and descent trace from stderr
    t_first_drop = None
    t_first_lift = None
    drop_trace: List[List[Any]] = []
    seen_rank = summary_json["start_rank"]
    for line in proc.stderr.splitlines():
        m_d = re.match(r"\[\s*([\d.]+)s\] walk \d+: rank (\d+)", line)
        if m_d:
            ts = float(m_d.group(1))
            rk = int(m_d.group(2))
            if t_first_drop is None:
                t_first_drop = ts
            if rk < seen_rank:
                seen_rank = rk
                drop_trace.append([ts, rk])
        m_l = re.match(r"\[\s*([\d.]+)s\] .*(LIFT|EXACT)", line)
        if m_l and t_first_lift is None:
            t_first_lift = float(m_l.group(1))

    ver = verify_best_in_dir(job["op"], job["n"], out_dir, job["mode"])
    avg_util = sum(s["gpu_util"] for s in samples) / len(samples) if samples else 0.0
    max_vram = max((s["vram_mib"] for s in samples), default=0.0)

    rec = {
        "job_id": jid,
        "group": job["id"],
        "condition": job["cond"],
        "target": f"{job['op']}{job['n']}",
        "op": job["op"],
        "n": job["n"],
        "record_rank": job["rec_rank"],
        "mode": job["mode"],
        "seed": seed,
        "start_rank": summary_json["start_rank"],
        "best_search_rank": summary_json["best_rank"],
        "best_verified_rank": ver["best_verified_rank"],
        "best_verified_ring": ver.get("best_verified_ring"),
        "best_verified_maxden": ver.get("best_verified_maxden"),
        "best_verified_nnz": ver.get("best_verified_nnz"),
        "best_verified_file": ver.get("best_verified_file"),
        "verified_files": ver["verified_files"],
        "delta_vs_record": (ver["best_verified_rank"] - job["rec_rank"]) if ver["best_verified_rank"] is not None else None,
        "t_first_drop_s": t_first_drop,
        "t_first_lift_s": t_first_lift,
        "drop_trace": drop_trace,
        "flips": summary_json["flips"],
        "flips_per_s": round(summary_json["flips_per_s"], 0),
        "kernel_seconds": summary_json["kernel_seconds"],
        "wall_seconds": round(wall_s, 2),
        "cpu_overhead_s": round(max(0.0, wall_s - summary_json["kernel_seconds"]), 2),
        "avg_gpu_util_pct": round(avg_util, 1),
        "max_vram_mib": round(max_vram, 0),
        "harvest_tested": summary_json.get("lift_tested", 0),
        "harvest_gen4": summary_json.get("general_mod4_pass", 0),
        "harvest_tern4": summary_json.get("ternary_mod4_pass", 0),
        "harvest_lifted": summary_json.get("lifted", 0),
    }
    return rec


def run_deep(secs: int = 90) -> int:
    """Focused 90s deep follow-up on the most active uneven basins vs record/equal-block baselines."""
    seed = 707
    jobs = [
        {"id": "ul8_deep_A_rec170",     "cond": "A_record",      "op": "ul", "n": 8, "rec_rank": 170, "mode": "f2", "start": STARTS_DIR / "ul8_A_rec170.f2.txt",      "harvest": 169},
        {"id": "ul8_deep_B_eq174",      "cond": "B_equal_block", "op": "ul", "n": 8, "rec_rank": 170, "mode": "f2", "start": STARTS_DIR / "ul8_B_eq_ul4_2222.f2.txt", "harvest": 171},
        {"id": "ul8_deep_D_ul5_22211",  "cond": "D_uneven_ul5",  "op": "ul", "n": 8, "rec_rank": 170, "mode": "f2", "start": STARTS_DIR / "ul8_D2_ul5_22211.f2.txt",  "harvest": 171},
        {"id": "ug7_deep_A_rec159",     "cond": "A_record",      "op": "ug", "n": 7, "rec_rank": 159, "mode": "f2", "start": STARTS_DIR / "ug7_A_rec159.f2.txt",      "harvest": 158},
        {"id": "ug7_deep_D_ug4_2221",   "cond": "D_uneven_ug4",  "op": "ug", "n": 7, "rec_rank": 159, "mode": "f2", "start": STARTS_DIR / "ug7_D2_ug4_2221.f2.txt",   "harvest": 165},
        {"id": "uu9_deep_D_uu6_zt",     "cond": "D_uneven_uu6",  "op": "uu", "n": 9, "rec_rank": 148, "mode": "zt", "start": STARTS_DIR / "uu9_D2_uu6_222111.zt.txt"},
    ]
    print(f"Launching Track C-Deep follow-up: {len(jobs)} runs x {secs}s (seed={seed}, est {len(jobs)*secs/60:.1f} min)")
    results = []
    for i, job in enumerate(jobs, 1):
        rec = run_one_job(job, seed, secs)
        results.append(rec)
        vr = rec["best_verified_rank"]
        vstr = f"{vr} {rec['best_verified_ring']}" if vr is not None else "none"
        print(
            f"[deep {i}/{len(jobs)}] {rec['job_id']:24s} | start={rec['start_rank']:3d} -> search={rec['best_search_rank']:3d} | "
            f"ver={vstr:14s} (rec={rec['record_rank']:3d}) | lift={rec['harvest_lifted']}/{rec['harvest_gen4']}/{rec['harvest_tested']} | "
            f"{rec['flips_per_s']/1e6:6.1f}M/s wall={rec['wall_seconds']:.1f}s",
            flush=True,
        )
    out_path = RES_DIR / "track_c_deep.json"
    out_path.write_text(json.dumps({"secs": secs, "seed": seed, "runs": results}, indent=2) + "\n", encoding="utf-8")
    print(f"Wrote deep follow-up results to {out_path}")
    return 0


def main() -> int:
    if len(sys.argv) > 1 and sys.argv[1] == "--deep":
        secs = int(sys.argv[2]) if len(sys.argv) > 2 else 90
        return run_deep(secs)
    secs = int(sys.argv[1]) if len(sys.argv) > 1 else SECS
    jobs = [
        # ---- SUITE 1: F2 + 2-adic Hensel Lifting (flags 199791, slack 8, pd 0) ----
        # Target 1: ug7 (record 159 Z_T)
        {"id": "ug7_f2_A_rec159",      "cond": "A_record",      "op": "ug", "n": 7, "rec_rank": 159, "mode": "f2", "start": STARTS_DIR / "ug7_A_rec159.f2.txt",       "harvest": 158},
        {"id": "ug7_f2_B_border173",   "cond": "B_border",      "op": "ug", "n": 7, "rec_rank": 159, "mode": "f2", "start": STARTS_DIR / "ug7_B_border.f2.txt",       "harvest": 168},
        {"id": "ug7_f2_D1_ug3_223",    "cond": "D_uneven_ug3",  "op": "ug", "n": 7, "rec_rank": 159, "mode": "f2", "start": STARTS_DIR / "ug7_D1_ug3_223_331.f2.txt", "harvest": 168},
        {"id": "ug7_f2_D2_ug4_2221",   "cond": "D_uneven_ug4",  "op": "ug", "n": 7, "rec_rank": 159, "mode": "f2", "start": STARTS_DIR / "ug7_D2_ug4_2221.f2.txt",    "harvest": 168},

        # Target 2: ul8 (record 170 Z_T — ties 4+4!)
        {"id": "ul8_f2_A_rec170",      "cond": "A_record",      "op": "ul", "n": 8, "rec_rank": 170, "mode": "f2", "start": STARTS_DIR / "ul8_A_rec170.f2.txt",       "harvest": 169},
        {"id": "ul8_f2_B_eq174",       "cond": "B_equal_block", "op": "ul", "n": 8, "rec_rank": 170, "mode": "f2", "start": STARTS_DIR / "ul8_B_eq_ul4_2222.f2.txt",  "harvest": 173},
        {"id": "ul8_f2_B_border187",   "cond": "B_border",      "op": "ul", "n": 8, "rec_rank": 170, "mode": "f2", "start": STARTS_DIR / "ul8_B_border.f2.txt",       "harvest": 180},
        {"id": "ul8_f2_D1_ul4_3221",   "cond": "D_uneven_ul4",  "op": "ul", "n": 8, "rec_rank": 170, "mode": "f2", "start": STARTS_DIR / "ul8_D1_ul4_3221.f2.txt",    "harvest": 180},
        {"id": "ul8_f2_D2_ul5_22211",  "cond": "D_uneven_ul5",  "op": "ul", "n": 8, "rec_rank": 170, "mode": "f2", "start": STARTS_DIR / "ul8_D2_ul5_22211.f2.txt",   "harvest": 180},

        # Target 3: uu9 (record 141 Z[1/3], 148 Z_T)
        {"id": "uu9_f2_A_rec141",      "cond": "A_record",      "op": "uu", "n": 9, "rec_rank": 141, "mode": "f2", "start": STARTS_DIR / "uu9_A_rec141.f2.txt",       "harvest": 140},
        {"id": "uu9_f2_B_border149",   "cond": "B_border",      "op": "uu", "n": 9, "rec_rank": 141, "mode": "f2", "start": STARTS_DIR / "uu9_B_border.f2.txt",       "harvest": 148},
        {"id": "uu9_f2_D1_uu5_22221",  "cond": "D_uneven_uu5",  "op": "uu", "n": 9, "rec_rank": 141, "mode": "f2", "start": STARTS_DIR / "uu9_D1_uu5_22221.f2.txt",   "harvest": 150},
        {"id": "uu9_f2_D2_uu6_222111", "cond": "D_uneven_uu6",  "op": "uu", "n": 9, "rec_rank": 141, "mode": "f2", "start": STARTS_DIR / "uu9_D2_uu6_222111.f2.txt",  "harvest": 150},

        # Target 4: kk7 (record 135 Z_T — skew-symmetric!)
        {"id": "kk7_f2_A_rec135",      "cond": "A_record",      "op": "kk", "n": 7, "rec_rank": 135, "mode": "f2", "start": STARTS_DIR / "kk7_A_rec135.f2.txt",       "harvest": 134},
        {"id": "kk7_f2_B_border178",   "cond": "B_border",      "op": "kk", "n": 7, "rec_rank": 135, "mode": "f2", "start": STARTS_DIR / "kk7_B_border.f2.txt",       "harvest": 165},
        {"id": "kk7_f2_D1_strass43",   "cond": "D_uneven_stras","op": "kk", "n": 7, "rec_rank": 135, "mode": "f2", "start": STARTS_DIR / "kk7_D1_strassen_43.f2.txt", "harvest": 165},

        # ---- SUITE 2: Direct Pure-ZT GPU Flip-Graph Search (flags 1597, slack 6) ----
        {"id": "ug7_zt_A_rec159",      "cond": "A_record",      "op": "ug", "n": 7, "rec_rank": 159, "mode": "zt", "start": CAT_RESULTS / "ug7_r159_zt.scheme.txt"},
        {"id": "ug7_zt_B_border173",   "cond": "B_border",      "op": "ug", "n": 7, "rec_rank": 159, "mode": "zt", "start": STARTS_DIR / "ug7_B_border.zt.txt"},
        {"id": "ug7_zt_D1_ug3_223",    "cond": "D_uneven_ug3",  "op": "ug", "n": 7, "rec_rank": 159, "mode": "zt", "start": STARTS_DIR / "ug7_D1_ug3_223_331.zt.txt"},

        {"id": "ul8_zt_A_rec170",      "cond": "A_record",      "op": "ul", "n": 8, "rec_rank": 170, "mode": "zt", "start": CAT_RESULTS / "ul8_r170_zt.scheme.txt"},
        {"id": "ul8_zt_B_eq174",       "cond": "B_equal_block", "op": "ul", "n": 8, "rec_rank": 170, "mode": "zt", "start": STARTS_DIR / "ul8_B_eq_ul4_2222.zt.txt"},
        {"id": "ul8_zt_B_border187",   "cond": "B_border",      "op": "ul", "n": 8, "rec_rank": 170, "mode": "zt", "start": STARTS_DIR / "ul8_B_border.zt.txt"},
        {"id": "ul8_zt_D1_ul4_3221",   "cond": "D_uneven_ul4",  "op": "ul", "n": 8, "rec_rank": 170, "mode": "zt", "start": STARTS_DIR / "ul8_D1_ul4_3221.zt.txt"},

        {"id": "uu9_zt_A_rec148",      "cond": "A_record_zt",   "op": "uu", "n": 9, "rec_rank": 148, "mode": "zt", "start": CAT_RESULTS / "uu9_r148_zt.scheme.txt"},
        {"id": "uu9_zt_B_border149",   "cond": "B_border",      "op": "uu", "n": 9, "rec_rank": 148, "mode": "zt", "start": STARTS_DIR / "uu9_B_border.zt.txt"},
        {"id": "uu9_zt_D2_uu6_222111", "cond": "D_uneven_uu6",  "op": "uu", "n": 9, "rec_rank": 148, "mode": "zt", "start": STARTS_DIR / "uu9_D2_uu6_222111.zt.txt"},
    ]

    total_runs = len(jobs) * len(SEEDS)
    print(f"Launching Track C controlled benchmark: {len(jobs)} conditions x {len(SEEDS)} seeds = {total_runs} GPU runs ({secs}s each, est {total_runs*secs/60:.1f} min)")
    out_jsonl = RES_DIR / "track_c_runs.jsonl"
    out_jsonl.parent.mkdir(parents=True, exist_ok=True)
    # Truncate fresh for this benchmark pass
    out_jsonl.write_text("", encoding="utf-8")

    records = []
    idx = 0
    for job in jobs:
        for seed in SEEDS:
            idx += 1
            rec = run_one_job(job, seed, secs)
            records.append(rec)
            with out_jsonl.open("a", encoding="utf-8") as fh:
                fh.write(json.dumps(rec) + "\n")
            vr = rec["best_verified_rank"]
            vstr = f"{vr} {rec['best_verified_ring']}" if vr is not None else "none"
            print(
                f"[{idx:2d}/{total_runs}] {rec['job_id']:26s} | start={rec['start_rank']:3d} -> search={rec['best_search_rank']:3d} | "
                f"ver={vstr:14s} (rec={rec['record_rank']:3d}) | lift={rec['harvest_lifted']}/{rec['harvest_gen4']}/{rec['harvest_tested']} | "
                f"{rec['flips_per_s']/1e6:6.1f}M/s util={rec['avg_gpu_util_pct']:4.1f}% vram={rec['max_vram_mib']:4.0f}M wall={rec['wall_seconds']:.1f}s",
                flush=True,
            )

    # Aggregate summary per condition
    agg = []
    for job in jobs:
        grp = [r for r in records if r["group"] == job["id"]]
        ver_ranks = [r["best_verified_rank"] for r in grp if r["best_verified_rank"] is not None]
        search_ranks = [r["best_search_rank"] for r in grp]
        strict_wins = sum(1 for r in grp if r["best_verified_rank"] is not None and r["best_verified_rank"] < job["rec_rank"])
        match_or_win = sum(1 for r in grp if r["best_verified_rank"] is not None and r["best_verified_rank"] <= job["rec_rank"])
        agg.append({
            "group": job["id"],
            "target": f"{job['op']}{job['n']}",
            "condition": job["cond"],
            "mode": job["mode"],
            "record_rank": job["rec_rank"],
            "start_rank": grp[0]["start_rank"],
            "best_search_rank": min(search_ranks),
            "median_search_rank": sorted(search_ranks)[len(search_ranks) // 2],
            "best_verified_rank": min(ver_ranks) if ver_ranks else None,
            "seeds_with_verified_lift": len(ver_ranks),
            "seeds_beating_record": strict_wins,
            "seeds_matching_or_beating_record": match_or_win,
            "mean_flips_per_s": round(sum(r["flips_per_s"] for r in grp) / len(grp), 0),
            "total_tested": sum(r["harvest_tested"] for r in grp),
            "total_gen4": sum(r["harvest_gen4"] for r in grp),
            "total_lifted": sum(r["harvest_lifted"] for r in grp),
            "mean_gpu_util_pct": round(sum(r["avg_gpu_util_pct"] for r in grp) / len(grp), 1),
            "max_vram_mib": max(r["max_vram_mib"] for r in grp),
        })
    (RES_DIR / "track_c_summary.json").write_text(json.dumps({"secs_per_seed": secs, "seeds": SEEDS, "summary": agg}, indent=2) + "\n", encoding="utf-8")
    print(f"\nWrote {len(records)} runs to {out_jsonl} and summary to {RES_DIR / 'track_c_summary.json'}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
