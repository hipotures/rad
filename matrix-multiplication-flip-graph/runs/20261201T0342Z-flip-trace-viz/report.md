# Flip-graph search history as a growing tree (sw4, 64 -> 33)

## Question

Can one GPU flip-graph search be recorded completely enough to draw it as a tree (who descended
where, and where restarts forked the population), and does such a picture show the dynamics of
the search?

## Method

* New `fmm gpu --trace FILE` (code/fmm/rs/main.rs). After every kernel launch it writes JSONL:
  a `d` line per walk whose best rank dropped (`t`, launch `l`, walk `w`, `from`, `r`, `nnz` of
  its best scheme), a `c` line per pool restart (walk `w` overwritten by the best scheme of walk
  `src` at rank `r`), and for the first `--trace-sample` walks (32) a `p` line with the rank and
  nnz of the current scheme, plus the full best scheme (`s`) on each of their drops. `start` and
  `end` lines carry the settings and the final best rank.
* New `--launch-ramp N`: the first launch runs N steps per walk, each next one 1.25x more, up to
  `--launch-steps`. It gives fine time resolution for the fast initial descent without slowing
  the plateau phase.
* Tree reconstruction (in the page): every walk points at its current node; a drop adds a child
  of that node at the new rank; a restart points the overwritten walk at the source walk's node,
  so later drops of both walks become siblings (a fork). Parents always precede children, and
  every child has a lower rank than its parent (checked on the selected trace).
* Settings of the published sw4 record run (`--flags 29 --islands 8 --probes 32 --slack 8
  --plus-denom 0`, 4096 walks) plus restarts `--pool-delta 2 --pool-every 5`, RTX 4070 Ti.

## Results

| attempt | launches | best | time to 33 |
|---|---:|---:|---:|
| sw4-nopool (200k steps/launch) | 33 | 34 | - |
| sw4-pool (200k steps/launch) | 30 | 34 | - |
| sw4-pool-ls2k seeds 1, 2, 3 (2k steps/launch) | 1899-2598 | 35, 34, 34 | - |
| **sw4-ramp seed 1** (ramp 500) | 47 | **33** | **45.4 s** |
| sw4-ramp seeds 2, 3, 4 | 55-57 | 35, 35, 35 | - |

Data: [`results/runs.jsonl`](results/runs.jsonl); raw traces as gzip copies in
[`../../evidence/20261201T0342Z-flip-trace`](../../evidence/20261201T0342Z-flip-trace).

Selected trace (sw4-ramp seed 1): 32,326 rank drops, 11,887 restarts, 57 launch times. The record
lineage has 14 drops, 64 -> 58 -> 56 -> 55 -> 51 -> 48 -> 47 -> 44 -> 42 -> 40 -> 39 -> 38 -> 37
-> 34 -> 33, and passes through 5 walks via restarts. Global bests: 56 at 0.16 s, 42 at 0.60 s,
36 at 1.24 s, 34 at 6.97 s, 33 at 45.44 s ([`results/sw4-s1-global-bests.json`](results/sw4-s1-global-bests.json)).

The new rank-33 scheme ([`results/sw4_r33_cb48b42e4e43fd78.scheme.txt`](results/sw4_r33_cb48b42e4e43fd78.scheme.txt))
verifies exactly (`fmm verify-struct sw 4`: mismatches=0) and has nnz 326, sparser than the
published sw4 rank-33 scheme (nnz 351).

Observed density pattern (sampled walks and all drop events): nnz rises from 192 (naive) to about
560-610 while flips mix terms, then falls with further reductions (the record has 326).

## Visualisation

[`code/viz/flip-tree.html`](../../code/viz/flip-tree.html): radial tree (rings = ranks, 64 in the
centre), replay in log time, gold ancestry of the record (or of any clicked branch), rank over time
(best, median, 10-90% band of all walks), rank against nnz, and the barcode of the best scheme at
the chosen time. It fetches `trace.jsonl` and `bests.json` from its own directory (served copies of
the selected trace and of `results/sw4-s1-global-bests.json`). Preview published as a private
claude.ai artifact.

## Limitations

* One traced run reached the record (1 of 4 ramp seeds in 60 s); the tree shows that run only.
* Tracing reads every walk's state after each launch; with short fixed launches it cut throughput
  enough to miss 33 (ls2k attempts). The ramp keeps the overhead to the first second.
* Drops are recorded per launch, so one launch can show a multi-rank drop as one edge (21,486 of
  32,326 drops are by 1; the rest by 2-8).
* Pool copies change which walks exist at a given rank, so GPU runs are not reproducible
  bit-for-bit across machines.

## Reproduce

```bash
source code/env.sh && (cd code/fmm && cargo build --release)
F=$CARGO_TARGET_DIR/release/fmm; o=work/raw/flip-trace/sw4-ramp-s1; mkdir -p $o
$F gpu --ring ZT --format sw4 --flags 29 --islands 8 --probes 32 --slack 8 --plus-denom 0 \
  --walks 4096 --seconds 60 --target 33 --seed 1 --pool-delta 2 --pool-every 5 \
  --launch-ramp 500 --out $o --trace $o/trace.jsonl > $o/summary.json 2> $o/events.log
$F verify-struct sw 4 $o/sw4_r33_*.scheme.txt
```

To view: serve `code/viz/flip-tree.html` next to `trace.jsonl` (the trace) and `bests.json`
(the improvement schemes as a JSON array of file texts) from any static web server.

## Next step

Trace more formats (uw5 to 53, kk5 over F3) and add the per-flip animation for a small case
(2x2x2 to rank 7), then move the page to the public scheme gallery.

## Publication (2026-12-01)

The page was ported to the public visualisation site hipotures/machina-visualis
(`flip-graph/search-tree.html`, `assets/tree.js`, data in `data/flip-graph/sw4/`, commit `be0ae47`),
<https://hipotures.github.io/machina-visualis/flip-graph/search-tree.html>, together with the
scheme gallery that moved there from hipotures/conjectures (`31a1506`). `code/viz/flip-tree.html`
here is the original prototype.
