# Four-track swarm census: exact lower-bound proofs, class closure, external catalogs, and escape ablations

Date: 2026-12-20 UTC. Scope: four parallel bounded tracks (`<= 4` CPU cores each, total `<= 16` cores) investigating whether rank-23 `T_{3,3,3}` integer decompositions can beat `one-shot <= 54` (standard basis, current best `55`) or `core <= 50` (unimodular target basis, current best `51`). All durable source files and compact measurements from `work/swarm-{oneshot54,c4096,nonbin,rank23-plus}/` are retained under `code/` and `results/` in this directory; large external downloads (`48 MB`), compiled binaries, and `work/swarm-nonbin/{verified_z.jsonl,eval_results.jsonl}` remain in ignored `work/`.

No decomposition improving `one-shot <= 54` or `core <= 50` was found. Instead, the run produced an **exact `F_2` obstruction proof closing all 188 distinct raw `F_2` components encountered across local and external catalogs** (including 32,208 nodes across the 5 largest classes), plus strong negative evidence from 4,945 verified external schemes and 354,595 unique local non-binary `Z` schemes.

## 1. Track `oneshot54`: exact `GL_3(Z)^3` and `GL_9(Z)^3` obstruction proof

Key sources: [screen_f2.c](code/screen_f2.c), [verify_all_classes.c](code/verify_all_classes.c), [q1_audit.py](code/q1_audit.py), [q2_gl3_exact.c](code/q2_gl3_exact.c), [q2_proof_f2.c](code/q2_proof_f2.c), [q3_core_audit.c](code/q3_core_audit.c), [q3_all_d60_63.c](code/q3_all_d60_63.c), [q3_d61_check.c](code/q3_d61_check.c).
Key results: [screen_all_results.jsonl](results/oneshot54/screen_all_results.jsonl), [idx7_oneshot55.json](results/oneshot54/idx7_oneshot55.json), [idx5_oneshot56.json](results/oneshot54/idx5_oneshot56.json).

### Audit of `floor = 52` gap and `+14` combining layer
* `code/check.py` enforces strictly per-leg circuits (`b = I_9`), `s in {-1, +1}` (`i == j` doubling allowed), and a fixed `+14 = 23 - 9` output combining layer (when all 23 products have nonzero `C`-rows and `rank(C) = 9`, merging duplicate/signed `C`-rows still costs `23 - d_C` additions plus `d_C - 9` = `14`).
* Across all 54 verified models in `runs/20261220T2125Z-hunt-floor53/results/floor53.jsonl` (`3` at `std_floor = 52`, `51` at `std_floor = 53`), `0 / 162` legs close with 0 helpers under `±1` (including `i == j`) or even under arbitrary `a*x + b*y` over `Q`.
* Exact unrestricted evaluations on the three `std_floor = 52` models:
  * `idx=7`: helpers `[1, 1, 1]`, exact optimum **`55`** (`[14, 14, 13] + 14 = 55`, verified by `code/check.py`: [idx7_oneshot55.json](results/oneshot54/idx7_oneshot55.json)).
  * `idx=5`: helpers `[2, 1, 1]`, exact optimum **`56`** ([idx5_oneshot56.json](results/oneshot54/idx5_oneshot56.json)).
  * `idx=43`: helpers `['>=3', 2, '>=3']`, exact optimum `>= 60`.

### Reduction theorem over `GL_3(Z)^3`, `GL_9(Z)^3`, and mod-2-nonzero `Z` lifts
* For every `(P, Q, R) in GL_3(Z)^3` (no entry bounds), `std_floor_Z(P, Q, R) >= std_floor_F2(P mod 2, Q mod 2, R mod 2)`. Column permutations preserve counts, reducing all of `GL_3(F_2)^3` (`|GL_3(F_2)| = 168 = 28 * 6`) to `28^3 = 21,952` unordered basis triples per node.
* In `core`, `GL_3(Z)^3` leaves `d_A, d_B, d_C` and exact `core` cost strictly invariant (absorbed into `B_l in GL_9(Z)`). For any leg with `d` targets and `|B \ t| = k`, `cost >= d - 9 + k`, so slack `0` forces `k = 0` (`z0`) and slack `1` forces `k in {0, 1}` (`z1` or `nt1`). Doubling `2v` vanishes mod 2.
* Thus, for any `Z` model with **no all-even row (`0 mod 2`)**, exact `F_2` lower bounds bind across all `GL_3(Z)^3` alignments, all unimodular `B in GL_9(Z)^3` (including `B not subset t`), and all lifts (not only `{-1, 0, 1}`).

### Exact bounds on the 5 major `F_2` classes (`32,208` nodes, `1.32 s`)

| Class | Nodes | `min d_F2` | `min std_fl_F2` (`52/53/54` triples) | `z_legs` at `52 / 53 / 54` | `one-shot` LB | `d60 le1/node` | `d61` (`>=1 z0` -> LB) | `d62(>=2z0)` / `d63(3z0)` | `core` LB |
|---|---:|---:|---:|---|---:|---|---|---|---:|
| Class 0 (`flat`/`core`) | `10,560` | 60 | **52** (`4 / 42 / 252`) | `[4,0,0,0]` / `[42,0,0,0]` / `[244,8,0,0]` | **`>= 55`** | `[17,34,13,0]` | `48` -> `51:12, 52:36` | `0` / `0` | **`>= 51`** |
| Class 1 (`19,20,21`) | `13,248` | 60 | **54** (`0 / 0 / 72`) | `-` / `-` / `[72,0,0,0]` | **`>= 57`** | `[28,4,0,0]` | `4` -> `52:4` | `0` / `0` | **`>= 52`** |
| `c4096` | `4,096` | 60 | **55** (`0 / 0 / 0`) | `-` | **`>= 56`** | `[1,0,0,0]` | `0` | `0` / `0` | **`>= 53`** |
| `size=3072` | `3,072` | 61 | **53** (`0 / 4 / 57`) | `-` / `[2,2,0,0]` / `[50,7,0,0]` | **`>= 56`** | `d60=0` | `0` (`le1=[32,13,3,0]`) | `0` / `0` | **`>= 52`** |
| `size=2304` | `2,304` | 61 | **54** (`0 / 0 / 2`) | `-` / `-` / `[0,2,0,0]` | **`>= 56`** | `d60=0` | `1` -> `52:1` | `0` / `0` | **`>= 52`** |

* Sanity checks matched known baselines (`flat`: `d=60, fl=52, core_f2>=52`; `core/alt`: `d=61, fl=56, core_f2>=51`; `idx7`: `d=60, fl=52, core_f2>=52`).
* At `d=60` in Class 0, `z0_legs = 0` rules out `(0,1,2)` and `(0,0,3)`, and `le1_per_node = [17, 34, 13, 0]` rules out `(1,1,1)`.
* On `size=3072`, both `fl=53, z_legs=1` triples tighten to `one-shot >= 56` even over `F_2` (`rem=[4,0,1], h=[2,0,1]`), and `d61_le1 = [32, 13, 3, 0]` tightens `core >= 52`.

### All 188 distinct raw `F_2` components screened (`screen_f2`, `3.0 s`, cap `45,000`, `0` capped)
* Combined all 179 entries from `runs/20261220T2138Z-deep-plus-5m/results/classes.jsonl` and all 74 distinct `(sz, min_d, prof)` buckets from `work/swarm-nonbin/` -> **188 unique raw `F_2` components**.
* **`0` hits with `oneshot_f2_lb <= 54`**, **`0` hits with `core_f2_lb <= 50`**.
* `min_std_fl_f2` histogram: `{52:1, 53:4, 54:11, 55:26, 56:17, 57:47, 58:13, 59:28, 60:20, 61:16, 62:2, 63:3}`.
* `oneshot_f2_lb` histogram: `{55:5, 56:5, 57:29, 58:67, 59:13, 60:28, 61:20, 62:16, 63:2, 64:3}`.
* Class 0 (`10,560`) is the only screened class reaching `oneshot_f2_lb == 55`.

## 2. Track `c4096`: full class exhaustion, 52-class scan, and from-scratch `27 -> 23` `F_2` discovery

Key sources: [analyze.rs](code/analyze.rs), [deep_check.rs](code/deep_check.rs), [scan_classes.rs](code/scan_classes.rs), [from27.rs](code/from27.rs).
Key results: [c4096_results.json](results/c4096/c4096_results.json), [mid_2000_3500_results.json](results/c4096/mid_2000_3500_results.json), [deep_check_results.json](results/c4096/deep_check_results.json), [scan_classes_results.json](results/c4096/scan_classes_results.json), [sz3072_best_aligned.json](results/c4096/sz3072_best_aligned.json), [from27_results.json](results/c4096/from27_results.json), [from27_novel.jsonl](results/c4096/from27_novel.jsonl).

* **`comp_size = 4,096` equivalence:** All 5 entries in `classes.jsonl` span 3 raw `F_2` components that collapse to **1 single `GL_3(F_2)^3 × S_3` class** (exact constructive witnesses recorded in `c4096_results.json`).
* **Complete exact BFS (`4,096` nodes):** `sum_d_f2` histogram `{60:1, 61:27, 62:261, 63:1053, 64:1566, 65:972, 66:216}`; degree histogram `{6:216, 8:972, 10:1566, 12:1053, 14:261, 16:27, 18:1}`. The unique `d=60` node (`[20,20,20]`) has `{-1,0,1}` lift count dependent on the `GL_3(F_2)^3` orbit representative (`16` / `16` / `8` across the 3 raw comps, up to `128` across random `GL_3(F_2)^3` transforms). Exact minimum `core = 53` on all 10 `z_d=60` lifts; exact minimum `one-shot = 60` (`aligned_floor = 55`).
* **All 52 classes from `classes.jsonl` (`179 -> 114` raw `-> 52` `GL_3(F_2)^3 × S_3`):** Full 3,072-node scan of `size=3072` found `aligned_floor = 53` (`[11,16,12]`, `d_F2 = 61..62`, exact best `one-shot = 56`), proving `std_floor <= 53` is reachable even at `d_F2 >= 61` outside Class 0. Five of six `jsonl_lifted=false` classes lifted at other BFS nodes; only `c50` (`size=3, min_d=68, min_af2=63`) failed mod-4 checks on all 6 tested nodes.
* **Independent from-scratch `27 -> 23` over `F_2` (`251,648` walks, `100.05 s`, 4 cores, BFS cap `40,000`):**
  * `rank_reached_hist`: `{27: 135203, 26: 98915, 25: 16589, 24: 924, 23: 17}` (`0` hits `<= 22`).
  * Variant hit rates: `V0_pure` `4 / 83,883` (`0.0048%`), **`V1_rare_plus`** (`plus` `p=1/128` at `r<=25`) **`11 / 83,883` (`0.0131%`, 2.7×)**, `V2_high_plus` `2 / 83,882` (`0.0024%`).
  * Sizes of the 17 hits (`0` capped): `13,248` (`3`, Class 1), `10,560` (`1`, Class 0), `3,072` (`1`), `2,304` (`2`), `2,043` (`1`), `1,536` (`1`), `1,485` (`1`), `1,056` (`1`), `576` (`1`), `165` (`1`), `72` (`2`), `24` (`1`), `16` (`1`). Zero components `> 13,248`, zero `d_F2 <= 59`.
  * *(Note: in `from27.rs`, `fixtures/core.json` belongs to Class 0 `10,560`, so the internal reference label `Class1_13248` actually tracked `10,560` while real Class 1 `13,248` was logged under `novel_top30[0]`.)*

## 3. Track `nonbin`: external catalogs and `rank23_3x3_dataset` census

Key source: [verify_all.py](code/verify_all.py).
Key results: [provenance.json](results/nonbin/provenance.json), [verify_w2.log](results/nonbin/verify_w2.log), [eval_w2.log](results/nonbin/eval_w2.log), [verify_w3.log](results/nonbin/verify_w3.log), [eval_w3.log](results/nonbin/eval_w3.log), [stapleton_51_rec.json](results/nonbin/stapleton_51_rec.json), [core_hit_01_c51.json](results/nonbin/core_hit_01_c51.json).

* **Metadata index:** Full 62,029-row `dataset.json` from `dronperminov/rank23_3x3_dataset` (*arXiv:2611.31155*, commit `500c2942`): `21,585 ZT`, `22,130 Z`, `18,314 Q`. Also collected `dronperminov/FastMatrixMultiplication` (`8e63d705`), `google-deepmind/alphatensor` (`factorizations_r.npz`, `factorizations_f2.npz`), `RakTikoo/matmul-333-tensor-rank` (`gg611_r23_Q.json`, `core_p53.json`), `kparasha_best.json`, `stapleton_51_alt.json` (*arXiv:2609.32388*), `sun56_verify.py`, and Laderman (`fmm.univ-lille.fr`). Total external inputs: `48 MB` (kept in ignored `work/swarm-nonbin/inputs/`).
* **Exact 729/729 verification (`4,945` schemes, `0` failures):** `4,631` exact `Z` (`2,702` binary `max=1`, **`1,929` non-binary**: `1,298` `max=2`, `618` `max=3`, `8` `max=4`, `3` `max=5`, `2` `max=6`) + `313` exact `Q`-only + `1` `F_2`-only. Wave 3 specifically covered high-`nnz` dense extremes, highest `sum(g)`, all 10 rank-`(3,3,3)` schemes, unbalanced `min(g)=27`, and uniform random samples.
* **Mod-2 and component census (`75` distinct `(sz, min_dF2, prof)` buckets, `0` capped):**
  * **`4,631 / 4,631`** `Z` schemes retained full rank 23 mod 2 (`0` mod-2 collapses).
  * **`0` components `> 13,248`**, **`0` components with `min d_F2 <= 59`**, **`0` `d_F2 <= 61` schemes with any `z0` leg**.
  * Every `d_F2 = 60` scheme belonged to `{4096 [20,20,20] (cnt=3, nb=0), 10560 [20,20,20] (cnt=27, nb=4, min_af=53), 13248 [19,20,21] (cnt=246, nb=73, min_af=54)}`.
  * External non-binary `Z` (`1,929` schemes): `min d_Z = 63` (incl. `alphatensor/factorizations_r.npz` in `sz=2,304`), `min aligned_floor = 58`, `0` `core <= 55`, `0` `one-shot <= 55`.
  * External binary `Z` (`2,702` schemes): `stapleton_51_alt.json` reproduced `core = 51` in Class 0 (`sz=10,560, af=53, os=56`); `gg611_r23_Q.json` reproduced `os = 57` in `sz=3,072`.

## 4. Track `rank23-plus`: deeper `F_2` excursions and direct non-binary `Z` searches

Key sources: [f2_escape.cpp](code/f2_escape.cpp), [z_escape.cpp](code/z_escape.cpp), [z_zero_hunt.cpp](code/z_zero_hunt.cpp).
Key results: `results/rank23-plus/*_summary.json`, `results/rank23-plus/*_discoveries.jsonl`, [seeds_f2.txt](results/rank23-plus/seeds_f2.txt), [seeds_z_all.txt](results/rank23-plus/seeds_z_all.txt).

### Deeper / guided `F_2` rank excursions (`r = 27..30 -> 23`, 21 seeds, 30 s/mode on 4 cores)

| Mode | Target rank & moves | Attempts | `red->23` | New states | Novel states | `min_d` | `min_leg` | `max_comp` (`max_novel`) | `d<=59` |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `blind28` | `r=28`, plus+flip+reduce | 232,739 | 96,937 | 40,181 | 34,521 | 60 | 19 | 13,248 (3,072) | 0 |
| `blind30_split` | `r=30`, plus+split+flip+reduce | 231,837 | 81,523 | 37,539 | 32,833 | 60 | 19 | 13,248 (3,072) | 0 |
| `guided_lowd27` | `r=27`, shared-vec SA + split | 231,796 | 26,904 | 12,368 | 9,255 | 60 | 19 | 13,248 (3,072) | 0 |
| `novelty27` | `r=27`, skip known big + split | 267,490 | 119,948 | 44,586 | **42,884** | 60 | 19 | 13,248 (3,072) | 0 |
| `sparse_minleg27` | `r=27`, min-leg/popcount bias | 446,053 | 99,833 | 4,748 | 2,563 | 60 | 19 | 13,248 (3,072) | 0 |

Totals: `1,409,915` attempts, `425,145` reductions to rank 23 (`0` below 23), **51 distinct `F_2` component sizes** all strictly obeying the monotonic `size -> min_d_F2` ceiling (`1->69`, `3->68`, `8..9->67`, `16..32->66`, `44..115->65`, `128..216->64`, `256..681->63`, `864..2043->62`, `2304..3072->61`, `{4096, 10560, 13248}->60`).

### Direct signed-`Z` flip/plus/split/reduce and mod-2-zero-row hunt (`±2 / ±3`)
* `z_escape` (5 modes, `r = 24..27`): **`219,283`** unique non-binary `Z` schemes (`83,776` at `d_Z <= 63`, **`182` unique** verified 729/729 at `d_Z = 60`, **`4`** at `aligned_floor = 53`). All `182` `d_Z=60` projected mod 2 to `10,560` (`166`) or `13,248` (`17`, 1 cross-mode overlap); all `4` `af=53` projected to `10,560`. Zero mod-2 collapses (`mod2_zero_terms = 0`, `mod2_rank != 23 = 0`).
* `z_zero_hunt` (`45 s` each on 4 cores):
  * `mod2_zero_bias` (`23 -> 24/25 -> 23`, `254,111` restarts): trivially produced all-even (`0 mod 2`) rows at elevated rank `24–25` (`162,701 / 254,111 = 64.0%`), and drove `133,390 / 135,345` (`98.6%`) unique rank-23 `Z` schemes to contain `1–12` `pop1_even` rows, yet **`0 / 135,345`** crossed to `0 mod 2` at rank 23 (since deleting an all-even row would yield `rank_{F_2}(T_{3,3,3}) <= 22`).
  * `from27_z` (300 steps, `±2/±3`, `127,494` restarts): `0` reductions below rank 27 (300 steps is too short compared to the 2,000–3,000 steps needed over `F_2`; logged as a bounded negative, not a proof).
* Cumulative `rank23-plus` non-binary `Z` count: **`354,595`** unique schemes, `0` mod-2 collapses, `0` `d_F2 <= 59`.

## 5. Reproduction (quick checks)

```bash
# Recompile and run the exact F_2 lower-bound screener on the retained 188-component seed list
gcc -O3 -march=native -pthread runs/20261220T2156Z-swarm-census/code/screen_f2.c -o /tmp/screen_f2
/tmp/screen_f2 --raw all runs/20261220T2156Z-swarm-census/results/oneshot54/all_seeds.txt > /tmp/screen_out.jsonl

# Independently verify the idx=7 one-shot=55 certificate
python3 code/check.py runs/20261220T2156Z-swarm-census/results/oneshot54/idx7_oneshot55.json

# Verify Stapleton core=51 certificate reproduced in Class 0
python3 code/check.py runs/20261220T2156Z-swarm-census/results/nonbin/stapleton_51_rec.json
```

## 6. Limitations and recommended next step

* The exact proof in Section 1 covers all 188 distinct raw `F_2` components encountered so far (and all `Z` lifts without an all-even row). It does **not** rule out (a) an undiscovered disconnected `F_2` component (`comp_size > 13,248`, `d_F2 <= 59`, or `d_F2 = 60` with `z0` legs), or (b) a rank-23 `Z` decomposition with an all-even row (which implies `rank_{F_2}(T_{3,3,3}) <= 22`).
* **Only remaining high-information compute direction:** scaling `V1_rare_plus` (`27 -> 23` from scratch over `F_2`, `3,000` steps, `plus` `p = 1/128` at `r <= 25`) piped directly into `screen_f2` to search for rare disconnected components outside `{10560, 13248, 4096}`. Do **not** spend further compute on `{-1,0,1}` or mod-2-nonzero `Z` searches inside the 188 closed components, on blind `deep-plus` at rank `25..30` from Class 0/1 seeds, or on further `rank23_3x3_dataset` scraping.
