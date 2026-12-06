#!/usr/bin/env python3
"""Token-efficient cycle operations for structured MM flip-graph campaigns.

Subcommands:
  summary <run_dir>
      Print a compact (<= 25 lines) summary of SUMMARY.tsv, WINNERS.tsv vs
      rank-catalog.json, and lift.jsonl wall statistics.
  promote <run_dir> --cycle N [--allow-nnz] [--fmm PATH] [--dry-run]
      Verify winning schemes with `fmm verify-struct`, copy strictly better
      schemes into results/ without printing matrix rows, and append 1 line
      to collab/cycles.jsonl.
  launch --cycle N --version V --flags F --slack S --secs T --seed SEED
         --targets fmt:n:r,... [--name TAG] [--fmm PATH] [--dry-run]
      Generate code/cycles-4090/v<V>.sh from template and print the background
      launch command.
"""

from __future__ import annotations

import argparse
import csv
import json
import os
import re
import subprocess
import sys
from collections import Counter
from datetime import datetime, timezone
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
CATALOG_PATH = ROOT / "rank-catalog.json"
RESULTS_DIR = ROOT / "runs/20261129T1003Z-structured-formats-n6/results"
CYCLES_JSONL = ROOT / "collab/cycles.jsonl"
DEFAULT_FMM = ROOT / "work/builds/cargo-v21/release/fmm"

RING_PRIO = {"Z_T": 0, "Z": 1, "Z[1/2]": 2, "Z[1/3]": 3}


def ring_prio(ring: str) -> int:
    return RING_PRIO.get(ring, 4)


def parse_fmt(fmt: str) -> tuple[str, int]:
    m = re.match(r"^([a-z]+)(\d+)$", fmt)
    if not m:
        raise ValueError(f"Unrecognized format: {fmt}")
    return m.group(1), int(m.group(2))


def load_current_best() -> dict[str, dict]:
    """Return {fmt: {best_rank, best_ring, best_nnz, zt_rank, zt_nnz}}."""
    if not CATALOG_PATH.exists():
        return {}
    cat = json.loads(CATALOG_PATH.read_text(encoding="utf-8"))
    best: dict[str, dict] = {}
    for op, sizes in cat.get("formats", {}).items():
        if not isinstance(sizes, dict):
            continue
        for n_str, entry in sizes.items():
            fmt = f"{op}{n_str}"
            ov = entry.get("best_overall") or {}
            zt = entry.get("best_zt") or {}
            best[fmt] = {
                "best_rank": ov.get("rank"),
                "best_ring": ov.get("ring"),
                "best_nnz": ov.get("nnz"),
                "zt_rank": zt.get("rank"),
                "zt_nnz": zt.get("nnz"),
            }
    return best


def classify_winner(fmt: str, rank: int, ring: str, nnz: int, cur: dict | None) -> tuple[str, str]:
    """Classify a candidate winner against current catalog best.

    Returns (status, detail) where status is one of:
      RANK_DROP, RING_UP, ZT_DROP, NNZ_ONLY, NO_GAIN
    """
    if not cur or cur.get("best_rank") is None:
        return "RANK_DROP", f"init->{rank} {ring} nnz={nnz}"

    br, brg, bnnz = cur["best_rank"], cur["best_ring"] or "Q", cur["best_nnz"] or 10**9
    zr, znnz = cur.get("zt_rank"), cur.get("zt_nnz") or 10**9

    if rank < br:
        return "RANK_DROP", f"{br}->{rank} ({rank - br:+d}) {ring} nnz={nnz}"
    if rank == br and ring_prio(ring) < ring_prio(brg):
        return "RING_UP", f"r={rank} {brg}->{ring} nnz={nnz}"
    if ring == "Z_T" and (zr is None or rank < zr):
        return "ZT_DROP", f"Z_T {zr}->{rank} nnz={nnz}"
    if rank == br and ring == brg and nnz < bnnz:
        return "NNZ_ONLY", f"r={rank} {ring} nnz {bnnz}->{nnz} ({nnz - bnnz:+d})"
    if ring == "Z_T" and zr is not None and rank == zr and nnz < znnz:
        return "NNZ_ONLY", f"r={rank} Z_T nnz {znnz}->{nnz} ({nnz - znnz:+d})"
    return "NO_GAIN", f"r={rank} {ring} nnz={nnz} (best={br} {brg} nnz={bnnz})"


def read_tsv(path: Path) -> list[dict[str, str]]:
    if not path.exists():
        return []
    with path.open(encoding="utf-8", newline="") as f:
        return list(csv.DictReader(f, delimiter="\t"))


def best_winners_by_fmt(run_dir: Path) -> dict[str, dict]:
    """Deduplicate WINNERS.tsv to the single best candidate per (fmt, ring_bucket)."""
    rows = read_tsv(run_dir / "WINNERS.tsv")
    best: dict[tuple[str, bool], dict] = {}
    for r in rows:
        try:
            rank = int(r["rank"])
            nnz = int(r["nnz"])
            maxden = int(r.get("maxden", "1"))
        except (KeyError, ValueError):
            continue
        fmt = r["fmt"]
        ring = r["ring"]
        is_zt = ring == "Z_T"
        key = (fmt, is_zt)
        cand = {
            "job_id": r["job_id"],
            "fmt": fmt,
            "rank": rank,
            "ring": ring,
            "maxden": maxden,
            "nnz": nnz,
            "file": r["file"],
        }
        prev = best.get(key)
        if prev is None or (rank, ring_prio(ring), nnz) < (
            prev["rank"],
            ring_prio(prev["ring"]),
            prev["nnz"],
        ):
            best[key] = cand
    return {f"{k[0]}|{'zt' if k[1] else 'ov'}": v for k, v in best.items()}


def lift_wall_stats(run_dir: Path) -> dict[str, dict]:
    """Compact per-job lift and failure breakdown from jobs/*/lift.jsonl."""
    out: dict[str, dict] = {}
    jobs_dir = run_dir / "jobs"
    if not jobs_dir.is_dir():
        return out
    for jdir in sorted(jobs_dir.iterdir()):
        jl = jdir / "lift.jsonl"
        if not jl.exists():
            continue
        hensel = Counter()
        min_r = None
        min_mod4_r = None
        min_obs = None
        lifted = 0
        with jl.open(encoding="utf-8", errors="ignore") as f:
            for line in f:
                try:
                    obj = json.loads(line)
                except json.JSONDecodeError:
                    continue
                rk = obj.get("rank")
                if isinstance(rk, int):
                    if min_r is None or rk < min_r:
                        min_r = rk
                    if (obj.get("general_mod4") or obj.get("supp_mod9") or obj.get("full_mod9")) and (
                        min_mod4_r is None or rk < min_mod4_r
                    ):
                        min_mod4_r = rk
                for ok_key in ("obs", "step2_obs"):
                    ov = obj.get(ok_key)
                    if isinstance(ov, int) and ov >= 0 and (min_obs is None or ov < min_obs):
                        min_obs = ov
                if obj.get("lifted"):
                    lifted += 1
                else:
                    h = obj.get("hensel")
                    if not h and obj.get("ring") in ("F3", "F5"):
                        h = f"steps={obj.get('lifted_steps', 0)}"
                    hensel[h or "fail"] += 1
        out[jdir.name] = {
            "min_r": min_r,
            "min_mod4_r": min_mod4_r,
            "min_obs": min_obs,
            "lifted": lifted,
            "walls": dict(hensel.most_common(2)),
        }
    return out


def _as_int(val: str | None) -> int | None:
    try:
        return int(val) if val is not None and val != "" else None
    except ValueError:
        return None


def build_job_records(run_dir: Path) -> list[dict]:
    """Compact per-job telemetry (including negative results/walls) for cycles.jsonl."""
    summary_rows = read_tsv(run_dir / "SUMMARY.tsv")
    walls = lift_wall_stats(run_dir)
    records: list[dict] = []
    for r in summary_rows:
        jid = r.get("job_id", "?")
        st = walls.get(jid, {})
        rec = {
            "job": jid,
            "fmt": r.get("fmt", "?"),
            "start": _as_int(r.get("start_rank")),
            "search": _as_int(r.get("best_search_rank")),
            "min_mod4": st.get("min_mod4_r"),
            "mod4": _as_int(r.get("mod4")),
            "tern4": _as_int(r.get("tern4")),
            "lifted": _as_int(r.get("lifted")),
            "flags": _as_int(r.get("flags")),
            "slack": _as_int(r.get("slack")),
            "secs": _as_int(r.get("secs")),
            "seed": _as_int(r.get("seed")),
            "walls": st.get("walls", {}),
        }
        records.append(rec)
    return records


def cmd_summary(args: argparse.Namespace) -> int:
    run_dir = Path(args.run_dir)
    if not run_dir.is_absolute():
        run_dir = ROOT / run_dir
    if not run_dir.exists():
        print(f"ERROR: run_dir not found: {run_dir}", file=sys.stderr)
        return 2

    cur_best = load_current_best()
    summary_rows = read_tsv(run_dir / "SUMMARY.tsv")
    winners = best_winners_by_fmt(run_dir)
    walls = lift_wall_stats(run_dir)

    print(f"RUN: {run_dir.name} | jobs={len(summary_rows)} | winner_buckets={len(winners)}")

    # 1. Classify winners (show strictly improved first)
    hits: list[tuple[str, str, str, dict]] = []
    for cand in winners.values():
        status, detail = classify_winner(
            cand["fmt"], cand["rank"], cand["ring"], cand["nnz"], cur_best.get(cand["fmt"])
        )
        if status != "NO_GAIN":
            hits.append((status, cand["fmt"], detail, cand))

    prio = {"RANK_DROP": 0, "RING_UP": 1, "ZT_DROP": 2, "NNZ_ONLY": 3}
    hits.sort(key=lambda x: (prio.get(x[0], 9), x[1]))

    if hits:
        print("IMPROVEMENTS:")
        for status, fmt, detail, cand in hits[:15]:
            print(f"  [{status:9s}] {fmt:5s} {detail} ({cand['job_id']})")
    else:
        print("IMPROVEMENTS: none")

    # 2. Compact job/wall table (max 16 lines)
    if summary_rows:
        print("JOBS (fmt start->search | mod4/tern4/lifted | walls):")
        for r in summary_rows[:16]:
            jid = r.get("job_id", "?")
            fmt = r.get("fmt", "?")
            sr = r.get("start_rank", "?")
            br = r.get("best_search_rank", "?")
            m4, t4, lf = r.get("mod4", "0"), r.get("tern4", "0"), r.get("lifted", "0")
            st = walls.get(jid, {})
            top_fail = ",".join(f"{k}:{v}" for k, v in st.get("walls", {}).items())
            m4r = st.get("min_mod4_r")
            m4r_str = f" mod4_r={m4r}" if m4r is not None else ""
            mobs = st.get("min_obs")
            mobs_str = f" min_obs={mobs}" if mobs is not None else ""
            w = f"min_r={st.get('min_r')}{m4r_str}{mobs_str} walls=[{top_fail}]" if st else ""
            print(f"  {jid:22s} {fmt:4s} {sr}->{br} | {m4}/{t4}/{lf} | {w}")
    return 0


def target_filename(fmt: str, rank: int, ring: str) -> str:
    if ring == "Z_T":
        suf = "zt"
    elif ring == "Z":
        suf = "z"
    else:
        suf = "q"
    return f"{fmt}_r{rank}_{suf}.scheme.txt"


def verify_scheme(fmm: Path, op: str, n: int, path: Path) -> tuple[bool, str]:
    proc = subprocess.run(
        [str(fmm), "verify-struct", op, str(n), str(path)],
        capture_output=True,
        text=True,
        check=False,
    )
    out = (proc.stdout + " " + proc.stderr).strip()
    ok = proc.returncode == 0 and "mismatches=0" in out
    return ok, out


def copy_with_source(src: Path, dst: Path, source_note: str) -> None:
    lines = src.read_text(encoding="utf-8").splitlines()
    out_lines: list[str] = []
    inserted = False
    for line in lines:
        if line.startswith("# source="):
            if not inserted:
                out_lines.append(f"# source={source_note}")
                inserted = True
            continue
        out_lines.append(line)
        if not inserted and line.startswith("# name="):
            out_lines.append(f"# source={source_note}")
            inserted = True
    if not inserted:
        out_lines.insert(0, f"# source={source_note}")
    dst.parent.mkdir(parents=True, exist_ok=True)
    dst.write_text("\n".join(out_lines) + "\n", encoding="utf-8")


def cmd_promote(args: argparse.Namespace) -> int:
    run_dir = Path(args.run_dir)
    if not run_dir.is_absolute():
        run_dir = ROOT / run_dir
    fmm = Path(args.fmm)
    if not fmm.is_absolute():
        fmm = ROOT / fmm

    cur_best = load_current_best()
    winners = best_winners_by_fmt(run_dir)
    allowed = {"RANK_DROP", "RING_UP", "ZT_DROP"}
    if args.allow_nnz:
        allowed.add("NNZ_ONLY")

    promoted = []
    skipped = 0
    for cand in winners.values():
        fmt = cand["fmt"]
        status, detail = classify_winner(
            fmt, cand["rank"], cand["ring"], cand["nnz"], cur_best.get(fmt)
        )
        if status not in allowed:
            # DEN_DROP: same rank and ring as the stored file but a strictly smaller maxden (v125: st5 35
            # maxden 64 -> 2). classify_winner does not see denominators, so check the stored file itself.
            dst0 = RESULTS_DIR / target_filename(fmt, cand["rank"], cand["ring"])
            den_drop = False
            if status in ("NNZ_ONLY", "NO_GAIN") and dst0.exists() and cand["rank"] == (cur_best.get(fmt) or {}).get("best_rank", cand["rank"]):
                op0, n0 = parse_fmt(fmt)
                _, d0 = verify_scheme(fmm, op0, n0, dst0)
                m0 = re.search(r"maxden=(\d+)", d0)
                den_drop = bool(m0) and cand["maxden"] < int(m0.group(1))
                if den_drop:
                    status, detail = "DEN_DROP", f"r={cand['rank']} {cand['ring']} maxden {m0.group(1)}->{cand['maxden']} nnz={cand['nnz']}"
            if not den_drop:
                skipped += 1
                continue
        src = Path(cand["file"])
        if not src.exists():
            print(f"WARN: missing winner file {src}", file=sys.stderr)
            continue
        op, n = parse_fmt(fmt)
        ok, vout = verify_scheme(fmm, op, n, src)
        if not ok:
            print(f"REJECT: {fmt} r={cand['rank']} failed verify-struct: {vout}", file=sys.stderr)
            continue
        dst = RESULTS_DIR / target_filename(fmt, cand["rank"], cand["ring"])
        # rank-catalog.json is refreshed by CI only after a push, so it can lag behind results/ (v102: a
        # 126 nnz=1479 candidate looked like a RANK_DROP over the stale 127 while results/ already held 126 nnz=1415).
        # Never overwrite an existing file unless the candidate is strictly better (maxden, then nnz).
        if dst.exists():
            dok, dout = verify_scheme(fmm, op, n, dst)
            m_den = re.search(r"maxden=(\d+)", dout)
            m_nnz = re.search(r"nnz=(\d+)", dout)
            if dok and m_den and m_nnz:
                old = (int(m_den.group(1)), int(m_nnz.group(1)))
                # Same rank and ring already stored: only a strictly smaller maxden is a gain in rank_hunt;
                # an nnz-only gain (v111: us7 133 nnz 1657 -> 1633 looked like a RANK_DROP) needs --allow-nnz.
                if (cand["maxden"], cand["nnz"]) >= old or (cand["maxden"] >= old[0] and not args.allow_nnz):
                    print(f"KEEP: {dst.name} already holds maxden={old[0]} nnz={old[1]} "
                          f"(candidate maxden={cand['maxden']} nnz={cand['nnz']}; catalog is stale)", file=sys.stderr)
                    skipped += 1
                    continue
        source_note = (
            f"Agent Cycle {args.cycle} {run_dir.name}/{cand['job_id']} "
            f"({status} {detail})"
        )
        if not args.dry_run:
            copy_with_source(src, dst, source_note)
        promoted.append({
            "status": status,
            "fmt": fmt,
            "rank": cand["rank"],
            "ring": cand["ring"],
            "nnz": cand["nnz"],
            "detail": detail,
            "dst": str(dst.relative_to(ROOT)),
        })

    record = {
        "utc": datetime.now(timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ"),
        "cycle": args.cycle,
        "run_dir": run_dir.name,
        "allow_nnz": bool(args.allow_nnz),
        "promoted": promoted,
        "skipped": skipped,
        "jobs": build_job_records(run_dir),
        "note": args.note or "",
    }
    if not args.dry_run:
        CYCLES_JSONL.parent.mkdir(parents=True, exist_ok=True)
        with CYCLES_JSONL.open("a", encoding="utf-8") as f:
            f.write(json.dumps(record, separators=(",", ":")) + "\n")

    tag = "DRY-RUN PROMOTE" if args.dry_run else "PROMOTED"
    if promoted:
        summary = "; ".join(f"{p['fmt']} [{p['status']}] {p['detail']}" for p in promoted)
        print(f"{tag} ({len(promoted)}): {summary}")
        for p in promoted:
            print(f"  -> {p['dst']}")
    else:
        print(f"{tag} (0): no eligible improvements (skipped={skipped}, allow_nnz={args.allow_nnz})")
    return 0


def _parse_target_spec(
    raw: str, default_mode: str, default_flags: int, default_slack: int
) -> dict:
    """Parse target spec:
      fmt:n:r
      fmt:n:r:mode
      fmt:n:r:mode:flags:slack
      fmt:n:r:stage2:flags:slack:@path/to/frontier.scheme.txt
      fmt:n:r:mode:flags:slack:pdN[:@file]   (v18: per-job PLUS_DENOM=N, overrides --plus-denom)
    """
    start_override = None
    if ":@" in raw:
        raw, start_override = raw.split(":@", 1)
    parts = raw.split(":")
    if len(parts) < 3:
        raise ValueError(f"Invalid target spec (need fmt:n:r...): {raw}")
    fmt = parts[0]
    n = int(parts[1])
    r = int(parts[2])
    mode = parts[3] if len(parts) >= 4 and parts[3] else default_mode
    flags = int(parts[4]) if len(parts) >= 5 and parts[4] else default_flags
    slack = int(parts[5]) if len(parts) >= 6 and parts[5] else default_slack
    pd = None
    if len(parts) >= 7 and parts[6]:
        if not re.fullmatch(r"pd\d+", parts[6]):
            raise ValueError(f"7th field must be pdN (per-job PLUS_DENOM): {raw}")
        pd = int(parts[6][2:])
    if mode not in ("sub1", "at-r", "at-r-drop", "stage2", "zt-relay", "f3", "f5"):
        raise ValueError(f"Unsupported mode {mode!r} in {raw}")
    if mode == "stage2" and not start_override:
        raise ValueError(f"stage2 target requires :@<frontier_file>: {raw}")
    op, _ = parse_fmt(fmt)
    return {
        "op": op,
        "fmt": fmt,
        "n": n,
        "r": r,
        "mode": mode,
        "flags": flags,
        "slack": slack,
        "start_override": start_override,
        "pd": pd,
    }


def _auto_walks(r: int, slack: int) -> int:
    """v18 wave-matched walk count for an RTX 4090. Slots per lane follow fg_slots_for:
    ceil((rank + slack + 1) / 32). 2048 walks fill only 0.57-0.80 of a wave at <= 6 slots."""
    slots = -(-(r + slack + 1) // 32)
    if slots <= 4:
        return 3584
    if slots <= 6:
        return 3072
    return 2048


def _zt_record(fmt: str, fallback: int) -> int:
    """Best Z_T rank of fmt: the minimum of rank-catalog.json and the results/ filenames (CI refreshes the
    catalog only after a push, so just-promoted Z_T records exist only in results/; v122 relays got
    win=169/109 instead of 166/106). Fallback: best overall, then the given rank."""
    cat = None
    try:
        op, n = parse_fmt(fmt)
        e = json.loads(CATALOG_PATH.read_text(encoding="utf-8"))["formats"][op][str(n)]
        cat = int((e.get("best_zt") or e.get("best_overall") or {}).get("rank", fallback))
    except Exception:  # noqa: BLE001
        pass
    res = [int(m.group(1)) for p in RESULTS_DIR.glob(f"{fmt}_r*zt.scheme.txt")
           if (m := re.match(rf"^{re.escape(fmt)}_r(\d+)(?:_[a-zA-Z0-9]+)?_zt\.scheme\.txt$", p.name))]
    cands = [x for x in [cat, min(res) if res else None] if x is not None]
    return min(cands) if cands else fallback


def _resolve_result_src(fmt: str, rank: int, zt_only: bool = False) -> str:
    """Resolve record scheme path under $RES, supporting suffixed records (e.g. _rec12_zt, _isotwin_zt)."""
    sufs = ("zt",) if zt_only else ("zt", "z", "q")
    for suf in sufs:
        exact = RESULTS_DIR / f"{fmt}_r{rank}_{suf}.scheme.txt"
        if exact.exists():
            return f"$RES/{exact.name}"
    for suf in sufs:
        matches = sorted(RESULTS_DIR.glob(f"{fmt}_r{rank}_*_{suf}.scheme.txt"))
        if matches:
            return f"$RES/{matches[0].name}"
    return f"$RES/{fmt}_r{rank}_zt.scheme.txt"


def cmd_launch(args: argparse.Namespace) -> int:
    raw_targets = [t.strip() for t in args.targets.split(",") if t.strip()]
    if not raw_targets:
        print("ERROR: --targets must be non-empty (e.g. sk8:8:215,kt8:8:127)", file=sys.stderr)
        return 2

    specs = [
        _parse_target_spec(t, args.mode, args.flags, args.slack) for t in raw_targets
    ]

    tag = re.sub(r"[^a-zA-Z0-9_-]+", "-", args.name)
    script_path = ROOT / "code/cycles-4090" / f"v{args.version}.sh"
    run_dir_rel = f"work/raw/rtx4090-screen-v{args.version}-{tag}"

    # Build start-conversion lines for record-image starts (deduplicated)
    seen_starts: set[tuple[str, int]] = set()
    start_lines: list[str] = []
    for sp in specs:
        if sp["start_override"]:
            continue
        if sp["mode"] == "zt-relay":
            continue
        key = (sp["fmt"], sp["r"], sp["mode"] if sp["mode"] in ("f3", "f5") else "")
        if key in seen_starts:
            continue
        seen_starts.add(key)
        f, r = sp["fmt"], sp["r"]
        resolved_src = _resolve_result_src(f, r)
        if sp["mode"] in ("f3", "f5"):
            # F3/F5 image of the record (a denominator divisible by p has no image: the job is then skipped)
            rg = sp["mode"]
            start_lines.append(
                f'src="{resolved_src}"; '
                f'[[ -e "$src" ]] || src="$RES/{f}_r{r}_z.scheme.txt"; '
                f'[[ -e "$src" ]] || src="$RES/{f}_r{r}_q.scheme.txt"; '
                f'[[ -e "$DIR/starts/{f}_r{r}.{rg}.txt" ]] || q_to_{rg} "$src" "$DIR/starts/{f}_r{r}.{rg}.txt" "{f}" "{f}_r{r}_{rg}" '
                f'|| echo "[$(ts)] SKIP {rg.upper()} start {f}_r{r} (no {rg.upper()} image)"'
            )
            continue
        start_lines.append(
            f'src="{resolved_src}"; '
            f'[[ -e "$src" ]] || src="$RES/{f}_r{r}_z.scheme.txt"; '
            f'[[ -e "$src" ]] || src="$RES/{f}_r{r}_q.scheme.txt"; '
            f'[[ -e "$DIR/starts/{f}_r{r}.f2.txt" ]] || q_to_f2 "$src" "$DIR/starts/{f}_r{r}.f2.txt" "{f}" "{f}_r{r}"'
        )

    job_lines: list[str] = []
    for idx, sp in enumerate(specs, start=1):
        op, f, n, r = sp["op"], sp["fmt"], sp["n"], sp["r"]
        mode, fl, sl = sp["mode"], sp["flags"], sp["slack"]
        seed = args.seed + idx
        walks = args.walks or _auto_walks(r, sl)
        # per-job PLUS_DENOM: bash applies a VAR=value prefix to a function call for that call only
        pdpre = f"PLUS_DENOM={sp['pd']} " if sp["pd"] is not None else ""
        pdtag = f"_pd{sp['pd']}" if sp["pd"] is not None else ""
        # v18: at-r-drop only lifts R-1 (--lift-as), so ranks below R-2 are not harvested by default
        hmin = max(1, r - (args.hmin_delta_drop if mode == "at-r-drop" else args.hmin_delta))
        if mode == "zt-relay":
            # fmt:n:r:zt-relay:flags:slack[:@start]; without @start the Z_T record file of rank r is used
            sfile = sp["start_override"] or _resolve_result_src(f, r, zt_only=True)
            if not sfile.startswith(("/", "$")):
                sfile = f"$ROOT/{sfile}"
            win = _zt_record(f, r) - 1
            jid = f"{idx:02d}_{f}_{r}_ztrelay_{fl}s{sl}{pdtag}"
            job_lines.append(
                f'{pdpre}run_zt_relay "{jid}" "{op}" "{n}" "{f}" "{sfile}" "{r}" "{fl}" "{walks}" "{sl}" 50000 '
                f'"{args.relay_secs}" "{seed}" "{win}"'
            )
            continue
        if mode in ("f3", "f5"):
            # F3/F5 search from the record image, harvesting R-1 (p-adic Hensel lift, F3/F5 harvester).
            # D003 F5 kernels refuse group reductions (flags bit 1) and cap slots at S=8 (256 terms).
            if mode == "f5" and fl & 2:
                raise SystemExit(f"f5 target {f}:{r}: flags {fl} has bit 1 (group reductions), not supported for F5")
            if mode == "f5" and r + sl + 1 > 256:
                raise SystemExit(f"f5 target {f}:{r} (slack {sl}): r+slack+1={r + sl + 1} exceeds F5 GPU capacity 256")
            sfile = sp["start_override"] or f"$DIR/starts/{f}_r{r}.{mode}.txt"
            if not sfile.startswith(("/", "$")):
                sfile = f"$ROOT/{sfile}"
            jid = f"{idx:02d}_{f}_{r}_{mode}_{fl}s{sl}{pdtag}"
            job_lines.append(
                f'if [[ -e "{sfile}" ]]; then {pdpre}run_seeded_{mode} "{jid}" "{op}" "{n}" "{f}" "{sfile}" "{r}" "{r - 1}" '
                f'"{hmin}" "{fl}" "{walks}" "{sl}" "{args.secs}" "{seed}" "{args.threads}" "{r - 1}"; '
                f'else echo "[$(ts)] SKIP {jid} (no {mode.upper()} start)"; fi'
            )
            continue
        if mode == "sub1":
            harvest, hrank, win_thresh = r - 1, r - 1, r - 1
            mtag = "sub1"
        elif mode == "at-r":
            harvest, hrank, win_thresh = r, r, r
            mtag = "atR"
        elif mode == "at-r-drop":
            harvest, hrank, win_thresh = r, r - 1, r - 1
            mtag = "atRdrop"
        else:  # stage2
            harvest, hrank, win_thresh = r, r, r
            mtag = "fr"
        # at-r-drop keeps --harvest R (unchanged GPU harvesting) but lifts only ranks <= R-1: in v100 ~99-100% of
        # the lift-thread CPU time went to rank-R schemes (gen4 + Hensel), which can never win in this mode.
        extra = f"--lift-as {f}:{r - 1}" if mode == "at-r-drop" else ""

        if sp["start_override"]:
            sfile = sp["start_override"]
            if not sfile.startswith("/"):
                sfile = f"$ROOT/{sfile}"
        else:
            sfile = f"$DIR/starts/{f}_r{r}.f2.txt"

        jid = f"{idx:02d}_{f}_{r}_{mtag}_{fl}s{sl}{pdtag}"
        job_lines.append(
            f'{pdpre}run_seeded_f2 "{jid}" "{op}" "{n}" "{f}" "{sfile}" '
            f'"{r}" "{harvest}" "{hmin}" "{hrank}" "{fl}" "{walks}" '
            f'"{sl}" "{args.secs}" "{seed}" "{args.threads}" "{win_thresh}" "{extra}"'
        )

    starts_block = "\n".join(start_lines) if start_lines else ": # all stage2 starts"
    jobs_block = "\n".join(job_lines)

    script = f"""#!/usr/bin/env bash
# Auto-generated by code/cycle_ops.py launch — Cycle {args.cycle} (v{args.version})
set -euo pipefail
ROOT="$(cd "$(dirname "${{BASH_SOURCE[0]}}")/../.." && pwd)"
cd "$ROOT"
FMM="{args.fmm}"
RES="$ROOT/runs/20261129T1003Z-structured-formats-n6/results"
DIR="$ROOT/{run_dir_rel}"
source "$ROOT/code/gpu_cycle_lib.sh"
{f'export PLUS_DENOM={args.plus_denom}' if args.plus_denom else ': # PLUS_DENOM default (0)'}
echo "[$(ts)] === CYCLE {args.cycle}/v{args.version} ({len(specs)}x{args.secs}s, default mode={args.mode} flags={args.flags} slack={args.slack}) ==="
{starts_block}
verify_starts
echo "[$(ts)] Verified all starts"
{jobs_block}
echo "[$(ts)] === CYCLE {args.cycle}/v{args.version} COMPLETE ==="
"""
    if args.dry_run:
        print(f"DRY-RUN: would write {script_path.relative_to(ROOT)} ({len(specs)} targets)")
    else:
        script_path.parent.mkdir(parents=True, exist_ok=True)
        script_path.write_text(script, encoding="utf-8")
        os.chmod(script_path, 0o755)
        print(f"CREATED: {script_path.relative_to(ROOT)} ({len(specs)} targets, dir={run_dir_rel})")

    n_relay = sum(1 for sp in specs if sp["mode"] == "zt-relay")
    est_gpu_secs = (len(specs) - n_relay) * args.secs + n_relay * args.relay_secs
    est_gpu_mins = est_gpu_secs / 60.0
    print(f"EST_GPU_TIME: {est_gpu_mins:.1f} min ({len(specs)} jobs; target 25-35 min)")
    if est_gpu_secs > 2100:
        print(
            f"WARN: estimated GPU time {est_gpu_mins:.1f} min exceeds 35 min cycle budget!",
            file=sys.stderr,
        )
    timeout_s = args.timeout or max(
        1200, (len(specs) - n_relay) * (args.secs + 75) + n_relay * (args.relay_secs + 30) + 900
    )
    print(
        f"CMD: mkdir -p {run_dir_rel} && timeout {timeout_s} bash {script_path.relative_to(ROOT)} "
        f"> {run_dir_rel}/run.log 2>&1; python3 code/cycle_ops.py summary {run_dir_rel}"
    )
    return 0


def main() -> int:
    p = argparse.ArgumentParser(description="Token-efficient cycle operations")
    sub = p.add_subparsers(dest="cmd", required=True)

    ps = sub.add_parser("summary", help="Compact summary of a completed cycle directory")
    ps.add_argument("run_dir", help="Path to work/raw/... cycle directory")
    ps.set_defaults(func=cmd_summary)

    pp = sub.add_parser("promote", help="Verify and promote strictly better winners")
    pp.add_argument("run_dir", help="Path to work/raw/... cycle directory")
    pp.add_argument("--cycle", type=int, required=True, help="Cycle number")
    pp.add_argument("--allow-nnz", action="store_true", help="Also promote nnz-only improvements")
    pp.add_argument("--fmm", default=str(DEFAULT_FMM), help="Path to fmm binary")
    pp.add_argument("--note", default="", help="Optional short note for cycles.jsonl")
    pp.add_argument("--dry-run", action="store_true", help="Verify only, do not write files")
    pp.set_defaults(func=cmd_promote)

    pl = sub.add_parser("launch", help="Generate cycle script from template")
    pl.add_argument("--cycle", type=int, required=True)
    pl.add_argument("--version", type=int, required=True)
    pl.add_argument(
        "--mode",
        choices=("sub1", "at-r", "at-r-drop"),
        default="at-r",
        help="Default job mode: at-r (harvest R), at-r-drop (harvest R, win<=R-1), sub1 (harvest R-1)",
    )
    pl.add_argument("--flags", type=int, default=68719)
    pl.add_argument("--slack", type=int, default=6)
    pl.add_argument("--secs", type=int, default=120)
    pl.add_argument("--timeout", type=int, default=0, help="Override timeout seconds (0=auto)")
    pl.add_argument("--seed", type=int, required=True)
    pl.add_argument(
        "--targets",
        required=True,
        help="Comma-separated fmt:n:r[:mode[:flags[:slack[:@frontier_file]]]]; modes: at-r, at-r-drop, sub1, "
        "stage2 (needs @file), zt-relay (Z_T relay from the record or @file of rank r), f3 (F3 search, harvest R-1), "
        "f5 (D003 F5 search, harvest R-1, cargo-v19; flags without bit 1)",
    )
    pl.add_argument("--name", default="rank-hunt", help="Short run tag")
    pl.add_argument("--fmm", default=str(DEFAULT_FMM))
    pl.add_argument("--hmin-delta", type=int, default=13)
    pl.add_argument("--hmin-delta-drop", type=int, default=2, help="hmin = R - this for at-r-drop (v18)")
    pl.add_argument("--walks", type=int, default=0, help="0 = auto by slots (3584 / 3072 / 2048)")
    pl.add_argument("--relay-secs", type=int, default=300, help="seconds per zt-relay job")
    pl.add_argument("--plus-denom", type=int, default=0, help="export PLUS_DENOM for F2/F3 jobs (v18; 0 = off)")
    pl.add_argument("--threads", type=int, default=12)
    pl.add_argument("--dry-run", action="store_true")
    pl.set_defaults(func=cmd_launch)

    args = p.parse_args()
    return args.func(args)


if __name__ == "__main__":
    raise SystemExit(main())
