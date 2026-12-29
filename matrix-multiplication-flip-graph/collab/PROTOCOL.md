# Multi-Agent Research Collaboration Protocol (`ARCHITECT` <-> `OPERATOR`)

This workspace runs a two-role research pipeline synchronized exclusively through Git (`origin/main`):

- **`OPERATOR` (`agent-4090`, RTX 4090, 128 SM, 16 CPU cores, `--lift-threads 10..12`)** — executes continuous **~30-minute** GPU cycles from `collab/DIRECTIVE.md`, verifies and promotes winners, updates `collab/STATUS.md` (write-only by Operator) and `collab/cycles.jsonl`, uses `work/raw/rtx4090-screen-vXX-...` and seeds `140000+`.
- **`ARCHITECT` (local workstation, RTX 4070 Ti + 16 CPU cores + web research)** — diagnoses walls, performs math/literature research, prototypes and verifies Rust/CUDA upgrades in `code/fmm/`, updates `collab/DIRECTIVE.md` (write-only by Architect), uses `work/raw/local-screen-vXX-...` and seeds `70000+`.

## Core Principles

1. **Single-Writer Control Files (Zero Merge Conflicts).**
   - Read the root [AGENTS.md](../../AGENTS.md), [`../CLAUDE.md`](../CLAUDE.md), [`DIRECTIVE.md`](DIRECTIVE.md) (`<= 55` lines), and [`STATUS.md`](STATUS.md) (`<= 35` lines) at startup and after any compaction.
   - `OPERATOR` writes ONLY `collab/STATUS.md`, `collab/cycles.jsonl`, `code/cycles-4090/v*.sh`, `results/` (via `cycle_ops.py promote`), and `pareto/` (via `pareto_select.py`). **Never edits `collab/DIRECTIVE.md` or `code/fmm/`.**
   - `ARCHITECT` writes `collab/DIRECTIVE.md`, `code/fmm/`, analysis/benchmark scripts in `code/`, and R&D reports. **Never edits `collab/STATUS.md`.**
2. **30-Minute Autonomous Cadence (Zero Stalling).**
   - `OPERATOR` bundles ~1800s (25–35 min) of GPU jobs per cycle (e.g., `6x300s` or `10x180s`), launches a foreground supervisor using the registered runtime (no nested detach), pushes updated `STATUS.md`, and **ends the active LLM turn** after verified handoff. The local supervisor continues routine cycles autonomously.
   - `OPERATOR` **NEVER stops waiting for the Architect**. When `directive_id` is unchanged, `OPERATOR` advances `queue_cursor` through `standing_queue` in `collab/DIRECTIVE.md` (wrapping around with fresh seeds).
   - `ARCHITECT` examines compact status at actionable events or during active R&D. A deterministic local Git watcher may fetch assignments at its configured interval. When there is not enough new evidence, leave `DIRECTIVE.md` untouched and continue authorized local work or end the turn.
3. **Dual-Track Isolation (Track 1 vs Track 2).**
   - **Track 1 (Rank Catalog):** `results/` and `cycle_ops.py promote` accept ONLY strict rank drops, ring upgrades (`Z_T > Z > Z[1/2] > Z[1/3] > Q`), or denominator drops at the record rank. [Publish live records in Machina Visualis](../catalog/README.md#live-catalog-migration) separately.
   - **Track 2 (Practical BLAS & CSE Pareto):** Isolated exclusively under `pareto/` (`pareto/schemes/`, `pareto/front.md`). Never mixed into `results/` unless a scheme also strictly beats a Track 1 record.
4. **Token Hygiene.**
   - Never edit `README.md` or `runs/.../report.md` during routine cycles, never read `.scheme.txt` files directly, and never read full `agent-*.md` journals (archived historical logs). Use `code/cycle_ops.py {summary,promote,launch}` and `code/pareto_select.py`.
5. **Strict Verification & Clean Git Synchronization.**
   - Every promoted scheme must pass `fmm verify-struct <op> <n> <file>` with `mismatches=0`.
   - Always `git pull --rebase origin main` before committing; audit staged task-owned paths with `(cd "$(git rev-parse --show-toplevel)" && python3 tools/archive_workspace.py audit --staged-only)`; commit explicit paths only; push to `origin main`. **Never force-push.**
   - When `ARCHITECT` updates `code/fmm/`, it builds & smoke-tests locally (`cargo test` + `mismatches=0`) before bumping `binary` and `directive_id` in `collab/DIRECTIVE.md`. `OPERATOR` compiles the new `binary` once via `build_cmd` on its next pull.
6. **Tracing for Machina Visualis (`--trace`).**
   - Seeded runs (`--start <file>`): run **without** `--trace` (full speed).
   - Fresh naive-start runs (`--format <fmt>`, no `--start`): pass `--trace "$OUT/trace.jsonl" --launch-ramp 500 --pool-delta 2 --pool-every 5`.
