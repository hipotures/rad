#!/usr/bin/env bash
# Isolated regression tests. No real user service, GPU, or model is invoked.
set -euo pipefail
export LC_ALL=C
cd "$(dirname "$0")/.."
runtime="$PWD/rad-agent"
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
export HOME="$tmp/home" XDG_CONFIG_HOME="$tmp/config" XDG_STATE_HOME="$tmp/state with space"
export MOCK_DIR="$tmp/mock"
mkdir -p "$HOME" "$XDG_CONFIG_HOME/rad-agent" "$XDG_STATE_HOME/rad-agent/jobs/smoke" "$tmp/bin" "$MOCK_DIR"
export PATH="$tmp/bin:$PATH"
cat > "$tmp/bin/systemctl" <<'MOCK'
#!/usr/bin/env bash
if [[ "$*" == *" show "* ]]; then
    cat "$MOCK_DIR/unit"
elif [[ "$*" == *" stop "* ]]; then
    printf '%s\n' "$*" >> "$MOCK_DIR/stops"
fi
MOCK
cat > "$tmp/bin/stdbuf" <<'MOCK'
#!/usr/bin/env bash
printf '%s\n' "$@" > "$MOCK_DIR/stdbuf-args"
while [[ $# -gt 0 && "$1" == -* ]]; do shift; done
"$@"
MOCK
cat > "$tmp/bin/nvidia-smi" <<'MOCK'
#!/usr/bin/env bash
[[ -f "$MOCK_DIR/gpu" ]] || exit 1
cat "$MOCK_DIR/gpu"
MOCK
cat > "$tmp/bin/herdr" <<'MOCK'
#!/usr/bin/env bash
case "$1 $2" in
  'agent get')
    jq -n --arg status "$(cat "$MOCK_DIR/agent-status")" --arg name "$(cat "$MOCK_DIR/agent-name" 2>/dev/null || true)" '{result:{agent:{name:$name,terminal_id:"terminal-1",pane_id:"w1:p1",workspace_id:"w1",agent_session:{value:"session-1"},agent_status:$status,interactive_ready:true}}}';;
  'agent rename')
    [[ "$3" == w1:p1 && "$4" == agent-4070 ]] || exit 1
    [[ ! -e "$MOCK_DIR/name-conflict" ]] || exit 1
    printf '%s\n' "$4" > "$MOCK_DIR/agent-name";;
  'tab create')
    echo created >> "$MOCK_DIR/tabs"
    echo '{"result":{"root_pane":{"pane_id":"w1:p2","terminal_id":"runtime-1"}}}';;
  'pane get')
    echo '{"result":{"pane":{"terminal_id":"runtime-1","workspace_id":"w1","focused":false,"agent":null}}}';;
  'pane process-info')
    echo '{"result":{"process_info":{"shell_pid":123,"foreground_process_group_id":123,"foreground_processes":[{"pid":123}]}}}';;
  'pane run')
    printf '%s' "$4" > "$MOCK_DIR/command";;
  'agent prompt')
    printf '%s\n' "$4" >> "$MOCK_DIR/prompts"
    [[ ! -f "$MOCK_DIR/fail-transport" ]];;
  'pane report-metadata') ;;
  *) exit 2;;
esac
MOCK
cat > "$tmp/bin/systemd-run" <<'MOCK'
#!/usr/bin/env bash
printf '%s\n' "$@" > "$MOCK_DIR/systemd-args"
while [[ $# -gt 0 && "$1" != -- ]]; do shift; done
shift
"$@"
MOCK
chmod +x "$tmp/bin/"*
export HERDR_ENV=1 HERDR_PANE_ID=w1:p1 HERDR_SOCKET_PATH="$tmp/herdr.sock"
# Only create a Unix socket inode; the mock CLI never connects to it.
python3 - "$HERDR_SOCKET_PATH" <<'PY'
import socket, sys
s = socket.socket(socket.AF_UNIX)
s.bind(sys.argv[1])
s.close()
PY
cfg="$XDG_CONFIG_HOME/rad-agent/profile.json"
state="$XDG_STATE_HOME/rad-agent"
jq -n '{agent:"agent-4070",cpu_quota:400,max_runtime_sec:900,allow_gpu:false,mode:"standalone",bound:false,enabled:false}' > "$cfg"
echo working > "$MOCK_DIR/agent-status"
# Init owns only the calling agent and its own runtime tab.
touch "$MOCK_DIR/name-conflict"
if "$runtime" init; then exit 1; fi
test ! -e "$MOCK_DIR/tabs"
rm "$MOCK_DIR/name-conflict"
"$runtime" init | tail -n 1 | jq -e '.agent=="agent-4070" and .mode=="standalone" and .runtime_pane=="w1:p2" and .bound==true' >/dev/null
test "$(cat "$MOCK_DIR/agent-name")" == agent-4070
"$runtime" init
test "$(wc -l < "$MOCK_DIR/tabs")" -eq 1
"$runtime" disable
if "$runtime" init; then exit 1; fi
"$runtime" enable
unit() { printf 'LoadState=loaded\nActiveState=%s\nSubState=%s\nResult=%s\nControlGroup=\n' "$1" "$2" "$3" > "$MOCK_DIR/unit"; }
current() {
    jq -n --arg id "$1" --arg cwd "$PWD" --arg profile "$2" --argjson last "$(date +%s)" '{id:$id,label:$id,unit:"mock.scope",backend:"herdr",resources:$profile,cwd:$cwd,state:"running",last_active:$last,sample_time:0,cpu_sample:0,min_cpu:11,min_gpu:85}' > "$state/current.json"
}
unit active running success
current smoke cpu-only
"$runtime" init
if (cd "$tmp" && "$runtime" init); then exit 1; fi
test "$(wc -l < "$MOCK_DIR/tabs")" -eq 1
"$runtime" worker smoke /bin/true
"$runtime" tick
test -z "$("$runtime" next)"
# A wrapper exit must not complete or stop an active scope.
unit inactive dead success
"$runtime" tick
"$runtime" next | jq -e 'select(.kind=="COMPLETED" and .id=="smoke-completed")' >/dev/null
"$runtime" tick
test "$(find "$state/events" -maxdepth 1 -name '*.json' | wc -l)" -eq 1
"$runtime" ack smoke-completed
"$runtime" ack smoke-completed
test -f "$state/events/archive/smoke-completed.json"
test -z "$("$runtime" next)"
test ! -e "$MOCK_DIR/stops"
# Abrupt stop without marker is failure.
current crash cpu-only
unit failed failed signal
"$runtime" tick
"$runtime" next | jq -e 'select(.kind=="FAILED" and .id=="crash-failed")' >/dev/null
# Retry after the former three-attempt cutoff; no retry during backoff.
echo idle > "$MOCK_DIR/agent-status"
f="$state/events/crash-failed.json"
jq --argjson last "$(($(date +%s)-7201))" '.attempts=3 | .last_sent=$last' "$f" > "$f.tmp"; mv "$f.tmp" "$f"
"$runtime" tick
jq -e '.attempts==4 and .transport=="submitted"' "$f" >/dev/null
"$runtime" tick
test "$(wc -l < "$MOCK_DIR/prompts")" -eq 1
"$runtime" ack crash-failed
echo working > "$MOCK_DIR/agent-status"
# Unknown sensors preserve last known active and trigger a distinct event.
current sensor dual-lane
unit active running success
old=$(($(date +%s)-360))
jq --argjson old "$old" '.last_active=$old | .unknown_since=$old' "$state/current.json" > "$state/current.tmp"; mv "$state/current.tmp" "$state/current.json"
"$runtime" tick
jq -e --argjson old "$old" '.last_active==$old and .resource_health=="unknown"' "$state/current.json" >/dev/null
"$runtime" next | jq -e 'select(.kind=="TELEMETRY_UNAVAILABLE")' >/dev/null
# Known low GPU usage must trigger inactivity even if CPU sensor is absent.
echo 4 > "$MOCK_DIR/gpu"
jq --argjson old "$old" '.below_since=$old' "$state/current.json" > "$state/current.tmp"; mv "$state/current.tmp" "$state/current.json"
"$runtime" tick
"$runtime" next | jq -e 'select(.kind=="INACTIVITY")' >/dev/null
unit failed failed signal
"$runtime" tick
"$runtime" ack sensor-failed
test -z "$("$runtime" next)"
# Exact audited failure: 98% GPU, only one CPU core of eleven required.
"$runtime" evaluate-resources dual-lane 1.00 98 11 85 | jq -e '.health=="false" and .cpu=="false" and .gpu=="true" and .missing==false' >/dev/null
"$runtime" evaluate-resources dual-lane 13.9 98 11 85 | jq -e '.health=="true"' >/dev/null
"$runtime" evaluate-resources dual-lane 1.00 unknown 11 85 | jq -e '.health=="false" and .missing==true' >/dev/null
"$runtime" evaluate-resources cpu-or-gpu 1.00 unknown 0.25 85 | jq -e '.health=="true" and .missing==false' >/dev/null
# Host limits and explicit dual-lane gates.
if "$runtime" launch forbidden 901 cpu-only -- /bin/true; then exit 1; fi
if "$runtime" launch forbidden 60 gpu-only -- /bin/true; then exit 1; fi
if "$runtime" launch forbidden 60 dual-lane -- /bin/true; then exit 1; fi
if "$runtime" launch forbidden 60 cpu-only --min-cpu 5 -- /bin/true; then exit 1; fi
# Herdr submission stays STARTING until the actual foreground wrapper begins.
"$runtime" launch visible 60 cpu-only -- /bin/printf '%s\n' 'literal $HOME ; "quote"'
jq -e '.backend=="herdr" and .state=="starting" and .runtime_pane=="w1:p2"' "$state/current.json" >/dev/null
id=$(jq -r .id "$state/current.json")
bash -c "$(cat "$MOCK_DIR/command")"
"$runtime" verify-start
jq -e '.state=="running"' "$state/current.json" >/dev/null
grep -qx -- '--scope' "$MOCK_DIR/systemd-args"
grep -Fq 'export XDG_CONFIG_HOME=' "$state/jobs/$id/launch.sh"
grep -qx -- '-oL' "$MOCK_DIR/stdbuf-args"
grep -qx -- '-eL' "$MOCK_DIR/stdbuf-args"
grep -Fx 'literal $HOME ; "quote"' "$state/jobs/$id/worker.log"
unit inactive dead success
"$runtime" tick
"$runtime" next | jq -e --arg id "$id-completed" 'select(.id==$id and .kind=="COMPLETED")' >/dev/null
"$runtime" ack "$id-completed"
 # The next campaign may safely reuse the runtime-owned idle shell.
"$runtime" launch visible2 60 cpu-only -- /bin/true
test "$(wc -l < "$MOCK_DIR/tabs")" -eq 1
id2=$(jq -r .id "$state/current.json")
bash -c "$(cat "$MOCK_DIR/command")"
"$runtime" verify-start
unit inactive dead success
"$runtime" tick
"$runtime" ack "$id2-completed"
# Rebind names an unnamed calling pane and fails on a live name conflict.
rm -f "$MOCK_DIR/agent-name"
touch "$MOCK_DIR/name-conflict"
if "$runtime" rebind; then exit 1; fi
rm "$MOCK_DIR/name-conflict"
"$runtime" rebind | grep -q 'Rebound agent-4070'
test "$(cat "$MOCK_DIR/agent-name")" == agent-4070
# Finished empty systemd services are stopped to reclaim RemainAfterExit units.
mkdir -p "$state/jobs/svc-done"
jq -n --arg cwd "$PWD" --argjson last "$(date +%s)" '{id:"svc-done",label:"svc-done",unit:"mock-svc.service",backend:"systemd",resources:"cpu-only",cwd:$cwd,state:"running",last_active:$last,sample_time:0,cpu_sample:0,min_cpu:0.25,min_gpu:5}' > "$state/current.json"
jq -n --argjson ts "$(date +%s)" '{exit_code:0,finished:$ts}' > "$state/jobs/svc-done/exit.json"
unit active exited success
"$runtime" tick
"$runtime" next | jq -e 'select(.id=="svc-done-completed" and .kind=="COMPLETED")' >/dev/null
grep -q 'stop mock-svc.service' "$MOCK_DIR/stops"
"$runtime" ack svc-done-completed
# Git baseline ignores historical tasks; new immutable tasks are delivered once.
git init -q -b main "$tmp/repo"
cd "$tmp/repo"
git config user.name Test
git config user.email test@example.invalid
mkdir -p collab/tasks/agent-4070
echo historical > collab/tasks/agent-4070/old.md
git add . && git commit -qm historical
git clone -q --bare . "$tmp/origin.git"
git remote add origin "$tmp/origin.git"
"$runtime" init hybrid main collab/tasks
"$runtime" init | tail -n 1 | jq -e '.mode=="hybrid"' >/dev/null
"$runtime" tick
test -z "$("$runtime" next)"
echo new > collab/tasks/agent-4070/new.md
git add . && git commit -qm new && git push -q origin main
rm -f "$state/last-fetch"
"$runtime" tick
task=$("$runtime" next | jq -er 'select(.kind=="TASK") | .id')
test "$("$runtime" task "$task")" == new
"$runtime" ack "$task"
rm -f "$state/last-fetch"
"$runtime" tick
test -z "$("$runtime" next)"
echo 'All isolated lifecycle, backoff, telemetry, launch, resource and Git baseline regressions passed.'
