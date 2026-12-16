# Agent 1 (`agent-cpu`) Status — Deep M_89 Arithmetic Campaign (8–12h)

- **State:** Wave 2 COMPLETE (`70.6 min` wall, `18.64` CPU-h, **`eff_par = 15.96/16`**); building Wave 3 (`Engine B-D8` across 252 extensible clean `D16` bases)
- **Cumulative Compute:** `2.12h` wall / `33.62` CPU-h (target: 8–12h or win/obstruction)
- **Best Verified Record:** `Z[1/30]`, `D = 216,000 = 2^6 * 3^3 * 5^3`, `max_abs = 150`, `nnz = 456` (Lean 4.37.0 Category-A certified, commit `bb8f306b0`)
- **Wave 2 Highlights (`waves.jsonl`):**
  - `wave02_screen286` (2.5s, `eff_par = 15.12/16`): **`252/286` (88.1%)** harvested clean `D16` bases extend to exact R24 (`214` pure $\mathbb{Z}[1/2]$ incl. `lcm04=4`, `38` $\mathbb{Z}[1/6]$)!
  - `wave02a_B_z6` (Engine B, $\mathbb{Z}[1/6]$, 30m): `1071` trajs, `eff_par = 15.96/16`, `max_uv_snap = 89/192`, `max_tot_snap = 185/288`.
  - `wave02b_B_z2` (Engine B, $\mathbb{Z}[1/2]$, 25m): `846` trajs, `eff_par = 15.96/16`, `max_uv_snap = 159/192`, `max_tot_snap = 253/288`.
  - `wave02c_C_f3` (Engine C, $\mathbb{F}_3$, 15m): **`15.66B`** $\mathbb{F}_3$ steps (`17.4M/s`), `eff_par = 15.97/16`, **`min_err = 16/192`**, `0` exact hits.
- **Wave 3 Plan:** Launch **Engine B-D8** (dedicated 100-var 5D `D8`-manifold lattice snapper, 15x faster) across all **252 extensible $\mathbb{Z}[1/2]$/$\mathbb{Z}[1/6]$ `D16` bases** + Engine A `alpha=2` harvester (`{-2..2}`).
- **Host Health:** Disk 61%, Inodes 3%, RAM 59Gi free, 16 cores.
