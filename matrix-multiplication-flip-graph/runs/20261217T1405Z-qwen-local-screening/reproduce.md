# Reproduction — 20261217T1405Z-qwen-local-screening

All commands are run from the topic directory `matrix-multiplication-flip-graph/`.
Nothing here needs internet access. Raw logs and candidate files live in the ignored
`work/qwen-local-screening/` directory; the tracked `results/` files are the compact
published versions.

## Prerequisites

```bash
source code/env.sh                      # topic-local CUDA 13.4.3 + Rust
python3 -V                              # stdlib only, no third-party packages
nvidia-smi --query-gpu=name --format=csv,noheader   # expect RTX 4070 Ti (sm_89)
```

Pinned campaign binary (reused, not rebuilt):

```bash
FMM=work/builds/cargo-v25/release/fmm
sha256sum $FMM
# a3e4b229e2609616e26a4d080811e32d963721bbd22a6c0000f699089bfa67c0
```

Optional isolated rebuild of the current engine source (control, ~10 min). Two detached `setsid`
attempts failed silently on this host; the reliable form is a transient systemd user service:

```bash
export XDG_RUNTIME_DIR=/run/user/1000 DBUS_SESSION_BUS_ADDRESS=unix:path=/run/user/1000/bus
systemd-run --user --quiet --unit=fmm-qwen-build --collect bash -c \
  "cd code/fmm && source ../../code/env.sh && \
   env CARGO_TARGET_DIR=$PWD/../../work/builds/cargo-qwen1 \
       FMM_NVCC_DEFS='-DFMM_ZT_FAST -DFMM_F2_EXACT -DFMM_LEAN_RNG' \
       cargo build --release > ../../work/qwen-build3.log 2>&1; \
   echo \$? > ../../work/qwen-build3.done"
systemctl --user is-active fmm-qwen-build       # wait for "inactive" + done marker "0"
sha256sum work/builds/cargo-qwen1/release/fmm   # 0dae673d3f8be31cef58... (full: results/binary_equivalence.jsonl)
```

Tracked seed schemes (all verify with `mismatches=0`):

```bash
S=runs/20261129T1003Z-structured-formats-n6/results
for t in "kk 5 kk5_r45_zt" "ul 6 ul6_r76_zt" "uu 6 uu6_r49_zt" "ug 7 ug7_r159_zt"; do
  set -- $t; $FMM verify-struct $1 $2 $S/$3.scheme.txt
done
python3 catalog/verify.py kk 5 $S/kk5_r45_zt.scheme.txt   # independent verifier
```

Expected: `rank=45 nnz=493 maxden=1 mismatches=0`, `rank=76 nnz=730`, `rank=49 nnz=425`,
`rank=159 nnz=3023`.

## Phase 0 — flag support probe (~50 s GPU)

```bash
R=runs/20261217T1405Z-qwen-local-screening
python3 $R/code/phase0_probe.py --fmm $FMM --work work/qwen-local-screening/v25 \
  --results $R/results/phase0_probe_v25.jsonl --seedscheme $S --probe-seconds 8
```

Expected: `rc=0`, `flags_echo` equal to the requested flag word and `honoured=True` for
all six (format, policy) pairs; `regs`/`smem_per_block` depend on the format width, not
on the policy bits. With the pre-`0acdfc681` binary the runner logs
`save_best_supported=false` (the `--save-best` option does not exist there).

## Wave 1 — policy comparison (12 x 30 s, executed twice)

```bash
python3 $R/code/wave1_policy_compare.py --fmm $FMM --work work/qwen-local-screening/v25rerun \
  --results $R/results/wave1_trials_rerun.jsonl --seedscheme $S --trial-seconds 30
```

Schedule and all fixed parameters are in the script docstring and `protocol.json`.
Per-trial counters go to `results/wave1_trials_rerun.jsonl` (the first run of this command produced
`results/wave1_trials_first_run.jsonl`), aggregated cells to the `--stats` target (default
`wave1_stats*.json`). Every trial re-verifies its final scheme (`mismatches=0`). The two runs are an
independent repetition of the identical balanced schedule; their agreement is quantified in
`results/final_metrics.json` (`wave1_reproducibility`, median 0.32%, max 3.42%).

Deterministic policy choice used for Wave 2b (also embedded in
`code/run_remaining_waves.sh`; it aborts instead of defaulting when fewer than 12 trials are
usable):

```bash
python3 - $R/results/wave1_trials_rerun.jsonl <<'PY'
import json, sys, statistics
rows = [json.loads(l) for l in open(sys.argv[1]) if l.strip()]
rows = [r for r in rows if r.get("phase") == "wave1" and r.get("engine_summary")]
assert len(rows) == 12, f"only {len(rows)} usable trials"
per = {}
for fmt in sorted({r["fmt"] for r in rows}):
    for pol in sorted({r["policy"] for r in rows}):
        rs = [r for r in rows if r["fmt"] == fmt and r["policy"] == pol]
        if rs:
            per[(fmt, pol)] = statistics.fmean(r["reductions_per_1e9_flips"] or 0.0 for r in rs)
pols = sorted({p for _, p in per})
score = {p: statistics.fmean(per[(f, p)] for f in {f for f, _ in per} if (f, p) in per) for p in pols}
print(max(sorted(pols), key=lambda p: score[p]))   # -> C
PY
```

## Wave 2a — exact tensor-preserving seed enumeration (CPU only)

```bash
python3 $R/code/wave2_seed_diversify.py --fmm $FMM --work work/qwen-local-screening \
  --results work/qwen-local-screening/wave2_transforms_raw.jsonl \
  --depth2 --diagonal \
  --seed uu:6:$S/uu6_r49_zt.scheme.txt --seed ug:7:$S/ug7_r159_zt.scheme.txt
```

Correctness control (no engine needed, exact integer arithmetic against `A*B`):

```bash
python3 $R/code/wave2_transform_check.py \
  --seed uu:6:$S/uu6_r49_zt.scheme.txt --seed ug:7:$S/ug7_r159_zt.scheme.txt
```

Expected: `RESULT: ALL CHECKS PASSED`.

Compact publication (accepted candidates + statistics, raw log stays ignored):

```bash
python3 $R/code/wave2_summarize.py --raw work/qwen-local-screening/wave2_transforms_raw.jsonl \
  --out $R/results
```

Accepted candidates are also kept in `work/qwen-local-screening/wave2/<fmt>/valid/`; they
regenerate deterministically from the tracked record plus the transformation id recorded
in `results/wave2_transforms_accepted.jsonl`. The six published seeds in `results/seeds/` were
additionally checked with `python3 catalog/verify.py <op> <n> <file>` (all `mismatches=0`,
`maxden=1`).

## Wave 2b — do the transformed seeds search differently (2 x 8 x 45 s)

```bash
V=work/qwen-local-screening/wave2
python3 $R/code/wave2_seed_compare.py --fmm $FMM --work work/qwen-local-screening/v25 \
  --results <trials.jsonl> --records $S --transformed $V --policy C --seconds 45
```

`results/wave2b_trials.jsonl` contains two independent repetitions of this 8-trial paired schedule,
one with `--policy C` (chosen by the rule above) and one with `--policy A` (kept from the supervisor
described in `summary.md` section 8.3). To reproduce, run the command once per policy into separate
files; the aggregate keys them by policy. `--transformed` is read per format from the recorded
candidate ids; the two formats use `$V/uu6/valid/uu6_s1_p3_q4_s+1.scheme.txt` and
`$V/ug7/valid/ug7_s1_p1_q5_s+1.scheme.txt`. Each policy run takes ~6 min and appends its records;
`code/aggregate.py` deduplicates by (label, policy, flags, utc).

## Aggregation

```bash
python3 $R/code/aggregate.py --run $R      # writes results/final_metrics.json
```

Expected: `trials_total: 40`, `trials_verified_mismatches_0: 40`, per-cell Wave 1 table,
Wave 2b paired comparisons and the `diag` equivariance test.

## Binary-to-source equivalence control (4 x 30 s)

```bash
python3 $R/code/binary_equivalence.py --fmm work/builds/cargo-qwen1/release/fmm \
  --work work/qwen-local-screening/qwen1 --seedscheme $S \
  --reference $R/results/wave1_trials_rerun.jsonl \
  --results $R/results/binary_equivalence.jsonl
```

Expected (`0acdfc681` adds 128-coordinate support, not RNG changes): identical final ranks, and
`reductions_per_1e9_flips` within the campaign's own run-to-run spread. Measured: median 0.46%,
max 3.20%. Raw counter equality is **not** expected and not used as the criterion, because the two
measurements ran at different throughput (`throughput_ratio` in the records shows the factor).
