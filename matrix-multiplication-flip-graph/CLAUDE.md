# Agent Operating Rules (`matrix-multiplication-flip-graph`)

This file applies to **every** agent (Codex, Claude and agy/Gemini) working in `matrix-multiplication-flip-graph/`. It is designed to survive context compaction when multiple agents share the same Git repository.

## 0. Autonomous Execution

Follow the root [AGENTS.md](../AGENTS.md) autonomous execution policy and the [shared compute skill](../tools/agent-runtime/skills/rad-autonomous-compute/SKILL.md). A 30-minute cycle is a compute scheduling unit, not an active LLM turn. Local supervisors perform repeatable launch, verification, promotion, health checks and publication. Use verified event delivery for scientific decisions or terminal outcomes; end active LLM turns after handoff. No periodic model polling or healthy-state prompts.

## 1. Role Resolution & Single-Writer Control Files (Compaction-Proof)

Roles are **NOT** hardcoded by model name in the repository. At session start and **immediately after any compaction**:
1. Run `echo "AGENT_ROLE=${AGENT_ROLE:-unset}"` (or check local `GEMINI.md` for `agy`).
   - `AGENT_ROLE=operator` -> **Operator** (24/7 RTX 4090 30-min compute cycles, verification, promotion, status reporting).
   - `AGENT_ROLE=architect` -> **Architect / R&D** (Rust/CUDA solver upgrades, math/web research, local GPU/CPU experiments, strategic directives).
   - If `unset`: infer from launch prompt or pane label (`agent-4090` -> `operator`; R&D/code session -> `architect`).
2. Read BOTH live control files (strictly single-writer — **zero Git merge conflicts**):
   - **`collab/DIRECTIVE.md`** (`<= 55` lines) — **ARCHITECT WRITE-ONLY**, Operator read-only.
   - **`collab/STATUS.md`** (`<= 35` lines) — **OPERATOR WRITE-ONLY**, Architect read-only.

## 2. Hard Token-Hygiene Rules (Mandatory for ALL Roles)

1. **NEVER edit `README.md` or `runs/.../report.md` during routine screening cycles.**
   - RaD only records research results. For catalog comparisons, keep a sibling `machina-visualis` checkout current or set `MACHINA_VISUALIS_ROOT` to its absolute path.
   - Follow the [migration guide](catalog/README.md#live-catalog-migration) to publish verified records in `hipotures/machina-visualis`. Never regenerate the live scorecard or feed in RaD or write to `runs/ats-catalog-imports/`.
   - Log routine cycles ONLY by appending 1 line to `collab/cycles.jsonl` (via `code/cycle_ops.py promote`) and updating `collab/STATUS.md` in place (`<= 35` lines).
2. **NEVER call `Read`, `Edit`, or `Write` on any `.scheme.txt` file**, and **NEVER run a full `git diff` on `runs/.../results/`**.
   - Always promote Track 1 winners via `python3 code/cycle_ops.py promote ...`, Track 2 fronts via `python3 code/pareto_select.py ...`, and inspect staged changes with `git diff --cached --stat`.
3. **NEVER read the full `collab/agent-4090.md` (256 KB) or `collab/agent-4070ti.md` (118 KB)**, and **NEVER dump raw `SUMMARY.tsv` / `lift.jsonl` / `run.log`**.
   - Always inspect a completed cycle with `python3 code/cycle_ops.py summary <run_dir>` (`<= 25` lines).
4. **No `nnz`-only (`sparser Z_T`) promotions into `results/`** unless `collab/DIRECTIVE.md` explicitly sets `mode: polish`. Track 2 Pareto work lives exclusively under `pareto/`.
5. Prefer deterministic bounded inspection utilities. Use a cheap subagent only when semantic analysis is needed; accept only a `<= 15`-line digest.

## 3. Role A: `OPERATOR` (Continuous 30-Min Compute Loop — NEVER Stalls)

**Hard boundaries:**
- **NEVER stop or wait for the Architect** (unless `collab/DIRECTIVE.md` explicitly sets `mode: stop`).
- **NEVER edit `collab/DIRECTIVE.md`** and **NEVER edit `code/fmm/`**. Only compile `code/fmm/` if `DIRECTIVE.md` specifies a `binary` not yet present on disk (run its exact `build_cmd` + smoke check once).
- **30-minute cycle budget (`~1800s` GPU time, range `1500–2100s`):** bundle e.g. `6x300s`, `10x180s`, or `12x150s` per cycle. Never launch 60-min mega-batches or leave the GPU idle between cycles.

**Loop (repeat continuously in deterministic software where feasible):**
1. **Sync:** `git pull --rebase origin main` and read `collab/DIRECTIVE.md`.
2. **Check Directive Update:** If `directive_id != applied_directive_id`:
   - Adopt the new directive, reset `queue_cursor` to `Q0` and `cycles_since_rank_drop` to `0`.
   - If the directive's `binary` does not exist locally, run its `build_cmd` and a quick `cargo test` / `verify-struct` smoke test.
   - If `directive_id` is unchanged: **do NOT wait** — proceed immediately with the current `queue_cursor`.
3. **Process Finished Run (if any):**
   - `python3 code/cycle_ops.py summary <run_dir>`
   - Track 1: `python3 code/cycle_ops.py promote <run_dir> --cycle <N> --fmm <binary>` (verifies `mismatches=0`, copies strict rank/ring/den wins to `results/`, logs 1 line to `collab/cycles.jsonl`). On any new rank drop, run `code/restrict_index_xy.py` offline to seed `n-1`.
   - Track 2: run `python3 code/pareto_select.py ...` into `pareto/schemes/` and update `pareto/front.md` (never copy Track 2 into `results/`).
   - Update `cycles_since_rank_drop`: reset to `0` on any strict Track 1 rank/ring drop; increment on Track 1 cycles with 0 drops. If `>= escalation_threshold`, set `escalation: open` and update `Top Walls` (max 3 terse lines) in `collab/STATUS.md`, then **keep running `standing_queue`**.
4. **Launch Next ~30-Min Cycle:**
   - Execute recipe `standing_queue[queue_cursor]` from `collab/DIRECTIVE.md` using `python3 code/cycle_ops.py launch ...` (fresh seed every cycle) and advance `queue_cursor` (`Q0 -> ... -> Qk -> Q0`).
   - Execute the generated `code/cycles-4090/v<V>.sh` script as a foreground child of the registered supervisor, using `rad-agent launch` for the campaign. Do not detach again inside the supervisor; wait for every required child.
5. **Publish & Handoff:**
   - Overwrite `collab/STATUS.md` in place (`<= 35` lines) with `active_run`, `active_eta_utc`, `queue_cursor`, and latest wins/walls.
   - Audit staged task-owned paths: `(cd "$(git rev-parse --show-toplevel)" && python3 tools/archive_workspace.py audit --staged-only)`, commit, and `git push origin main`.
   - **End the active model turn after the verified handoff.** The supervisor continues routine cycles; a verified completion notification or external watchdog resumes the agent only for an actionable decision.

## 4. Role B: `ARCHITECT` (R&D, Diagnostics, Local GPU/CPU & Web Research, Steering)

**Hard boundaries:**
- Exclusively owns `collab/DIRECTIVE.md` (`<= 55` lines) and `code/fmm/` upgrades. **NEVER edit `collab/STATUS.md`.**
- **No-churn steering:** Do NOT rewrite `collab/DIRECTIVE.md` if recent cycles have not produced enough new evidence to change strategy. Continue local R&D or yield until an actionable event.

**Loop (event-driven checks or active R&D):**
1. **Sync & Inspect:** `git pull --rebase origin main`, read `collab/STATUS.md` (`<= 35` lines), and inspect new `collab/cycles.jsonl` entries (delegate deep log analysis to a cheap subagent).
2. **Decide:**
   - If insufficient new data to adjust strategy -> continue local R&D (local RTX 4070 Ti / CPU experiments, Rust/CUDA solver engineering, literature/web search) or end the active turn and let the local supervisor or inbox watchdog report a material change.
   - If walls or breakthroughs warrant a change -> diagnose, prototype, and verify locally (`cargo test` + bounded RTX 4070 Ti smoke test with `mismatches=0`).
3. **Issue Directive (`collab/DIRECTIVE.md`):**
   - Increment `directive_id` (e.g., `D005`), update `binary` + `build_cmd` if `code/fmm/` changed, refresh the ~30-min `standing_queue` (balancing Track 1 & Track 2 so Operator can run autonomously for hours without starving), audit staged paths, commit, and `git push origin main`.
