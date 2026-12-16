# GPU and telemetry preflight

This report describes the original preflight base. See the [128-coordinate engine gate](engine-u128.md) for the subsequent implementation and validation.

The catalog lacks the 16 assigned cells. The 14 search targets have
characteristic-zero ternary border seeds that passed both exact verifiers.
The two additional `gt` cells follow from `ug` by mode A/C exchange.
Both verifiers also accepted the `gt9`/`gt10` twins (339 and 484) and the
dyadic `ss9`/`ss10` towers (321 and 430). Preparation did not publish these
starts into the catalog.

| Family | Verified ZT base at N=9 | Verified ZT base at N=10 |
| --- | ---: | ---: |
| ug | 339 | 484 |
| sg | 505 | 776 |
| wg | 505 | 776 |
| kg | 480 | 732 |
| ss | 441 | 703 |
| sw | 441 | 703 |
| ww | 441 | 703 |

The CUDA probe rejected both F3 and ZT for `ug9`, `ss9`, `sg10`, and
`ww10` with exit code 2 before creating a CUDA context. Each stderr names
the 64-coordinate parser limit. In `ug9` and `sg10` the general input and
output are both wide, while `ss9` and `ww10` exercise a wide output with
packed inputs. The dense rational Rust verifier and independent Python
verifier already accept 81- and 100-coordinate output modes. Dense `to-f3`
emits signed text at both widths. The subsequent `lift-f3` loader rejects the
same two files with exit code 2 and the same mask limit.

The clean release build of engine source `41decd7e60209f604d7fb6e511d13a41eeeb458a`
completed in 10m 09s using CUDA 13.4.92, sm_89. Its SHA-256 is
`4107c3febdb874330a29dda9ce49b2fc556f0a5ffeddb56397dd53162e82dd20`.
This build reproduced all eight width rejections and the two lift-loader
rejections. Its `ug6` ZT sanity check ran two CUDA launches, with 127,944
flips in 0.441 kernel seconds. [Build and probe evidence](evidence/current-build-20261216/archive-manifest.jsonl.gz).

## Supported-width control

The resident GPU binary `work/builds/cargo-v24/release/fmm` with SHA-256
`34acf75e9c35aff9a1e6d784b6681a5417bbe4568e6e3690b3eead3f69d7d448`
ran the supervisor's `ug6` control on RTX 4090, driver 615.71.09. This
control has 36 coordinates in its general input and output and exercises
the existing signed 64-coordinate path.

| Ring | Worker seconds | GPU kernel seconds | Launches | Flips | Lift tests | Exact lift reports |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| F3 | 15.168 | 13.994 | 3,825 | 244,740,373 | 63 | 28 |
| ZT | 15.003 | 14.441 | 3,432 | 219,537,694 | — | — |

The standalone F3 lift on the verified control seed reconstructed a
rank-103 exact scheme. The runner independently checked every retained
characteristic-zero candidate. The canonical Machina Visualis validator
accepted the definition and all 10 receipts together. All 10 measurements
were published into the configured live spool. At inspection the definition
remained and the pending directory was empty. The operator confirmed that
Machina Visualis listed the run as Completed with 10 measurements.
The exact terminal record and all other receipts are retained in the
[evidence bundle](evidence/preflight-20261216/archive-manifest.jsonl.gz).

The preceding experiment, `issac19-smoke-a561fc88-11e3-4a97-bcb8-7810cdba04e1`,
reported one Failed measurement after an older resident binary rejected
`verify-struct`. That attempt reached no CUDA launch. The runner now checks
the binary with a tracked exact scheme before registering an experiment.

## Coordinated engine changes required

1. **Rust representation and parser.** In
   `code/fmm/rs/scheme.rs`, add a separate wide backend or widen the
   coordinate masks used by `Format::parse_struct`, `Format::masks`,
   `Term`, and each sign plane. Cover naive construction, signed and
   F2 text round-trips, exact verification, hashing and all index
   operations. Include bits 64 through 127 in equality and fingerprints
   and handle the full-width mask without a shift by 128. Preserve
   existing 32/64-coordinate behavior. Coordinate this shared layer
   with the [CPU preflight](../20261216-issac19-n9-n10-cpu/report.md).
2. **CUDA FFI and kernels.** In `code/fmm/rs/gpu.rs` and
   `code/fmm/cuda/walk.cu`, add a distinct 128-coordinate dispatch.
   The current `wide` flag switches from 32 to 64 coordinates.
   `S64` has separate 64-bit positive and negative masks, so a
   128-coordinate signed factor needs two limbs per sign. Update
   F2/F3/ZT upload and download, masks, slots, allocation sizes,
   shuffle/scan, bit enumeration, hash/equality, signed operations,
   settle/reduce, copy and harvest paths. Use an explicit word ABI
   rather than Rust `u128` layout across FFI. Keep the existing kernels.
   Existing wide signed capacity is at most 14 slots per lane
   (448 terms per warp before slack) in the default path. The current
   N=10 seeds reach rank 776, plus configured slack. Validate storage
   sizing and actual RTX 4090 shared-memory/occupancy limits for this
   case, or provide a larger-rank kernel/storage path.
3. **Lifting and import.** Widen mask handling in
   `code/fmm/rs/lift.rs`, `f3lift.rs`, `walk.rs` and the shared
   call sites in `main.rs`. Update `structcheck.rs` mask-backed
   border conversions that build `1u64 << i`. Cover sparse supports,
   high-bit equations, modular residuals, solution reconstruction and
   exact result export. Keep the existing packed elimination rows and
   residue arithmetic widths where they do not represent coordinates.
   Dense `border … q`, `to-f3`, and `verify-struct` already work
   independently of the GPU packing.
4. **Acceptance.** Exercise high-bit scheme round-trips, basis bits
   63/64/80/99, signed and unsigned kernels, post-move exact invariants,
   device-to-host harvest, exact rational reconstruction, and large-rank
   slot capacity. Run the existing narrow regressions as well as the
   full-width supervisor gate. No shared Rust or CUDA patch is included
   in this preparation.

No 12-hour process was launched. The positive telemetry result does not
satisfy the width gate.
