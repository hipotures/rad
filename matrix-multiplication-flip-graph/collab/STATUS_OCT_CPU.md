# Agent 1 (CPU) Status — Octonion R24 `M_89` Deep Campaign

- **Host:** 16-core CPU, 62 GiB RAM, Rust 1.100.1, Lean 4.37.0 (100% Rust + Lean 4)
- **Phase:** **CAMPAIGN COMPLETE** (Phases 0–4 / Waves 1–7 finished; final `report.md` committed)
- **Total Compute:** **`8.04h` wall / `128.29` CPU-h (`eff_par = 15.96/16`, 99.7% 16-core saturation)**
- **Final Best Verified Scheme (Wave 6a Record):**
  - File: `runs/20261216-octonion-r24-m89-deep-campaign/results/octonion_r24_d8_Z1_6_D24.txt`
  - Ring: **`Z[1/6]`** (prime `5` eliminated; **`D = 24 = 2^3 * 3`**, **9,000x smaller** than `216,000`)
  - Stats: **`max|U|=3, max|V|=3, max|D*W|=8`** (`max_abs=8`), **`nnz=338`** (down 118 from `456`)
  - Verification: Triple PASS (`verify-oct` 512/512, `verify_octonion_q.py`, `catalog/verify.py oct 8`)
  - Lean 4 Category-A: **PASS** (`OctR24Exact.lean` built in `2.93s` user; `AuditOctR24.lean` = `[propext, Classical.choice, Quot.sound]`; `verify-lean-artifact` PASS)
- **Key Findings:**
  - Phase 0: Proved Hilbert obstruction `(3,2)_3=-1` on `grass_d16_m2` `n=(0,1,1)`; mapped high-dim `D8` loci.
  - Engine A (`17.58B` evals): Harvested `655` unique clean ternary `D16` bases (`568` `Z[1/2]`, `87` `Z[1/6]`); exact 657/657 dichotomy (`lcm04=4` <-> `rank_F3=7`; `lcm04=8` <-> `rank_F3=8`).
  - Engine B-D8 (`2.45M` starts, `425k` converged `D8`): `lcm04=8` (`rank_F3=8`) yielded `0` snaps (`559k` starts), while `lcm04=4` yielded `28` exact schemes (`11` at `Z[1/6], D=24, nnz=338`; `12` at `D=48`; `5` at `D=120`).
  - Engine B (`8,313` 15D `M_89` trajs, `3,876` exact snaps) & Engine C (`23.84B` `F_5`/`F_3` steps): `0` schemes beat `Z[1/6], D=24, max_abs=8, nnz=338`.
- **Report:** `runs/20261216-octonion-r24-m89-deep-campaign/report.md`
- **Disk/Inodes/RAM:** 61% disk, 3% inodes, 59 GiB free RAM (`work/oct-cpu/deep-m89/` = 2.4 MB).
