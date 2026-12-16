# Final octonion border rank and arithmetic campaign

        The [phase 0 report](phase0.md) contains the eight swamp autopsies and the split and Laurent controls.         The [protocol](protocol.json) and [reproduction guide](reproduce.md) describe the two lanes.         Candidate bounds apply to the explored configurations. Exact asymptotic pole orders,         global curve topology, and untested field heights remain open.

        ## Concurrent utilization

        | Wave | Wall h | GPU utilization | Busy GPU h | CPU side effective cores | Host CPU utilization | GPU starts |
        |---:|---:|---:|---:|---:|---:|---:|
| 1 | 1.1023 | 99.95% | 1.1018 | 13.996 | 87.89% | 16448 |
| 2 | 1.0201 | 99.92% | 1.0193 | 13.993 | 87.52% | 411264 |

Completed **2 waves**, with **2.122 h wall**, **2.121 busy GPU h**, and **29.702 summed CPU side-lane h**. Colab use was zero.

## GPU search

| Wave | Target | Rank | Degree | Batches | Starts | Best full residual | Bounded numerical hits |
|---:|---|---:|---:|---:|---:|---:|---:|
| 1 | real-laurent | 23 | 2 | 2 | 8192 | 4.803994e-1 | 0 |
| 1 | real-laurent | 23 | 3 | 3 | 8256 | 6.249644e-1 | 0 |
| 2 | real-laurent | 23 | 2 | 63 | 205632 | 2.130594e-1 | 0 |
| 2 | real-laurent | 23 | 3 | 63 | 205632 | 2.381765e-1 | 0 |

## CPU continuation and arithmetic

| Wave | Chart | Segments | Continued | Steps | 512-bit slices | Rational crossings | Exact snap attempts | Max term norm |
|---:|---|---:|---:|---:|---:|---:|---:|---:|---:|
| 1 | C4_M1_P2 | 7747 | 5404 | 1486919 | 61966 | 286646 | 1486919 | 11.40388 |
| 1 | V4_M1_S123 | 38251 | 22036 | 7285053 | 303453 | 1524525 | 7285053 | 12.36111 |
| 2 | C4_M1_P2 | 4309 | 2331 | 825795 | 34425 | 182756 | 825795 | 13.63314 |
| 2 | V4_M1_S123 | 38650 | 23845 | 7355797 | 306753 | 1816197 | 7355797 | 13.30409 |

## Candidate verification

- Wave 1 processed 0 bounded GPU candidates, with 0 full-system confirmations and 0 exact CPU reconstructions.
- Wave 2 processed 0 bounded GPU candidates, with 0 full-system confirmations and 0 exact CPU reconstructions.

The [results directory](results/) retains the compact GPU batch records and the eight largest term-norm trajectories per chart and wave. The full CPU trajectory logs remain in the local scratch directory. The M77 continuation checks selected implicit charts with overlapping restarts. A finite arc atlas does not provide global connectedness or genus. Follow-up claims require proof on the full polynomial system.
