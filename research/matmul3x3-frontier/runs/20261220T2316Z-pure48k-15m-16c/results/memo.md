Run a 15-minute 16-core pure 48k flip+reduce F_2 closing sweep (~180k independent rank-23 components) with live Machina Visualis telemetry.

## Hypothesis and scope
Prior runs collected 17,966 independent rank-23 F_2 components (11,798 campaign + 6,168 live smoke) and 4,945 external schemes (incl. arXiv:2611.31155), with 0 components > 13,248, 0 at d_F2 <= 59, and all d_F2 = 60 comps in {4096, 10560, 13248}. This 15-minute (900 s) 16-core sweep multiplies the independent sample 10x (~180k comps) to tighten the statistical bound on rare disconnected F_2 classes (frequency ~1/50k -> ~97% detection probability).

## Paths and configuration
- Binary: `./pure48k_mv` (built from `code/pure48k_mv.cpp`, commit `92db919be`, 0 warnings)
- Self-check fixture: `./seed_c4096.txt` (`comp_size=4096, min_d_f2=60, min_std_fl_f2=55`)
- Outputs: `./out/{summary.json,comps.jsonl,alerts.jsonl,hits.jsonl}`
- Telemetry: live Machina Visualis via injected `MV_SPOOL`, `session.id = A2_SESSION`, `cadence = 30 s`
- Parameters: `seconds=900`, `threads=16`, `steps=48000`, `seed=2026122299`, `bfs_cap=45000`
- Stop handling: honors `.a2/stop` and exits `75` cleanly with terminal `status: "interrupted"` MV measurement.

## Decision thresholds
- Alert (`alerts > 0`): verify any hit with `r <= 22`, `comp_size > 13,248`, `min_d_f2 <= 59`, `min_std_fl_f2 <= 51`, or `d_F2 = 60` outside `{4096, 10560, 13248}` immediately with `code/check.py` / `screen_f2` / `comp_invariant`.
- Zero alerts (`alerts == 0`): persist compact summary and close the `pure 48k F_2` closing sweep (no further blind scaling without a new hypothesis).

## Checkpoint format
Immutable per-measurement MV JSON files (`definitions/00000001.json` + `pending/<uuid>.json`) and append-only `./out/comps.jsonl` + `./out/alerts.jsonl` + final `./out/summary.json`.

## Learned context
See `./LEARNED.md` and `runs/20261220T2236Z-campaign-27to23/report.md` and `runs/20261220T2246Z-pure48k-mv-smoke/report.md`.
