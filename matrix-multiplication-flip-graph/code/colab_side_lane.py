#!/usr/bin/env python3
"""One-shot Colab L4 side-lane job for the Agent 4090 cycle loop.

Allocates one L4 session via colab_l4_campaign.acquire_l4 (retried continuously until a genuine L4 is assigned),
uploads the prebuilt local sm_89 `fmm` binary plus one start file, runs a single `fmm gpu`
job, downloads the job directory to OUT, and ALWAYS stops the session in `finally`.

Usage:
  python3 code/colab_side_lane.py --out work/raw/colab-l4-side/<cycle> --job <id> \
      --start <scheme> --seed <n> -- <fmm gpu args without --start/--seed/--out>

Exit codes: 0 job ran, 3 budget guard, 1 other error.
"""

import time
import argparse
from pathlib import Path
import subprocess
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
from colab_l4_campaign import acquire_l4, colab_cmd, colab_exec_py, log, run_local, run_remote_job  # noqa: E402

ROOT = Path(__file__).resolve().parent.parent
MIN_BALANCE = 20.0


def balance(config):
    cp = subprocess.run(colab_cmd(["usage"], config), text=True, capture_output=True, timeout=30.0)
    for line in cp.stdout.splitlines():
        if line.strip().startswith("Current balance:"):
            return float(line.split(":", 1)[1].split()[0])
    return None


def stop(session, config):
    cp = subprocess.run(colab_cmd(["stop", "-s", session], config), text=True, capture_output=True, timeout=60.0)
    log(f"colab stop -s {session}: rc={cp.returncode} {cp.stdout.strip()[:200]} {cp.stderr.strip()[:200]}")


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--session", default="l4-side")
    ap.add_argument("--config", default=None)
    ap.add_argument("--fmm", default=str(ROOT / "work/builds/cargo-v16/release/fmm"))
    ap.add_argument("--start", required=True)
    ap.add_argument("--job", required=True)
    ap.add_argument("--seed", type=int, required=True)
    ap.add_argument("--out", required=True)
    ap.add_argument("--retry-sec", type=int, default=60, help="pause between L4 allocation attempts")
    ap.add_argument("fmm_args", nargs=argparse.REMAINDER)
    a = ap.parse_args()
    fmm_args = [x for x in a.fmm_args if x != "--"]
    out = Path(a.out)
    out.mkdir(parents=True, exist_ok=True)

    bal = balance(a.config)
    log(f"balance before: {bal}")
    if bal is not None and bal < MIN_BALANCE:
        log("budget guard: balance below 20 compute units, skipping")
        return 3

    allocated = False
    try:
        # L4 assignment can take ~10 min: reuse acquire_l4 from colab_l4_campaign (one `colab new`
        # per attempt, stale session stopped before each attempt, T4/failed sessions stopped, retried
        # continuously until a genuine L4 is assigned).
        allocated = True
        acquire_l4(a.session, a.config, retry_sec=a.retry_sec)
        # Setup steps can hit transient `colab exec` client-side timeouts right after assignment
        # (Cycle 79: one timeout aborted the job); retry each step a few times before giving up.
        def retry(step, fn, attempts=4):
            for k in range(1, attempts + 1):
                try:
                    return fn()
                except Exception as exc:  # noqa: BLE001
                    if k == attempts:
                        raise
                    log(f"setup step {step} failed ({k}/{attempts}): {exc!r}; retrying in 15 s")
                    time.sleep(15)

        retry("upload fmm", lambda: run_local(colab_cmd(["upload", "-s", a.session, a.fmm, "/content/fmm"], a.config), timeout=300.0))
        retry("upload start", lambda: run_local(colab_cmd(["upload", "-s", a.session, a.start, "/content/start.txt"], a.config), timeout=120.0))
        retry("chmod", lambda: colab_exec_py(a.session, "import os; os.chmod('/content/fmm', 0o755); print('ok')", a.config, timeout=30.0))
        rc = run_remote_job(a.session, a.config, a.job, ["gpu", "--start", "/content/start.txt"] + fmm_args, a.seed, out)
        log(f"job {a.job} done rc={rc}")
        return 0
    except Exception as exc:  # noqa: BLE001
        log(f"side-lane error: {exc!r}")
        return 1
    finally:
        if allocated:
            stop(a.session, a.config)
        log(f"balance after: {balance(a.config)}")


if __name__ == "__main__":
    sys.exit(main())
