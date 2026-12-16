#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
bash -n rad-agent install.sh tests/check.sh
grep -qx 'name: rad-autonomous-compute' skills/rad-autonomous-compute/SKILL.md
grep -qx 'OnUnitInactiveSec=30s' systemd/rad-agent-watch.timer
echo "Static shell syntax and package checks passed. Live Herdr/systemd tests remain required."
