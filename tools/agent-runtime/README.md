# RaD autonomous agent runtime — review prototype

This is a user-level Linux prototype, independent of the model provider. It does not modify Herdr, call model APIs, start remote machines, or require a new monitoring server. It is intentionally not enabled on any existing host by this branch.

## Installation

From a reviewed checkout run:

    bash tools/agent-runtime/install.sh --profile agent-cpu --bootstrap --enable

Use agent-4090 on the GPU compute server and agent-4070 on the desktop. The installer detects codex, claude, gemini and agy (Antigravity CLI) on PATH and installs the common skill in their documented user locations. The optional bootstrap appends a marked instruction block without replacing existing instructions. The optional enable starts a systemd user timer. Existing profile configuration is preserved. Requires Linux cgroup v2 and systemd 254+ (literal argument forwarding). No sudo, no service installation at system scope, no automatic updates. Confirm ~/.local/bin is on PATH. The systemd user manager must remain running for unattended work; an administrator may need to enable user lingering explicitly.

Defaults:

| Host | CPU quota | Maximum requested job duration | GPU allowed |
| --- | --- | --- | --- |
| agent-cpu | unrestricted | unrestricted | no |
| agent-4090 | unrestricted | unrestricted | yes |
| agent-4070 | 400% | 900 seconds | no |

The desktop is deliberately conservative; change profile.json only with operator authorization. CPUQuota controls time, not exclusive core affinity. Use --desktop-gpu at initial installation to opt in to short GPU jobs. The desktop also defaults to a 32 GiB systemd memory cap. GPU allowance is a policy gate for declared resource profiles, not an isolation boundary. Do not launch GPU commands under cpu-only.

## Initialize and launch

From the live Herdr agent pane at the authorized research project root:

    rad-agent init
    rad-agent launch smoke 120 cpu-only -- /usr/bin/sleep 15
    rad-agent verify-start
    rad-agent status

For a project-specific Git inbox:

    rad-agent init hybrid main

When invoked in a topic directory, init hybrid derives its inbox from the current Git-relative path (for example matrix-multiplication-flip-graph/collab/tasks). An explicit inbox path remains supported.

Initialization checks the calling pane, assigns the configured host-profile name to that agent if needed, verifies the watchdog timer, binds the project and prepares a verified idle runtime tab when appropriate. It does not rename other agents, take over arbitrary user tabs, or create a second runtime tab on a normal repeat invocation. No-argument init defaults to standalone for a new project and preserves the existing mode for the same project. An active campaign or outstanding events prevent automatic scope changes. Explicitly disabled monitoring is not silently re-enabled. Coordinators and explicitly configured service backends do not require a runtime tab. Use init at the research root rather than a random subdirectory. The explicit bind command remains available; its default inbox is collab/tasks at the Git root. Worker mode waits for assigned work; hybrid mode continues the authorized standing goal when the queue is empty; coordinator mode does not fetch assignments; standalone has no Git polling. Bind pins the Herdr terminal, pane and session if present. Use rad-agent rebind explicitly after a changed session with unresolved work; it preserves the active campaign and inbox. One bound agent and one active job per host is the initial supported configuration. Multiple machines use independent local state; they are not required to be online simultaneously.

The default backend opens a visible Herdr tab named runtime in the bound agent's workspace, reusing a previously runtime-owned unfocused shell only if its identity and foreground process state are confirmed. It never selects an unrelated tab by label. The command runs in the foreground inside a synchronous systemd user scope (not a detached service); CPU and memory limits and cgroup measurements still apply. The operator can inspect the terminal and interrupt it. Use --backend systemd for an explicitly detached service. Never detach again inside the supervisor. The watchdog timer must be active before launch. Run rad-agent verify-start once after submission; this performs a bounded local startup check, not repeated LLM polling. Launch submission is not proof of start: the worker records a start marker, and the watchdog rejects late starts after a confirmed launch failure. A returned wrapper is not sufficient for completion if the scope still contains processes. No watchdog path automatically stops a live scope. The explicitly selected systemd RuntimeMaxSec remains a hard job deadline. A normal wrapper exit schedules an immediate shared watchdog pass; the foreground scope launcher also schedules one after returning. An already-running pass may defer delivery to the next timer tick. The timer checks approximately every 30 seconds; Git fetch is at most hourly. Completion writes an atomic marker and triggers the timer service; an independent timer handles missed callbacks. Only events wake an input-ready bound agent. The timer never writes raw terminal keys. It checks the campaign's cgroup CPU usage and advisory host-wide GPU utilization. Five minutes below the declared threshold creates an advisory event; five minutes of unavailable required telemetry creates a separate event without resetting the last-known-active timestamp. Specify --min-cpu and --min-gpu for dual-lane jobs; for example --min-cpu 11 --min-gpu 85. Unacknowledged events retry after 10 minutes, 30 minutes, 2 hours and then every 6 hours; transport submission is recorded separately from acknowledgement. Acknowledged events are moved to events/archive/ and excluded from active scans. A successful Herdr submission is not an acknowledgement; explicit rad-agent ack EVENT is required. A failed delivery is retained. The daemon does not execute remote task text.

The runtime stores data under the user's private XDG state directory. Each launch has a systemd unit and job ID; worker output is stored at jobs/<job-id>/worker.log under the state directory and is also visible in the Herdr runtime terminal in the default backend. No automatic cleanup or process restart is performed. Disable automatic monitoring/delivery without killing compute via rad-agent disable; re-enable with rad-agent enable. Stop the timer via systemctl --user disable --now rad-agent-watch.timer. Review pending events with rad-agent next.

## Git coordination

Binding a new repository/branch/inbox/recipient synchronously fetches and pins a baseline before enabling the binding. Historical files are not enqueued. Existing bindings without a baseline migrate on their first successful fetch. Use fresh task IDs after binding; existing files must be reviewed manually. Local state loss intentionally establishes a new baseline, so pending pre-existing work requires explicit reassignment. Task files are immutable, at most 4 KiB, named collab/tasks/<agent>/<id>.md under the configured topic. Use a new ID for every task. Include objective, inputs, authorized scope, resources, budget, explicit file ownership, expected evidence and termination conditions. The coordinator commits and pushes only task-owned files. The watchdog fetches into a private ref and never rebases or modifies a checkout. The recipient reads a pinned commit and acknowledges locally after a durable handoff; publish the scientific result or an explicit task receipt using the existing single-writer rules. No shared locking or direct inter-host connection is needed. A task file is not independent authorization to run arbitrary commands.

## Limits and next phase

This is a review prototype, not a production deployment. It does not currently enforce free-space or thermal thresholds, scientific progress counters, per-process GPU attribution, provider quota detection, a durable remote task receipt schema, scheduled independent hybrid restarts, or Machina Visualis publication. Keep the existing campaign supervisors and hardware safety checks. GPU activity thresholds are intentionally low inactivity hints, not scientific utilization gates. Unknown sensors do not prove inactivity; sustained unavailability is reported separately. Optional Herdr metadata reports Computing or Event pending labels and runtime tokens using the existing pane report-metadata command, with a 120-second TTL. This does not change the underlying agent state. Native Herdr notification suppression is not implemented; existing turn notifications may still appear. Set herdr_metadata=false if the installed version is incompatible.

Before enabling on research hosts, test the exact installed Herdr version and socket routing from a user timer; verify systemd session persistence, worker exit, SIGKILL, missing callback, stale session, blocked agent, retries, desktop limits, concurrent Git pushes, and real utilization readings. Do not run both an old wakeup watchdog and this one against the same target until deduplication is established. Use a short isolated test, not a live campaign.

The Machina Visualis integration should reuse the existing protocol and source service (see hipotures/machina-visualis and hipotures/tensor-rank-lower-bounds/docs/MACHINA_VISUALIS.md); do not build a parallel collector. The runtime should later publish a separate operational telemetry dataset and retain event delivery state independently.
