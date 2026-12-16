# Herdr integration boundary

The prototype uses the existing Herdr agent get, agent prompt and pane report-metadata APIs. It does not report a false working state. Its metadata labels describe the registered compute workload separately from input readiness; metadata expires after 120 seconds if the watchdog disappears.

Herdr's AgentStatus currently exposes idle, working, blocked, done and unknown. Native turn notifications must not be used as evidence of campaign completion. A future Herdr change should introduce a separate externally reported workload lifecycle, scoped to the pane, agent session, source, campaign ID and monotonic revision:

- running / waiting for compute
- result ready / action required
- paused
- completed / failed

The UI may show Computing while the agent is idle; the agent prompt API must continue to use actual input readiness. Suppress routine start/stop notifications only when a validated registered workload is active. Preserve blocked/approval alerts and terminal workload events; do not suppress a genuine completion. Clear stale state on expiry, explicit unregister, agent replacement or session change. Never derive workload completion from a terminal spinner, title or model stop hook.

Test native Codex/Claude hooks and terminal-only detection, stale and out-of-order state reports, reconnect/restart, multiple panes, blocked agents, and repeated compute cycles. This is a proposed upstream/fork change, not implemented in the prototype. The watchdog does not depend on it.

The default launch backend creates a dedicated visible runtime tab through the tab create and pane run APIs. The scope wrapper writes start and exit markers into the same local registry as the detached-service backend. Both immediate completion callbacks and the independent timer invoke the same locked dispatcher. Terminal readiness is not proof of process start or completion. A Herdr server shutdown may interrupt its foreground tasks; use the explicit systemd service backend if terminal-server independence is required.
