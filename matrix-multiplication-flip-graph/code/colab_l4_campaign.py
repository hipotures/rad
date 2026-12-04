#!/usr/bin/env python3
"""Fault-tolerant Google Colab L4 campaign runner for `fmm` (sm_89 prebuilt binary).

Features:
  - Retries `colab new --gpu L4` cleanly until Google allocates an actual L4
    (guards against silent downgrade to T4 / sm_75).
  - Uploads our prebuilt local sm_89 `fmm` binary + verified F2/F3 start files
    once per VM (zero 14-min nvcc compile on Colab!).
  - Prints `colab url -s <session>` immediately so you can watch in the browser.
  - Runs each `fmm gpu` job detached on the VM (`start_new_session=True`) and
    polls safely so transient websocket blips never kill a running GPU job.
  - Downloads logs and ALL lifted schemes locally after EVERY job into
    `work/raw/colab-<session>/`, auto-reconnecting if a VM expires at 12h/24h.

Examples:
  # Dry-run: generate and `fmm verify` all F2/F3 starts locally without Colab
  python3 code/colab_l4_campaign.py --dry-run

  # 5-minute smoke test on L4 (retries until L4 is available, then runs 2x150s)
  python3 code/colab_l4_campaign.py --session l4-smoke --mode smoke --stop-after

  # Continuous burn campaign (Worker 1..4; use --config /tmp/c1.json for parallel)
  python3 code/colab_l4_campaign.py --session l4-w1 --mode burn --worker 1
"""

from __future__ import annotations

import argparse
from fractions import Fraction
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tarfile
import tempfile
import time


ROOT = Path(__file__).resolve().parent.parent
FMM_DEFAULT = ROOT / "work/builds/fmm-dev/release/fmm"
RES_N6 = ROOT / "runs/20261129T1003Z-structured-formats-n6/results"
RES_OCT = ROOT / "runs/20261129T0855Z-octonion-r25-z12/results/octonion_r25_z12.txt"


def utc_now() -> str:
    return time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime())


def log(msg: str) -> None:
    print(f"[{utc_now()}] {msg}", flush=True)


def run_local(
    cmd: list[str],
    env: dict[str, str] | None = None,
    check: bool = True,
    timeout: float | None = 300.0,
) -> subprocess.CompletedProcess:
    return subprocess.run(cmd, env=env, text=True, capture_output=True, check=check, timeout=timeout)


def colab_cmd(base_args: list[str], config: str | None) -> list[str]:
    cmd = ["colab"]
    if config:
        cmd += ["--config", config]
    cmd += base_args
    return cmd


# ---------------------------------------------------------------------------
# Local start-file preparation (F3 via `fmm to-f3`, F2 via exact odd-den mod 2)
# ---------------------------------------------------------------------------

def convert_to_f2(src: Path, dst: Path, shape: str, name: str) -> None:
    """Convert any odd-denominator Q (`|`-separated) or Z_T (`+/-/0` string) scheme into `fmm` hex F2 format."""
    terms: list[tuple[int, int, int]] = []
    for raw in src.read_text().splitlines():
        line = raw.strip()
        if not line or line.startswith("#") or line.startswith("shape="):
            continue
        _, body = line.split(":", 1)
        body = body.strip()
        masks = []
        if "|" in body:
            parts = [p.strip() for p in body.split("|")]
            assert len(parts) == 3, f"Bad Q scheme line in {src}: {line}"
            for p in parts:
                m = 0
                for idx, tok in enumerate(p.split(",")):
                    frac = Fraction(tok.strip())
                    assert frac.denominator % 2 == 1, f"Even denominator {frac} in {src}; cannot reduce mod 2"
                    if frac.numerator % 2 != 0:
                        m |= 1 << idx
                masks.append(m)
        else:
            parts = body.split()
            assert len(parts) == 3, f"Bad Z_T scheme line in {src}: {line}"
            for p in parts:
                m = 0
                for idx, ch in enumerate(p):
                    if ch in ("+", "-"):
                        m |= 1 << idx
                    elif ch != "0":
                        raise ValueError(f"Unexpected char {ch!r} in {src}: {line}")
                masks.append(m)
        terms.append((masks[0], masks[1], masks[2]))

    out_lines = [
        f"# name={name}",
        f"# rank={len(terms)}",
        "# field=F2",
        f"shape={shape}",
    ]
    for i, (a, b, c) in enumerate(terms):
        out_lines.append(f"{i}: {a:x} {b:x} {c:x}")
    dst.write_text("\n".join(out_lines) + "\n")


def convert_to_f3(fmm_bin: Path, op: str, n: int, src: Path, dst: Path) -> None:
    cp = run_local([str(fmm_bin), "to-f3", op, str(n), str(src)])
    text = cp.stdout
    if op == "oct":
        text = text.replace("shape=oct8\n", "shape=oct\n", 1)
    dst.write_text(text)


def prepare_starts(fmm_bin: Path, starts_dir: Path) -> dict[str, Path]:
    """Generate and `fmm verify` all F2/F3 start files locally."""
    starts_dir.mkdir(parents=True, exist_ok=True)
    built: dict[str, Path] = {}

    f3_specs = [
        ("oct8_r25_f3", "oct", 8, RES_OCT),
        ("ug8_r222_f3", "ug", 8, RES_N6 / "ug8_r222_zt.scheme.txt"),
        ("sw8_r266_f3", "sw", 8, RES_N6 / "sw8_r266_zt.scheme.txt"),
        ("ww8_r267_f3", "ww", 8, RES_N6 / "ww8_r267_zt.scheme.txt"),
        ("kk8_r238_f3", "kk", 8, RES_N6 / "kk8_r238_zt.scheme.txt"),
        ("sk7_r158_f3", "sk", 7, RES_N6 / "sk7_r158_zt.scheme.txt"),
        ("ww7_r181_f3", "ww", 7, RES_N6 / "ww7_r181_zt.scheme.txt"),
        ("sw6_r113_f3", "sw", 6, RES_N6 / "sw6_r113_zt.scheme.txt"),
        ("ww6_r114_f3", "ww", 6, RES_N6 / "ww6_r114_q.scheme.txt"),
        ("ss6_r97_f3",  "ss", 6, RES_N6 / "ss6_r97_q.scheme.txt"),
        ("ug6_r106_f3", "ug", 6, RES_N6 / "ug6_r106_q.scheme.txt"),
        ("us6_r86_f3",  "us", 6, RES_N6 / "us6_r86_zt.scheme.txt"),
        ("uw6_r86_f3",  "uw", 6, RES_N6 / "uw6_r86_zt.scheme.txt"),
        ("uk6_r81_f3",  "uk", 6, RES_N6 / "uk6_r81_zt.scheme.txt"),
        ("wt6_r67_f3",  "wt", 6, RES_N6 / "wt6_r67_q.scheme.txt"),
    ]
    for key, op, n, src in f3_specs:
        dst = starts_dir / f"{key}.txt"
        convert_to_f3(fmm_bin, op, n, src, dst)
        run_local([str(fmm_bin), "verify", str(dst)])
        built[key] = dst

    f2_specs = [
        ("ug7_r165_f2",  "ug7",  RES_N6 / "ug7_r165_zt.scheme.txt"),
        ("ug8_r222_f2",  "ug8",  RES_N6 / "ug8_r222_zt.scheme.txt"),
        ("ul8_r170_f2",  "ul8",  RES_N6 / "ul8_r170_zt.scheme.txt"),
        ("ul6_r78_f2",   "ul6",  RES_N6 / "ul6_r78_zt.scheme.txt"),
        ("kk7_r163_f2",  "kk7",  RES_N6 / "kk7_r163_zt.scheme.txt"),
        ("uu8_r103_f2",  "uu8",  RES_N6 / "uu8_r103_q.scheme.txt"),
        ("ut9_r143_f2",  "ut9",  RES_N6 / "ut9_r143_q.scheme.txt"),
        ("uu10_r189_f2", "uu10", RES_N6 / "uu10_r189_q.scheme.txt"),
        ("ww8_r267_f2",  "ww8",  RES_N6 / "ww8_r267_zt.scheme.txt"),
        ("sk6_r89_f2",   "sk6",  RES_N6 / "sk6_r89_q.scheme.txt"),
    ]
    for key, shape, src in f2_specs:
        dst = starts_dir / f"{key}.txt"
        convert_to_f2(src, dst, shape, key)
        run_local([str(fmm_bin), "verify", str(dst)])
        built[key] = dst

    log(f"Prepared and verified {len(built)} start files in {starts_dir}")
    return built


# ---------------------------------------------------------------------------
# Worker playlists (disjoint across workers 1..4)
# ---------------------------------------------------------------------------

def build_playlist(mode: str, worker: int, job_sec: int, lift_threads: int) -> list[dict]:
    """Return ordered list of job dicts. Each job runs on remote `/content/fmm`."""
    if mode == "smoke":
        s = min(job_sec, 150)
        return [
            {
                "name": "smoke_01_oct8_r25_f3",
                "args": [
                    "gpu", "--start", "/content/starts/oct8_r25_f3.txt",
                    "--seconds", str(s), "--walks", "4096",
                    "--flags", "2027", "--slack", "6", "--plateau", "100000", "--plus-denom", "0",
                    "--harvest", "24", "--lift-threads", str(lift_threads),
                ],
            },
            {
                "name": "smoke_02_sw6_r113_f3",
                "args": [
                    "gpu", "--start", "/content/starts/sw6_r113_f3.txt",
                    "--seconds", str(s), "--walks", "4096",
                    "--flags", "2027", "--slack", "6", "--plateau", "100000", "--plus-denom", "0",
                    "--harvest", "112", "--lift-threads", str(lift_threads),
                ],
            },
        ]

    # Burn mode: 4 disjoint high-ROI playlists (seeds varied every round!)
    def f3_job(name: str, start_key: str, harv: int, slack: int = 6, plateau: int = 100000, extra: list[str] | None = None) -> dict:
        args = [
            "gpu", "--start", f"/content/starts/{start_key}.txt",
            "--seconds", str(job_sec), "--walks", "4096",
            "--flags", "2027", "--slack", str(slack), "--plateau", str(plateau), "--plus-denom", "0",
            "--harvest", str(harv), "--lift-threads", str(lift_threads),
        ]
        if extra:
            args += extra
        return {"name": name, "args": args}

    def f2_job(name: str, start_key: str, harv: int, hrank: int, flags: int = 3183, slack: int = 6, extra: list[str] | None = None) -> dict:
        args = [
            "gpu", "--start", f"/content/starts/{start_key}.txt",
            "--seconds", str(job_sec), "--walks", "4096",
            "--flags", str(flags), "--slack", str(slack), "--plateau", "100000", "--plus-denom", "0",
            "--harvest", str(harv), "--hensel-rank", str(hrank), "--lift-threads", str(lift_threads),
        ]
        if extra:
            args += extra
        return {"name": name, "args": args}

    def naive_f3_job(name: str, fmt: str, harv: int, slack: int = 6) -> dict:
        return {
            "name": name,
            "args": [
                "gpu", "--ring", "f3", "--format", fmt,
                "--seconds", str(job_sec), "--walks", "4096",
                "--flags", "2027", "--slack", str(slack), "--plateau", "100000", "--plus-denom", "0",
                "--pool-delta", "2", "--pool-every", "5",
                "--harvest", str(harv), "--lift-threads", str(lift_threads),
            ],
        }

    if worker == 1:
        # High-ROI F2 kBigBurst (68719, slack 8) double-prize + ww8 hunt (zero overlap with 4090 kt lane)
        return [
            f2_job("w1_uu10_189_f2_bb", "uu10_r189_f2", 188, 188, flags=68719, slack=8),
            f2_job("w1_ut9_143_f2_bb",  "ut9_r143_f2",  142, 142, flags=68719, slack=8),
            f2_job("w1_uu8_103_f2_bb",  "uu8_r103_f2",  102, 102, flags=68719, slack=8),
            f2_job("w1_ug8_222_f2_bb",  "ug8_r222_f2",  221, 221, flags=68719, slack=8),
            f2_job("w1_ug7_165_f2_bb",  "ug7_r165_f2",  164, 164, flags=68719, slack=8),
            f2_job("w1_ww8_267_f2_bb",  "ww8_r267_f2",  266, 266, flags=68719, slack=8),
        ]
    elif worker == 2:
        # Hard n=6 F3 full-Jacobian wall
        return [
            f3_job("w2_sw6_113_f3_s6", "sw6_r113_f3", 112, slack=6),
            f3_job("w2_ww6_114_f3_s6", "ww6_r114_f3", 113, slack=6),
            f3_job("w2_ss6_97_f3_s6",  "ss6_r97_f3",  96,  slack=6),
            f3_job("w2_ug6_106_f3_s6", "ug6_r106_f3", 105, slack=6),
            f3_job("w2_us6_86_f3_s8",  "us6_r86_f3",  85,  slack=8),
            f3_job("w2_uw6_86_f3_s8",  "uw6_r86_f3",  85,  slack=8),
            f3_job("w2_uk6_81_f3_s8",  "uk6_r81_f3",  80,  slack=8),
            f3_job("w2_wt6_67_f3_s8",  "wt6_r67_f3",  66,  slack=8),
        ]
    elif worker == 3:
        # Double-prize cross-block F2 (n=6..10)
        return [
            f2_job("w3_ug7_165_f2_s6",  "ug7_r165_f2",  164, 164, flags=3183,  slack=6),
            f2_job("w3_ug7_165_f2_bb",  "ug7_r165_f2",  164, 164, flags=68719, slack=8),
            f2_job("w3_uu10_189_f2_s6", "uu10_r189_f2", 188, 188, flags=3183,  slack=6),
            f2_job("w3_ut9_143_f2_s6",  "ut9_r143_f2",  142, 142, flags=3183,  slack=6),
            f2_job("w3_ul8_170_f2_s6",  "ul8_r170_f2",  169, 169, flags=3183,  slack=6),
            f2_job("w3_kk7_163_f2_bb",  "kk7_r163_f2",  162, 162, flags=68719, slack=8),
            f2_job("w3_ul6_78_f2_bb",   "ul6_r78_f2",   77,  77,  flags=68719, slack=8),
        ]
    else:
        # Worker 4: 32-bit F3 Lie brackets + column panels + C6 sk6
        return [
            naive_f3_job("w4_lie6_f3",  "lie6",  30, slack=6),
            naive_f3_job("w4_lie7_f3",  "lie7",  64, slack=6),
            naive_f3_job("w4_kg6x3_f3", "kg6x3", 59, slack=6),
            naive_f3_job("w4_sg6x3_f3", "sg6x3", 62, slack=6),
            f2_job("w4_sk6_89_f2_s6",   "sk6_r89_f2", 88, 88, flags=3183, slack=6),
            f2_job("w4_sk6_89_f2_bb",   "sk6_r89_f2", 88, 88, flags=68719, slack=8),
        ]


# ---------------------------------------------------------------------------
# Colab remote helpers
# ---------------------------------------------------------------------------

def colab_exec_py(session: str, code: str, config: str | None, timeout: float = 60.0) -> str:
    cmd = colab_cmd(["exec", "-s", session, "--timeout", str(timeout)], config)
    try:
        cp = subprocess.run(cmd, input=code, text=True, capture_output=True, timeout=timeout + 25.0)
    except subprocess.TimeoutExpired as exc:
        raise TimeoutError(f"colab exec client-side timeout after {timeout + 25.0:.0f}s") from exc
    if cp.returncode != 0:
        raise RuntimeError(f"colab exec failed (rc={cp.returncode}): {cp.stderr or cp.stdout}")
    return cp.stdout


def check_live_l4(session: str, config: str | None) -> str | None:
    """Return GPU info string if `session` is already alive with an L4, else None."""
    try:
        gpu_info = colab_exec_py(
            session,
            "import subprocess; print(subprocess.check_output(['nvidia-smi','--query-gpu=name,memory.total','--format=csv,noheader'], text=True).strip())",
            config,
            timeout=20.0,
        ).strip()
        if "L4" in gpu_info:
            return gpu_info
    except Exception:
        pass
    return None


def acquire_l4(session: str, config: str | None, retry_sec: int, reuse: bool = False) -> None:
    """Retry `colab new --gpu L4` until an actual NVIDIA L4 is assigned (or reuse live L4)."""
    if reuse:
        gpu_info = check_live_l4(session, config)
        if gpu_info:
            log(f"Reusing live L4 session '{session}' -> GPU: {gpu_info}")
            return
        log(f"Session '{session}' not live (or not L4); acquiring fresh L4...")

    env = os.environ.copy()
    env["COLAB_CLI_ASSIGN_RETRIES"] = "0"
    attempt = 0
    while True:
        attempt += 1
        # Clean up any stale session with the same name first
        subprocess.run(colab_cmd(["stop", "-s", session], config), text=True, capture_output=True, timeout=30.0)
        log(f"Attempt #{attempt}: requesting L4 session '{session}'...")
        try:
            cp = subprocess.run(
                colab_cmd(["new", "-s", session, "--gpu", "L4"], config),
                env=env, text=True, capture_output=True, timeout=120.0,
            )
        except subprocess.TimeoutExpired:
            log(f"colab new timed out after 120s. Waiting {retry_sec}s before retry...")
            time.sleep(retry_sec)
            continue
        if cp.returncode == 0:
            # Verify GPU is genuinely an L4 (sm_89), not a silent T4 fallback
            try:
                gpu_info = colab_exec_py(
                    session,
                    "import subprocess; print(subprocess.check_output(['nvidia-smi','--query-gpu=name,memory.total','--format=csv,noheader'], text=True).strip())",
                    config,
                    timeout=30.0,
                ).strip()
            except Exception as e:
                log(f"Allocated session '{session}' but nvidia-smi failed: {e}; retrying...")
                subprocess.run(colab_cmd(["stop", "-s", session], config), text=True, capture_output=True, timeout=30.0)
                time.sleep(retry_sec)
                continue

            log(f"Connected to '{session}' -> GPU: {gpu_info}")
            if "L4" not in gpu_info:
                log(f"WARNING: Google downgraded GPU to '{gpu_info}' (not L4/sm_89). Stopping and retrying in {retry_sec}s...")
                subprocess.run(colab_cmd(["stop", "-s", session], config), text=True, capture_output=True, timeout=30.0)
                time.sleep(retry_sec)
                continue

            # Print live URL and current usage rate for user visibility
            try:
                url_cp = subprocess.run(colab_cmd(["url", "-s", session], config), text=True, capture_output=True, timeout=20.0)
                usage_cp = subprocess.run(colab_cmd(["usage"], config), text=True, capture_output=True, timeout=20.0)
                log(f"Browser URL: {(url_cp.stdout or '').strip()}")
                for line in (usage_cp.stdout or "").splitlines():
                    if line.strip():
                        log(f"  {line.strip()}")
            except Exception:
                pass
            return

        err_tail = (cp.stderr or cp.stdout or "").strip().splitlines()[-3:]
        log(f"L4 unavailable ({' | '.join(err_tail)}). Waiting {retry_sec}s before retry...")
        time.sleep(retry_sec)


def provision_vm(session: str, config: str | None, fmm_bin: Path, starts_dir: Path) -> None:
    """Upload prebuilt sm_89 `fmm` binary (if not already present) and tarball of verified start files."""
    expected_size = fmm_bin.stat().st_size
    has_fmm = False
    try:
        chk = colab_exec_py(
            session,
            f"import os; print('HAS_FMM' if os.path.exists('/content/fmm') and os.path.getsize('/content/fmm') == {expected_size} else 'NO_FMM')",
            config,
            timeout=20.0,
        )
        has_fmm = "HAS_FMM" in chk
    except Exception:
        has_fmm = False

    with tempfile.TemporaryDirectory() as td:
        tar_path = Path(td) / "starts.tar.gz"
        with tarfile.open(tar_path, "w:gz") as tf:
            for p in sorted(starts_dir.glob("*.txt")):
                tf.add(p, arcname=p.name)
        if has_fmm:
            log(f"Remote /content/fmm already present ({expected_size / 1e6:.1f} MB); skipping binary upload.")
        else:
            log(f"Uploading {fmm_bin.name} ({expected_size / 1e6:.1f} MB) to /content/fmm ...")
            run_local(colab_cmd(["upload", "-s", session, str(fmm_bin), "/content/fmm"], config), timeout=300.0)
        log(f"Uploading starts.tar.gz ({tar_path.stat().st_size / 1e3:.1f} KB) ...")
        run_local(colab_cmd(["upload", "-s", session, str(tar_path), "/content/starts.tar.gz"], config), timeout=120.0)

    out = colab_exec_py(
        session,
        """
import os, subprocess, tarfile
os.chmod('/content/fmm', 0o755)
os.makedirs('/content/starts', exist_ok=True)
os.makedirs('/content/jobs', exist_ok=True)
with tarfile.open('/content/starts.tar.gz', 'r:gz') as tf:
    tf.extractall('/content/starts')
cp = subprocess.run(['/content/fmm', 'verify', '/content/starts/oct8_r25_f3.txt'], text=True, capture_output=True)
print('PROVISION_RC', cp.returncode, cp.stdout.strip(), cp.stderr.strip())
""",
        config,
        timeout=60.0,
    )
    log(f"VM provision check: {out.strip()}")
    if "PROVISION_RC 0" not in out:
        raise RuntimeError(f"Uploaded fmm binary failed smoke verify on VM: {out}")


def run_remote_job(
    session: str,
    config: str | None,
    job_id: str,
    fmm_args: list[str],
    seed: int,
    local_out_dir: Path,
) -> int:
    """Launch `fmm` detached on the VM, poll until done, and download results locally."""
    remote_dir = f"/content/jobs/{job_id}"
    full_args = ["/content/fmm"] + fmm_args + ["--seed", str(seed), "--out", remote_dir]

    spec_json = json.dumps({
        "remote_dir": remote_dir,
        "cmd": full_args,
    })
    launch_py = (
        "import json, os, subprocess, sys\n"
        f"spec = json.loads({spec_json!r})\n"
        "rd = spec['remote_dir']\n"
        "os.makedirs(rd, exist_ok=True)\n"
        "with open(rd + '/spec.json', 'w') as f:\n"
        "    json.dump(spec, f)\n"
        "runner = (\n"
        "    'import json, subprocess\\n'\n"
        "    'spec = json.load(open(r\"' + rd + '/spec.json\"))\\n'\n"
        "    'with open(spec[\"remote_dir\"] + \"/stdout.log\", \"w\") as lf:\\n'\n"
        "    '    p = subprocess.run(spec[\"cmd\"], stdout=lf, stderr=subprocess.STDOUT)\\n'\n"
        "    'with open(spec[\"remote_dir\"] + \"/exit.code\", \"w\") as ef:\\n'\n"
        "    '    ef.write(str(p.returncode))\\n'\n"
        ")\n"
        "with open(rd + '/_run.py', 'w') as f:\n"
        "    f.write(runner)\n"
        "p = subprocess.Popen([sys.executable, rd + '/_run.py'], start_new_session=True,\n"
        "                     stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)\n"
        "print('LAUNCHED_PID', p.pid)\n"
    )
    out = colab_exec_py(session, launch_py, config, timeout=30.0)
    log(f"Job {job_id} (seed={seed}): {out.strip()}")

    # Poll every 30s until exit.code appears
    poll_py = f"""
import os, glob
done = os.path.exists({remote_dir + "/exit.code"!r})
rc = open({remote_dir + "/exit.code"!r}).read().strip() if done else ""
lifted = len(glob.glob({remote_dir + "/lifted/*"!r}))
tail = ""
if os.path.exists({remote_dir + "/stdout.log"!r}):
    lines = open({remote_dir + "/stdout.log"!r}).read().splitlines()
    tail = lines[-1] if lines else ""
print(f"DONE={{int(done)}} RC={{rc}} LIFTED={{lifted}} TAIL={{tail}}")
"""
    t0 = time.time()
    consec_poll_errs = 0
    while True:
        time.sleep(30)
        elapsed = int(time.time() - t0)
        try:
            status = colab_exec_py(session, poll_py, config, timeout=30.0).strip()
            consec_poll_errs = 0
        except Exception as exc:
            consec_poll_errs += 1
            log(f"  [{job_id} {elapsed}s] transient poll error ({consec_poll_errs}/5): {exc}")
            if consec_poll_errs >= 5:
                raise RuntimeError(f"5 consecutive poll failures on {session}: {exc}") from exc
            continue
        if "DONE=1" in status:
            log(f"Job {job_id} finished ({elapsed}s): {status}")
            break
        log(f"  [{job_id} {elapsed}s] {status}")

    # Pack remote job directory and download locally. Packing runs detached on the VM and is polled via a marker
    # file: a synchronous `colab exec` has a ~55 s client-side limit, and big jobs (>100k mod4 files, >10k lifts;
    # side-lane c97 / c99 on 2026-12-04) failed here, so the results were lost when the session was stopped.
    tar_remote = f"/content/jobs/{job_id}.tar.gz"
    marker = f"/content/jobs/{job_id}.packed"
    pack_code = (
        "import tarfile, pathlib\n"
        f"with tarfile.open({tar_remote!r}, 'w:gz') as tf:\n"
        f"    tf.add({remote_dir!r}, arcname={job_id!r})\n"
        f"pathlib.Path({marker!r}).write_text('ok')\n"
    )
    colab_exec_py(
        session,
        "import subprocess, sys\n"
        f"subprocess.Popen([sys.executable, '-c', {pack_code!r}], start_new_session=True,\n"
        "                 stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)\n"
        "print('PACKING')\n",
        config,
        timeout=30.0,
    )
    for k in range(80):  # up to ~20 min
        time.sleep(15)
        try:
            st = colab_exec_py(session, f"import os; print('PACKED' if os.path.exists({marker!r}) else 'WAIT')", config, timeout=30.0)
        except Exception as exc:  # noqa: BLE001
            log(f"  [{job_id}] pack poll error ({k + 1}): {exc}")
            continue
        if "PACKED" in st:
            break
    else:
        raise RuntimeError(f"packing {remote_dir} did not finish within ~20 min")
    local_out_dir.mkdir(parents=True, exist_ok=True)
    local_tar = local_out_dir / f"{job_id}.tar.gz"
    for k in range(1, 5):
        try:
            run_local(colab_cmd(["download", "-s", session, tar_remote, str(local_tar)], config), timeout=900.0)
            break
        except Exception as exc:  # noqa: BLE001
            if k == 4:
                raise
            log(f"  [{job_id}] download failed ({k}/4): {exc!r}; retrying in 15 s")
            time.sleep(15)
    with tarfile.open(local_tar, "r:gz") as tf:
        tf.extractall(local_out_dir)
    local_tar.unlink(missing_ok=True)

    # Clean up remote job artifacts to keep VM disk clean
    colab_exec_py(
        session,
        f"import shutil, os; shutil.rmtree({remote_dir!r}, ignore_errors=True); os.remove({tar_remote!r}) if os.path.exists({tar_remote!r}) else None",
        config,
        timeout=30.0,
    )

    lifted_files = list((local_out_dir / job_id / "lifted").glob("*")) if (local_out_dir / job_id / "lifted").exists() else []
    if lifted_files:
        log(f"*** NEW LIFT(S) FOUND in {job_id}: {len(lifted_files)} file(s) -> {local_out_dir / job_id / 'lifted'} ***")
    return len(lifted_files)


def main() -> int:
    ap = argparse.ArgumentParser(description="Colab L4 campaign runner for fmm (sm_89).")
    ap.add_argument("--session", default="l4-smoke", help="Colab session name")
    ap.add_argument("--mode", choices=["smoke", "burn"], default="smoke", help="smoke (~5m) or burn (continuous)")
    ap.add_argument("--worker", type=int, choices=[1, 2, 3, 4], default=1, help="Disjoint worker playlist (1..4)")
    ap.add_argument("--job-sec", type=int, default=1800, help="Seconds per job in burn mode (default 1800 = 30 min)")
    ap.add_argument("--lift-threads", type=int, default=8, help="CPU lift threads on L4 VM (default 8)")
    ap.add_argument("--retry-sec", type=int, default=90, help="Seconds between L4 allocation retries (default 90)")
    ap.add_argument("--config", default=None, help="Optional isolated colab-cli state file for parallel workers")
    ap.add_argument("--fmm-bin", type=Path, default=FMM_DEFAULT, help="Path to prebuilt sm_89 fmm binary")
    ap.add_argument("--stop-after", action="store_true", help="Stop VM after smoke mode completes")
    ap.add_argument("--reuse", action="store_true", help="Reuse an already-live L4 session instead of stopping/reallocating")
    ap.add_argument("--dry-run", action="store_true", help="Only build & verify start files locally and print playlist")
    args = ap.parse_args()

    if not args.fmm_bin.exists():
        raise SystemExit(f"Missing prebuilt sm_89 binary: {args.fmm_bin}")

    local_out = ROOT / "work/raw" / f"colab-{args.session}"
    starts_dir = local_out / "starts"
    prepare_starts(args.fmm_bin, starts_dir)
    playlist = build_playlist(args.mode, args.worker, args.job_sec, args.lift_threads)

    if args.dry_run:
        log(f"DRY-RUN OK! Mode={args.mode}, Worker={args.worker}, {len(playlist)} jobs in playlist:")
        for i, job in enumerate(playlist, 1):
            log(f"  {i:02d}. {job['name']} -> {' '.join(job['args'])}")
        return 0

    round_idx = 0
    total_lifts = 0
    first_try = True
    while True:
        try:
            acquire_l4(args.session, args.config, args.retry_sec, reuse=(args.reuse and first_try))
            first_try = False
            provision_vm(args.session, args.config, args.fmm_bin, starts_dir)
            while True:
                round_idx += 1
                for idx, job in enumerate(playlist):
                    seed = 500000 + args.worker * 100000 + round_idx * 100 + idx
                    job_id = f"r{round_idx:03d}_{job['name']}"
                    total_lifts += run_remote_job(
                        args.session, args.config, job_id, job["args"], seed, local_out
                    )
                usage_cp = subprocess.run(colab_cmd(["usage"], args.config), text=True, capture_output=True, timeout=20.0)
                log(f"Round {round_idx} complete (total_lifts={total_lifts}). Usage: {(usage_cp.stdout or '').strip().replace(chr(10), ' | ')}")
                if args.mode == "smoke":
                    if args.stop_after:
                        log(f"Stopping smoke session '{args.session}'...")
                        subprocess.run(colab_cmd(["stop", "-s", args.session], args.config), text=True, capture_output=True, timeout=30.0)
                    else:
                        log(f"Smoke complete! Session '{args.session}' kept alive for inspection (stop with: colab stop -s {args.session}).")
                    return 0
        except KeyboardInterrupt:
            log(f"Interrupted by user. Stopping session '{args.session}'...")
            subprocess.run(colab_cmd(["stop", "-s", args.session], args.config), text=True, capture_output=True, timeout=30.0)
            return 130
        except Exception as e:
            log(f"Session error: {e}. Will re-acquire L4 in {args.retry_sec}s...")
            time.sleep(args.retry_sec)


if __name__ == "__main__":
    sys.exit(main())
