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

Optional isolated rebuild of the current engine source (control, ~10 min):

```bash
source code/env.sh
( cd code/fmm && setsid nohup bash -c \
  'env CARGO_TARGET_DIR=$PWD/../../work/builds/cargo-qwen1 \
       FMM_NVCC_DEFS="-DFMM_ZT_FAST -DFMM_F2_EXACT -DFMM_LEAN_RNG" cargo build --release; \
    echo $? > ../../work/qwen-build2.done' )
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

## Wave 1 — policy comparison (12 x 30 s)

```bash
python3 $R/code/wave1_policy_compare.py --fmm $FMM --work work/qwen-local-screening/v25 \
  --results $R/results/wave1_trials.jsonl --seedscheme $S --trial-seconds 30
```

Schedule and all fixed parameters are in the script docstring and `protocol.json`.
Per-trial counters go to `results/wave1_trials.jsonl`, aggregated cells to
`results/wave1_stats.json`. Every trial re-verifies its final scheme
(`mismatches=0`) and always keeps one (`trial_best.scheme.txt` per trial directory).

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
in `results/wave2_transforms_accepted.jsonl`.

## Wave 2b — do the transformed seeds search differently (8 x 45 s)

```bash
V=work/qwen-local-screening/wave2
python3 $R/code/wave2_seed_compare.py --fmm $FMM --work work/qwen-local-screening/v25 \
  --results $R/results/wave2b_trials.jsonl --records $S --transformed $V/uu6/valid \
  --policy A --seconds 45
```

(`--transformed` is read per format from the recorded candidate ids; the two formats use
`$V/uu6/valid/uu6_s1_p3_q4_s+1.scheme.txt` and `$V/ug7/valid/ug7_s1_p1_q5_s+1.scheme.txt`.)

## Binary-to-source equivalence control (4 x 30 s)

```bash
python3 $R/code/binary_equivalence.py --fmm work/builds/cargo-qwen1/release/fmm \
  --work work/qwen-local-screening/qwen1 --seedscheme $S \
  --reference $R/results/wave1_trials.jsonl \
  --results $R/results/binary_equivalence.jsonl
```

Expected: `reductions`, `plus`, `misses`, `resets` identical for the same seed. If they
are identical the Wave 1 comparison is binary-independent; any mismatch is reported as a
limitation instead of being merged.
