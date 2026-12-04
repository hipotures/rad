# Agent Operating Rules (`matrix-multiplication-flip-graph`)

This file applies to **every** agent (Claude and agy/Gemini) working in `matrix-multiplication-flip-graph/`. It is designed to survive context compaction when multiple agents share the same Git repository.

## 1. Role Resolution (Compaction-Proof)

Roles are **NOT** hardcoded by model name in the repository, because both agents share this checkout and may swap roles or run asymmetrically when one agent is out of tokens.

At session start and **immediately after any compaction**:
1. Run `echo "AGENT_ROLE=${AGENT_ROLE:-unset}"` in your shell.
   - `AGENT_ROLE=operator` -> **Operator** (24/7 GPU screening, strategy execution, verification, escalation).
   - `AGENT_ROLE=architect` -> **Architect / R&D** (impulsive Rust/CUDA solver upgrades, new search methods, steering).
   - If `unset`: infer from your launch prompt or pane label (`agent-4090` / `agent-4070ti` -> `operator`; R&D/code session -> `architect`).
2. Read **`collab/STEERING.md`** (always `< 60` lines). This is the single live control board between Operator and Architect.

## 2. Hard Token-Hygiene Rules (Mandatory for ALL Roles)

1. **NEVER edit `README.md` or `runs/.../report.md` during routine screening cycles.**
   - `README.md` contains a 28.5 KB single-line paragraph (~14k tokens per edit diff) and `report.md` is 69 KB.
   - `SCORECARD.md` and `rank-catalog.json` are refreshed automatically by GitHub Actions.
   - Log routine cycles ONLY by appending 1 line to `collab/cycles.jsonl` (via `code/cycle_ops.py promote`) and updating `collab/STEERING.md` in place.
2. **NEVER call `Read`, `Edit`, or `Write` on any `.scheme.txt` file**, and **NEVER run a full `git diff` on `runs/.../results/`**.
   - Scheme matrices (`0000+00-00...`) burn 3k–12k tokens of noise per file.
   - Always promote winners via `python3 code/cycle_ops.py promote ...` (or `cp` in bash) and inspect staged changes with `git diff --cached --stat`.
3. **NEVER read the full `collab/agent-4090.md` (256 KB) or `collab/agent-4070ti.md` (118 KB)**, and **NEVER dump raw `SUMMARY.tsv` / `lift.jsonl` / `run.log`**.
   - Always inspect a completed cycle with `python3 code/cycle_ops.py summary <run_dir>` (≤ 20 compact lines).
4. **No `nnz`-only (`sparser Z_T`) loops when the objective is `rank ↓`**, unless `collab/STEERING.md` explicitly sets `mode: polish`.
5. **Delegate heavy read/digging work to a cheap subagent (`Haiku 5.5` under Claude / `Hydrogen` (`flash`/`flash_lite`) under agy)** whenever you need to inspect large logs, `collab/cycles.jsonl` history, `report.md`, or old `agent-*.md` journals — keep the main agent's context (`Opus 5.5` / `Gemini 4 Neon`) clean and accept only a ≤ 15-line digest back.

## 3. Role A: `OPERATOR` (Continuous Compute Loop)

1. Before each cycle: `git pull --rebase origin main` and read `collab/STEERING.md`.
2. **Check Architect Directives:** if `architect.directive_id` != `operator.applied_directive_id`:
   - Switch to the Architect's specified binary, flags, targets, and mode.
   - Update `operator.applied_directive_id` and reset `operator.cycles_since_rank_drop` to `0`.
3. **Inspect finished run** (1 command):
   ```bash
   python3 code/cycle_ops.py summary <run_dir>
   ```
4. **Promote verified winners** (1 command — verifies `mismatches=0`, copies `.scheme.txt`, logs 1 line to `collab/cycles.jsonl`):
   ```bash
   python3 code/cycle_ops.py promote <run_dir> --cycle <N>
   ```
   *(Add `--allow-nnz` ONLY if `collab/STEERING.md` has `mode: polish`.)*
5. **Plateau Escalation & Autonomous Fallback (No Deadlock When Architect Is Out of Tokens):**
   - Increment `operator.cycles_since_rank_drop` on every cycle with 0 strict `rank ↓` (reset to `0` on any strict `rank ↓`).
   - When `cycles_since_rank_drop >= escalation_threshold` (default `5`):
     - Set `operator.escalation: open` in `collab/STEERING.md` and list the top 3 concrete walls (format, rank, failure stage from `summary`).
     - **Do NOT stall waiting for Architect** and **do NOT fall back to endless `nnz` polishing.** Follow `operator.fallback_policy` in `collab/STEERING.md` (e.g., work through `fallback_queue`, or pause cleanly at `stop_at_cycle`).
6. **Launch next cycle** using `python3 code/cycle_ops.py launch ...` (generates `code/cycles-4090/v<V>.sh` from template).
7. **Commit & push** explicit task-owned paths only, after `(cd "$(git rev-parse --show-toplevel)" && python3 tools/archive_workspace.py audit --staged-only)`.

## 4. Role B: `ARCHITECT` (Impulsive R&D & Steering)

1. Run `git pull --rebase origin main`, read `collab/STEERING.md` (`< 60` lines), and check `git log -n 10 --oneline`.
2. Diagnose the open walls in `collab/STEERING.md` (and targeted `lift.jsonl` / profiler evidence if needed).
3. Implement a concrete engine/algorithmic upgrade in `code/fmm/` (Rust/CUDA), build into a fresh `work/builds/cargo-vXX/`, and run a bounded smoke test verifying `mismatches=0`.
4. Update `collab/STEERING.md` (`## Architect Directive`):
   - Increment `directive_id` (e.g., `D002`),
   - Specify the new binary path, flags, target priority list, and `mode`,
   - Set `operator.escalation: resolved`.
5. Audit staged paths, commit, and push. The Operator will automatically adopt the new directive on its next `git pull`.
