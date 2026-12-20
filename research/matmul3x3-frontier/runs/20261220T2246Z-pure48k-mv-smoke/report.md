# `pure48k_mv`: Machina Visualis protocol v1 instrumentation and smoke test

Date: 2026-12-20 UTC. Scope: native C++17 instrumentation of the winning `48k pure flip + reduce` (`27 -> 23` over `F_2`) searcher for Machina Visualis protocol v1 (`MV_SPOOL`, optional `A2_SESSION`, `.a2/stop` exit `75`, atomic `renameat2(RENAME_NOREPLACE)` + `fsync`), validated in an isolated sandbox spool with a 30-second A/B telemetry overhead benchmark.

## Source & retained fixtures

* Source: [pure48k_mv.cpp](../../code/pure48k_mv.cpp) (compiles cleanly with `g++ -O3 -march=native -pthread -std=c++17 -Wall -Wextra`, **0 warnings**).
* Definition v1: [definition.json](results/definition.json) (`9.0 KiB`, 4 datasets: `progress` append, `size_dist` snapshot, `rank_hist` snapshot, `config` snapshot; 8 KPIs, 5 charts, 2 tables; zero HTML/URL/script options).
* Full smoke archive: [smoke-archive.json](results/smoke-archive.json) (`50 KiB`, 1 definition + 4 immutable measurements including terminal `status: "completed"`).
* Summaries: [summary-telemetry-on.json](results/summary-telemetry-on.json), [summary-telemetry-off.json](results/summary-telemetry-off.json).

## Validation & self-checks

* Startup self-test on `work/swarm-oneshot54/seed_c4096.txt`: **`PASS`** (`comp_size=4096, min_d_f2=60, min_std_fl_f2=55`, exact `729/729` `F_2`).
* Caught and fixed during initial test: `machina-visualis validate` rejected `"Target <=59"` in `markLine` (`Error: external or HTML option` due to `<`); replaced with `"Target at most 59"` (and `"27->23"` with `"27 to 23"`). Also widened `utc_now_rfc3339` buffer to `80` bytes to eliminate `-Wformat-truncation`.
* `machina-visualis validate` on `definitions/00000001.json`, all `4` `pending/*.json` files (`3.6–3.9 KiB` each), and combined `smoke-archive.json`: **`PASS` (exit 0)**.

## 30-second A/B overhead benchmark (4 cores, `seed=20261221`, `steps=48,000`, `cadence=10 s`)

| Run | `elapsed_s` | `walks` | `walks/s` | `hits_23` (`distinct`) | `distinct/min` | `d60` | `queue_drops` | `mv_emitted` / `mv_errors` |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| Telemetry **ON** (`pure48k-smoke-v2`) | `30.11` | `3,848` | `127.80` | `1,505` (`1,505`) | **`2,999.05`** | `240` | `0` | `4 / 0` |
| Telemetry **OFF** (`--no-telemetry`) | `30.10` | `3,856` | `128.10` | `1,510` (`1,510`) | `3,009.93` | `243` | `0` | `0 / 0` |

* **Measured telemetry overhead:** **`0.23%`** (`127.80` vs `128.10` walks/s; `0` queue drops, `0` MV errors).
* Throughput on 4 cores reached **`2,999` distinct raw comps/min** (extrapolates to **`~12,000/min` = `~720,000/hour` on 16 cores**).
* `alerts: 0`, `min_d_f2: 60`, `max_comp_size: 13,248`, `hits_lt23: 0`.

## Limitations and live publication command

* Smoke test used an isolated sandbox spool (`work/pure48k-mv/sandbox-spool`), not the live global source spool, and did not test browser rendering or `.a2/stop` exit-code-75 interruption yet.
* To run live against the installed source daemon (after user authorization for duration/cores):

```bash
g++ -O3 -march=native -pthread -std=c++17 code/pure48k_mv.cpp -o work/pure48k-mv/pure48k_mv
MV_SPOOL="$(machina-visualis spool)" work/pure48k-mv/pure48k_mv \
  --seconds 600 --threads 16 --steps 48000 --cadence 30 \
  --exp-id pure48k-live-<UTC> --out work/pure48k-mv/live-<UTC> \
  --self-check-c4096 work/swarm-oneshot54/seed_c4096.txt
```
