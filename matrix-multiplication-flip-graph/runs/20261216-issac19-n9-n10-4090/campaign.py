#!/usr/bin/env python3
"""Foreground, single-GPU supervisor for the assigned ISSAC families."""
import argparse
import hashlib
import json
import os
import re
from pathlib import Path
import signal
import subprocess
import sys
import time

from telemetry import Publisher, atomic_json

RUN = Path(__file__).resolve().parent
TOPIC = RUN.parent.parent
ROOT = TOPIC.parent
WORK = TOPIC / "work" / RUN.name.removeprefix("20261216-")
STORE = TOPIC / "runs/20261129T1003Z-structured-formats-n6/results"
STATUS = TOPIC / "collab/STATUS_ISSAC_4090.md"
CONFIG = json.loads((RUN / "protocol.json").read_text())
FAMILIES = CONFIG["families"]
TELEMETRY_CASES = (("ul", 9), ("ul", 10))
WIDTH_CASES = (("ug", 9), ("ug", 10), ("ss", 9), ("sg", 10), ("ww", 10))
sys.path.insert(0, str(TOPIC / "catalog"))
from verify import verify_scheme  # noqa: E402


def call(args, timeout=30):
    return subprocess.check_output(args, cwd=TOPIC, text=True, timeout=timeout)


def write_new(path, text):
    with path.open("x", encoding="utf-8") as file:
        file.write(text)
    return path


def timeout_handler(_signal, _frame):
    raise TimeoutError("Exact candidate verification exceeded its time budget")


def checked(fmm, family, n, path, deadline=None):
    if deadline is not None:
        remaining = deadline - time.monotonic()
        if remaining <= 0:
            raise TimeoutError("Exact verification window expired")
        handler = signal.signal(signal.SIGALRM, timeout_handler)
        signal.setitimer(signal.ITIMER_REAL, remaining)
    try:
        rust = call([fmm, "verify-struct", family, str(n), path])
        result = verify_scheme(family, n, path)
    finally:
        if deadline is not None:
            signal.setitimer(signal.ITIMER_REAL, 0)
            signal.signal(signal.SIGALRM, handler)
    if "mismatches=0" not in rust or result["mismatches"]:
        raise RuntimeError(f"Exact verification failed for {path}")
    return result


def zt(info):
    return info["ring"] == "Z_T"


def quality(info):
    return info["rank"], info["nnz"]


def existing(fmm, family, n):
    # The canonical store can lead the generated catalog while CI is building it.
    best = None
    best_zt = None
    for path in sorted(STORE.glob(f"{family}{n}_r*.scheme.txt")):
        match = re.match(r"[a-z]{2}\d+_r(\d+)_", path.name)
        if match is None:
            continue
        dec_rank = int(match[1])
        if best and best_zt and dec_rank > max(best[1]["rank"], best_zt[1]["rank"]):
            continue
        info = checked(fmm, family, n, path)
        if best is None or quality(info) < quality(best[1]):
            best = path, info
        if zt(info) and (best_zt is None or quality(info) < quality(best_zt[1])):
            best_zt = path, info
    return best, best_zt


def seed_from(fmm, family, n, directory, previous):
    if n == 8:
        _, current = existing(fmm, family, n)
        if current is None:
            raise RuntimeError(f"Missing N=8 Z_T seed for {family}")
        return current
    _, current = existing(fmm, family, n)
    if current is not None:
        return current
    path = write_new(directory / f"{family}{n}-border.txt",
                     call([fmm, "border", family, str(n), "q", previous[0]]))
    info = checked(fmm, family, n, path)
    if not zt(info):
        raise RuntimeError(f"Border for {family}{n} departed from Z_T")
    return path, info


def search_input(fmm, family, n, source, ring, directory):
    if ring == "F3":
        return write_new(directory / "start.txt", call([fmm, "to-f3", family, str(n), source]))
    # The exact border and rational lift writers may use dense integer columns.
    # Convert the already verified Z_T coefficients to native signed factors.
    from verify import parse_scheme
    terms, finite = parse_scheme(source.read_text(), family, n)
    if finite:
        raise RuntimeError("Expected a characteristic-zero Z_T seed")
    chars = {-1: "-", 0: "0", 1: "+"}
    text = [f"# field=ZT\nshape={family}{n}\n"]
    for i, factors in enumerate(terms):
        text.append(f"{i}: " + " ".join("".join(chars[x] for x in v) for v in factors) + "\n")
    return write_new(directory / "start.txt", "".join(text))


def probe(fmm, work):
    """Build and check all exact baselines and attempt both GPU front doors."""
    result = []
    for family in FAMILIES:
        start = existing(fmm, family, 8)[1]
        parent = {"path": str(start[0].relative_to(TOPIC)), "sha256": start[1]["sha256"]}
        for n in (9, 10):
            start = seed_from(fmm, family, n, work, start)
            row = {
                "format": f"{family}{n}", "parent": parent,
                "exact": {key: start[1][key] for key in ("rank", "nnz", "mismatches", "sha256")},
            }
            if (family, n) in WIDTH_CASES:
                row["probes"] = {}
                for ring in ("f3", "zt"):
                    attempt = subprocess.run(
                        [fmm, "gpu", "--format", f"{family}{n}", "--ring", ring,
                         "--walks", "32", "--flags", "9", "--launches", "1",
                         "--launch-steps", "64"], capture_output=True, text=True, timeout=15)
                    row["probes"][ring] = {"exit_code": attempt.returncode,
                                           "stdout": attempt.stdout, "stderr": attempt.stderr}
            parent = {"sha256": start[1]["sha256"]}
            result.append(row)
    atomic_json(work / "probes.json", result)
    print(f"Evidence: {work.relative_to(TOPIC)}/probes.json", flush=True)
    return 2 if any(p["exit_code"] for row in result for p in row.get("probes", {}).values()) else 0


class LineReader:
    """Read only complete JSONL records written by the engine."""
    def __init__(self, path):
        self.path = path
        self.offset = 0

    def rows(self):
        if not self.path.exists():
            return
        with self.path.open("rb") as stream:
            stream.seek(self.offset)
            for line in stream:
                if not line.endswith(b"\n"):
                    break
                self.offset += len(line)
                yield json.loads(line)


def search(fmm, publisher, family, n, ring, start, exact, directory, seed, seconds,
           *, smoke=False, cap=None, allow_timeout=False):
    started = time.monotonic()
    directory.mkdir()
    source = search_input(fmm, family, n, start[0], ring, directory)
    call([fmm, "verify", source])
    output = directory / "output"
    output.mkdir()
    trace = output / "trace.jsonl"
    log = directory / "gpu.log"
    summary = directory / "gpu.json"
    flags = CONFIG["f3_flags" if ring == "F3" else "zt_flags"]
    grace = 30 if allow_timeout else 10
    command = [
        fmm, "gpu", "--start", source, "--seconds", str(seconds if smoke else seconds - grace),
        "--out", output, "--walks", str(32 if smoke else CONFIG["walks"]),
        "--flags", str(flags), "--slack", str(CONFIG["slack"]), "--seed", str(seed),
        "--trace", trace, "--trace-sample", "0", "--launch-steps", str(CONFIG["launch_steps"]),
    ]
    if smoke:
        command += ["--save-best", "--launch-ramp", "128"]
    if ring == "F3":
        command += [
            "--harvest", str(cap), "--harvest-every", ("1" if smoke else "5"),
            "--harvest-drain", ("0" if smoke else "32"),
            "--lift-threads", str(2 if smoke else CONFIG["lift_threads"]),
            "--hensel-attempts", "2", "--max-lifted-files", "32", "--max-mod4-files", "16",
        ]
    with (directory / "command.json").open("x") as stream:
        json.dump([os.fspath(arg) for arg in command], stream)
    reader = LineReader(trace)
    lifts = LineReader(output / "lift.jsonl")
    metrics = dict(format=f"{family}{n}", ring=ring, start_rank=start[1]["rank"],
                   best_rank=start[1]["rank"], rank=exact, **publisher.totals,
                   phase=("rational_screen" if ring == "F3" else "zt_fallback"),
                   flips_per_s=None, since_improve_s=0.0)
    publisher.sample("running", metrics)
    worker_start = time.monotonic()
    last_improvement = worker_start

    def observe():
        nonlocal last_improvement
        for row in reader.rows():
            if row["k"] == "d" and row["r"] < metrics["best_rank"]:
                metrics["best_rank"] = row["r"]
                last_improvement = worker_start + row["t"]
        if ring == "F3":
            for row in lifts.rows():
                metrics["lift_tested"] += 1
                metrics["lift_ok"] += int(row["lifted"])
        metrics["since_improve_s"] = round(max(0.0, time.monotonic() - last_improvement), 3)
    cadence = 5 if smoke else CONFIG["telemetry_seconds"]
    next_sample = started + cadence
    watchdog = started + seconds + (8 if smoke else (-20 if allow_timeout else -1))
    timed_out = False
    with summary.open("w") as stdout, log.open("w") as stderr:
        proc = subprocess.Popen(command, cwd=TOPIC, stdout=stdout, stderr=stderr)
        try:
            while proc.poll() is None:
                now = time.monotonic()
                if now >= watchdog:
                    timed_out = True
                    proc.terminate()
                    try:
                        proc.wait(timeout=0.25)
                    except subprocess.TimeoutExpired:
                        proc.kill()
                        proc.wait()
                    break
                if now >= next_sample:
                    observe()
                    publisher.sample("running", metrics)
                    next_sample += cadence
                try:
                    proc.wait(timeout=min(1, max(0.01, watchdog - now)))
                except subprocess.TimeoutExpired:
                    pass
        except BaseException:
            if proc.poll() is None:
                proc.terminate()
                try:
                    proc.wait(timeout=1)
                except subprocess.TimeoutExpired:
                    proc.kill()
                    proc.wait()
            raise
    observe()
    if timed_out and not allow_timeout:
        raise TimeoutError(f"{family}{n} {ring} exceeded {seconds}s slot: {log}")
    if proc.returncode and not timed_out:
        raise RuntimeError(f"fmm exited {proc.returncode}: {log.read_text()[-1600:]}")
    gpu = {} if timed_out else json.loads(summary.read_text())
    if not timed_out and not (gpu["launches"] > 0 and gpu["kernel_seconds"] > 0 and gpu["flips"] > 0):
        raise RuntimeError(f"No valid CUDA work reported by {summary}")
    if timed_out:
        print(f"{family}{n} {ring}: time limit reached. Checking complete output files.", flush=True)
    else:
        if gpu["best_rank"] < metrics["best_rank"]:
            metrics["since_improve_s"] = 0.0
        metrics["best_rank"] = gpu["best_rank"]
        metrics["flips"] = (publisher.totals["flips"] or 0) + gpu["flips"]
        metrics["flips_per_s"] = gpu["flips_per_s"]
        if ring == "F3":
            metrics["lift_tested"] = publisher.totals["lift_tested"] + gpu["lift_tested"]
            metrics["lift_ok"] = publisher.totals["lift_ok"] + gpu["lifted"]
    candidates = sorted(output.glob("*.scheme.txt")) if ring == "ZT" else sorted(
        (output / "lifted").glob("*.txt"))
    verified = []
    for path in sorted(candidates, key=lambda p: int(p.name.split("_")[1][1:])):
        if allow_timeout and time.monotonic() >= started + seconds:
            break
        try:
            verified.append((path, checked(fmm, family, n, path,
                                           started + seconds if allow_timeout else None)))
        except TimeoutError:
            if not allow_timeout:
                raise
            break
        except (ValueError, RuntimeError, subprocess.CalledProcessError) as exc:
            if not timed_out:
                raise
            print(f"Rejected a candidate from the interrupted batch: {path.name}: {exc}", flush=True)
    if smoke:
        final = list(output.glob("*_best.scheme.txt"))
        if len(final) != 1:
            raise RuntimeError(f"Expected one CUDA final scheme in {output}")
        call([fmm, "verify", final[0]])
        if ring == "ZT" and not any(path == final[0] for path, _ in verified):
            raise RuntimeError(f"CUDA final scheme lacks independent exact verification: {final[0]}")
    metrics["rank"] = min([exact] + [info["rank"] for _, info in verified])
    publisher.totals = {field: metrics[field] for field in publisher.totals}
    publisher.sample("running", metrics)
    return gpu, verified


def smoke_run(fmm, publisher, work, mode):
    wide = mode == "width-smoke"
    quick = mode == "telemetry-smoke"
    pairs = WIDTH_CASES if wide else (TELEMETRY_CASES if quick else (("ug", 6),))
    evidence = []
    for family, n in pairs:
        publisher.begin_target()
        directory = work / f"{family}{n}"
        directory.mkdir()
        start = (seed_from(fmm, family, 8, directory, None) if wide or quick
                 else existing(fmm, family, n)[1])
        if wide or quick:
            for size in range(9, n + 1):
                start = seed_from(fmm, family, size, directory, start)
        # Exercise the rational lift on a controlled valid F3 seed, in addition
        # to any candidates the GPU harvester sees.
        seed_dir = directory / "lift-test"
        seed_dir.mkdir()
        f3 = search_input(fmm, family, n, start[0], "F3", seed_dir)
        lifted = json.loads(call([fmm, "lift-f3", "--out", seed_dir, f3]))
        if not lifted["lifted"]:
            raise RuntimeError(f"Controlled F3 lift failed for {family}{n}")
        lifts = sorted(seed_dir.glob("*_q.txt"))
        if not lifts:
            raise RuntimeError(f"No rational output from lift-f3 for {family}{n}")
        verified = [checked(fmm, family, n, path) for path in lifts]
        atomic_json(seed_dir / "verification.json", {"lift": lifted, "verified": verified})
        for ring in (("F3",) if quick else ("F3", "ZT")):
            seconds = 5 if quick else ((11 if family == "ug" else 4) if wide else 15)
            gpu, hits = search(fmm, publisher, family, n, ring, start, start[1]["rank"],
                               directory / ring, CONFIG["seed"] + n, seconds,
                               smoke=True, cap=start[1]["rank"])
            if ring == "F3":
                if not gpu.get("lift_tested"):
                    raise RuntimeError(f"GPU harvester did not test a candidate for {family}{n}")
                publisher.screen_outcome = (
                    "improved" if any(hit["rank"] < start[1]["rank"] for _, hit in hits)
                    else "timeout_fallback"
                )
                publisher.sample("running", publisher.last_metrics)
            evidence.append(gpu)
        publisher.finish_target(terminal=(family, n) == pairs[-1])
    return evidence


def install_scheme(fmm, family, n, candidate, directory):
    source, info = candidate
    digest = hashlib.sha256(source.read_bytes()).hexdigest()[:12]
    tag = "zt" if zt(info) else ("z" if info["maxden"] == 1 else "q")
    suffix = f"{n}_r{info['rank']}_{digest}_{tag}.scheme.txt"
    destinations = [(source, STORE / (family + suffix))]
    if family == "ug":
        # The twin script verifies the shape convention by swapping modes A and C.
        twin = directory / ("gt" + suffix)
        if not twin.exists():
            call(["bash", TOPIC / "code/iso_twin.sh", source.relative_to(TOPIC), twin])
        checked(fmm, "gt", n, twin)
        destinations.append((twin, STORE / ("gt" + suffix)))
    for src, dst in destinations:
        if dst.exists():
            if src.read_bytes() != dst.read_bytes():
                raise RuntimeError(f"Refusing to overwrite {dst}")
        else:
            write_new(dst, src.read_text())
    return [dst for _, dst in destinations]


def git(*args):
    return call(["git", "-C", ROOT, *args], timeout=120)


def check_branch():
    if (git("branch", "--show-current").strip() != "main"
            or git("remote", "get-url", "origin").strip() != "https://github.com/hipotures/rad.git"):
        raise RuntimeError("Publication requires main in the RaD checkout")


def publish_wave(fmm, family, n, best, best_zt, directory):
    check_branch()
    if git("status", "--porcelain", "--untracked-files=no"):
        raise RuntimeError("Shared worktree has tracked or staged edits. Retained candidates in work/.")
    git("pull", "--rebase", "origin", "main")
    prior, prior_zt = existing(fmm, family, n)
    paths = []
    for candidate, incumbent in ((best, prior), (best_zt, prior_zt)):
        if incumbent is None or quality(candidate[1]) < quality(incumbent[1]):
            paths.extend(install_scheme(fmm, family, n, candidate, directory))
    text = STATUS.read_text()
    with STATUS.open("w") as stream:
        stream.write(text + f"\n- {family}{n} completed. Verified rank {best[1]['rank']} "
                     f"over {best[1]['ring']}. Verified ternary rank {best_zt[1]['rank']}.\n")
    git("add", "--", *dict.fromkeys([STATUS, *paths]))
    git("diff", "--cached", "--check")
    call([sys.executable, ROOT / "tools/archive_workspace.py", "audit", "--staged-only"], timeout=120)
    git("commit", "-m", f"Record ISSAC {family}{n} 4090 wave")
    try:
        git("push", "origin", "main")
    except subprocess.CalledProcessError:
        git("pull", "--rebase", "origin", "main")
        git("push", "origin", "main")
    git("fetch", "origin", "main")
    git("merge-base", "--is-ancestor", "HEAD", "origin/main")


def campaign(fmm, publisher, work):
    check_branch()
    origin = time.monotonic()
    offset = 0
    previous = {}
    for ns, minutes in CONFIG["phase_minutes"].items():
        n = int(ns)
        for index, (family, size) in enumerate(zip(FAMILIES, minutes, strict=True)):
            publisher.begin_target()
            offset += size * 60
            deadline = origin + offset
            directory = work / f"{family}{n}"
            directory.mkdir()
            old_size = previous.get(family) or existing(fmm, family, 8)[1]
            best_zt = seed_from(fmm, family, n, directory, old_size)
            old_best, _ = existing(fmm, family, n)
            best = min(filter(None, (best_zt, old_best)), key=lambda item: quality(item[1]))
            base_rank = best_zt[1]["rank"]
            screen_baseline = min(base_rank, best[1]["rank"])
            seed = CONFIG["seed"] + n * 1000 + index * 100
            screen_seconds = CONFIG["rational_seconds"]
            if deadline - time.monotonic() < screen_seconds + 60:
                raise RuntimeError(f"Insufficient slot time for {family}{n}")
            if family == "ss":
                tower = write_new(directory / "ss-tower.txt", call([fmm, "ss-tower", str(n)]))
                best = min((best, (tower, checked(fmm, family, n, tower))),
                           key=lambda item: quality(item[1]))
            rational_start = best if best[1]["lcmden"] % 3 else best_zt
            _, lifts = search(fmm, publisher, family, n, "F3", rational_start, best[1]["rank"],
                              directory / "screen", seed, screen_seconds,
                              cap=min(base_rank, best[1]["rank"]) - 1, allow_timeout=True)
            current = min([best, *lifts], key=lambda item: quality(item[1]))
            extension = CONFIG["rational_extension_seconds"]
            fresh_drop = (
                current[1]["rank"] < min(base_rank, best[1]["rank"])
                and time.time() - current[0].stat().st_mtime < extension
            )
            best = current
            for candidate in lifts:
                if zt(candidate[1]) and quality(candidate[1]) < quality(best_zt[1]):
                    best_zt = candidate
            if fresh_drop and best[1]["lcmden"] % 3 and deadline - time.monotonic() > extension + 60:
                _, lifts = search(fmm, publisher, family, n, "F3", best, best[1]["rank"],
                                  directory / "extension", seed + 1, extension,
                                  cap=best[1]["rank"] - 1, allow_timeout=True)
                best = min([best, *lifts], key=lambda item: quality(item[1]))
                best_zt = min([best_zt, *(x for x in lifts if zt(x[1]))],
                              key=lambda item: quality(item[1]))
            publisher.screen_outcome = ("improved" if best[1]["rank"] < screen_baseline
                                        else "timeout_fallback")
            publisher.sample("running", publisher.last_metrics | {"rank": best[1]["rank"]})
            batch = 0
            remaining = int(deadline - time.monotonic()) - 45
            while remaining >= 20:
                _, hits = search(fmm, publisher, family, n, "ZT", best_zt, best[1]["rank"],
                                 directory / f"zt-{batch:02}", seed + 2 + batch,
                                 min(CONFIG["fallback_batch_seconds"], remaining))
                best_zt = min([best_zt, *hits], key=lambda item: quality(item[1]))
                best = min([best, best_zt], key=lambda item: quality(item[1]))
                batch += 1
                remaining = int(deadline - time.monotonic()) - 45
            publish_wave(fmm, family, n, best, best_zt, directory)
            previous[family] = best_zt
            publisher.finish_target(terminal=publisher.targets_done + 1 == publisher.targets_total)


def terminate(_signal, _frame):
    raise SystemExit("Terminated by the supervisor")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("mode", choices=["plan", "probe", "smoke", "telemetry-smoke", "width-smoke", "campaign"])
    parser.add_argument("--fmm", type=Path)
    parser.add_argument("--validator", type=Path)
    parser.add_argument("--spool", type=Path, default=os.environ.get("MV_SPOOL"))
    args = parser.parse_args()
    if args.mode == "plan":
        print(json.dumps(CONFIG, indent=2))
        return
    if not args.fmm:
        parser.error("--fmm is required")
    fmm = args.fmm.resolve(strict=True)
    if args.mode == "probe":
        WORK.mkdir(parents=True, exist_ok=True)
        work = WORK / time.strftime("probe-%Y%m%dT%H%M%SZ", time.gmtime())
        work.mkdir()
        return probe(fmm, work)
    if not args.validator or not args.spool:
        parser.error("--validator and --spool or MV_SPOOL are required")
    validator = args.validator.resolve(strict=True)
    digest = hashlib.sha256(fmm.read_bytes()).hexdigest()
    gate = WORK / f"width-pass-{digest}.json"
    if args.mode == "campaign":
        if not gate.is_file():
            raise SystemExit("Mandatory 81/100-coordinate CUDA and lifting gate has not passed")
        record = json.loads(gate.read_text())
        if record["sha256"] != digest or record["formats"] != [f"{family}{n}" for family, n in WIDTH_CASES]:
            raise SystemExit("Width attestation does not cover this engine")
        cgroup = Path("/proc/self/cgroup").read_text()
        if not re.search(r"/rad-agent-[a-zA-Z0-9-]+[.](?:scope|service)(?:/|$)", cgroup, re.M):
            raise SystemExit("Launch this campaign through rad-agent")
    WORK.mkdir(parents=True, exist_ok=True)
    work = WORK / (args.mode + "-" + time.strftime("%Y%m%dT%H%M%SZ", time.gmtime()))
    work.mkdir()
    # Check that the selected binary can read a tracked exact scheme before
    # registering an experiment with the live collector.
    existing(fmm, "ug", 6)
    signal.signal(signal.SIGTERM, terminate)
    total = {"campaign": len(FAMILIES) * len(CONFIG["phase_minutes"]),
             "width-smoke": len(WIDTH_CASES),
             "telemetry-smoke": len(TELEMETRY_CASES)}.get(args.mode, 1)
    publisher = Publisher(args.spool, validator, work / "telemetry", args.mode, total)
    print(f"Evidence: {work.relative_to(TOPIC)}", flush=True)
    try:
        if args.mode == "campaign":
            campaign(fmm, publisher, work)
        else:
            evidence = smoke_run(fmm, publisher, work, args.mode)
            atomic_json(work / "gpu-results.json", evidence)
            if args.mode == "width-smoke" and not gate.exists():
                atomic_json(gate, {"sha256": digest, "formats": [f"{family}{n}" for family, n in WIDTH_CASES]})
    except BaseException:
        metrics = publisher.last_metrics
        if metrics is not None:
            try:
                publisher.sample("failed", metrics)
            except Exception as error:
                print(f"Failed to publish terminal telemetry: {error}", file=sys.stderr)
        raise


if __name__ == "__main__":
    sys.exit(main())
