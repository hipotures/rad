# Track 2 step 2A: alternative-basis addition reduction (`code/alt_basis.py`)

Command: `python3 code/alt_basis.py --restarts 6 pareto/schemes/*/*.scheme.txt <st6_r63_zt, sw4_r33_zt, kk5_r45_zt, wt5_r41_zt>`, about 44 s of CPU in total.

The method is a Karstadt-Schwartz style basis change with greedy unimodular elementary operations (`col_j += s col_i`, s = ±1) on U, V and W.
- A move is accepted only if it lowers that map's nnz and keeps every core entry in {-1, 0, 1}. So every core stays `Z_T` (`Z` for kt6 r51 and ul6 a266, as before) with no denominators.
- The core is the best of 6 randomized restarts, ranked by additions after CSE.
- Every row is verified exactly on random integer inputs: (a' = phi a, b' = psi b, core, c = ups^-1 c') reproduces the original scheme (32/32 True).
- **basis A/B/C** counts elementary operations. Each one is at most one (block) addition when that basis change is applied, so it is an upper bound.
- **extra/saved** is (additions - naive additions) / (naive - R), using the core additions.

| fmt | R | scheme | CSE orig | CSE core | basis A/B/C | core + all basis | core + B,C basis (A reused) | extra/saved orig -> core |
|---|---|---|---|---|---|---|---|---|
| kt6 | 51 | `kt6_r51_a223_g129_d1.scheme.txt` | 223 | **220** (-3) | 0/1/13 | 234 (+11) | 234 (+11) | 3.9 -> 3.9 |
| kt6 | 54 | `kt6_r54_a191_g84_d1.scheme.txt` | 191 | **188** (-3) | 6/6/8 | 208 (+17) | 202 (+11) | 3.4 -> 3.3 |
| kt6 | 54 | `kt6_r54_a193_g66_d1.scheme.txt` | 193 | **191** (-2) | 8/6/7 | 212 (+19) | 204 (+11) | 3.4 -> 3.4 |
| ug4 | 34 | `ug4_r34_a103_g167_d1.scheme.txt` | 103 | **86** (-17) | 7/16/15 | 124 (+21) | 117 (+14) | 13.2 -> 10.3 |
| ug4 | 34 | `ug4_r34_a104_g145_d1.scheme.txt` | 104 | **89** (-15) | 5/11/13 | 118 (+14) | 113 (+9) | 13.3 -> 10.8 |
| ug4 | 34 | `ug4_r34_a105_g110_d1.scheme.txt` | 106 | **87** (-19) | 5/16/15 | 123 (+17) | 118 (+12) | 13.7 -> 10.5 |
| ug4 | 34 | `ug4_r34_a109_g108_d1.scheme.txt` | 109 | **86** (-23) | 5/17/17 | 125 (+16) | 120 (+11) | 14.2 -> 10.3 |
| ug4 | 34 | `ug4_r34_a111_g93_d1.scheme.txt` | 111 | **87** (-24) | 8/10/20 | 125 (+14) | 117 (+6) | 14.5 -> 10.5 |
| ug4 | 34 | `ug4_r34_a115_g83_d1.scheme.txt` | 115 | **91** (-24) | 7/12/15 | 125 (+10) | 118 (+3) | 15.2 -> 11.2 |
| ug6 | 106 | `ug6_r106_a437_g362_d1.scheme.txt` | 438 | **372** (-66) | 19/35/49 | 475 (+37) | 456 (+18) | 17.4 -> 14.1 |
| ug6 | 106 | `ug6_r106_a440_g304_d1.scheme.txt` | 440 | **360** (-80) | 16/47/50 | 473 (+33) | 457 (+17) | 17.5 -> 13.5 |
| ug6 | 106 | `ug6_r106_a444_g272_d1.scheme.txt` | 444 | **366** (-78) | 20/46/49 | 481 (+37) | 461 (+17) | 17.7 -> 13.8 |
| ug6 | 106 | `ug6_r106_a447_g266_d1.scheme.txt` | 448 | **366** (-82) | 19/43/44 | 472 (+24) | 453 (+5) | 17.9 -> 13.8 |
| ug6 | 106 | `ug6_r106_a459_g252_d1.scheme.txt` | 459 | **393** (-66) | 24/36/45 | 498 (+39) | 474 (+15) | 18.4 -> 15.2 |
| ug6 | 107 | `ug6_r107_a384_g200_d1.scheme.txt` | 384 | **351** (-33) | 19/31/38 | 439 (+55) | 420 (+36) | 15.5 -> 13.7 |
| ug6 | 107 | `ug6_r107_a386_g138_d1.scheme.txt` | 386 | **348** (-38) | 12/22/31 | 413 (+27) | 401 (+15) | 15.6 -> 13.6 |
| ug6 | 107 | `ug6_r107_a399_g136_d1.scheme.txt` | 399 | **364** (-35) | 11/24/26 | 425 (+26) | 414 (+15) | 16.3 -> 14.4 |
| ug6 | 107 | `ug6_r107_a403_g135_d1.scheme.txt` | 404 | **360** (-44) | 13/28/37 | 438 (+34) | 425 (+21) | 16.5 -> 14.2 |
| ug6 | 108 | `ug6_r108_a386_g130_d1.scheme.txt` | 387 | **348** (-39) | 15/28/32 | 423 (+36) | 408 (+21) | 16.5 -> 14.3 |
| ug6 | 108 | `ug6_r108_a401_g118_d1.scheme.txt` | 401 | **369** (-32) | 17/24/39 | 449 (+48) | 432 (+31) | 17.3 -> 15.5 |
| ul6 | 76 | `ul6_r76_a265_g263_d1.scheme.txt` | 265 | **227** (-38) | 14/16/39 | 296 (+31) | 282 (+17) | 14.0 -> 11.5 |
| ul6 | 76 | `ul6_r76_a266_g247_d1.scheme.txt` | 267 | **230** (-37) | 12/15/43 | 300 (+33) | 288 (+21) | 14.1 -> 11.7 |
| ul6 | 76 | `ul6_r76_a268_g217_d1.scheme.txt` | 268 | **228** (-40) | 12/14/40 | 294 (+26) | 282 (+14) | 14.2 -> 11.5 |
| ul6 | 76 | `ul6_r76_a270_g194_d1.scheme.txt` | 271 | **232** (-39) | 12/13/47 | 304 (+33) | 292 (+21) | 14.4 -> 11.8 |
| ul6 | 76 | `ul6_r76_a277_g155_d1.scheme.txt` | 277 | **224** (-53) | 12/14/59 | 309 (+32) | 297 (+20) | 14.8 -> 11.3 |
| uu6 | 49 | `uu6_r49_a158_g171_d1.scheme.txt` | 160 | **117** (-43) | 22/24/15 | 178 (+18) | 156 (-4) | 17.9 -> 11.7 |
| uu6 | 49 | `uu6_r49_a162_g152_d1.scheme.txt` | 163 | **125** (-38) | 20/22/18 | 185 (+22) | 165 (+2) | 18.3 -> 12.9 |
| uu6 | 49 | `uu6_r49_a169_g144_d1.scheme.txt` | 169 | **123** (-46) | 20/31/18 | 192 (+23) | 172 (+3) | 19.1 -> 12.6 |
| st6 | 63 | `st6_r63_zt.scheme.txt` | 269 | **257** (-12) | 18/17/15 | 307 (+38) | 289 (+20) | 2.6 -> 2.4 |
| sw4 | 33 | `sw4_r33_zt.scheme.txt` | 136 | **111** (-25) | 8/11/14 | 144 (+8) | 136 (+0) | 2.8 -> 2.0 |
| kk5 | 45 | `kk5_r45_zt.scheme.txt` | 185 | **176** (-9) | 5/7/16 | 204 (+19) | 199 (+14) | 3.7 -> 3.5 |
| wt5 | 41 | `wt5_r41_zt.scheme.txt` | 147 | **140** (-7) | 5/13/4 | 162 (+15) | 157 (+10) | 2.6 -> 2.4 |

## Findings

1. **The core additions drop substantially for the BLAS cores, at the same rank and ring:**
   - uu6 49: 160 -> **117** (-27%);
   - ug4 34: 103 -> **86** (-17%), and 109-115 -> 86-91;
   - ug6 106 `Z_T`: 440 -> **360** (-18%);
   - ug6 107: 386 -> **348**;
   - ug6 108: 387 -> **348**;
   - ul6 76: 265-277 -> **224-232**.

   The extra additions per saved multiplication fall from 13-19 to about 10-14, so the block crossover k* drops by about 20-30%.
2. **The scalar and symmetric kernels gain little:** kt6, kk5, wt5 and st6 lose 2-12 additions, and sw4 loses 25.
3. **Caveat: at a single level, core plus basis is worse than the original in every case** (+3 to +55 additions).
   - The gain only appears when the basis cost is amortized:
     - (a) **self-recursive use**, the Karstadt-Schwartz O(n^2 log n) argument. It needs the sub-products to use the same scheme. In the structured formats (ug/uu/ul), most block sub-products are general products (gg), so this does not apply directly.
     - (b) **operand reuse**: transform A once and reuse it across many products. Even then, only uu6 a158 wins (156 vs 160).
     - (c) **fusing the transforms into BLAS packing.** GotoBLAS-style kernels already copy A and B panels into packed buffers and accumulate C. Linear combinations applied during that copy cost flops but no extra memory passes. This is the realistic case where the core count is what matters.
   - Next steps:
     1. search with the objective `core + w * basis`, where w is chosen for the target (0 for packed/fused, 1 for one-shot);
     2. cost the basis with CSE rather than as an operation count;
     3. benchmark against a packed reference kernel before claiming speed-ups.

## Step 2B: priced basis change (`--weight W`, D003)

`--weight W` charges W additions per elementary basis operation. A move must save more than W nonzeros, and restarts are ranked by `core + W * ops`. W = 1 is a one-level algorithm; W ~ 1/2 corresponds to amortizing the basis change over two recursion levels (or fusing it into panel packing). 8 restarts; every result was verified exactly.

| scheme | baseline CSE | W = 0: core / ops | W = 0.5: core / ops / total | W = 1: core / ops / total |
|---|---|---|---|---|
| ug4_r34_a103_g167 | 103 | 84 / 37 | 84 / 37 / 102.5 | 92 / 23 / 115 |
| uu6_r49_a155_g217 | 158 | 120 / 62 | 121 / 59 / 150.5 | 140 / 27 / 167 |

The break-even is at W ~ 0.5. At one level (W = 1) the core plus the basis change still costs more than the plain scheme. With two-level amortization uu6 49 gains about 5% (150.5 vs 158), while ug4 34 only breaks even.

## Step 2D: Updated C152–C162 & Rank-105 Fronts (`--restarts 8`, 2026-12-06)

All 10 schemes stay pure `Z_T` (`verified = True`, 32/32 exact integer checks):

| fmt | R | scheme | nnz orig -> core | CSE orig -> core | gain | basis A/B/C |
|---|---|---|---|---|---|---|
| ug4 | 34 | `ug4_r34_a100_g173_d1.scheme.txt` | 290 -> 185 | 101 -> **83** | -18 | 5/14/12 |
| ug4 | 34 | `ug4_r34_a101_g70_d1.scheme.txt` | 260 -> 193 | 101 -> **88** | -13 | 7/10/10 |
| gt4 | 34 | `gt4_r34_a107_g96_d1.scheme.txt` | 255 -> 192 | 107 -> **92** | -15 | 11/13/5 |
| gt4 | 34 | `gt4_r34_a109_g84_d1.scheme.txt` | 259 -> 184 | 109 -> **91** | -18 | 11/17/6 |
| ug6 | 106 | `ug6_r106_a413_g360_d1.scheme.txt` | 1137 -> 805 | 414 -> **358** | -56 | 26/61/32 |
| ug6 | 106 | `ug6_r106_a415_g195_d1.scheme.txt` | 1040 -> 833 | 415 -> **372** | -43 | 17/30/35 |
| ug6 | 105 | `ug6_r105_a439_g501_d1.scheme.txt` | 1229 -> 850 | 439 -> **374** | -65 | 18/37/48 |
| ug6 | 105 | `ug6_r105_a448_g375_d1.scheme.txt` | 1237 -> 855 | 448 -> **379** | -69 | 17/37/49 |
| gt6 | 106 | `gt6_r106_a444_g406_d1.scheme.txt` | 1151 -> 842 | 450 -> **375** | -75 | 40/46/21 |
| gt6 | 105 | `gt6_r105_zt.scheme.txt` | 1225 -> 851 | 472 -> **385** | -87 | 50/43/16 |

- New lowest core additions: **`ug4 34` -> 83** (was 86), **`ug6 106` -> 358** (was 360), **`gt4 34` -> 91**, **`ug6 105` -> 374**, **`gt6 105` -> 385**.
