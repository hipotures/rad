# Rank-24 Octonion Rationalization Probes: Zorn Conjugate-Pair Descent (GS #2) & Exact Char-0 Flip Graph (GS #4)

## Objective
Following the high-degree monodromy finding ($d_{\text{moduli}} \ge 717$) on the original `3*Orb6 + 3*Fix2` $S_3$ section ([20261202T1142Z](../20261202T1142Z-octonion-r24-signature-monodromy/report.md)), test two structurally distinct paths to an explicit rank-24 octonion scheme over $\mathbb{Q}$ / $\mathbb{Z}[1/2]$ using 8 CPU threads:
1. **Gold Shot #2 ([oct_zorn_descent.rs](../../../code/oct_zorn_descent.rs))**: $\sigma$-equivariant conjugate-pair descent from $\mathbb{O}_s(\mathbb{Q}(i))$ to $\mathbb{R}$ / $\mathbb{Q}$ via Gauss's exact 3-term identity
   $$\operatorname{Re}\big((u^R + i u^I)\otimes(v^R + i v^I)\otimes(w^R + i w^I)\big) = u^R\otimes v^R\otimes(w^R+w^I) - u^I\otimes v^I\otimes(w^R-w^I) - (u^R+u^I)\otimes(v^R+v^I)\otimes w^I$$
   for $(s, p) \in \{(15, 3), (18, 2), (21, 1)\}$ (both $S_3$-symmetric using $P_2(z) = \overline{z}$ and unconstrained on all 512 Brent equations), plus pure-real $S_3$ ansätze with odd-size orbits (`Fix3`, `Fix1`, avoiding the mod-2 obstruction of even-only orbits).
2. **Gold Shot #4 ([oct_char0_flip.rs](../../../code/oct_char0_flip.rs))**: Exact characteristic-0 dyadic ($\mathbb{Z}[1/2]$) flip-graph + `Plus` starting from `octonion_r25_z12.txt` (eliminating the finite-field split-octonion basin), plus a $C_3$-orbit char-0 flip-graph starting from the naive 64-term decomposition (`4` fixed + `20` size-3 orbits).

## Measured Results

### Gold Shot #2: Conjugate-Pair Descent & Odd-Orbit $S_3$ Ansätze
Logs: [gs2_broad_sweep.log](results/gs2_broad_sweep.log) (66.7 s), [gs2_deep_hot.log](results/gs2_deep_hot.log) (150.0 s).

- **Broad sweep (22 $S_3$ configs $\times$ 80 starts $\times$ 220 LM iters + 3 unconstrained configs $\times$ 16 starts $\times$ 250 LM iters)**:
  - All 7 $S_3$ `(15, 3)` configs (`ConjOrb3` + 15 real terms): `0/80` hits, `best_res` in `0.823–1.619`.
  - Unconstrained `(15, 3)`, `(18, 2)`, `(21, 1)` (`504`, `528`, `552` vars): `0/16` hits, `best_res = 1.559`, `0.494`, `0.145`.
  - Only configs containing `3*Orb6` (18 generic $S_3$-orbit terms) reached `< 0.08` residual in 220 iters.
- **Deep follow-up (11 `3*Orb6` / `3*ConjPair1` configs $\times$ 200 starts $\times$ 2000 LM iters)**:

| Config | Vars | Exact hits (`<1e-9`) | `best_res` | `full512` max err | `max|x|` | Diagnosis |
| --- | --- | --- | --- | --- | --- | --- |
| `ctrl_real_3o6_3f2` (positive control) | 108 | **39 / 200** | `6.512e-15` | `3.109e-15` | `3.10` | Exact smooth real family |
| `hot_18_2_2c1_3o6` (`(18,2)`) | 96 | 0 / 200 | `1.748e-2` | `7.770e-3` | `176.60` | Border-rank escape |
| `hot_21_1_1c1_3o6_f2_f1` (`(21,1)`) | 102 | 0 / 200 | `2.742e-4` | `1.027e-4` | `34.58` | Border-rank escape |
| `hot_21_1_1c1_3o6_1f3` (`(21,1)`) | 96 | 0 / 200 | `1.432e-3` | `4.824e-4` | `33.55` | Border-rank escape |
| `hot_21_1_1c1_3o6_3f1` (`(21,1)`) | 102 | 0 / 200 | `5.685e-1` | `3.066e-1` | `52.24` | Local minimum |
| `hot_real_3o6_f3_f2_f1` (odd orbits) | 102 | 0 / 200 | `2.758e-4` | `8.876e-5` | `22.94` | Border-rank escape |
| `hot_real_3o6_2f2_2f1` (subspace of ctrl) | 108 | 0 / 200 | `1.527e-4` | `4.390e-5` | `14.17` | Border-rank escape |
| `hot_real_3o6_1f2_4f1` | 108 | 0 / 200 | `6.325e-1` | `2.406e-1` | `7983.74` | Divergence |
| `hot_real_3o6_1f3_3f1` | 102 | 0 / 200 | `7.078e-1` | `2.493e-1` | `34.46` | Local minimum |
| `hot_15_3_3c1_2o6_f3` (`(15,3)`) | 96 | 0 / 200 | `8.206e-1` | `3.388e-1` | `65.58` | Local minimum |
| `hot_15_3_3c1_2o6_f2_f1` (`(15,3)`) | 102 | 0 / 200 | `1.418e0` | `5.985e-1` | `260.46` | Local minimum |

### Gold Shot #4: Exact Char-0 $\mathbb{Z}[1/2]$ Flip Graph & $C_3$-Orbit Flip Graph
Log: [gs4_char0_flip.log](results/gs4_char0_flip.log) (120.0 s total).

- **Start verification**: `octonion_r25_z12.txt` passed exact 512/512 `i128` verification over $\mathbb{Z}[1/2]$ with **4 direct flips** (`U=1, V=2, W=1`), independently confirming the cluster diagnosis.
- **Direct char-0 $\mathbb{Z}[1/2]$ flip-graph + `Plus`** (60.0 s, 8 threads, bounds `|entry| <= 8..16`, `shift <= 3..4`, slack up to rank `27..30`):
  - **68,149,552 exact flips**, **186,657 `Plus` moves**, **150,654 exact reduces** (`~1.14M` exact dyadic flips/sec, `~27,800` Plus-burst trajectories).
  - **`best_rank = 25`** (no reduction to rank 24).
- **$C_3$-orbit char-0 $\mathbb{Z}[1/2]$ flip-graph** from naive rank 64 (`4` fixed + `20` size-3 orbits, 60.0 s, 8 threads):
  - **4,925,345 exact orbit flips**, descended `64 -> 61 -> 60 -> 58 -> 57 -> 54` (`3 fix + 17*3`, verified 512/512).

## Conclusions, Limitations & Next Steps
1. **Strong negative evidence against $S_3$ conjugate-pair descent and odd-orbit $S_3$ rank-24 families**: With the exact same LM solver finding `39/200` smooth `1e-15` solutions on `3*Orb6 + 3*Fix2`, every tested $S_3$ conjugate-pair variant (`(15,3)`, `(18,2)`, `(21,1)`) and odd-orbit variant gave `0/200` exact solutions (the closest four all exhibited border-rank norm blowup at `1e-4`–`1e-2`).
2. **Limitations**:
   - Unconstrained `(15, 3)`, `(18, 2)`, `(21, 1)` were only probed from 16 random Gaussian starts (250 LM iters); initializing from an explicit rank-21 split-octonion $\mathbb{O}_s(\mathbb{Z}[1/2])$ scheme rotated into $\mathbb{O}(\mathbb{Q}(i))$ remains untested.
   - The 60 s direct char-0 $\mathbb{Z}[1/2]$ walk always restarted from the single 4-flip seed `octonion_r25_z12.txt` rather than harvesting a diverse pool of newly discovered rank-25 $\mathbb{Z}[1/2]$ schemes with more flips (or using non-peelable $k=6\text{–}10$ subscheme replacement).
   - The $C_3$-orbit char-0 walk only flipped same-size orbits (`1-with-1` and `3-with-3`), without cross-size orbit-mixing moves.
3. **Recommended next steps**:
   - **If pursuing $\mathbb{Q}$ rank 24 via char-0 flip-graph**: add rank-25 pool harvesting (keeping diverse high-flip $\mathbb{Z}[1/2]$ rank-25 states discovered after Plus+Reduce) + longer multi-minute CPU run, OR scan non-peelable $k=6\text{–}8$ subschemes of `octonion_r25_z12.txt`.
   - **If pursuing Zorn $\mathbb{Q}(i) \to \mathbb{Q}$ descent**: obtain/construct an explicit rank-21 split-octonion $\mathbb{O}_s(\mathbb{Z}[1/2])$ scheme first and test its distance to $\sigma$-invariance in $\mathrm{Spin}(8, \mathbb{C})$.

## Reproduction
```bash
rustc -C opt-level=3 -C target-cpu=native code/oct_zorn_descent.rs -o work/builds/oct_zorn_descent
work/builds/oct_zorn_descent --threads 8 --s3-starts 80 --unc-starts 16
work/builds/oct_zorn_descent --deep-hot --threads 8 --s3-starts 200 --max-iters 2000 --unc-starts 0

rustc -C opt-level=3 -C target-cpu=native code/oct_char0_flip.rs -o work/builds/oct_char0_flip
work/builds/oct_char0_flip direct --threads 8 --secs 60
work/builds/oct_char0_flip c3-orbit --threads 8 --secs 60
```
