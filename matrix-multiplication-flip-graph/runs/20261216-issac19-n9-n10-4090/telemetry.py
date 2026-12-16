"""Publish fmm GPU summary fields using Machina Visualis protocol v1."""
import ctypes
import json
import os
from datetime import datetime, timezone
from pathlib import Path
import subprocess
import tempfile
import uuid


FIELDS = (
    ("time", "time", "temporal", "Observation time"),
    ("format", "string", "categorical", "Tensor format"),
    ("ring", "string", "categorical", "Search ring"),
    ("start_rank", "integer", "discrete", "Starting search rank"),
    ("best_rank", "integer", "discrete", "Best search rank in the search ring"),
    ("rank", "integer", "discrete", "Best verified characteristic-zero rank"),
    ("launches", "integer", "discrete", "CUDA launches this batch"),
    ("flips", "integer", "discrete", "CUDA flips this batch (final summary)"),
    ("lift_tested", "integer", "discrete", "Candidates lift-tested this batch"),
)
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
    def __init__(self, spool, validator, receipts, label):
        if not spool.is_absolute() or not spool.is_dir():
            raise ValueError("MV_SPOOL must name an existing absolute spool directory")
        self.last_metrics = None
        self.validator = validator
        self.id = f"issac19-{label}-{uuid.uuid4()}"
        self.receipts = receipts
        self.receipts.mkdir()
        self.path = spool / self.id
        self.definition = self.receipts / "definition.json"
        dims = [
            {"id": field, "type": kind, "domain": domain, "label": title}
            | ({"min": 0, "nullable": True} if kind == "integer" else {})
            for field, kind, domain, title in FIELDS
        ]
        definition = {
            "protocol_version": 1, "experiment_id": self.id, "version": 1,
            "title": f"ISSAC structured matrix multiplication · {label}",
            "description": (
                "GPU counters use fmm GPU output. The search rank can be over F3. "
                "The characteristic-zero rank requires independent exact verification. "
                "GPU counters restart at each batch."
            ),
            "datasets": [{"id": "progress", "mode": "append", "dimensions": dims}],
            "widgets": [
                {"id": "progress", "title": "Wave observations", "kind": "table",
                 "datasets": ["progress"]},
            ],
            "layout": [{"title": "Progress", "panels": [
                {"title": "Search and exact verification", "columns": 1,
                 "widgets": ["progress"]},
            ]}],
        }
        atomic_json(self.definition, definition)
        self.validate(self.definition)
        (self.path / "definitions").mkdir(parents=True, mode=0o700)
        (self.path / "pending").mkdir(mode=0o700)
        sync_dir(self.path)
        sync_dir(spool)
        atomic_json(self.path / "definitions/00000001.json", definition)

    def validate(self, *paths):
        result = subprocess.run([self.validator, *paths], capture_output=True, text=True, timeout=10)
        if result.returncode:
            raise RuntimeError(result.stderr or result.stdout)

    def sample(self, status, metrics):
        now = datetime.now(timezone.utc).isoformat(timespec="milliseconds").replace("+00:00", "Z")
        measurement = {
            "protocol_version": 1, "experiment_id": self.id,
            "measurement_id": str(uuid.uuid4()), "definition_version": 1,
            "observed_at": now, "status": status,
            "datasets": {"progress": [{"time": now, **metrics}]},
        }
        name = f"{measurement['measurement_id']}.json"
        receipt = self.receipts / name
        atomic_json(receipt, measurement)
        self.validate(self.definition, receipt)
        atomic_json(self.path / "pending" / name, measurement)
        self.last_metrics = metrics.copy()
