# Final octonion border rank and arithmetic campaign

        The [phase 0 report](phase0.md) contains the eight swamp autopsies and the split and Laurent controls.         The [protocol](protocol.json) and [reproduction guide](reproduce.md) describe the two lanes.         Candidate bounds apply to the explored configurations. Exact asymptotic pole orders,         global curve topology, and untested field heights remain open.

        ## Concurrent utilization

        | Wave | Wall h | GPU utilization | Busy GPU h | CPU side effective cores | Host CPU utilization | GPU starts |
        |---:|---:|---:|---:|---:|---:|---:|
| 1 | 1.1023 | 99.95% | 1.1018 | 13.996 | 87.89% | 16448 |
| 2 | 1.0201 | 99.92% | 1.0193 | 13.993 | 87.52% | 411264 |
| 3 | 1.0015 | 99.91% | 1.0006 | 13.994 | 87.53% | 538688 |
| 4 | 1.0048 | 99.92% | 1.0040 | 13.995 | 87.54% | 518144 |
| 5 | 1.0623 | 99.94% | 1.0617 | 13.997 | 87.52% | 78864 |
| 6 | 1.0845 | 99.94% | 1.0838 | 13.997 | 87.53% | 74816 |
| 7 | 1.0188 | 99.94% | 1.0182 | 13.997 | 87.53% | 74768 |
| 8 | 1.0015 | 99.94% | 1.0009 | 13.995 | 87.56% | 74816 |

Completed **8 waves**, with **8.296 h wall**, **8.290 busy GPU h**, and **116.104 summed CPU side-lane h**. Colab use was zero.

## GPU search

| Wave | Target | Rank | Degree | Batches | Starts | Best full residual | Bounded numerical hits |
|---:|---|---:|---:|---:|---:|---:|---:|
| 1 | real-laurent | 23 | 2 | 2 | 8192 | 4.803994e-1 | 0 |
| 1 | real-laurent | 23 | 3 | 3 | 8256 | 6.249644e-1 | 0 |
| 2 | real-laurent | 23 | 2 | 63 | 205632 | 2.130594e-1 | 0 |
| 2 | real-laurent | 23 | 3 | 63 | 205632 | 2.381765e-1 | 0 |
| 3 | real-laurent | 23 | 2 | 82 | 271360 | 1.663334e-1 | 0 |
| 3 | real-laurent | 23 | 3 | 82 | 267328 | 2.414361e-1 | 0 |
| 4 | real-laurent | 23 | 2 | 79 | 259072 | 1.814657e-1 | 0 |
| 4 | real-laurent | 23 | 3 | 79 | 259072 | 2.374733e-1 | 0 |
| 5 | complex-rank | 20 | 0 | 7 | 16528 | 6.248819e-3 | 0 |
| 5 | split-laurent | 18 | 1 | 2 | 8192 | 4.231608e-1 | 0 |
| 5 | split-laurent | 18 | 2 | 1 | 4096 | 9.391840e-1 | 0 |
| 5 | split-laurent | 19 | 1 | 1 | 4096 | 4.719229e-1 | 0 |
| 5 | split-laurent | 19 | 2 | 1 | 4096 | 2.608201e-1 | 0 |
| 5 | split-laurent | 20 | 1 | 1 | 4096 | 4.908681e-1 | 0 |
| 5 | split-laurent | 20 | 2 | 1 | 4096 | 2.014182e-1 | 0 |
| 5 | split-rank | 20 | 0 | 7 | 28672 | 1.403403e-3 | 0 |
| 5 | split-rank | 21 | 0 | 1 | 4096 | 7.039568e-1 | 0 |
| 5 | split-zorn-descent | 20 | 0 | 7 | 896 | 4.079307e-3 | 0 |
| 6 | complex-rank | 20 | 0 | 7 | 12480 | 6.245893e-3 | 0 |
| 6 | split-laurent | 18 | 1 | 1 | 4096 | 8.989393e-1 | 0 |
| 6 | split-laurent | 18 | 2 | 1 | 4096 | 2.840315e-1 | 0 |
| 6 | split-laurent | 19 | 1 | 1 | 4096 | 4.809306e-1 | 0 |
| 6 | split-laurent | 19 | 2 | 1 | 4096 | 2.158315e-1 | 0 |
| 6 | split-laurent | 20 | 1 | 2 | 8192 | 4.557268e-1 | 0 |
| 6 | split-laurent | 20 | 2 | 1 | 4096 | 1.914628e-1 | 0 |
| 6 | split-rank | 20 | 0 | 8 | 32768 | 1.350194e-3 | 0 |
| 6 | split-zorn-descent | 20 | 0 | 7 | 896 | 4.226954e-3 | 0 |
| 7 | complex-rank | 20 | 0 | 7 | 16528 | 6.262156e-3 | 0 |
| 7 | split-laurent | 18 | 1 | 1 | 4096 | 4.689062e-1 | 0 |
| 7 | split-laurent | 18 | 2 | 1 | 4096 | 9.542857e-1 | 0 |
| 7 | split-laurent | 19 | 1 | 2 | 8192 | 4.884957e-1 | 0 |
| 7 | split-laurent | 19 | 2 | 1 | 4096 | 3.201414e-1 | 0 |
| 7 | split-laurent | 20 | 1 | 1 | 4096 | 5.822281e-1 | 0 |
| 7 | split-laurent | 20 | 2 | 1 | 4096 | 2.541821e-1 | 0 |
| 7 | split-rank | 20 | 0 | 7 | 28672 | 1.937389e-3 | 0 |
| 7 | split-zorn-descent | 20 | 0 | 7 | 896 | 3.938789e-3 | 0 |
| 8 | complex-rank | 20 | 0 | 7 | 12480 | 6.237577e-3 | 0 |
| 8 | split-laurent | 18 | 1 | 2 | 8192 | 7.987831e-1 | 0 |
| 8 | split-laurent | 18 | 2 | 1 | 4096 | 2.692204e-1 | 0 |
| 8 | split-laurent | 19 | 1 | 1 | 4096 | 5.049230e-1 | 0 |
| 8 | split-laurent | 19 | 2 | 1 | 4096 | 2.569873e-1 | 0 |
| 8 | split-laurent | 20 | 1 | 1 | 4096 | 4.241138e-1 | 0 |
| 8 | split-laurent | 20 | 2 | 1 | 4096 | 2.220762e-1 | 0 |
| 8 | split-rank | 20 | 0 | 8 | 32768 | 1.878155e-3 | 0 |
| 8 | split-zorn-descent | 20 | 0 | 7 | 896 | 4.192733e-3 | 0 |

## CPU continuation and arithmetic

| Wave | Chart | Segments | Continued | Steps | 512-bit slices | Rational crossings | Exact snap attempts | Max term norm |
|---:|---|---:|---:|---:|---:|---:|---:|---:|---:|
| 1 | C4_M1_P2 | 7747 | 5404 | 1486919 | 61966 | 286646 | 1486919 | 11.40388 |
| 1 | V4_M1_S123 | 38251 | 22036 | 7285053 | 303453 | 1524525 | 7285053 | 12.36111 |
| 2 | C4_M1_P2 | 4309 | 2331 | 825795 | 34425 | 182756 | 825795 | 13.63314 |
| 2 | V4_M1_S123 | 38650 | 23845 | 7355797 | 306753 | 1816197 | 7355797 | 13.30409 |
| 3 | C4_M1_P2 | 6923 | 4663 | 1326860 | 55296 | 303319 | 1326860 | 13.27050 |
| 3 | V4_M1_S123 | 35090 | 20210 | 6674411 | 278301 | 1634310 | 6674411 | 14.51258 |
| 4 | C4_M1_P2 | 4312 | 2370 | 826342 | 34447 | 183920 | 826342 | 12.27838 |
| 4 | V4_M1_S123 | 38008 | 23512 | 7233276 | 301613 | 1783790 | 7233276 | 14.47177 |
| 5 | S3_AUT | 108455 | 78497 | 20623302 | 860777 | 0 | 20623302 | 31.12440 |
| 6 | S3_AUT | 110651 | 79697 | 21038231 | 878776 | 0 | 21038231 | 42.09935 |
| 7 | S3_AUT | 104150 | 75000 | 19797258 | 826823 | 0 | 19797258 | 35.46310 |
| 8 | S3_AUT | 102247 | 73688 | 19437570 | 811382 | 0 | 19437570 | 34.08748 |

| Wave | Chart | Fewest mod-3 mismatches | Fewest mod-5 mismatches | Best 3-adic lift exponent | Best 5-adic lift exponent |
|---:|---|---:|---:|---:|---:|
| 5 | S3_AUT | 20 | 20 | 0 | 0 |
| 6 | S3_AUT | 20 | 20 | 0 | 0 |
| 7 | S3_AUT | 20 | 20 | 0 | 0 |
| 8 | S3_AUT | 20 | 20 | 0 | 0 |

The reductions and Hensel checks start from finite snapped seeds. They give no finite-field nonexistence certificate.

## Candidate verification

- Wave 1 processed 0 bounded GPU candidates, with 0 full-system confirmations and 0 exact CPU reconstructions.
- Wave 2 processed 0 bounded GPU candidates, with 0 full-system confirmations and 0 exact CPU reconstructions.
- Wave 3 processed 0 bounded GPU candidates, with 0 full-system confirmations and 0 exact CPU reconstructions.
- Wave 4 processed 0 bounded GPU candidates, with 0 full-system confirmations and 0 exact CPU reconstructions.
- Wave 5 processed 0 bounded GPU candidates, with 0 full-system confirmations and 0 exact CPU reconstructions.
- Wave 6 processed 0 bounded GPU candidates, with 0 full-system confirmations and 0 exact CPU reconstructions.
- Wave 7 processed 0 bounded GPU candidates, with 0 full-system confirmations and 0 exact CPU reconstructions.
- Wave 8 processed 0 bounded GPU candidates, with 0 full-system confirmations and 0 exact CPU reconstructions.

The [results directory](results/) retains the compact GPU batch records and the eight largest term-norm trajectories per chart and wave. The full CPU trajectory logs remain in the local scratch directory. The M77 continuation checks selected implicit charts with overlapping restarts. A finite arc atlas does not provide global connectedness or genus. Follow-up claims require proof on the full polynomial system.
