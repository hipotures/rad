# 15-minute 16-core `pure48k_mv` closing sweep (`a2` + Machina Visualis live)

Date: 2026-12-20 UTC. Scope: authorized 900-second, 16-core `pure flip + reduce` (`27 -> 23` over `F_2`, `48,000` steps/walk) closing sweep executed via Agent Angel (`a2`, `cpu-strict` with `cpu_quota_pct = 1600`, queue `serial`, node `tensor-rank-lower-bounds`) with live Machina Visualis protocol v1 telemetry (`cadence = 30 s`, `session.id = A2_SESSION`).

## Execution & service verification

* **Run ID:** `cf049e2f-e70e-427c-ae77-8c17d7299bbb` (`pure48k-15m-16c`, `is_test: false`)
* **Session:** `pure48k-f2-15m` (`7cf5a9e0-352a-444d-967a-19472d5b592b`, now `CLOSED`)
* **Exit / resources:** `exit_code = 0`, `elapsed = 900.20 s`, `oom = 0`, `queue_drops = 0`, `fd.open = 6 / 4096`.
* **Machina Visualis delivery:** `mv_emitted = 30`, `mv_errors = 0`, `pending/` directory drained (`0` files remaining after delivery).
* **Prior interrupted attempt:** `7051f13f-0e4a-499f-985a-6c8e8710b3b8` was hit by a daemon restart while updating `node.toml` from `cpu_quota_pct = 400` to `1600` (`FAILED`, `PROCESS_CRASH`, wake acked).

## Headline metrics ([summary.json](results/summary.json), [size_summary.json](results/size_summary.json))

* **`walks`:** `401,076` (`445.54` walks/s across 16 cores)
* **`hits_23`:** `157,586` (`39.29%` hit rate), **`hits_lt23`: `0`**
* **`distinct_comps`:** **`157,566`** (`10,502.07` distinct raw comps/min; `20` cross-walk raw component collisions)
* **`capped` (BFS cap `45,000`):** **`0`**
* **`alerts`:** **`0`** (`r <= 22: 0`, `comp_size > 13,248: 0`, `min_d_f2 <= 59: 0`, `min_std_fl_f2 <= 51: 0`, `d_F2 = 60` outside `{4096, 10560, 13248}: 0`)
* **`distinct_sizes`:** **`52`** — **`new_sizes_vs_52: []`** (**0 new sizes** beyond the 52 already seen in the first `11,798` campaign components!)
* **Per-size invariance across all `157,566` comps:** `min_d_f2 == max_d_f2` for **every single one of the 52 sizes** (`0` exceptions).
* **`d_F2 = 60` breakdown (`26,619` comps, `16.89%`):**
  * `comp_size =  4,096`: `2,079` (`1.32%`)
  * `comp_size = 10,560`: `16,923` (`10.74%`) — exact match to `fl_hist["52"] = 16,923` (**only** size reaching `min_std_fl_f2 = 52`)
  * `comp_size = 13,248`: `7,617` (`4.83%`)

### Histograms (`157,566` distinct raw comps)

* **`min_d_f2`:** `{60: 26619, 61: 14218, 62: 38854, 63: 34627, 64: 18573, 65: 13835, 66: 7303, 67: 2792, 68: 677, 69: 68}`
* **`min_std_fl_f2`:** `{52: 16923, 53: 9389, 54: 17461, 55: 33751, 56: 21374, 57: 30503, 58: 9861, 59: 10601, 60: 4365, 61: 1705, 62: 1140, 63: 363, 64: 125, 65: 5}`

## Cumulative context & conclusion

Combining this run (`157,566`) with the prior `27 -> 23` campaign (`11,798`) and live smoke trials (`6,168`) yields **`175,532` independent rank-23 `F_2` components** generated from trivial rank 27 (plus `4,945` external schemes including *arXiv:2611.31155*, AlphaTensor, and Stapleton):
* **`0`** hits at `rank <= 22`
* **`0`** components with `comp_size > 13,248`
* **`0`** components with `min_d_f2 <= 59`
* **`0`** components with `min_std_fl_f2 <= 51`
* **`0`** new component sizes beyond the exact `52` observed in the first `11,798` components (complete saturation at this scale).
* Every `d_F2 = 60` component (`26,619` in this run alone) belongs strictly to sizes `{4096, 10560, 13248}` (all closed by `runs/20261220T2156Z-swarm-census/report.md` to `one-shot >= 55` and `core >= 51` over all `GL_3(Z)^3`, `GL_9(Z)^3`, and mod-2-nonzero `Z` lifts).

**Limitations:** `pure48k_mv` stores compact per-component metadata (`comps.jsonl`, `22 MiB` ignored in `work/a2-pure48k-15m-r2/out/comps.jsonl`, deterministically regenerable from `code/pure48k_mv.cpp` with `seed=2026122299`) and did not run exact `GL_3(F_2)^3 × S_3` invariant hashing on all `26,619` `d_F2 = 60` components (only on the earlier `958 / 958` sample, which found 0 fourth classes). A hypothetical disconnected class with probability `< 10^{-5}` per walk is not logically ruled out, nor is a rank-23 `Z` decomposition with an all-even row (equivalent to `rank_{F_2}(T_{3,3,3}) <= 22`).

**Decision:** Close the `pure 48k F_2` closing sweep per `memo.md` (`alerts == 0`). Do not spend further blind CPU scaling on `pure 48k` from trivial rank 27 without a genuinely new mathematical construction.
