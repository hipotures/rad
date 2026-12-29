# Reproduction and wave plan

The release GPU engine builds from the topic directory. The pinned initial
catalog at `cd023e591` lacks all 16 cells for the eight covered families.
Starting schemes use exact border extensions of each verified N=8 ternary
record in the canonical store. N=10 can reuse a better verified ternary N=9
scheme. The independent Python verifier reconstructs the target directly.
The separate `ss-tower` construction supplies an exact dyadic screen seed
of rank 321 at N=9 and 430 at N=10. For `ug`, every promoted record has
a separately verified `gt` twin via the A/C mode swap.

| Family | N=9 slot (min) | N=10 slot (min) |
| --- | ---: | ---: |
| ug (+ gt) | 40 | 55 |
| sg | 40 | 55 |
| wg | 40 | 55 |
| kg | 40 | 55 |
| ss | 46 | 66 |
| sw | 47 | 67 |
| ww | 47 | 67 |
| Total | 300 | 420 |

Each slot starts with an eight-minute F3 search and CPU reconstruction screen
including exact candidate checks. A successful screen requires improvement
over the current ternary rank and the best known characteristic-zero start.
A strict rank drop among the recent verified lifts allows one two-minute
extension when the new seed reduces modulo 3. Reconstruction accepts exact
dyadic or other rational lifts, including an integral result. Both paths use
the remaining time for direct ZT GPU walks in batches up to 900 seconds, with
the best verified ternary start carried forward. The campaign uses absolute
slot deadlines and reserves 45 seconds near each slot end for publication.
The runner records completed slots and stops on a non-recoverable verification error.
Search flags, seed base, lift threads and sample cadence are in
[protocol.json](protocol.json).

## Build and preflight

```bash
run=runs/20261216-issac19-n9-n10-4090
scratch=work/issac19-n9-n10-4090
source code/env.sh
CARGO_TARGET_DIR="$PWD/$scratch/build" cargo build --locked --release \
  --manifest-path code/fmm/Cargo.toml
fmm="$PWD/$scratch/build/release/fmm"
mv="$(cd ../../machina-visualis && pwd)"
validator="$mv/target/release/mv-protocol"

python3 "$run/campaign.py" plan
python3 "$run/campaign.py" probe --fmm "$fmm"
```

The probe builds all 14 exact border seeds and attempts one F3 and one ZT
launch on `ug9`, `ss9`, `sg10`, and `ww10`. It exits 2 when GPU preflight
fails. To check the wide lift loader on the current engine, use either
`ug9-border.txt` or `ug10-border.txt` from the generated probe directory:

```bash
probe_dir="$scratch/probe-<UTC>"
for n in 9 10; do
  "$fmm" to-f3 ug "$n" "$probe_dir/ug$n-border.txt" > "$scratch/ug$n-full-width.f3.txt"
  "$fmm" lift-f3 "$scratch/ug$n-full-width.f3.txt"
done
```

Each `lift-f3` command exits 2 with the current parser. All execution
output stays under `$scratch`. For a supported-width
GPU and telemetry control, set `MV_SPOOL` to an existing absolute directory
and run the following. Use a fresh private directory for an offline test.

```bash
python3 "$run/campaign.py" smoke --fmm "$fmm" --validator "$validator" --spool "$MV_SPOOL"
```

A coordinated wide engine must first pass the full-width smoke below. This
tests both F3 and ZT CUDA execution, the live lift harvester and a controlled
F3 lift followed by both exact verifiers. It attests the exact binary hash.
Rebuilding or replacing the binary requires a fresh attestation.

```bash
python3 "$run/campaign.py" width-smoke --fmm "$fmm" --validator "$validator" --spool "$MV_SPOOL"
```

## Machina Visualis and Git

The producer implements [protocol v1 at f0a29d4](https://github.com/hipotures/machina-visualis/tree/f0a29d4bac8062c9660ada9ef98b9c2401894114/protocol)
and uses the project's `mv-protocol` executable to validate every definition
and measurement. It writes one immutable `definitions/00000001.json` and
one `pending/<measurement_id>.json` per observation beneath
`$MV_SPOOL/<experiment_id>/`. File and directory fsync and same-directory
`renameat2(RENAME_NOREPLACE)` precede delivery. The host's configured spool
is `$HOME/.local/state/machina-visualis/spool`. `mv-source` serves
`GET /api/v1/experiments/{id}/definitions/{version}` and
`GET /api/v1/experiments/{id}/measurements` to the collector. Only the collector
acknowledges measurements after durable ingestion. The Rust worker emits its
native trace and lift logs under work, and the producer retains exact outbound
documents as local receipts.

The wire envelope uses `protocol_version`, `experiment_id`, `measurement_id`,
`definition_version`, `observed_at`, `status`, and `datasets`. The
[versioned definition](definitions/00000001.json) declares the search ring,
start and best search ranks, exact characteristic-zero rank, phase, screen
outcome, rank saved and completed targets. `wave` and `waves_done` preserve
the existing CPU progress fields. `flips` counts completed GPU batches
in the current target. `flips_per_s` is the latest completed batch's rate
per kernel second. `since_improve_s` measures time since the best search
rank decreased in the current batch, or time since that batch started.
`lift_tested` and `lift_ok` count completed lift tests and successful
reconstructions across the target. An accepted characteristic-zero `rank`
still requires both exact checks. Rank savings measure the active search
ring, so F3 savings do not represent characteristic-zero improvements.

The rational screen emits `running`, followed by `improved` for a verified
rank drop or `timeout_fallback` when its allotted window ends without one.
ZT batches carry that verdict. A published target emits `done` and advances
the completed-target count. Observations appear at batch boundaries and
every 30 seconds during the worker subprocess. Host CPU, RAM, GPU and
VRAM readings come from `mv-source`.

The telemetry-only control uses one five-second F3 batch each for `ul9`
and `ul10`, without catalog publication. This control does not change the
4090 campaign's family assignments or width receipt.

```bash
python3 "$run/campaign.py" telemetry-smoke --fmm "$fmm" --validator "$validator" --spool "$MV_SPOOL"
```

After each approved campaign wave the runner checks clean tracked state and
rebases on `origin/main`, then stores verified improvements under
`runs/20261129T1003Z-structured-formats-n6/results/`. It stages only those
schemes and `collab/STATUS_ISSAC_4090.md`, audits, commits and pushes. The
[historical scorecard action](https://github.com/hipotures/rad/blob/3457ae09eda2b441170cf40e8d65b0b365592fab/.github/workflows/update-scorecard.yml)
verified committed schemes and owned `rank-catalog.json` and `SCORECARD.md`.
The generator embeds current time and HEAD, so concurrent local regeneration
would introduce conflicts and non-identical output. Preparation writes no
schemes to the canonical store.

**Migration note.** The above describes the original run. Live publication now happens in [Machina Visualis](../../catalog/README.md#live-catalog-migration).

After the width gate and **explicit approval**, the launch command from the
topic directory is:

```bash
rad-agent launch issac-n9-n10-4090 --timeout 44100 --resources gpu-only --min-gpu 5 -- \
  python3 "$run/campaign.py" campaign --fmm "$fmm" --validator "$validator" \
  --spool "${MV_SPOOL:?Set the configured source spool}"
```

The runtime timeout allows checkpoint overhead above the internal 12-hour
schedule. The GPU profile lets CPU lift workers consume useful work without
requiring an artificial CPU utilization target during pure ZT batches.
