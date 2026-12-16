#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
for file in rad-agent install.sh tests/*.sh; do bash -n "$file"; done
grep -qx 'name: rad-autonomous-compute' skills/rad-autonomous-compute/SKILL.md
grep -qx 'OnUnitInactiveSec=30s' systemd/rad-agent-watch.timer
echo "Static shell syntax and package checks passed. Live Herdr/systemd tests remain required."
