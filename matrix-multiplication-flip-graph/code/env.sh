# Source this file (bash) to use the topic-local toolchain installed by setup_toolchain.sh.
_topic="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
export CUDA_HOME="$_topic/work/envs/cuda-${CUDA_VER:-13.4.3}"
export CUDA_PATH="$CUDA_HOME"
export CARGO_TARGET_DIR="$_topic/work/builds/cargo-target"
export PATH="$CUDA_HOME/bin:$CUDA_HOME/nsight-compute:$PATH"
export LD_LIBRARY_PATH="$CUDA_HOME/lib64:${LD_LIBRARY_PATH:-}"
# Topic-local Rust only when setup_toolchain.sh had to install one (no cargo on PATH).
if [[ -x "$_topic/work/envs/rust/cargo/bin/cargo" ]]; then
  export RUSTUP_HOME="$_topic/work/envs/rust/rustup" CARGO_HOME="$_topic/work/envs/rust/cargo"
  export PATH="$CARGO_HOME/bin:$PATH"
fi
unset _topic
