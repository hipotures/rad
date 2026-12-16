---
name: rad-autonomous-compute
description: Run authorized long-running CPU/GPU research campaigns autonomously, protect LLM quota, and resume only on useful events.
---

# RaD autonomous compute

RaD runtime managed skill.

Use for authorized long-running scientific or engineering experiments, not ordinary interactive tasks. Explicit user scope and safety limits always apply.

## Start

- Inspect the repository's instructions and identify the intended research root. If the agent pane is not yet named, run `rad-agent init [NAME]` (with 1 live agent it auto-names the pane; with >1 live agents it lists `[1]`, `[2]`, ... so the user selects which pane to name). `rad-agent` is multi-job, repo-agnostic, and pane-label-addressed.
- Run `rad-agent status` and `rad-agent next` once when starting or resuming to check for active jobs or unacknowledged events.
- If `rad-agent` is unavailable, use a detached deterministic supervisor and a compact handoff, and disclose the missing automatic wakeup.

## Execute

- Build and verify with a bounded smoke test appropriate to the workload. Use a foreground supervisor script to run sequential waves, resource gates, exact verification, checkpointing, and bounded recovery without LLM calls.
- Launch the supervisor directly from the research directory:
  `rad-agent launch [LABEL] [--timeout SEC] [--resources PROFILE] [--min-cpu CORES] [--min-gpu PCT] [--notify LABEL] [--backend herdr|systemd] -- COMMAND ARGS`
  - Minimal form: `rad-agent launch -- COMMAND ARGS` (auto-derives `LABEL`, uses host `max_runtime_sec` where `0` is unlimited on servers, defaults to `cpu-only` on CPU hosts, and routes wakeups to the pane's label or the single named agent pane).
  - `PROFILE` is `cpu-only`, `gpu-only`, `cpu-or-gpu`, or `dual-lane`.
  - For `dual-lane`, supply explicit `--min-cpu` and `--min-gpu` thresholds justified by the workload (e.g., `--resources dual-lane --min-cpu 11 --min-gpu 85`).
  - The default `herdr` backend opens a dedicated `run-LABEL` Herdr tab and runs the command synchronously inside `systemd-run --user --scope` with line-buffered output (`stdbuf -oL -eL`) and `tee` logging. Use `--backend systemd` only when an explicitly detached service is needed.
  - `COMMAND` must stay in the foreground and wait for every required child. Never nest `setsid`, `nohup`, `&`, or another detached launcher inside `rad-agent launch`.
  - Set a realistic deadline (`SECONDS`); systemd's `RuntimeMaxSec` includes startup and finalization. Do not forward API credentials.
- Run `rad-agent verify-start <JOB_ID>` (and `rad-agent status <JOB_ID>` if needed) once to confirm the wrapper acknowledged start and the systemd unit is active, record the compact handoff (job ID, unit, log path), then **END THE ACTIVE LLM TURN**. Do not sleep, tail, poll, stream telemetry, or hold a turn open.
- Respect host profile limits (`agent-4070` defaults to conservative CPU-only limits with a 15-minute cap and 400% CPU quota; servers respect allocated resources and campaign thresholds).
- Keep bulk logs and telemetry in ignored local storage. Publish scientific results and exact verification artifacts through the repository's scoped commit/push workflow.

## Resume

- The watchdog delivers actionable events (`COMPLETED`, `FAILED`, `INACTIVITY`, `TELEMETRY_UNAVAILABLE`) to the unique Herdr pane matching the job's `caller_label` (`pane.label`, defaulted to `host_profile` or set via `--pane-name`). Reopening a closed pane with the same name automatically restores wakeup delivery.
- Run `rad-agent next` to inspect pending events. Acknowledge an event with `rad-agent ack <EVENT_ID>` only after the next safe action or handoff has been durably recorded.
- Completion: inspect compact results, interpret scientifically, then either launch the next authorized campaign or conclude.
- Inactivity: inspect one bounded summary. If planned, acknowledge; if unexpected, diagnose and recover safely. Do not repeatedly poll.
- Failure: preserve evidence and recover within scope; avoid duplicate launches.
- Healthy checks never justify a model turn. Do not generate cache-keepalive requests.

## Telemetry

If Machina Visualis is configured, use its existing experiment-telemetry skill and v1 protocol. Publish atomic measurement files to the configured private spool. Do not introduce a new HTTP collector or put raw samples in LLM context. Telemetry acknowledgment is not agent-event acknowledgment.
