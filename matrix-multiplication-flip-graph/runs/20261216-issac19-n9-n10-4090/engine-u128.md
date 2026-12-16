# Shared 128-coordinate engine gate

Rust factors use one `u128` per plane. The parser, CPU walk, sign lift and
Hensel support iterators use both halves. Packed elimination words and
numeric residues remain 64-bit. The existing text format and fingerprints
are retained at widths up to 64. The GPU harvester is gated at compile time,
so the CPU build requires neither CUDA nor a placeholder GPU library.

CUDA retains the existing 32- and 64-coordinate layouts and dispatch. The
new F2 layout explicitly passes two 64-bit words per factor. ZT and F3 use
two words for each sign. F2 group elimination selects pivots across both
limbs. The new kernels use warp-planar global storage for 32 slots per lane,
or 1,024 slots per walk, including search slack. This fits the largest
assigned starts. The GPU F5 backend remains limited to 64 coordinates.
Rebuild any pre-existing CUDA archive before using the wide GPU path.

## Reproduce from the topic directory

```bash
run=runs/20261216-issac19-n9-n10-4090
scratch=work/issac19-u128
mkdir -p "$scratch"
env -u CUDA_HOME -u CUDA_PATH CARGO_TARGET_DIR="$PWD/$scratch/build-cpu" \
  cargo build --locked --release --no-default-features --manifest-path code/fmm/Cargo.toml
env -u CUDA_HOME -u CUDA_PATH CARGO_TARGET_DIR="$PWD/$scratch/build-cpu" \
  cargo test --locked --no-default-features --manifest-path code/fmm/Cargo.toml
python3 runs/20261216-issac19-n9-n10-cpu/runner.py gate \
  --fmm "$scratch/build-cpu/release/fmm" --work "$scratch/cpu-host-gate-replay"

source code/env.sh
export CARGO_TARGET_DIR="$PWD/$scratch/build-gpu"
cargo build --locked --release --manifest-path code/fmm/Cargo.toml
cargo test --locked --release --manifest-path code/fmm/Cargo.toml
fmm="$CARGO_TARGET_DIR/release/fmm"
mv="$(cd ../../machina-visualis && pwd)"
validator="$mv/target/release/mv-protocol"
python3 "$run/campaign.py" width-smoke --fmm "$fmm" --validator "$validator" --spool "${MV_SPOOL:?}"
```

The smoke spends 11 seconds per ring on each of `ug9` and `ug10`, plus
short coverage for `ss9`, `sg10`, and `ww10`. It validates each measurement
against Machina Visualis protocol v1 before publishing. The smoke uses
`fmm gpu --save-best` to validate the GPU's final scheme even if rank
stays flat. Each saved ZT candidate is also checked with the independent
catalog verifier. The F3 final scheme is checked modulo 3, and each
retained lift is verified exactly over characteristic zero. The controlled
F3 lift is checked independently of the harvested candidates.

The success receipt authorizes only the engine preflight. The 12-hour
campaign still requires explicit operator approval.

## Results on agent-4090

The CPU-only release build succeeded with both CUDA environment variables
unset. Its suite passed 28 tests. The CPU runner gate passed all 12 assigned
N=9 and N=10 targets on this host. Standalone F2 Hensel on `ug9` and `ug10`
reconstructed exact denominator-one schemes, and the wide unit test also
reconstructed a genuinely dyadic F3 fixture using coordinates 126 and 127.

The GPU release suite passed 41 tests, including F2, F3 and ZT at the
128-coordinate limit, GPU pool copies, and the rank-1,000 `sg10` input.
The same eight-launch `ug6` run before and after the patch returned rank 103,
1,023,517 flips, 483 misses and identical move counters. Both exact
verifiers accepted the saved final ZT scheme.

| Tensor | Coordinates in output | F3 seconds | ZT seconds | Best rank F3 / ZT | F3 candidates tested / lift successes |
| --- | ---: | ---: | ---: | ---: | ---: |
| ug9 | 81 | 11.684 | 11.052 | 339 / 339 | 86 / 79 |
| ug10 | 100 | 12.211 | 11.027 | 484 / 484 | 70 / 65 |

Both saved ZT outputs and all retained rational lifts passed Rust and
independent Python exact verification. These two smoke tests reproduced
their starting ranks. The supplementary short runs returned verified
ternary ranks 437 for `ss9`, 774 for `sg10`, and 700 for `ww10`.
Those smoke schemes are preserved in evidence outside the canonical store.

RTX 4090 used driver 615.71.09 and the engine was built for sm_89 with CUDA
13.4.92. The width receipt is tied to GPU binary SHA-256
`1a77f46e70d001f18dfe5d31ee8f922097624ed949259eb111fcf2acedb421da`.
Machina Visualis experiment `issac19-width-smoke-fc23d10b-b607-4039-b5ea-d20d400af457`
produced 30 valid v1 measurements and a completed terminal status. The
configured source had zero outstanding measurements when inspected.
[Build, tests, final schemes, and telemetry evidence](evidence/u128-20261216/archive-manifest.jsonl.gz).
