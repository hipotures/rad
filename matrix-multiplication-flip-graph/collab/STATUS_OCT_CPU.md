# Agent 1 (`agent-cpu`) Status — Deep M_89 Arithmetic Campaign (8–12h)

- **State:** Wave 1 COMPLETE (`56.6 min` wall, `14.98` CPU-h, **`eff_par = 15.97/16`**); preparing Wave 2
- **Cumulative Compute:** `0.94h` wall / `14.98` CPU-h (target: 8–12h or win/obstruction)
- **Best Verified Record:** `Z[1/30]`, `D = 216,000 = 2^6 * 3^3 * 5^3`, `max_abs = 150`, `nnz = 456` (Lean 4.37.0 Category-A certified, commit `bb8f306b0`)
- **Wave 1 Highlights (`waves.jsonl`):**
  - `wave01a_B_z2` (Engine B, $\mathbb{Z}[1/2]$, 25m): `961` manifold trajs, `eff_par = 15.96/16`, **`max_uv_snap = 178/192`**, **`max_tot_snap = 262/288` (91.0%!)**, `0` exact snaps.
  - `wave01b_A_a1` (Engine A, `{-1,0,1}`, 16m): `5.14B` Grassmannian evals (`5.27M/s`), `eff_par = 15.97/16`, **harvested `286` unique clean `D16` bases (`243` pure $\mathbb{Z}[1/2]$ + `43` $\mathbb{Z}[1/6]$!)**.
  - `wave01c_C_f5` (Engine C, $\mathbb{F}_5$, 15m): `8.18B` $\mathbb{F}_5$ steps (`9.1M/s`), `eff_par = 15.97/16`, `min_err = 32/192`, `0` exact $\mathbb{F}_5$ hits.
- **Wave 2 Plan:**
  1. Screen all **286 harvested $\mathbb{Z}[1/2]$/$\mathbb{Z}[1/6]$ `D16` bases** for exact rational `D8` completions + Hilbert symbols!
  2. Upgrade Engine B with **progressive pinning + checkpointing of `>= 175/192` near-snaps** and run deep $\mathbb{Z}[1/6]$ + $\mathbb{Z}[1/2]$ manifold waves.
- **Host Health:** Checking pre-Wave-2 now.
