"""Read the structured rank catalog from a local Machina Visualis checkout."""

from __future__ import annotations

import json
import os
from pathlib import Path


def data_root() -> Path:
    override = os.environ.get("MACHINA_VISUALIS_ROOT")
    sibling = Path(__file__).resolve().parents[3] / "machina-visualis"
    checkout = Path(override).expanduser() if override else sibling
    return (checkout / "data").resolve()


def load_formats() -> dict:
    path = data_root() / "live-catalog/rank-catalog.json"
    try:
        catalog = json.loads(path.read_text(encoding="utf-8"))
    except FileNotFoundError as exc:
        raise FileNotFoundError(
            f"Missing {path}. Clone or update hipotures/machina-visualis alongside RaD "
            "or set MACHINA_VISUALIS_ROOT to the checkout directory."
        ) from exc
    except json.JSONDecodeError as exc:
        raise ValueError(f"Invalid JSON in {path}. Update the Machina Visualis checkout.") from exc
    formats = catalog.get("formats") if isinstance(catalog, dict) else None
    if not isinstance(formats, dict) or not formats:
        raise ValueError(f"No structured formats in {path}. Update the Machina Visualis checkout.")
    return formats


def witness_path(record: dict) -> Path:
    """Resolve feed paths relative to the JSON, including ../rank-bounds/."""
    data = data_root()
    rel = Path(record["path"])
    path = (data / "live-catalog" / rel).resolve()
    if rel.is_absolute() or data not in path.parents:
        raise ValueError(f"Expected a relative witness path inside Machina Visualis data: {rel}")
    if not path.is_file():
        raise FileNotFoundError(f"Missing witness {path}. Update the complete Machina Visualis checkout.")
    return path


def zt_path(formats: dict, op: str, n: int) -> Path:
    record = formats.get(op, {}).get(str(n), {}).get("best_zt")
    if not record:
        raise ValueError(f"No Z_T witness in the live catalog for {op}{n}.")
    return witness_path(record)
