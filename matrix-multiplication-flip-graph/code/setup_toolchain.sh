#!/usr/bin/env bash
# User-space toolchain for this topic (no sudo, no changes to $HOME dotfiles).
# Installs into <topic>/work/envs/:
#   cuda-<ver>/   CUDA toolkit assembled from NVIDIA redist archives (sha256-verified)
#   rust/         rustup + cargo, only if no cargo is already on PATH
# Use afterwards:  source code/env.sh
set -euo pipefail

TOPIC="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
ENVS="$TOPIC/work/envs"
DL="$TOPIC/work/downloads"
CUDA_VER="${CUDA_VER:-13.4.3}"      # must not exceed the driver's CUDA UMD version (nvidia-smi)
RUST_TOOLCHAIN="${RUST_TOOLCHAIN:-stable}"
COMPONENTS=(cuda_nvcc cuda_cudart cccl cuda_crt libnvvm cuda_nvrtc libnvjitlink
            cuda_cuobjdump cuda_nvdisasm cuda_profiler_api cuda_nvtx libcurand nsight_compute)
BASE=https://developer.download.nvidia.com/compute/cuda/redist
mkdir -p "$ENVS" "$DL"

# ---- CUDA ----
CUDA_DIR="$ENVS/cuda-$CUDA_VER"
if [[ ! -x "$CUDA_DIR/bin/nvcc" ]]; then
  json="$DL/redistrib_$CUDA_VER.json"
  [[ -f $json ]] || curl -fsSL "$BASE/redistrib_$CUDA_VER.json" -o "$json"
  mkdir -p "$CUDA_DIR"
  for c in "${COMPONENTS[@]}"; do
    read -r rel sha < <(python3 -I - "$json" "$c" <<'EOF'
import json, sys
d = json.load(open(sys.argv[1]))[sys.argv[2]]['linux-x86_64']
d = d if 'relative_path' in d else d['cuda13']
print(d['relative_path'], d['sha256'])
EOF
)
    f="$DL/$(basename "$rel")"
    [[ -f $f ]] || curl -fsSL "$BASE/$rel" -o "$f"
    echo "$sha  $f" | sha256sum -c --quiet
    if [[ $c == nsight_compute ]]; then
      mkdir -p "$CUDA_DIR/nsight-compute"
      tar -xJf "$f" -C "$CUDA_DIR/nsight-compute" --strip-components=1
    else
      tar -xJf "$f" -C "$CUDA_DIR" --strip-components=1
    fi
    echo "cuda: $c ok"
  done
fi
# Redist archives unpack to lib/, but nvcc's default link path is lib64/.
[[ -e "$CUDA_DIR/lib64" ]] || ln -s lib "$CUDA_DIR/lib64"

# ---- Rust ----
# Prefer an existing rustup/cargo on PATH (e.g. ~/.cargo). Only if none exists, install a
# topic-local toolchain with RUSTUP_HOME/CARGO_HOME confined to work/envs/rust (env.sh picks it up).
if ! command -v cargo >/dev/null; then
  export RUSTUP_HOME="$ENVS/rust/rustup" CARGO_HOME="$ENVS/rust/cargo"
  if [[ ! -x "$CARGO_HOME/bin/cargo" ]]; then
    f="$DL/rustup-init"
    curl -fsSL https://static.rust-lang.org/rustup/dist/x86_64-unknown-linux-gnu/rustup-init -o "$f"
    chmod +x "$f"
    "$f" -y --no-modify-path --profile minimal --default-toolchain "$RUST_TOOLCHAIN" -c clippy,rustfmt
  fi
  export PATH="$CARGO_HOME/bin:$PATH"
fi

"$CUDA_DIR/bin/nvcc" --version | tail -2
rustc --version
