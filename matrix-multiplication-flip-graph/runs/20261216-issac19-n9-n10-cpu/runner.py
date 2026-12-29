#!/usr/bin/env python3
"""Foreground supervisor and bounded preflight for the assigned ISSAC cells."""

import argparse
import ctypes
import datetime as dt
import hashlib
import json
import os
from pathlib import Path
import re
import shutil
import signal
import subprocess as sp
import sys
import time
import uuid

TOPIC = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(TOPIC / "code"))
from live_catalog import load_formats, zt_path  # noqa: E402

ROOT = TOPIC.parent
RUN = TOPIC / "runs/20261216-issac19-n9-n10-cpu"
STORE = TOPIC / "runs/20261129T1003Z-structured-formats-n6/results"
STATUS = TOPIC / "collab/STATUS_ISSAC_CPU.md"
FAMILIES = ("ul", "us", "uw", "uk", "sk", "kk")
PLAN = tuple((n, op, seconds) for n, seconds in ((9, 3000), (10, 4200)) for op in FAMILIES)
PERIOD = 10
THREADS = 16
SEARCH_COUNTERS = {
    "start_rank": "Start",
    "best_rank": "Best",
    "rank": "Verified",
    "flips": "Flips",
    "lift_tested": "Lifts",
    "lift_ok": "Lifted",
    "saved": "Saved",
}
WALK_RANK = re.compile(r"\[\s*(\d+(?:\.\d+)?)s\] thread \d+: rank (\d+)")


def run(*args, **kwargs):
    return sp.run(args, cwd=TOPIC, text=True, check=True, **kwargs)


def capture(*args, timeout=60):
    return run(*args, stdout=sp.PIPE, timeout=timeout).stdout


def utc():
    return dt.datetime.now(dt.timezone.utc).isoformat(timespec="milliseconds").replace("+00:00", "Z")


def sync_dir(path):
    fd = os.open(path, os.O_DIRECTORY)
    try:
        os.fsync(fd)
    finally:
        os.close(fd)


class Telemetry:
    def __init__(self, spool, validator, prefix, total):
        self.validator = validator
        self.total = total
        self.id = f"{prefix}-{uuid.uuid4()}"
        self.path = spool / self.id
        self.pending = self.path / "pending"
        definitions = self.path / "definitions"
        self.path.mkdir(mode=0o700)
        self.pending.mkdir()
        definitions.mkdir()
        sync_dir(self.path)
        sync_dir(spool)
        self.definition = definitions / "00000001.json"
        dims = [{"id": "time", "type": "time", "domain": "temporal", "label": "Time"}]
        for field, label in (("format", "Format"), ("ring", "Ring"),
                             ("phase", "Phase"), ("screen_outcome", "Outcome")):
            dims.append({"id": field, "type": "string", "domain": "categorical",
                         "label": label, "nullable": True})
        dims = [
            {"id": "time", "type": "time", "domain": "continuous", "label": "Time"},
            {"id": "format", "type": "string", "domain": "categorical", "label": "Format"},
            {"id": "ring", "type": "string", "domain": "categorical", "label": "Ring"},
            {"id": "phase", "type": "string", "domain": "categorical", "label": "Phase"},
            {"id": "screen_outcome", "type": "string", "domain": "categorical", "label": "Outcome", "nullable": True},
            {"id": "start_rank", "type": "integer", "domain": "discrete", "label": "Start", "min": 0, "nullable": True},
            {"id": "best_rank", "type": "integer", "domain": "discrete", "label": "Best", "min": 0, "nullable": True},
            {"id": "rank", "type": "integer", "domain": "discrete", "label": "Verified", "min": 0, "nullable": True},
            {"id": "saved", "type": "integer", "domain": "discrete", "label": "Saved", "min": 0, "nullable": True},
        ]
        for field, label in SEARCH_COUNTERS.items():
            if field not in {d["id"] for d in dims}:
                dims.append({"id": field, "type": "integer", "domain": "discrete",
                             "label": label, "min": 0, "nullable": True})
        for field, label, unit in (("flips_per_s", "Rate", "flips/s"),
                                   ("since_improve_s", "Stale", "s")):
            dims.append({"id": field, "type": "number", "domain": "continuous",
                         "label": label, "unit": unit, "min": 0, "nullable": True})
        for field, label in (("targets_done", "Done"), ("targets_total", "Total")):
            dims.append({"id": field, "type": "integer", "domain": "discrete",
                         "label": label, "min": 0, "max": total})
        for field, label in (("wave", "Wave"), ("waves_done", "Waves")):
            dims.append({"id": field, "type": "integer", "domain": "discrete",
                         "label": label, "min": 0, "max": total})
        widgets = [
            {"id": "kpi_format", "title": "Current format", "kind": "kpi", "datasets": ["progress"], "field": "format", "reduce": "last"},
            {"id": "kpi_phase", "title": "Phase", "kind": "kpi", "datasets": ["progress"], "field": "phase", "reduce": "last"},
            {"id": "kpi_outcome", "title": "Screen outcome", "kind": "kpi", "datasets": ["progress"], "field": "screen_outcome", "reduce": "last"},
            {"id": "kpi_targets", "title": "Targets done", "kind": "kpi", "datasets": ["progress"], "field": "targets_done", "reduce": "max"},
            {"id": "kpi_best_rank", "title": "Best search rank", "kind": "kpi", "datasets": ["progress"], "field": "best_rank", "reduce": "last"},
            {"id": "kpi_verified_rank", "title": "Best verified rank", "kind": "kpi", "datasets": ["progress"], "field": "rank", "reduce": "last"},
            {"id": "kpi_saved", "title": "Rank saved", "kind": "kpi", "datasets": ["progress"], "field": "saved", "reduce": "last"},
            {"id": "kpi_flips_rate", "title": "Flip rate", "kind": "kpi", "datasets": ["progress"], "field": "flips_per_s", "reduce": "last"},
            {
                "id": "chart_ranks",
                "title": "Rank progression",
                "kind": "chart",
                "datasets": ["progress"],
                "option": {
                    "xAxis": {"type": "time"},
                    "yAxis": {"type": "value", "name": "Rank"},
                    "series": [
                        {"name": "Start rank", "type": "line", "datasetIndex": 0, "encode": {"x": "time", "y": "start_rank"}},
                        {"name": "Best search rank", "type": "line", "datasetIndex": 0, "encode": {"x": "time", "y": "best_rank"}},
                        {"name": "Verified rank", "type": "line", "datasetIndex": 0, "encode": {"x": "time", "y": "rank"}},
                    ],
                },
            },
            {
                "id": "chart_lifts",
                "title": "Lifting progress",
                "kind": "chart",
                "datasets": ["progress"],
                "option": {
                    "xAxis": {"type": "time"},
                    "yAxis": {"type": "value", "name": "Count"},
                    "series": [
                        {"name": "Lift tested", "type": "line", "datasetIndex": 0, "encode": {"x": "time", "y": "lift_tested"}},
                        {"name": "Lift ok", "type": "line", "datasetIndex": 0, "encode": {"x": "time", "y": "lift_ok"}},
                    ],
                },
            },
            {
                "id": "chart_saved",
                "title": "Rank saved",
                "kind": "chart",
                "datasets": ["progress"],
                "option": {
                    "xAxis": {"type": "time"},
                    "yAxis": {"type": "value", "name": "Saved"},
                    "series": [
                        {"name": "Saved", "type": "line", "datasetIndex": 0, "encode": {"x": "time", "y": "saved"}},
                    ],
                },
            },
            {
                "id": "chart_flips_rate",
                "title": "Throughput",
                "kind": "chart",
                "datasets": ["progress"],
                "option": {
                    "xAxis": {"type": "time"},
                    "yAxis": {"type": "value", "name": "flips/s"},
                    "series": [
                        {"name": "Flips/s", "type": "line", "datasetIndex": 0, "encode": {"x": "time", "y": "flips_per_s"}},
                    ],
                },
            },
            {
                "id": "chart_since_improve",
                "title": "Time since last improvement",
                "kind": "chart",
                "datasets": ["progress"],
                "option": {
                    "xAxis": {"type": "time"},
                    "yAxis": {"type": "value", "name": "s"},
                    "series": [
                        {"name": "Since improve (s)", "type": "line", "datasetIndex": 0, "encode": {"x": "time", "y": "since_improve_s"}},
                    ],
                },
            },
            {"id": "observations", "title": "Wave observations", "kind": "table", "datasets": ["progress"]},
        ]
        definition = {
            "protocol_version": 1,
            "experiment_id": self.id,
            "version": 1,
            "title": "ISSAC structured matrix multiplication CPU progress",
            "datasets": [{"id": "progress", "mode": "append", "dimensions": dims}],
            "widgets": widgets,
            "layout": [
                {
                    "title": "Overview",
                    "panels": [
                        {
                            "title": "Status and KPIs",
                            "columns": 4,
                            "widgets": [
                                "kpi_format", "kpi_phase", "kpi_outcome", "kpi_targets",
                                "kpi_best_rank", "kpi_verified_rank", "kpi_saved", "kpi_flips_rate",
                            ],
                        }
                    ],
                },
                {
                    "title": "Charts",
                    "panels": [
                        {"title": "Rank and lifting", "columns": 2, "widgets": ["chart_ranks", "chart_lifts"]},
                        {"title": "Savings, throughput and stagnation", "columns": 3, "widgets": ["chart_saved", "chart_flips_rate", "chart_since_improve"]},
                    ],
                },
                {
                    "title": "Observations",
                    "panels": [{"title": "Wave observations", "columns": 1, "widgets": ["observations"]}],
                },
            ],
        }
        self.publish(self.definition, definition)
        self.wave = self.done = 0
        self.next = 0
        self.metrics = dict.fromkeys(("format", "ring", "phase", "screen_outcome",
                                      "flips_per_s", *SEARCH_COUNTERS))
        self.last_improvement = None

    def begin_wave(self, wave, format_name, field):
        rank = next(int(line.removeprefix("# rank=")) for line in field.read_text().splitlines()
                    if line.startswith("# rank="))
        self.wave = wave
        self.last_improvement = time.monotonic()
        self.metrics.update(format=format_name, ring="F2", start_rank=rank, best_rank=rank,
                            rank=None, flips=None, flips_per_s=None, lift_tested=0, lift_ok=0,
                            phase="rational_screen", screen_outcome="running", saved=0)

    def search_rank(self, rank, improved_at):
        if rank < self.metrics["best_rank"]:
            self.metrics["best_rank"] = rank
            self.metrics["saved"] = self.metrics["start_rank"] - rank
            self.last_improvement = max(self.last_improvement, improved_at)

    def exact_rank(self, rank):
        current = self.metrics["rank"]
        if current is None or rank < current:
            self.metrics["rank"] = rank
            if current is not None:
                self.last_improvement = time.monotonic()

    def publish(self, target, payload, *dependencies):
        data = (json.dumps(payload, separators=(",", ":"), allow_nan=False) + "\n").encode()
        if len(data) > 1024 * 1024:
            raise ValueError("Machina Visualis document exceeds 1 MiB")
        temp = target.parent / f".{uuid.uuid4()}.part"
        try:
            with temp.open("xb") as file:
                file.write(data)
                file.flush()
                os.fsync(file.fileno())
            run(self.validator, *dependencies, temp, stdout=sp.DEVNULL, timeout=10)
            libc = ctypes.CDLL(None, use_errno=True)
            if libc.renameat2(-100, os.fsencode(temp), -100, os.fsencode(target), 1):
                errno = ctypes.get_errno()
                raise OSError(errno, os.strerror(errno), target)
            sync_dir(target.parent)
        finally:
            temp.unlink(missing_ok=True)

    def sample(self, status="running"):
        timestamp = utc()
        identifier = str(uuid.uuid4())
        payload = {
            "protocol_version": 1, "experiment_id": self.id, "measurement_id": identifier,
            "definition_version": 1, "observed_at": timestamp, "status": status,
            "datasets": {"progress": [{
                "time": timestamp, **self.metrics, "wave": self.wave, "waves_done": self.done,
                "targets_done": self.done, "targets_total": self.total,
                "since_improve_s": (
                    None if self.last_improvement is None
                    else round(max(0, time.monotonic() - self.last_improvement), 3)
                ),
            }]},
        }
        self.publish(self.pending / f"{identifier}.json", payload, self.definition)
        self.next = time.monotonic() + PERIOD

    def process(self, command, output, deadline, *, on_line=None, read_stderr=False, allow_timeout=False):
        log = output.with_suffix(".stderr.log")
        observed = log if read_stderr else output
        with output.open("x") as stream, log.open("x") as stderr, observed.open() as reader, \
                sp.Popen(command, cwd=TOPIC, stdout=stream, stderr=stderr) as child:
            def read_observations():
                if on_line is None:
                    return
                while True:
                    position = reader.tell()
                    line = reader.readline()
                    if not line.endswith("\n"):
                        reader.seek(position)
                        return
                    on_line(line)

            try:
                while child.poll() is None:
                    now = time.monotonic()
                    if now >= deadline:
                        if allow_timeout:
                            return
                        raise TimeoutError(f"Deadline reached running {command[:2]}")
                    if now >= self.next:
                        read_observations()
                        self.sample()
                    try:
                        child.wait(timeout=max(0.01, min(self.next, deadline) - time.monotonic()))
                    except sp.TimeoutExpired:
                        continue
                if child.returncode:
                    raise sp.CalledProcessError(child.returncode, command, stderr=log.read_text()[-1600:])
            finally:
                if child.poll() is None:
                    child.kill()
                    child.wait()
                read_observations()


def exact_check(fmm, op, n, file, deadline=None, *, receipt=None):
    def budget():
        remaining = 60 if deadline is None else min(60, deadline - time.monotonic())
        if remaining <= 0:
            raise TimeoutError("Exact verification budget exhausted")
        return remaining

    rust = capture(fmm, "verify-struct", op, str(n), file, timeout=budget())
    python = capture(sys.executable, TOPIC / "catalog/verify.py", op, str(n), file, timeout=budget())
    if "mismatches=0" not in rust or "mismatches=0" not in python:
        raise ValueError(f"{rust}\n{python}")
    if receipt is not None:
        with receipt.open("a") as stream:
            stream.write(rust)
            stream.write(python)
    result = {key: int(re.search(fr"{key}=(\d+)", python)[1])
              for key in ("rank", "lcmden", "maxden", "nnz")}
    return {**result, "ring": re.search(r"ring=(\S+)", python)[1], "mismatches": 0}


def seed_paths():
    catalog = load_formats()
    return {op: zt_path(catalog, op, 8) for op in FAMILIES}


def preflight(fmm, work):
    bases = seed_paths()
    for n, op, _ in PLAN:
        stamp = f"{op}{n}"
        exact = work / f"{stamp}_q.scheme.txt"
        with exact.open("x") as file:
            run(fmm, "border", op, str(n), "q", bases[op], stdout=file, timeout=60)
        exact_result = exact_check(fmm, op, n, exact)
        finite = work / f"{stamp}_f2.scheme.txt"
        # A shape-only probe tests both mask-based command entry points without walking.
        finite.write_text(f"# field=F2\nshape={stamp}\n")
        probes = (
            (fmm, "walk", "--format", stamp, "--threads", str(THREADS), "--seconds", "0.1"),
            (fmm, "lift", "--hensel", finite),
        )
        checks = [sp.run(p, cwd=TOPIC, capture_output=True, text=True, timeout=10) for p in probes]
        print(json.dumps({"format": stamp, "exact_rank": exact_result["rank"],
                          "mismatches": 0, "walk_probe": checks[0].stderr.strip(),
                          "hensel_parse_probe": checks[1].stderr.strip()}), flush=True)
        bases[op] = exact


def sync_main():
    if capture("git", "branch", "--show-current").strip() != "main" or capture(
        "git", "status", "--porcelain", "--untracked-files=normal"
    ).strip():
        raise RuntimeError("Publication requires a clean main branch")
    run("git", "pull", "--rebase", "origin", "main", timeout=60)
    if capture("git", "rev-list", "--count", "origin/main..HEAD").strip() != "0":
        raise RuntimeError("Publication requires main with no unpublished commits")


def checkpoint(telemetry, op, n, seconds, candidate, record):
    rank = record["rank"]
    digest = hashlib.sha256(candidate.read_bytes()).hexdigest()[:16]
    tag = {"Z_T": "zt", "Z": "z"}.get(record["ring"], "q")
    target = STORE / f"{op}{n}_r{rank}_{digest}_{tag}.scheme.txt"
    shutil.copyfile(candidate, target)
    waves = RUN / "waves.jsonl"
    with waves.open("a") as stream:
        print(json.dumps({"experiment_id": telemetry.id, "wave": telemetry.wave,
                          "format": f"{op}{n}", "budget_seconds": seconds, **record}), file=stream)
        stream.flush()
        os.fsync(stream.fileno())
    STATUS.write_text(
        f"# ISSAC CPU campaign\n\n- Experiment {telemetry.id}\n"
        f"- Completed wave {telemetry.wave}/{len(PLAN)} for {op}{n}, verified rank {rank}.\n"
    )
    paths = (target, waves, STATUS)
    run("git", "add", "--", *paths)
    run(sys.executable, ROOT / "tools/archive_workspace.py", "audit", "--staged-only", timeout=60)
    run("git", "commit", "-m", f"Record ISSAC CPU wave for {op}{n}", timeout=60)
    if sp.run(("git", "push", "origin", "main"), cwd=TOPIC, timeout=60).returncode:
        run("git", "pull", "--rebase", "origin", "main", timeout=60)
        run("git", "push", "origin", "main", timeout=60)
    if capture("git", "ls-remote", "origin", "refs/heads/main").split()[0] != capture("git", "rev-parse", "HEAD").strip():
        # A concurrent push is acceptable when the published commit is its ancestor.
        run("git", "fetch", "origin", "main", timeout=60)
        run("git", "merge-base", "--is-ancestor", "HEAD", "origin/main")


def walk(telemetry, fmm, field, folder, seed, duration, deadline, slack):
    started = time.monotonic()

    def observe_rank(line):
        if match := WALK_RANK.fullmatch(line.strip()):
            telemetry.search_rank(int(match[2]), started + float(match[1]))

    summary = folder / "walk.json"
    telemetry.process((fmm, "walk", "--start", field, "--out", folder / "walks",
                       "--threads", str(THREADS), "--slack", str(slack),
                       "--seed", str(seed), "--seconds", str(duration)),
                      summary, deadline, on_line=observe_rank, read_stderr=True)
    stats = json.loads(summary.read_text())
    if stats["start_rank"] != telemetry.metrics["start_rank"]:
        raise ValueError(f"Walk summary start rank differs from the seed: {summary}")
    telemetry.search_rank(stats["best_rank"], time.monotonic())
    telemetry.metrics["flips"] = (telemetry.metrics["flips"] or 0) + stats["flips"]
    telemetry.metrics["flips_per_s"] = stats["flips_per_s"]
    telemetry.sample()
    return sorted((folder / "walks").glob("*.scheme.txt"),
                  key=lambda p: (int(re.search(r"_r(\d+)_", p.name)[1]), p.name))


def lift(telemetry, fmm, folder, candidates, deadline, rational):
    if not candidates or time.monotonic() >= deadline:
        return
    lifted = folder / "lifted"
    flags = ("--hensel",) if rational else ("--ternary-only",)

    def observe_lift(line):
        result = json.loads(line)
        if "file" not in result or "rank" not in result:
            raise ValueError(f"Unexpected CPU lift result: {result}")
        telemetry.metrics["lift_tested"] += 1
        if result["lifted"] or (result["hensel"] or "").startswith("lifted_den_"):
            telemetry.metrics["lift_ok"] += 1

    telemetry.process((fmm, "lift", *flags, "--out", lifted, *candidates),
                      folder / "lift.jsonl", deadline, on_line=observe_lift, allow_timeout=True)
    pattern = "*_q.txt" if rational else "*_zt.scheme.txt"
    yield from sorted(lifted.glob(pattern))


def campaign(fmm, work, telemetry, finite_seeds):
    bases = seed_paths()
    campaign_end = time.monotonic() + sum(seconds for _, _, seconds in PLAN)
    for wave, (n, op, seconds) in enumerate(PLAN, 1):
        end = min(campaign_end, time.monotonic() + seconds)
        if shutil.disk_usage(work).free < 2 * 1024**3:
            raise RuntimeError("Less than 2 GiB free in the campaign workspace")
        sync_main()
        field = finite_seeds[op, n]
        telemetry.begin_wave(wave, f"{op}{n}", field)
        telemetry.sample()
        folder = work / f"wave{wave:02d}-{op}{n}"
        folder.mkdir()
        exact = folder / "border_q.scheme.txt"
        telemetry.process((fmm, "border", op, str(n), "q", bases[op]), exact, end - 180)
        baseline = exact_check(fmm, op, n, exact, end - 180)
        best, winner = baseline, exact
        telemetry.exact_rank(baseline["rank"])
        zt_pattern = re.compile(fr"^{op}{n}_r(\d+)(?:_[a-z0-9]+)?_zt\.scheme\.txt$")
        zt_rank = min((int(match[1]) for file in STORE.glob(f"{op}{n}_r*_zt.scheme.txt")
                       if (match := zt_pattern.fullmatch(file.name))), default=baseline["rank"])
        screen = folder / "rational"
        screen.mkdir()
        screen_end = min(end - 180, time.monotonic() + 600)
        seed = 26121600 + 2 * wave
        try:
            candidates = walk(telemetry, fmm, field, screen, seed, 120, screen_end - 30, 2)
            for file in lift(telemetry, fmm, screen, [*candidates[:7], field], screen_end - 30, True):
                result = exact_check(fmm, op, n, file, screen_end)
                if result["rank"] < min(best["rank"], zt_rank):
                    best, winner = result, file
                    telemetry.exact_rank(best["rank"])
        except (TimeoutError, sp.TimeoutExpired):
            pass
        screen_hit = winner != exact
        telemetry.metrics.update(phase="zt_fallback",
                                 screen_outcome="improved" if screen_hit else "timeout_fallback")
        telemetry.sample()

        standard = folder / "standard"
        standard.mkdir()
        duration = int(end - time.monotonic() - 180)
        if duration < 1:
            raise TimeoutError("Insufficient time remaining for a search wave")
        candidates = walk(telemetry, fmm, field, standard, seed + 1, duration, end - 175, 4)
        for file in lift(telemetry, fmm, standard, [*candidates[:7], field], end - 75, False):
            result = exact_check(fmm, op, n, file, end - 60)
            key = ("rank", "lcmden", "maxden", "nnz")
            if tuple(result[k] for k in key) < tuple(best[k] for k in key):
                best, winner = result, file
                telemetry.exact_rank(best["rank"])
        if n == 9:
            bases[op] = exact
        checkpoint(telemetry, op, n, seconds, winner,
                   {**best, "baseline_rank": baseline["rank"], "rational_screen_hit": screen_hit})
        telemetry.done = wave
        telemetry.metrics["screen_outcome"] = "done"
        telemetry.sample("completed" if wave == len(PLAN) else "running")


def readiness(fmm, work):
    seeds, finite_seeds = seed_paths(), {}
    for n, op, _ in PLAN:
        parent = seeds[op]
        for mode in ("q", "f2"):
            file = work / f"{op}{n}-{mode}.txt"
            with file.open("x") as stream:
                run(fmm, "border", op, str(n), mode, parent, stdout=stream, timeout=60)
            if mode == "q":
                seeds[op] = file
            else:
                finite_seeds[op, n] = file
                run(fmm, "walk", "--start", file, "--threads", str(THREADS), "--seconds", "0.1",
                    stdout=sp.DEVNULL, timeout=15)
                probe = json.loads(capture(fmm, "lift", "--hensel", file))
                if probe["hensel"] is None:
                    raise RuntimeError(f"Hensel did not run for {op}{n}")
    return finite_seeds


def smoke_test(fmm, work, telemetry, format_name):
    n = int(format_name[2:])
    receipt = work / "exact-verification.log"
    baseline = seed_paths()["ul"]
    for size in range(9, n + 1):
        extended = work / f"ul{size}_border_q.scheme.txt"
        with extended.open("x") as stream:
            run(fmm, "border", "ul", str(size), "q", baseline, stdout=stream, timeout=5)
        baseline = extended
    verified = exact_check(fmm, "ul", n, baseline, receipt=receipt)
    field = work / "start_f2.scheme.txt"
    run(fmm, "naive", format_name, field, timeout=3)
    telemetry.begin_wave(1, format_name, field)
    telemetry.exact_rank(verified["rank"])
    telemetry.sample()

    deadline = time.monotonic() + 21
    candidates = walk(telemetry, fmm, field, work, 26121600, 16, deadline - 3, 2)
    rational = work / "rational"
    rational.mkdir()
    rational_outputs = list(lift(telemetry, fmm, rational, [field], deadline - 2, True))
    for candidate in rational_outputs:
        verified = exact_check(fmm, "ul", n, candidate, deadline, receipt=receipt)
        telemetry.exact_rank(verified["rank"])
    if not rational_outputs:
        raise RuntimeError(f"No exact Hensel lift verified in {format_name} smoke test")
    telemetry.metrics.update(phase="zt_fallback", screen_outcome="timeout_fallback")
    telemetry.sample()
    standard = work / "standard"
    standard.mkdir()
    ternary_outputs = list(lift(telemetry, fmm, standard, [field, *candidates[:1]], deadline - 0.5, False))
    for candidate in ternary_outputs:
        verified = exact_check(fmm, "ul", n, candidate, deadline, receipt=receipt)
        telemetry.exact_rank(verified["rank"])
    if not ternary_outputs:
        raise RuntimeError(f"No exact ternary lift verified in {format_name} smoke test")
    telemetry.done = 1
    telemetry.metrics["screen_outcome"] = "done"
    telemetry.sample("completed")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("mode", choices=("preflight", "gate", "smoke", "campaign"))
    parser.add_argument("--fmm", type=Path, required=True)
    parser.add_argument("--validator", type=Path)
    parser.add_argument("--spool", type=Path)
    parser.add_argument("--work", type=Path, required=True, help="fresh ignored run directory")
    parser.add_argument("--smoke-format", choices=("ul8", "ul9", "ul10"), default="ul8")
    args = parser.parse_args()
    args.fmm = args.fmm.resolve(strict=True)
    args.work = args.work.resolve()
    if not args.work.is_relative_to(TOPIC / "work"):
        parser.error("--work must be under the ignored topic work directory")
    args.work.mkdir()
    if args.mode == "preflight":
        preflight(args.fmm, args.work)
        return
    if len(os.sched_getaffinity(0)) < THREADS:
        raise RuntimeError("The campaign preflight requires 16 available CPU cores")
    if args.mode == "gate":
        readiness(args.fmm, args.work)
        return
    if args.validator is None or args.spool is None:
        parser.error("telemetry modes require --validator and --spool")
    args.validator = args.validator.resolve(strict=True)
    args.spool = args.spool.resolve(strict=args.mode == "campaign")
    if args.mode == "smoke" and not args.spool.is_relative_to(args.work):
        parser.error("smoke requires an isolated spool under --work")
    if args.mode == "smoke":
        args.spool.mkdir(mode=0o700, exist_ok=True)
    else:
        seeds = readiness(args.fmm, args.work)
        sync_main()
    smoke = args.mode == "smoke"
    telemetry = Telemetry(args.spool, args.validator, "issac19-smoke" if smoke else "issac19-cpu",
                          1 if smoke else len(PLAN))
    print(telemetry.path, flush=True)
    def interrupt(_signum, _frame):
        raise KeyboardInterrupt
    signal.signal(signal.SIGTERM, interrupt)
    try:
        if smoke:
            smoke_test(args.fmm, args.work, telemetry, args.smoke_format)
        else:
            campaign(args.fmm, args.work, telemetry, seeds)
    except BaseException as error:
        telemetry.sample("interrupted" if isinstance(error, KeyboardInterrupt) else "failed")
        raise


if __name__ == "__main__":
    main()
