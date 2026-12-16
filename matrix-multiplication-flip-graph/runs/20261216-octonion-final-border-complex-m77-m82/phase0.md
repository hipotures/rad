# Phase 0 calibration and swamp autopsy

## Split and Laurent controls

The Zorn multiplication and split Cayley–Dickson multiplication agree on all basis pairs under an integer matrix (M) with (M^TM=2I). The seven imaginary basis squares give norm signs ((+,+,+,-,-,-,-)). Pullagurla's 21-term input satisfies all 512 integer identities in Zorn coordinates. Its transported split scheme satisfies the full tensor exactly. After a deterministic (10^{-5}) coordinate perturbation, the CUDA FP64 solver recovered residual (5.4007	imes10^{-15}) at maximum term norm 4.0899 in 7.09 GPU seconds. This calibrates the upper bound 21. The smallest possible rank remains open.

The full 512-equation checks at every coefficient power gave maximum residuals (2.998	imes 10^{-15}) at degree 2 and (1.555	imes 10^{-15}) at degree 3 in their seeded rank-24 controls. These lift two ordinary terms to the top coefficient and leave 22 regular terms. Lower-power residuals reached (8.49	imes10^{-23}) or smaller. The controls exercise the degree-dependent coefficient equations and a local solve near a known rank-24 point.

## Eight warm continuation paths

Each path used a fresh bounded GPU start and then 32 deterministic warm candidates per cap (B=16,32,64,128). The [autopsy table](results/swamp_autopsy.jsonl) records the full residual, maximum term norm and the 23 triples of slopes ((gamma_U,gamma_V,gamma_W)) fitted against (log B). The [coordinate archive](evidence/20261216-phase0/autopsy-centers.jsonl.gz) retains all 40 centers. Mode exponents vary with gauge and the cap need not be active at each step. These finite samples identify growing terms for interpolation. They give no exact pole order or proof of a border degeneration.

| Ansatz | Residual at B=8 | Residual at B=128 | Max TN at B=128 | Largest fitted term-product slope |
|---|---:|---:|---:|---:|
| C2_N1_R23_1xo1_v12_g2_c0_11xfree_o2 | 0.003937 | 0.001713 | 10.687 | 0.336 |
| C2_RN1_R23_4xo1_v13_g1_c0_3xo1_v13_g1_c1_8xfree_o2 | 0.0009709 | 0.000386 | 12.038 | 0.321 |
| C2_RN1_R23_7xo1_v13_g1_c1_8xfree_o2 | 0.002104 | 0.0005793 | 12.264 | 0.456 |
| HURW_C2_NV_R23_11xfree_1xppp | 0.00413 | 0.002351 | 10.753 | 0.207 |
| HURW_C2_NV_R23_11xfree_1xpmm | 0.004224 | 0.001032 | 11.678 | 0.496 |
| HURW_C2_NV_R23_11xfree_1xmpm | 0.003281 | 0.001331 | 13.471 | 0.378 |
| HURW_C2_NV_R23_11xfree_1xmmp | 0.006724 | 0.001264 | 13.262 | 0.579 |
| HURW_C2_NV_R23_10xfree_3xbal | 0.006315 | 0.001827 | 11.801 | 0.450 |

## Dual-lane smoke and CPU preparation

The 129.283-second wall run processed 12,288 GPU starts with 98.413% mean utilization and 13.984 effective CPU cores across the 14 nice-10 workers. Aggregate host CPU use was 87.395%. The CUDA feeder calls the blocking schedule setup before its first allocation or event. The previous Laurent kernel's final cooperative evaluation has been corrected so all block threads reach its barriers.

The M77 continuation front end uses the eight saved rank-499 census starts and a fixed gauge chart during local correction. A degree-1 through degree-4 bivariate LLL probe at 94 independently polished invariant samples found no candidate that passed the held-out residual test. This finite search leaves the defining equation, topology and genus open. The M82 chart replays the historical S3 center with 108 variables and 88 equations. The full formal arithmetic audit is reserved for its numbered waves.

GPU wave jobs are gated by measured GPU and side-lane utilization. A full-system exact arithmetic claim requires either an exact reconstruction or symbolic coverage of all equations by a verified Krawczyk square slice.
