#!/usr/bin/env bash
# rad-agent-runtime installer
set -euo pipefail
export LC_ALL=C
umask 077
src=$(cd "$(dirname "$0")" && pwd)
profile=""; enable=false; bootstrap=false; desktop_gpu=false
while (($#)); do
    case "$1" in
      --profile) profile=${2:?profile}; shift 2;;
      --enable) enable=true; shift;;
      --bootstrap) bootstrap=true; shift;;
      --desktop-gpu) desktop_gpu=true; shift;;
      *) echo "Usage: bash install.sh --profile agent-cpu|agent-4090|agent-4070 [--bootstrap] [--enable] [--desktop-gpu]" >&2; exit 2;;
    esac
done
case "$profile" in
    agent-cpu) quota=0; max=0; gpu=false; memory="";;
    agent-4090) quota=0; max=0; gpu=true; memory="";;
    agent-4070) quota=400; max=900; gpu=$desktop_gpu; memory=32G;;
    *) echo "Choose a host profile explicitly." >&2; exit 2;;
esac
for c in bash jq flock systemctl systemd-run git timeout; do command -v "$c" >/dev/null || { echo "Missing dependency: $c" >&2; exit 1; }; done
bash -n "$src/rad-agent"
if ! systemd-run --help | grep -q -- '--expand-environment'; then
    echo "Requires systemd-run with --expand-environment (systemd 254+)." >&2; exit 1
fi
if [[ "$profile" != agent-4070 ]]; then
    linger=unknown
    if command -v loginctl >/dev/null; then linger=$(loginctl show-user "$(id -u)" -p Linger --value 2>/dev/null || echo unknown); fi
    if [[ "$linger" != yes ]]; then
        printf 'WARNING: systemd user lingering is not confirmed (%s). Logging out may stop the watchdog or user services. Ask the administrator to enable lingering before unattended runs.\n' "$linger" >&2
    fi
fi
conf="${XDG_CONFIG_HOME:-$HOME/.config}/rad-agent"
units="${XDG_CONFIG_HOME:-$HOME/.config}/systemd/user"
mkdir -p "$HOME/.local/bin" "$conf" "$units"
if [[ -e "$HOME/.local/bin/rad-agent" ]] && ! grep -q '^# rad-agent-runtime managed v1$' "$HOME/.local/bin/rad-agent"; then echo "Refusing to overwrite an unrelated rad-agent." >&2; exit 1; fi
install -m 755 "$src/rad-agent" "$HOME/.local/bin/rad-agent"
if [[ ! -e "$conf/profile.json" ]]; then
    jq -n --arg name "$profile" --argjson quota "$quota" --argjson max "$max" --argjson gpu "$gpu" --arg memory "$memory" --argjson enabled "$enable" \
        '{host_profile:$name,cpu_quota:$quota,max_runtime_sec:$max,allow_gpu:$gpu,memory_max:$memory,backend:"herdr",enabled:$enabled}' > "$conf/profile.json"
else
    existing=$(jq -r '.host_profile // .agent // empty' "$conf/profile.json")
    if [[ "$existing" != "$profile" ]]; then
        echo "Existing host profile ($existing) differs from $profile; refusing to replace it." >&2; exit 1
    fi
    # Cleanly upgrade legacy schemas while preserving static host resource limits.
    tmp_profile=$(mktemp "$conf/profile.json.tmp.XXXXXXXX")
    jq --arg name "$profile" --argjson quota "$quota" --argjson max "$max" --argjson gpu "$gpu" --arg memory "$memory" --argjson enable "$enable" \
        '{host_profile:$name,
          cpu_quota:(.cpu_quota // $quota),
          max_runtime_sec:(.max_runtime_sec // $max),
          allow_gpu:(if has("allow_gpu") then .allow_gpu else $gpu end),
          memory_max:(.memory_max // $memory),
          backend:(.backend // "herdr"),
          enabled:(if $enable then true else (.enabled // false) end)}' "$conf/profile.json" > "$tmp_profile"
    mv -f -- "$tmp_profile" "$conf/profile.json"
fi
install_skill() {
    local target=$1 instruction=$2
    mkdir -p "$target/rad-autonomous-compute"
    if [[ -e "$target/rad-autonomous-compute/SKILL.md" ]] && ! grep -q 'RaD runtime managed skill' "$target/rad-autonomous-compute/SKILL.md"; then
        echo "Skill already exists and is not managed: $target" >&2; return 1
    fi
    install -m 644 "$src/skills/rad-autonomous-compute/SKILL.md" "$target/rad-autonomous-compute/SKILL.md"
    if $bootstrap; then
        mkdir -p "$(dirname "$instruction")"
        if ! grep -qs 'BEGIN RAD AUTONOMOUS COMPUTE' "$instruction"; then
            printf '\n<!-- BEGIN RAD AUTONOMOUS COMPUTE -->\nFor explicitly authorized long-running research or compute campaigns, load the rad-autonomous-compute skill before launch. Delegate routine monitoring to deterministic local software; never poll a running campaign from an active LLM turn. End the turn after a verified autonomous handoff. Do not initiate unattended work outside the user-authorized goal.\n<!-- END RAD AUTONOMOUS COMPUTE -->\n' >> "$instruction"
        fi
    fi
    echo "Installed skill: $target"
}
if command -v codex >/dev/null; then install_skill "$HOME/.agents/skills" "${CODEX_HOME:-$HOME/.codex}/AGENTS.md"; fi
if command -v claude >/dev/null; then install_skill "${CLAUDE_CONFIG_DIR:-$HOME/.claude}/skills" "${CLAUDE_CONFIG_DIR:-$HOME/.claude}/CLAUDE.md"; fi
if command -v gemini >/dev/null; then
    if command -v codex >/dev/null; then
        # Gemini also discovers the shared .agents/skills location.
        if $bootstrap; then
            mkdir -p "$HOME/.gemini"
            if ! grep -qs 'BEGIN RAD AUTONOMOUS COMPUTE' "$HOME/.gemini/GEMINI.md"; then
                printf '\n<!-- BEGIN RAD AUTONOMOUS COMPUTE -->\nFor explicitly authorized long-running research, load the rad-autonomous-compute skill. End active LLM turns after a verified autonomous handoff; do not poll running campaigns.\n<!-- END RAD AUTONOMOUS COMPUTE -->\n' >> "$HOME/.gemini/GEMINI.md"
            fi
        fi
    else install_skill "$HOME/.gemini/skills" "$HOME/.gemini/GEMINI.md"; fi
fi
if command -v agy >/dev/null; then
    install_skill "$HOME/.gemini/config/skills" "$HOME/.gemini/AGENTS.md"
fi
for unit in rad-agent-watch.service rad-agent-watch.timer; do
    if [[ -e "$units/$unit" ]] && ! grep -q '^# rad-agent-runtime managed v1$' "$units/$unit"; then echo "Refusing to replace unrelated unit $unit" >&2; exit 1; fi
    install -m 644 "$src/systemd/$unit" "$units/$unit"
done
if $enable; then systemctl --user daemon-reload; systemctl --user enable --now rad-agent-watch.timer; fi
printf 'Installed host profile %s. Add ~/.local/bin to PATH if needed.\n' "$profile"
