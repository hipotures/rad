#!/usr/bin/env bash
# ZT ({-1,0,1}) baselines, pinned:
#   dronperminov/ternary_flip_graph @ 1ab814b3 (CPU, OpenMP; the engine behind Perminov's ZT records)
#   dronperminov/FlipGraphGPU       @ ca8ac1c0 (GPU, default SCHEME_INTEGER mode) + <cstdint> patch
#   code/zt_baselines.sh build
#   code/zt_baselines.sh tfg N1 N2 N3 TARGET SECONDS THREADS SEED OUTDIR   # ternary_flip_graph
#   code/zt_baselines.sh fggpu N1 N2 N3 SECONDS SEED OUTDIR                # FlipGraphGPU, pure flips
set -euo pipefail
TOPIC="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
R="$TOPIC/work/repos"
TFG_REV=1ab814b34a592ee8fd4a7dac1ac174c1d8baca69
FG_REV=ca8ac1c09715f77bdedd61459a8c3e013d7718b7
case "${1:-build}" in
  build)
    mkdir -p "$R"
    [[ -d $R/ternary_flip_graph ]] || git clone -q https://github.com/dronperminov/ternary_flip_graph "$R/ternary_flip_graph"
    git -C "$R/ternary_flip_graph" checkout -q $TFG_REV
    (cd "$R/ternary_flip_graph" && nice -n 10 make flip_graph -j"${JOBS:-8}")
    [[ -d $R/FlipGraphGPU-int ]] || git clone -q https://github.com/dronperminov/FlipGraphGPU "$R/FlipGraphGPU-int"
    git -C "$R/FlipGraphGPU-int" checkout -q $FG_REV
    cfg="$R/FlipGraphGPU-int/src/config.cuh"
    grep -q '<cstdint>' "$cfg" || sed -i '1i #include <cstdint>  // portability: GCC 15 no longer pulls it in transitively' "$cfg"
    sed -i "s|^FLAGS = -O3 -Xptxas -O3\$|FLAGS = -O3 -Xptxas -O3 -arch=${GPU_ARCH:-sm_89}|" "$R/FlipGraphGPU-int/makefile"
    (source "$TOPIC/code/env.sh" && cd "$R/FlipGraphGPU-int" && make flip-graph -j8) ;;
  tfg)
    mkdir -p "${10}"
    timeout "$6" nice -n 5 "$R/ternary_flip_graph/flip_graph" -n1 "$2" -n2 "$3" -n3 "$4" --ring ZT \
      --count "$7" --threads "$7" --seed "$8" --target-rank "$5" --output-path "${10}" ;;
  fggpu)
    mkdir -p "$7"
    timeout "$5" "$R/FlipGraphGPU-int/flip_graph" -n1 "$2" -n2 "$3" -n3 "$4" --resize-probability 0 \
      --log-period 1 --seed "$6" --path "$7" ;;
esac
