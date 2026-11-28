#!/usr/bin/env bash
# Reproducible build of the GPU baseline: Medley et al., "GPU-Accelerated Search for Fast Matrix
# Multiplication over F_2" (ALENEX 2027 artifact, Zenodo 10.5281/zenodo.23043062, MIT), including
# its two comparison baselines pinned to the commits used here.
#
#   source code/env.sh && code/alenex_baseline.sh            # build (default GPU_ARCH=sm_89)
#   code/alenex_baseline.sh throughput 3,4,5,6,7 <results>   # Figure 6.1 throughput benchmark
set -euo pipefail
TOPIC="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
ZIP="$TOPIC/work/inputs/ALENEX-artifacts.zip"
ZIP_SHA256=051d8798706d2cf71d9bd20e05983eb79b6b4f7b6d999f8191f6f6e284a55ce6
ROOT="$TOPIC/work/repos/medley-alenex/ALENEX-artifacts"
FLIPS_REV=e31a0a0f0d2577cee5da047ca7dcae0c61992e40          # jakobmoosbauer/flips
FGGPU_REV=ca8ac1c09715f77bdedd61459a8c3e013d7718b7          # dronperminov/FlipGraphGPU
export GPU_ARCH="${GPU_ARCH:-sm_89}" JOBS="${JOBS:-12}"

if [[ "${1:-build}" == throughput ]]; then
  cd "$ROOT" && exec python3 scripts/throughput.py --sizes "${2:-3,4,5,6,7}" --results "$3"
fi

mkdir -p "$(dirname "$ZIP")" "$(dirname "$ROOT")"
[[ -f $ZIP ]] || curl -fsSL https://zenodo.org/api/records/23043062/files/ALENEX-artifacts.zip/content -o "$ZIP"
echo "$ZIP_SHA256  $ZIP" | sha256sum -c --quiet
[[ -d $ROOT ]] || (cd "$(dirname "$ROOT")" && unzip -q "$ZIP")

# Pre-clone the baselines at pinned commits (setup.sh reuses existing clones; it would
# otherwise take the default branch head).
mkdir -p "$ROOT/baselines"
clone() { # dir url rev
  [[ -d "$ROOT/baselines/$1" ]] && return
  git clone -q "$2" "$ROOT/baselines/$1"
  git -C "$ROOT/baselines/$1" checkout -q "$3"
}
clone flips https://github.com/jakobmoosbauer/flips "$FLIPS_REV"
clone FlipGraphGPU https://github.com/dronperminov/FlipGraphGPU "$FGGPU_REV"
# Portability patch: GCC 15 no longer includes <cstdint> transitively (uint64_t undefined).
cfg="$ROOT/baselines/FlipGraphGPU/src/config.cuh"
grep -q '<cstdint>' "$cfg" || sed -i '1i #include <cstdint>  // portability: GCC 15 no longer pulls it in transitively' "$cfg"

cd "$ROOT" && bash scripts/setup.sh
