#!/usr/bin/env bash
# Isolated state-machine smoke tests; no actual user services or agents.
set -euo pipefail
cd "$(dirname "$0")/.."
runtime="$PWD/rad-agent"
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
export HOME="$tmp/home" XDG_CONFIG_HOME="$tmp/config" XDG_STATE_HOME="$tmp/state"
mkdir -p "$HOME" "$XDG_CONFIG_HOME/rad-agent" "$XDG_STATE_HOME/rad-agent/jobs/smoke" "$tmp/bin"
export PATH="$tmp/bin:$PATH"
cat > "$tmp/bin/systemctl" <<'MOCK'
#!/usr/bin/env bash
if [[ "$*" == *" show "* ]]; then
    printf 'LoadState=loaded\nActiveState=failed\nSubState=failed\nResult=signal\nControlGroup=\n'
fi
MOCK
chmod +x "$tmp/bin/systemctl"
cfg="$XDG_CONFIG_HOME/rad-agent/profile.json"
state="$XDG_STATE_HOME/rad-agent"
jq -n '{agent:"agent-4070",cpu_quota:400,max_runtime_sec:900,allow_gpu:false,mode:"standalone",bound:true,enabled:true}' > "$cfg"
jq -n --arg cwd "$PWD" '{id:"smoke",label:"smoke",unit:"mock.service",resources:"cpu-only",cwd:$cwd,state:"running",last_active:0,sample_time:0,cpu_sample:0}' > "$state/current.json"
"$runtime" worker smoke /bin/true
"$runtime" tick
"$runtime" next | jq -e 'select(.kind=="COMPLETED" and .id=="smoke-completed")' >/dev/null
"$runtime" tick
test "$(find "$state/events" -name '*.json' | wc -l)" -eq 1
"$runtime" ack smoke-completed
test -z "$("$runtime" next)"
jq -n --arg cwd "$PWD" '{id:"crash",label:"crash",unit:"mock.service",resources:"cpu-only",cwd:$cwd,state:"running",last_active:0,sample_time:0,cpu_sample:0}' > "$state/current.json"
"$runtime" tick
"$runtime" next | jq -e 'select(.kind=="FAILED" and .id=="crash-failed")' >/dev/null
"$runtime" ack crash-failed
if "$runtime" launch forbidden 901 cpu-only -- /bin/true; then exit 1; fi
if "$runtime" launch forbidden 60 gpu-only -- /bin/true; then exit 1; fi
echo 'Mock completion, failure, acknowledgement, deduplication and desktop policy checks passed.'
