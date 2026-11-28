# Goal

## Brief (2026-11-27)

The user supplied `docs/Matrix Multiplication Flip-Graph SOTA.{md,pdf}` and asked (in Polish)
to "get familiar with the topic" ("Zapoznaj się z zagadnieniem").

## Objective

Understand the research area of exact small matrix multiplication tensor ranks
discovered with flip graphs and lifting, assess how reliable the supplied survey is, and
prepare a sound basis for choosing a concrete research goal.

## Scope and constraints

* Familiarization only: reading, source verification and small independent checks.
  No search engine is built or run yet.
* Treat the survey as a secondary, AI-generated source. Current records come from primary
  papers and the public catalogs, pinned to commits.
* Payloads (downloads, environments, fetched catalogs) stay in the ignored `work/`.

## Completion criteria

* Topic summary and claim-verification audit recorded in `reports/familiarization.md`.
* Verification run with pinned inputs, compact results and reproduction commands.
* Candidate next directions listed for the discussion layer to choose from.

## Phase 2 brief (2026-11-28): GPU flip-graph engine

User direction (Polish, paraphrased): use the GPU (an RTX 4090 in a new VM clone with the GPU
attached) to explore the topic; implement in **Rust**, with C++ only where unavoidable (CUDA
kernels). Optimise by profiling. Plan agreed in discussion:

* Stage 0: Rust core (F2 representation, Brent verifier, artifact-format I/O, reference CPU walker).
* Stage 1: F2 GPU kernel, measured against the Medley et al. ALENEX 2027 artifact on the same GPU.
* Stage 2: GPU kernel directly over `Z_T = {-1,0,1}` with warp matching (no published fast
  equivalent), aimed at the lifting gaps `<4,4,5>` 60/61, `<4,5,6>` 89/90 and `<4,5,5>` 73/76.
* Stage 3: concrete record attempts.

Constraints: no sudo needed (toolchains in `work/envs/`); do not modify global configuration
without being asked; measurements recorded with exact build flags and hardware.

Completion criteria for Stages 0-1: a measured baseline (steps/s and time-to-record) for existing
tools on the RTX 4090, a tested Rust core whose verifier agrees with the artifact's, and a Rust+CUDA
F2 engine benchmarked against that baseline.

### Resource constraint (user, 2026-11-28)

The CPU is shared with another VM on the same physical host that runs long parallel jobs. CPU
use from this topic: small tests on 1 thread are fine; real computations at most 12 threads.
The GPU is exclusive to this VM. Multi-threaded CPU timings are therefore not clean
measurements; GPU timings are.
