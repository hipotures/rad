#!/usr/bin/env python3
"""Phase 0 flag-support probe for the 2026-12-17 local screening campaign.

Question answered by this script (and nothing else): does the pinned binary
accept each Wave 1 policy flag set for each target format on the Z_T ring, does
it echo the flag word back unmodified, and does the flag word change the kernel
configuration (registers / shared memory) rather than being silently ignored?

Short runs only: --probe-seconds per trial (default 8), i.e. 6 x 8 = 48 s GPU.

Usage:
  python3 phase0_probe.py --fmm <binary> --work <dir> [--probe-seconds 8]
"""

from __future__ import annotations

import argparse
import json
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from fmm_trial import log, run_trial, utcnow  # noqa: E402

FORMATS = {
    "kk5": ("kk", 5, 45),
    "ul6": ("ul", 6, 76),
}
POLICIES = {
    "A": 9,
    "B": 1597,
    "C": 132669,
}


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--fmm", required=True)
    ap.add_argument("--work", required=True, help="ignored scratch directory")
    ap.add_argument("--results", required=True, help="jsonl to append (tracked)")
    ap.add_argument("--seedscheme", required=True, help="dir with tracked seeds")
    ap.add_argument("--probe-seconds", type=int, default=8)
    ap.add_argument("--walks", type=int, default=1024)
    ap.add_argument("--slack", type=int, default=6)
    ap.add_argument("--plateau", type=int, default=20000)
    args = ap.parse_args()

    seeds = {
        "kk5": Path(args.seedscheme) / "kk5_r45_zt.scheme.txt",
        "ul6": Path(args.seedscheme) / "ul6_r76_zt.scheme.txt",
    }
    out_jsonl = Path(args.results)
    out_jsonl.parent.mkdir(parents=True, exist_ok=True)

    order = [("kk5", "A"), ("ul6", "B"), ("kk5", "C"), ("ul6", "A"), ("kk5", "B"), ("ul6", "C")]
    with out_jsonl.open("a", encoding="utf-8") as sink:
        for idx, (fmt, pol) in enumerate(order, start=1):
            op, n, rank = FORMATS[fmt]
            out_dir = Path(args.work) / "probe" / f"{idx:02d}_{fmt}_{pol}"
            log(f"PROBE {idx}/6 {fmt} policy={pol} flags={POLICIES[pol]} {args.probe_seconds}s")
            rec = run_trial(
                fmm=args.fmm,
                op=op,
                n=n,
                fmt=fmt,
                start_scheme=seeds[fmt],
                start_rank=rank,
                flags=POLICIES[pol],
                seed=90900 + idx,
                seconds=args.probe_seconds,
                walks=args.walks,
                slack=args.slack,
                plateau=args.plateau,
                out_dir=out_dir,
                label=f"probe-{idx:02d}-{fmt}-{pol}",
            )
            rec["phase"] = "phase0-probe"
            eng = rec.get("engine_summary") or {}
            rec["kernel_config"] = {
                "regs": eng.get("regs"),
                "smem_per_block": eng.get("smem_per_block"),
                "blocks_per_sm": eng.get("blocks_per_sm"),
                "waves": eng.get("waves"),
                "sms": eng.get("sms"),
            }
            stderr_path = out_dir / "stderr.log"
            rec["stderr_bytes"] = stderr_path.stat().st_size if stderr_path.exists() else 0
            sink.write(json.dumps(rec) + "\n")
            sink.flush()
            log(
                f"  -> rc={rec['returncode']} flags_echo={rec.get('engine_echo_flags')} "
                f"honoured={rec.get('flag_honoured')} best={rec.get('best_rank_engine')} "
                f"fps={eng.get('flips_per_s')} regs={eng.get('regs')} smem={eng.get('smem_per_block')}"
            )
    log(f"probe records -> {out_jsonl}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
