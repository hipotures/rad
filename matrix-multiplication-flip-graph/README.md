# Matrix multiplication flip graphs

Exact bilinear (tensor) rank of small matrix multiplication formats `<m,n,p>`, and of related
structured bilinear maps, searched with flip graphs over F2, F3 or `{-1,0,1}`, followed by lifting to Z or Q.

## Status (2026-11-28)

Stage 2 in progress: GPU search over {-1,0,1} and lifting from F2 to Z for the gap formats
`<4,4,5>`, `<4,5,5>`, `<4,5,6>`. See `GOAL.md` (Phase 2 brief).

* Familiarization (2026-11-27): [`reports/familiarization.md`](reports/familiarization.md),
  evidence in [`runs/20261127T2252Z-source-verification`](runs/20261127T2252Z-source-verification/report.md).
* GPU baseline and Rust core (2026-11-28): [`runs/20261128T0010Z-gpu-baseline-rust-core`](runs/20261128T0010Z-gpu-baseline-rust-core/report.md).
  On the RTX 4090 the Medley et al. kernel runs at about 1.0-1.1e9 F2 flips/s (3x3..7x7) and reaches
  `<4,4,4>`:47 from the naive scheme in 10-60 s (5 seeds). The Rust core `code/fmm` (verifier, CPU walker)
  reaches 47 on CPU in 47-99 s (2 seeds, shared CPU), using several times fewer total flips; this is a hypothesis to test.
* Own GPU engine (`code/fmm`, Rust + CUDA): runs [v1](runs/20261128T0040Z-gpu-kernel-v1/report.md),
  [v2](runs/20261128T0130Z-gpu-kernel-v2-groups/report.md), [`<5,5,5>` 300 s](runs/20261128T0200Z-gpu-555-300s/report.md),
  [elite pool + live-slot probing](runs/20261128T0245Z-gpu-elite-pool/report.md). On the same RTX 4090:
  `<4,4,4>`:47 in a median of 7 s vs 33 s for the ALENEX kernel; `<5,5,5>` reaches rank 103/104 in 300 s vs 106/108.
* ZT kernel (search over {-1,0,1}, exact integer verification): [run](runs/20261128T0400Z-gpu-zt-kernel/report.md).
  With plateau-triggered plus transitions every 5e4 steps, `<4,4,4>`:49 over Z in a median of 38 s
  (3 seeds) vs 185 s for Perminov's ternary_flip_graph on 8 CPU threads; `<3,4,5>` reaches 48 in 120 s vs 50.
* F2 → Z sign lifting (`fmm lift`, `code/fmm/rs/lift.rs`): exact test whether an F2 scheme has a
  ternary lift (mod-4 linear sign system + exact search). Controls: the F2 images of 8 known ZT
  records lift back; `<4,4,4>`:47 and the F2 records `<4,5,5>`:73 (Arai) and `<4,5,6>`:89 (Kauers)
  fail already mod 4.
* Lifting gap ([run 20261128T0330Z](runs/20261128T0330Z-lift-gap/report.md)): GPU F2 walks feed CPU
  lift tests (`fmm gpu --harvest`). No F2 scheme of `<4,4,4>` rank 47-48 (159,720 distinct) and no F2
  scheme of `<4,4,5>` rank 60 on the plateau of the Kauers-Moosbauer scheme (337,515 distinct) passes the
  2-adic mod-4 lifting test; at `<4,4,5>` ranks 62-63 rational lifts are frequent (9-29%). Integer
  records of `<4,4,5>`/`<4,5,5>` sit in F2 flip components that stay liftable along random flips.
* Octonion `T_O` (`8x8x8`) ZT reconnaissance ([run 20261129T0810Z](runs/20261129T0810Z-octonion-zt-recon/report.md)):
  `Format::Octonion` (`oct`, matching `hxrdxkxvxd/octonion-rank` / `arXiv:2608.16649`) added to `fmm`.
  On RTX 4070 Ti (`v9-lean`), direct `Z_T` search reaches exact integer rank **30** (matching Cariow–Cariowa)
  from naive rank 64 in 2.3–3.1 s (`--plateau 1000 --slack 8 --pool-delta 2`), then stalls at 30 across ~1.45e11 flips.
* GPU `F3` kernel (`--ring f3`) and octonion `F3` + 3-adic lift check ([run 20261129T0840Z](runs/20261129T0840Z-gpu-f3-octonion/report.md)):
  branchless `f3add` in `walk.cu` runs at `0.87–0.89e9` flips/s on RTX 4070 Ti (`66` regs, ~1.5x `ZT`).
  Started from the rank-30 `ZT` octonion scheme, `F3` reaches verified **rank 21 over `F_3`** in 4.8 s;
  ranks 21–27 have rank-deficient Jacobians, while ranks 28–29 have full Jacobian rank (`512`) and lift into `Z_3`
  (algebraic branch with zero free vars). *Corrected 2026-11-30:* all of them lift mod 9, and ranks 21 and 23
  lift consistently to `3^25` with all coordinates free (`fmm lift-oct`,
  [recheck](runs/20261130T0252Z-oct-f3-lift-recheck/report.md)); an earlier "fail mod 9" claim was wrong.
* **Explicit exact rank-25 octonion multiplication over `Z[1/2]`** ([run 20261129T0855Z](runs/20261129T0855Z-octonion-r25-z12/report.md)):
  Stepping down liftable `F3` schemes (`30 -> 28 -> 27 -> 26 -> 25`) with GPU `F3` harvesting and
  support-preserving 3-adic Hensel lifting (`code/fmm/rs/f3lift.rs`) on RTX 4070 Ti produced **472**
  exact rational rank-25 schemes in under 5 minutes. The cleanest normalized scheme
  ([`octonion_r25_z12.txt`](runs/20261129T0855Z-octonion-r25-z12/results/octonion_r25_z12.txt),
  independently verified by `code/verify_octonion_q.py`) uses only the 7 values `{-2, -1, -1/2, 0, 1/2, 1, 2}`
  and 295 nonzeros — closing the gap from Cariow–Cariowa's explicit 30 down to Jain's certified real 25.
  No rank 24 appeared in 91.7e9 `F3` flips from one liftable rank-25 start.
* **Octonion rank-24 attack (negative)** ([run 20261129T0915Z](runs/20261129T0915Z-octonion-r24-attack/report.md)):
  16 diverse liftable rank-25 starts x 120 s on RTX 4090 (`F3` + `--harvest 24`, 3.46e12 flips): best rank stayed **25** in every run; no rank <= 24 `F3` scheme was observed. Negative for the tested starts/policies only.
* **Structured formats `Format::Struct` (ug/ul/us/ss/gt/ut/st/kt/wt) at n=5,6** ([run 20261129T1003Z](runs/20261129T1003Z-structured-formats-n6/report.md)):
  n=5 calibration matches the catalog for `gt5`=63, `ut5`=32, `kt5`=30 (others not matched in short runs). On uncharted `ut6` (X X^T, X upper triangular) F2 + lifting gave **4,026 exact Z_T schemes of rank 49** (sparsest `nnz = 473`, independently verified) vs our `uu6` = 50. Rank 49 for `ut6` is reproducible at ~20% per 60 s seed on the 4090 (8 of 40 seeds, 18,035 exact Z_T schemes; one long 600 s run found none); 48 not found in 40 seeds. `uu6` under the same policy: 0 of 20 seeds below 50.
  [Literature check](runs/20261129T1003Z-structured-formats-n6/literature.md): the ISSAC catalog (arXiv:2511.10786) stops at n=5 (no size-6 scheme file in flip-cpd), so our n=6 values for `ut`/`uu`/`st`/`wt`/`kt` are not in it. However, an open flip-cpd pull request (#1, 2026-11-25, claims only, no files) reports n=6 ranks `ut6` 50, `uu6` 51, `st6` 63 (Q), `wt6` 77 (Q): ours are lower for `ut6`/`uu6`/`wt6` and, after the rank-57 run, also for `st6` (56 vs 63). Our tensors match the published ones (12 published schemes verified, including `uw5`/`ww5`/`sw5`/`kk5`/`ss5`/`sk5`/`us5`); we improve five published ISSAC '26 `n=5` records: **`uw5` `Z_T` rank 53** ([`uw5_r53_zt.scheme.txt`](runs/20261129T1003Z-structured-formats-n6/results/uw5_r53_zt.scheme.txt), nnz = 461, verified; below published 54 over Z and Q), **`ss5` rank 58 over Q** ([`ss5_r58_q.scheme.txt`](runs/20261129T1003Z-structured-formats-n6/results/ss5_r58_q.scheme.txt), nnz = 729, verified; below published 59 and PR #1's unlifted F3 58), **`ww5` rank 66 over Q** ([`ww5_r66_q.scheme.txt`](runs/20261129T1003Z-structured-formats-n6/results/ww5_r66_q.scheme.txt), nnz = 707, verified; 2 below published 68 and 1 below PR #1's 67), **`sw5` rank 60 over Q** ([`sw5_r60_q.scheme.txt`](runs/20261129T1003Z-structured-formats-n6/results/sw5_r60_q.scheme.txt), nnz = 817, verified; 4 below published 64 and 1 below PR #1's 61), and **`wt5` `Z_T` rank 41** ([`wt5_r41_zt.scheme.txt`](runs/20261129T1003Z-structured-formats-n6/results/wt5_r41_zt.scheme.txt), nnz = 330, verified; 3 below published integer rank 44, vs published Q rank 40), plus at `n=4` **`sw4` `Z_T` rank 33** ([`sw4_r33_zt.scheme.txt`](runs/20261129T1003Z-structured-formats-n6/results/sw4_r33_zt.scheme.txt), nnz = 351, verified; 2 below published integer rank 35, vs published Q rank 31).
  F3 + 3-adic lift (from a ZT start) gave 482 exact rational schemes of rank 63 for `st6` (X X^T, X symmetric; naive 126, ZT 67), and longer 300 s F3 seeds on the 4090 then gave 903 exact rational schemes of rank 57 and **345 of rank 56 = C(8,3) for `st6`** (all verified with `fmm verify-struct`; [scheme](runs/20261129T1003Z-structured-formats-n6/results/st6_r56_q.scheme.txt)), matching the published `st2..st5` pattern C(n+2,3) and reproduced the catalog value `st5` = 35. Same method: `wt6` rank 68 over Q (ZT 69); `kt6` reached **exact ternary `Z_T` rank 55** ([`kt6_r55_zt.scheme.txt`](runs/20261129T1003Z-structured-formats-n6/results/kt6_r55_zt.scheme.txt), nnz = 469, verified; 9.9 s direct ZT with `v11` `--flags 29 --islands 8`, and 384 F2-from-ZT57 2-adic lifts; previously 57, peeling baseline 59). On uncharted 36-entry 6x6 formats (all independently verified `mismatches=0`): via wide 2-adic lifting, **`us6` 86 (`Z_T`)** ([`us6_r86_zt.scheme.txt`](runs/20261129T1003Z-structured-formats-n6/results/us6_r86_zt.scheme.txt)), **`ul6` 79 (`Z_T`)** ([`ul6_r79_zt.scheme.txt`](runs/20261129T1003Z-structured-formats-n6/results/ul6_r79_zt.scheme.txt)), **`sk6` 89 (Q)** ([`sk6_r89_q.scheme.txt`](runs/20261129T1003Z-structured-formats-n6/results/sk6_r89_q.scheme.txt)), **`ss6` 101 (Z)** ([`ss6_r101_z.scheme.txt`](runs/20261129T1003Z-structured-formats-n6/results/ss6_r101_z.scheme.txt)), **`gt6` 106 (Q, SYRK, via S64 F3 + Smirnov `<3,3,6>:40`)** ([`gt6_r106_q.scheme.txt`](runs/20261129T1003Z-structured-formats-n6/results/gt6_r106_q.scheme.txt), also 112 `Z_T`), **`ug6` 106 (Q, TRMM, via S64 F3 + kSparseLam)** ([`ug6_r106_q.scheme.txt`](runs/20261129T1003Z-structured-formats-n6/results/ug6_r106_q.scheme.txt), also 108 `Z[1/8]` and 110 `Z_T`); and via direct 128-bit `S64` `Z_T` search, **`uw6` 88 (Q, via `kSparseLam`; also 89 `Z_T`)** ([`uw6_r88_q.scheme.txt`](runs/20261129T1003Z-structured-formats-n6/results/uw6_r88_q.scheme.txt)), **`uk6` 83 (`Z_T`)** ([`uk6_r83_zt.scheme.txt`](runs/20261129T1003Z-structured-formats-n6/results/uk6_r83_zt.scheme.txt)), **`kk6` 99 (`Z_T`)** ([`kk6_r99_zt.scheme.txt`](runs/20261129T1003Z-structured-formats-n6/results/kk6_r99_zt.scheme.txt)), **`sk6` 100 (`Z_T`)** ([`sk6_r100_zt.scheme.txt`](runs/20261129T1003Z-structured-formats-n6/results/sk6_r100_zt.scheme.txt)), **`sw6` 117 (Q, via `kSparseLam`; also 118 `Z_T`)** ([`sw6_r117_q.scheme.txt`](runs/20261129T1003Z-structured-formats-n6/results/sw6_r117_q.scheme.txt)), **`ww6` 116 (`Z[1/2]`, via `kSparseLam` + balanced `f3lift`; also 119 `Z_T`)** ([`ww6_r116_q.scheme.txt`](runs/20261129T1003Z-structured-formats-n6/results/ww6_r116_q.scheme.txt)), **`sg6` 126 (`Z_T`, SYMM)** ([`sg6_r126_zt.scheme.txt`](runs/20261129T1003Z-structured-formats-n6/results/sg6_r126_zt.scheme.txt)), **`wg6` 126 (`Z_T`)** ([`wg6_r126_zt.scheme.txt`](runs/20261129T1003Z-structured-formats-n6/results/wg6_r126_zt.scheme.txt)), **`kg6` 126 (`Z_T`, projected from `wg6`)** ([`kg6_r126_zt.scheme.txt`](runs/20261129T1003Z-structured-formats-n6/results/kg6_r126_zt.scheme.txt)). First exact `Z_T` schemes at `n = 7` (all verified `mismatches=0`): **`uu7` 74** ([`uu7_r74_zt.scheme.txt`](runs/20261129T1003Z-structured-formats-n6/results/uu7_r74_zt.scheme.txt)), **`ut7` 74** ([`ut7_r74_zt.scheme.txt`](runs/20261129T1003Z-structured-formats-n6/results/ut7_r74_zt.scheme.txt)), **`kt7` 97** ([`kt7_r97_zt.scheme.txt`](runs/20261129T1003Z-structured-formats-n6/results/kt7_r97_zt.scheme.txt)), **`st7` 93 (Q, via F3 + kBurstPlus + probes 8; also 100 `Z_T`)** ([`st7_r93_q.scheme.txt`](runs/20261129T1003Z-structured-formats-n6/results/st7_r93_q.scheme.txt)), **`wt7` 105** ([`wt7_r105_zt.scheme.txt`](runs/20261129T1003Z-structured-formats-n6/results/wt7_r105_zt.scheme.txt)), **`ul7` 127 (`Z_T`, via `fmm border`)** ([`ul7_r127_zt.scheme.txt`](runs/20261129T1003Z-structured-formats-n6/results/ul7_r127_zt.scheme.txt)), **`us7` 135 (`Z_T`, 61 below naive 196, via `fmm border`)** ([`us7_r135_zt.scheme.txt`](runs/20261129T1003Z-structured-formats-n6/results/us7_r135_zt.scheme.txt)), **`uk7` 134 (`Z_T`, 34 below naive 168)** ([`uk7_r134_zt.scheme.txt`](runs/20261129T1003Z-structured-formats-n6/results/uk7_r134_zt.scheme.txt)), **`uw7` 138 (`Z_T`, 58 below naive 196)** ([`uw7_r138_zt.scheme.txt`](runs/20261129T1003Z-structured-formats-n6/results/uw7_r138_zt.scheme.txt)), **`kk7` 170 (`Z_T`, 82 below naive 252, via `fmm border`)** ([`kk7_r170_zt.scheme.txt`](runs/20261129T1003Z-structured-formats-n6/results/kk7_r170_zt.scheme.txt)), **`sk7` 162 (`Z_T`, 132 below naive 294)** ([`sk7_r162_zt.scheme.txt`](runs/20261129T1003Z-structured-formats-n6/results/sk7_r162_zt.scheme.txt)), **`ss7` 194 (`Z_T`, 149 below naive 343)** ([`ss7_r194_zt.scheme.txt`](runs/20261129T1003Z-structured-formats-n6/results/ss7_r194_zt.scheme.txt)), **`sw7` 189 (`Z_T`, 154 below naive 343)** ([`sw7_r189_zt.scheme.txt`](runs/20261129T1003Z-structured-formats-n6/results/sw7_r189_zt.scheme.txt)), **`ww7` 188 (`Z_T`, 155 below naive 343)** ([`ww7_r188_zt.scheme.txt`](runs/20261129T1003Z-structured-formats-n6/results/ww7_r188_zt.scheme.txt)), **`ug7` 176 (`Z[1/2]`, 7x7 TRMM)** ([`ug7_r176_q.scheme.txt`](runs/20261129T1003Z-structured-formats-n6/results/ug7_r176_q.scheme.txt)), **`gt7` 176 (`Z[1/2]`, 7x7 SYRK)** ([`gt7_r176_q.scheme.txt`](runs/20261129T1003Z-structured-formats-n6/results/gt7_r176_q.scheme.txt)), **`sg7` 196 (`Z_T`, 7x7 SYMM, 147 below naive 343)** ([`sg7_r196_zt.scheme.txt`](runs/20261129T1003Z-structured-formats-n6/results/sg7_r196_zt.scheme.txt)), **`wg7` 196 (`Z_T`, 147 below naive 343)** ([`wg7_r196_zt.scheme.txt`](runs/20261129T1003Z-structured-formats-n6/results/wg7_r196_zt.scheme.txt)), **`kg7` 196 (`Z_T`, projected from `wg7`, 98 below naive 294)** ([`kg7_r196_zt.scheme.txt`](runs/20261129T1003Z-structured-formats-n6/results/kg7_r196_zt.scheme.txt)). First exact `Z`/`Q` schemes at `n = 8` via `fmm block8` + 128-bit `S64 F3` (`flags 105` `kBurstPlus + kAutoProbe`, 60 s each on RTX 4070 Ti, all verified `mismatches=0`): **`uu8` 105 (`Z[1/3]`, 1 below block 106; also 106 Z)** ([`uu8_r105_q.scheme.txt`](runs/20261129T1003Z-structured-formats-n6/results/uu8_r105_q.scheme.txt)), **`ut8` 105 (`Z_T`, 1 below block 106)** ([`ut8_r105_zt.scheme.txt`](runs/20261129T1003Z-structured-formats-n6/results/ut8_r105_zt.scheme.txt)), **`kt8` 157 (Q, 13 below block 170, via `kSparseLam`)** ([`kt8_r157_q.scheme.txt`](runs/20261129T1003Z-structured-formats-n6/results/kt8_r157_q.scheme.txt)), **`st8` 174 (Q, 14 below block 188, via `kSparseLam`)** ([`st8_r174_q.scheme.txt`](runs/20261129T1003Z-structured-formats-n6/results/st8_r174_q.scheme.txt)), **`wt8` 173 (Q, 19 below block 192, via `kSparseLam`)** ([`wt8_r173_q.scheme.txt`](runs/20261129T1003Z-structured-formats-n6/results/wt8_r173_q.scheme.txt)), plus pioneer `n = 9` **`uu9` 150 (`Z[1/2]`, 15 below naive 165)** ([`uu9_r150_q.scheme.txt`](runs/20261129T1003Z-structured-formats-n6/results/uu9_r150_q.scheme.txt)), **`ut9` 149 (`Z_T`, 16 below naive 165, via `fmm border`)** ([`ut9_r149_zt.scheme.txt`](runs/20261129T1003Z-structured-formats-n6/results/ut9_r149_zt.scheme.txt)), **`kt9` 245 (Q, 79 below naive 324)** ([`kt9_r245_q.scheme.txt`](runs/20261129T1003Z-structured-formats-n6/results/kt9_r245_q.scheme.txt)), **`st9` 276 (Q, 129 below naive 405)** ([`st9_r276_q.scheme.txt`](runs/20261129T1003Z-structured-formats-n6/results/st9_r276_q.scheme.txt)), **`wt9` 274 (Q, 131 below naive 405)** ([`wt9_r274_q.scheme.txt`](runs/20261129T1003Z-structured-formats-n6/results/wt9_r274_q.scheme.txt)) and `n = 10` **`uu10` 190 (Z, 30 below naive 220)** ([`uu10_r190_z.scheme.txt`](runs/20261129T1003Z-structured-formats-n6/results/uu10_r190_z.scheme.txt)) and **`ut10` 190 (Z, 30 below naive 220)** ([`ut10_r190_z.scheme.txt`](runs/20261129T1003Z-structured-formats-n6/results/ut10_r190_z.scheme.txt)). Four more `st6` seeds found nothing below 63.
* **Structured 6x6 upper-triangular product `uu6`** ([run 20261129T0925Z](runs/20261129T0925Z-structured-uu6/report.md)):
  `Format::UpperTri(n)` (`uuN`) added to `fmm`. Calibrated on `uu5` (matches published ISSAC 2026 record **32** in 0.54 s F2 / 1.96 s ZT).
  On uncharted `uu6` (naive 56, block `2x(3x3)` bound 54), `F2` + 2-adic ternary lifting on RTX 4070 Ti produced **2,978** exact `Z_T = {-1,0,1}` schemes of **rank 50** over `Z` (cleanest [`uu6_r50_zt.scheme.txt`](runs/20261129T0925Z-structured-uu6/results/uu6_r50_zt.scheme.txt), `nnz = 435`, independently verified over all 9,261 tensor entries).
* Supplied survey: [`docs/Matrix Multiplication Flip-Graph SOTA.md`](docs/Matrix%20Multiplication%20Flip-Graph%20SOTA.md)
  (the PDF copy is kept locally only; see `input-manifest.json`).

## Main findings so far

* The survey's characteristic-0 record table matches the Lille catalog for all 35 formats
  with `2 <= m <= n <= p <= 6`. Its key 2026 claims are confirmed by the primary abstracts:
  `R_F2(<3,3,3>)=23`, `R(<3,2,5>)=25`, GPU flip search at more than 1e9 steps/s, `<7,7,7>`:245 over F2,
  and octonion rank between 18 and 25.
* The survey's F2 and Z columns are partly stale or inconsistent. `<3,4,6>` and `<4,4,6>`
  already have integer schemes of ranks 54 and 73, so two of its "lifting gaps" are closed.
* The two F2-only records behind its top targets were checked independently:
  `<4,5,5>`:73 and `<4,5,6>`:89 are valid F2 decompositions.

## Layout

* `GOAL.md`: brief and completion criteria.
* `code/`: fetch, cross-check and F2 scheme verification scripts; `setup_toolchain.sh`/`env.sh` (CUDA + Rust in `work/envs`);
  `alenex_baseline.sh` (GPU baseline build); `fmm/` (Rust crate, sources in `fmm/rs/`).
* `fixtures/`: transcription of the survey's 35-row table and the cited arXiv IDs.
* `runs/`: individual attempts with protocol, compact results and report.
* `reports/`: cross-run synthesis.
* `reproduce.md`: commands. `input-manifest.json`: inputs and hashes.
* `work/` (ignored): environments, downloads, raw fetches.

## Repository integration

This topic sits at the repository root, not under `research/`, because that is where it was designated.
It is whitelisted in the root `.gitignore` and registered in `ROOT_TOPICS` of `tools/archive_workspace.py`.
