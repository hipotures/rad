"""Publish fmm GPU summary fields using Machina Visualis protocol v1."""
import ctypes
import json
import os
from datetime import datetime, timezone
from pathlib import Path
import subprocess
import tempfile
import uuid


DEFINITION = Path(__file__).with_name("definitions") / "00000001.json"
PHASES = {"rational_screen", "zt_fallback"}
SCREEN_OUTCOMES = {"running", "improved", "timeout_fallback", "done"}
RENAME_NOREPLACE = 1
AT_FDCWD = -100
renameat2 = ctypes.CDLL(None, use_errno=True).renameat2
renameat2.argtypes = [ctypes.c_int, ctypes.c_char_p, ctypes.c_int, ctypes.c_char_p, ctypes.c_uint]


def sync_dir(path):
    fd = os.open(path, os.O_RDONLY | os.O_DIRECTORY)
    try:
        os.fsync(fd)
    finally:
        os.close(fd)


def atomic_json(path, value):
    data = json.dumps(value, separators=(",", ":"), allow_nan=False).encode()
    if len(data) > 1024 * 1024:
        raise ValueError("Machina Visualis document exceeds 1 MiB")
    fd, temp = tempfile.mkstemp(dir=path.parent, suffix=".tmp")
    try:
        with os.fdopen(fd, "wb") as stream:
            stream.write(data)
            stream.flush()
            os.fsync(stream.fileno())
        if renameat2(AT_FDCWD, os.fsencode(temp), AT_FDCWD, os.fsencode(path),
                     RENAME_NOREPLACE) != 0:
            error = ctypes.get_errno()
            raise OSError(error, os.strerror(error), str(path))
        sync_dir(path.parent)
    finally:
        Path(temp).unlink(missing_ok=True)


class Publisher:
    def __init__(self, spool, validator, receipts, label, targets_total):
        if not spool.is_absolute() or not spool.is_dir():
            raise ValueError("MV_SPOOL must name an existing absolute spool directory")
        self.last_metrics = None
        self.targets_total = targets_total
        self.targets_done = 0
        self.validator = validator
        self.id = f"issac19-{label}-{uuid.uuid4()}"
        self.receipts = receipts
        self.receipts.mkdir()
        self.path = spool / self.id
        self.definition = self.receipts / "definition.json"
        definition = json.loads(DEFINITION.read_text())
        definition["experiment_id"] = self.id
        definition["title"] += f" · 4090 {label}"
        atomic_json(self.definition, definition)
        self.validate(self.definition)
        (self.path / "definitions").mkdir(parents=True, mode=0o700)
        (self.path / "pending").mkdir(mode=0o700)
        sync_dir(self.path)
        sync_dir(spool)
        atomic_json(self.path / "definitions/00000001.json", definition)

    def begin_target(self):
        self.wave = self.targets_done + 1
        self.screen_outcome = "running"
        self.totals = {"flips": None, "lift_tested": 0, "lift_ok": 0}

    def finish_target(self, *, terminal):
        self.targets_done += 1
        self.screen_outcome = "done"
        self.sample("completed" if terminal else "running", self.last_metrics)

    def validate(self, *paths):
        result = subprocess.run([self.validator, *paths], capture_output=True, text=True, timeout=10)
        if result.returncode:
            raise RuntimeError(result.stderr or result.stdout)

    def sample(self, status, metrics):
        if metrics["phase"] not in PHASES or self.screen_outcome not in SCREEN_OUTCOMES:
            raise ValueError("Invalid ISSAC progress phase or screen outcome")
        now = datetime.now(timezone.utc).isoformat(timespec="milliseconds").replace("+00:00", "Z")
        measurement = {
            "protocol_version": 1, "experiment_id": self.id,
            "measurement_id": str(uuid.uuid4()), "definition_version": 1,
            "observed_at": now, "status": status,
            "datasets": {"progress": [{
                "time": now, **metrics, "screen_outcome": self.screen_outcome,
                "saved": metrics["start_rank"] - metrics["best_rank"],
                "wave": self.wave, "waves_done": self.targets_done,
                "targets_done": self.targets_done, "targets_total": self.targets_total,
            }]},
        }
        name = f"{measurement['measurement_id']}.json"
        receipt = self.receipts / name
        atomic_json(receipt, measurement)
        self.validate(self.definition, receipt)
        atomic_json(self.path / "pending" / name, measurement)
        self.last_metrics = metrics.copy()
