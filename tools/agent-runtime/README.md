# RaD autonomous agent runtime

A simple, multi-job, pane-addressed Linux user runtime for unattended compute campaigns. It is completely agent-agnostic and repo-agnostic: multiple AI CLIs (`codex`, `claude`, `agy`, `gemini`, etc.) and multiple repositories can launch and track concurrent jobs on the same host with zero per-agent binding or naming ceremony.

## Installation

From a reviewed checkout run:

```bash
bash tools/agent-runtime/install.sh --profile agent-cpu --bootstrap --enable
```

Use `agent-4090` on the GPU compute server and `agent-4070` on the desktop. The installer detects `codex`, `claude`, `gemini`, and `agy` (Antigravity CLI) on `PATH` and installs the shared skill in their user locations. Requires Linux cgroup v2 and systemd 254+ (`--expand-environment=no`). No `sudo`, no system-scope units, no automatic updates.

`~/.config/rad-agent/profile.json` stores **only** static host resource limits (`host_profile`, `cpu_quota`, `max_runtime_sec`, `allow_gpu`, `memory_max`, `backend`, `enabled`) — no pane, terminal, session, project, or agent-name state.

| Host profile | CPU quota | Max requested duration | GPU allowed |
| --- | --- | --- | --- |
| `agent-cpu` | unrestricted | unrestricted | no |
| `agent-4090` | unrestricted | unrestricted | yes |
| `agent-4070` | 400% | 900 seconds | no (`--desktop-gpu` to opt in) |

## Name an agent pane (`init`) and launch

To assign a unique pane label (automatically picks the first free `<host_profile>-1`, `<host_profile>-2`, ... when `NAME` is omitted):

```bash
rad-agent init [NAME] [--pane PANE_ID]
```

`rad-agent init` inspects `herdr agent list`:
- **0 live agents:** fails with an error.
- **1 live agent:** automatically names that agent's pane (`herdr pane rename`).
- **>1 live agents:** displays a numbered list (`[1] ...`, `[2] ...`) and prompts you to choose which pane to name (or accepts `--pane <PANE_ID>` non-interactively).

From any repository or working directory inside any Herdr pane (agent or shell):

```bash
rad-agent launch -- /usr/bin/sleep 10
rad-agent launch m87 -- bash code/oct_r24_arith/campaign-m87.sh
rad-agent verify-start [JOB_ID]
rad-agent status [JOB_ID]
```

Optional overrides when needed: `--timeout SEC` (defaults to `max_runtime_sec` from `profile.json`, `0` = unlimited on servers), `--resources cpu-only|gpu-only|cpu-or-gpu|dual-lane` (defaults to `cpu-only` on CPU hosts), `--min-cpu CORES`, `--min-gpu PCT`, `--notify LABEL`, `--backend herdr|systemd`. The legacy explicit 3-argument form (`rad-agent launch LABEL SECONDS PROFILE -- COMMAND`) remains supported.

What `rad-agent launch` does:
1. Validates resource profile (`cpu-only`, `gpu-only`, `cpu-or-gpu`, `dual-lane`), thresholds (`--min-cpu`, `--min-gpu`), and static host limits from `profile.json`.
2. In the default `herdr` backend, inspects the calling pane via `herdr pane get "$HERDR_PANE_ID"`, ensures it has a unique pane label (`--pane-name NAME`, existing `pane.label`, or `host_profile` by default via `herdr pane rename`), and records `caller_label`, `workspace_id`, and `socket`.
3. Creates a dedicated, isolated Herdr tab (`herdr tab create --workspace "$workspace_id" --cwd "$PWD" --label "run-$label" --no-focus`) for that job, waits up to 8 seconds for its shell to be ready, and runs the command synchronously inside `systemd-run --user --scope` wrapped with `stdbuf -oL -eL` and `tee -a worker.log` (preserving exit codes and cgroup CPU accounting).
4. Registers the job independently under `${XDG_STATE_HOME:-$HOME/.local/state}/rad-agent/jobs/<JOB_ID>/job.json`.

Use `--backend systemd` to run as an explicitly detached `RemainAfterExit=yes` systemd user service (automatically stopped once `exit.json` is confirmed and the cgroup is empty).

## Multi-job watchdog and pane-addressed delivery

`rad-agent-watch.timer` runs `rad-agent tick` every ~30 seconds (and `worker()` also triggers `rad-agent-watch.service` immediately upon exit):
- Iterates over all active `$state/jobs/*/job.json` entries independently.
- Samples each job's cgroup CPU usage and (when configured) advisory host-wide GPU utilization.
- Emits durable events under `$state/events/` (`COMPLETED`, `FAILED`, `INACTIVITY`, `TELEMETRY_UNAVAILABLE`).
- Before delivering an event, resolves the target pane strictly by unique `pane.label == caller_label` via `herdr pane list` (so closing and reopening a pane with the same name automatically restores delivery, while 0 or duplicate matches safely wait), then delivers via `herdr pane run "$target_pane" ...` without checking agent type or idle/working state.
- Retries unacknowledged events with exponential backoff (`600s -> 1800s -> 7200s -> 21600s`) and per-pane throttling.
- Inspect pending events with `rad-agent next` and acknowledge them with `rad-agent ack <EVENT_ID>` (which archives the event to `$state/events/archive/`).
- Pause or resume watchdog notifications without stopping running compute via `rad-agent disable` / `rad-agent enable`.
