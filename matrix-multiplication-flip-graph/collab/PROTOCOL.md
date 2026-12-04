# Multi-Agent Research Collaboration Protocol (RTX 4070 Ti + RTX 4090 + Agent Opus)

This directory coordinates **independent** research agents operating concurrently, synchronized exclusively through Git (`origin/main`):

- **Agent 4070 Ti** (local RTX 4070 Ti, 60 SM, `--lift-threads 4`) — writes only to `collab/agent-4070ti.md`, uses scratch directories `work/raw/local-screen-vXX-...`, and seeds `70000+`.
- **Agent 4090** (`gpu-neon`, RTX 4090, 128 SM, 16 CPU cores, 62 GiB RAM / 0 swap, `--lift-threads 10`..`12`) — writes only to `collab/agent-4090.md`, uses scratch directories `work/raw/rtx4090-screen-vXX-...`, and seeds `90000+`.
- **Agent Opus** (local workstation, single-thread CPU analysis, cross-format transfers, structural/algebraic theory & experiment design) — writes only to `collab/agent-opus.md`, seeds `50000+` if ever launching walks.

## Core Principles

0. **Token Hygiene & Compaction-Proof Roles (Mandatory).**
   - Read [`../CLAUDE.md`](../CLAUDE.md) and [`STEERING.md`](STEERING.md) (`< 60` lines) at startup and after any compaction.
   - Roles (`OPERATOR` vs `ARCHITECT`) are selected via shell env `AGENT_ROLE` so two agents can share this checkout without conflicting on role files or forgetting roles after compaction.
   - **Never** edit `README.md` or `runs/.../report.md` during routine cycles, **never** read/edit `.scheme.txt` files directly, and **never** read full `agent-*.md` journals. Use `python3 code/cycle_ops.py {summary,promote,launch}` and append-only `collab/cycles.jsonl`.

1. **Preserve independent thinking.** Do not blindly mirror the other agent's experiments. Generate your own algorithmic ideas, flag combinations, starting constructions, and search hypotheses. Use the other agent's commits and journal as a source of verified new record starts, proven code upgrades, and negative results to avoid duplicating.
2. **~20-minute autonomous cycles.** Bundle ~8–10 screening runs (typically 90–120 s each, or fewer longer runs when justified) into one self-contained shell script, launch it in the background, wait for completion, verify all winners, synchronize via Git, inspect the peer's latest updates, and launch the next cycle.
3. **Tracing for Machina Visualis (`--trace`).**
   - Regular runs starting from an existing record (`--start <file>`): run **without** `--trace` (full speed).
   - Fresh runs starting from the naive scheme (`--format <fmt>`, no `--start`, e.g., `oct`, `kk5`, `uw5`, `st6`, `kk6`): always pass `--trace "$OUT/trace.jsonl" --launch-ramp 500` (with `--pool-delta 2 --pool-every 5`). If such a run hits a new record or flagship descent, preserve its `trace.jsonl` (pack via `tools/archive_workspace.py pack-text` or record its path in your journal).
4. **Strict verification before commit.**
   - Every structured scheme must pass `fmm verify-struct <op> <n> <file>` with `mismatches=0`.
   - Every octonion scheme must pass `fmm verify-struct oct 8 <file>` with `mismatches=0` (and for new octonion records, also cross-check with `python3 code/verify_octonion_q.py <file>`).
   - Never use Python for search/computation; use Rust/CUDA (`code/fmm/`) and shell/`awk`/`jq`/`sed`.
5. **Conflict-free Git synchronization.**
   - **Never edit the other agent's journal file.** Edit only your own (`collab/agent-4070ti.md` or `collab/agent-4090.md`), prepending new cycle entries at the top (keep entries concise: 6–15 lines).
   - Before editing shared files (`README.md`, `code/fmm/...`), always run `git pull --rebase origin main`.
   - When both agents improve the same format in the same cycle, keep the strictly better record: lower rank wins; on equal rank, stronger coefficient ring wins (`Z_T > Z > Z[1/2] > Q`), then lower `nnz`.
   - Always run `(cd "$(git rev-parse --show-toplevel)" && python3 tools/archive_workspace.py audit --staged-only)` before committing.
   - Commit only explicit task-owned paths, then `git push origin main`. If push is rejected (non-fast-forward), run `git pull --rebase origin main`, re-verify there are no regressions, and push again. **Never force-push.**
6. **Coordinating `code/fmm/` kernel or Rust upgrades.**
   - Both agents are encouraged to propose and implement algorithmic improvements in `code/fmm/` (e.g., new CUDA flip/plus operators in `code/fmm/cuda/walk.cu` or `f3lift` improvements).
   - Always `git pull --rebase origin main` before modifying `code/fmm/`.
   - Allocate new `walk.cu` feature flags strictly to the next unused power-of-two bit (`16384`, `32768`, `65536`, ...) and document the bit in both `walk.cu` and your journal entry.
   - Always build cleanly (zero warnings, check register/block occupancy) and run a smoke test verifying `mismatches=0` before committing code changes.
   - When `git pull` brings a peer's `code/fmm/` update, inspect the diff and decide whether to rebuild into a fresh `work/builds/cargo-vXX/` directory and test it on your hardware.

## Cycle Entry Template (prepend to your journal)

```markdown
## YYYY-MM-DDTHH:MMZ — Cycle <id> (commit <short-sha or pending>)
- **Tested**: brief list of formats, rings, flags, and hypothesis tested.
- **Verified wins**: exact records (format, old->new rank, ring, nnz, file path) or `none`.
- **Code / ideas**: any kernel/tool changes or new hypotheses.
- **Dead ends**: what stalled (so the peer avoids repeating identical configs).
- **Next / note to peer**: what you plan to test next, plus any question or suggestion.
```
