## 5. Strict Zero-Polling & Detached Compute Discipline (Token Quota Protection)
- **NEVER Poll Long-Running Jobs:** An agent MUST NEVER run repeated `sleep`, `tail`, `ps`, `nvidia-smi`, or log-inspection loops to watch a multi-minute or multi-hour compute job. Repeated model-driven tool calls can reprocess substantial context and consume quota; cache behavior varies by provider. Deterministic local monitoring is permitted.
- **Fire-and-Exit Pattern for Runs > 3 Minutes:**
  1. Build and verify the binary with a short smoke test (`<= 60 s`).
  2. Write a self-contained detached supervisor script (bash or Rust) that executes all waves sequentially, logs compact metrics to `waves.jsonl`, checks disk/inode/GPU/CPU health automatically, and runs `git pull --rebase && git push` after each completed wave.
  3. Launch the supervisor fully detached (`setsid nohup ... < /dev/null > work/.../supervisor.log 2>&1 &`).
  4. Verify ONCE after `10–15 s` that the detached PID is alive and utilizing hardware, record the PID and log path in `STATUS_*.md`, and **IMMEDIATELY END YOUR TURN**. Use the root AGENTS.md autonomous compute policy and shared skill. Verified local event delivery or an independent watchdog can resume the session without polling.
- **Fresh Session for Post-Run Analysis:** Do not wait for multi-hour campaigns inside the build session. Post-run synthesis (`report.md`) happens later in a fresh session reading only compact `.jsonl` summaries.
