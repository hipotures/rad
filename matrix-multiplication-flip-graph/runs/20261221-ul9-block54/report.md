# Exact `(5, 4)` Pure-`Z_T` Block Record for `ul9`

`code/ul9_block54_build.py` constructs `ul9` ($U_9 \cdot L_9$) over pure $\mathbb{Z}_T = \{-1, 0, +1\}$ using the partition $9 = 5 + 4$:

- $U_{11} L_{11}$: `ul5_r47_zt` (`47`)
- $U_{22} L_{22}$: `ul5_r47_zt` restricted at index `4` (`29`)
- $U_{12} L_{21}$: `4x4x5_r62_zt` + `1x4x5` (`62 + 20 = 82`)
- $U_{12} L_{22}$: $\mathrm{ug}_4^{\mathsf{T}}$ (`ug4_r34_rec12_zt`) + `1x10` (`34 + 10 = 44`)
- $U_{22} L_{21}$: `ug4_r34_rec12_zt` + `1x10` (`34 + 10 = 44`)

Verified with `work/builds/cargo-v25/release/fmm verify-struct ul 9 runs/20261221-ul9-block54/results/ul9_r246_zt.scheme.txt`:
`rank=246 nnz=2296 denominators=[1] mismatches=0 naive=285 maxden=1 lcmden=1` (**−5 vs previous `251 Z_T`**).

Note: `runs/20261221-night9-f3-seeds/starts/` stages 10 lossless mod-3 `# field=F3` seeds verified `mismatches=0 (compared modulo 3)` for the upcoming `night9` GPU batch.
