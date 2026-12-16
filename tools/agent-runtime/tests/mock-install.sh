#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
export HOME="$tmp/home" XDG_CONFIG_HOME="$tmp/config"
export CODEX_HOME="$HOME/.codex" CLAUDE_CONFIG_DIR="$HOME/.claude"
mkdir -p "$HOME/.codex" "$tmp/bin"
export PATH="$tmp/bin:$PATH"
for name in codex claude gemini agy; do
    printf '#!/bin/sh\nexit 0\n' > "$tmp/bin/$name"; chmod +x "$tmp/bin/$name"
done
printf 'Existing user rule.\n' > "$CODEX_HOME/AGENTS.md"
bash install.sh --profile agent-4070 --bootstrap
bash install.sh --profile agent-4070 --bootstrap
test "$(grep -c 'BEGIN RAD AUTONOMOUS COMPUTE' "$CODEX_HOME/AGENTS.md")" -eq 1
grep -qx 'Existing user rule.' "$CODEX_HOME/AGENTS.md"
for file in "$HOME/.agents/skills" "$HOME/.claude/skills" "$HOME/.gemini/config/skills"; do
    test -f "$file/rad-autonomous-compute/SKILL.md"
done
jq -e '.agent=="agent-4070" and .cpu_quota==400 and .max_runtime_sec==900 and .allow_gpu==false and .memory_max=="32G" and .enabled==false' "$XDG_CONFIG_HOME/rad-agent/profile.json" >/dev/null
echo 'Installer discovery, profile defaults and idempotent bootstrap checks passed.'
