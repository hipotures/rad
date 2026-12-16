# Herdr integration boundary

`rad-agent` uses only Herdr's pane and tab APIs (`herdr pane get`, `herdr pane process-info`, `herdr tab create`, `herdr pane run`). It does not depend on Herdr agent detection, agent naming, agent status polling, or metadata reporting.

- **Launch:** `rad-agent launch` reads `caller_pane`, `caller_terminal`, and `workspace_id` from `herdr pane get "$HERDR_PANE_ID"`, creates an isolated `run-<label>` tab via `herdr tab create --no-focus`, confirms shell readiness via `herdr pane process-info`, and submits the foreground `systemd-run --user --scope` wrapper via `herdr pane run`.
- **Delivery:** When a job emits an event (`COMPLETED`, `FAILED`, `INACTIVITY`, `TELEMETRY_UNAVAILABLE`), `rad-agent tick` checks `herdr pane get "$caller_pane"` to verify that `terminal_id` still matches the launching `caller_terminal`, and submits the notification with `herdr pane run "$caller_pane" <message>`. If the pane was closed or recycled, delivery is safely skipped.
- **Multi-agent / multi-repo:** Because every job records its own `caller_pane`, `caller_terminal`, and `socket` in `jobs/<id>/job.json`, multiple agents (`codex`, `claude`, `agy`, `gemini`, etc.) and multiple repositories can run concurrent campaigns on the same host with zero shared pane or name state.
