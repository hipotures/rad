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
mkdir -p "$HOME" "$XDG_CONFIG_HOME/rad-agent" "$XDG_STATE_HOME/rad-agent/jobs" "$tmp/bin" "$MOCK_DIR"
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
panes_file="$MOCK_DIR/panes.json"
case "$1 $2" in
  'agent list')
    jq '{result:{agents:.}}' "$MOCK_DIR/agents.json";;
  'agent '*)
    # Runtime must never call agent get/rename/prompt.
    exit 99;;
  'tab create')
    n=$(( $(cat "$MOCK_DIR/tab-seq" 2>/dev/null || echo 1) + 1 ))
    printf '%s\n' "$n" > "$MOCK_DIR/tab-seq"
    printf '%s\n' "$*" >> "$MOCK_DIR/tabs"
    jq -n --arg p "w1:p$n" --arg t "runtime-$n" '{result:{root_pane:{pane_id:$p,terminal_id:$t}}}';;
  'pane list')
    jq '{result:{panes:.}}' "$panes_file";;
  'pane get')
    pane=$3
    if jq -e --arg p "$pane" 'any(.[]; .pane_id==$p)' "$panes_file" >/dev/null 2>&1; then
        jq --arg p "$pane" '{result:{pane:(map(select(.pane_id==$p))[0])}}' "$panes_file"
    else
        num="${pane#w1:p}"
        jq -n --arg p "$pane" --arg t "runtime-$num" '{result:{pane:{pane_id:$p,terminal_id:$t,workspace_id:"w1",focused:false}}}'
    fi;;
  'pane rename')
    pane=$3; label=$4
    jq --arg p "$pane" --arg l "$label" 'map(if .pane_id==$p then .label=$l else . end)' "$panes_file" > "$panes_file.tmp"
    mv -f "$panes_file.tmp" "$panes_file"
    jq --arg p "$pane" '{result:{pane:(map(select(.pane_id==$p))[0])}}' "$panes_file";;
  'pane process-info')
    [[ "$3" == "--pane" && -n "${4:-}" ]] || exit 2
    echo '{"result":{"process_info":{"shell_pid":123,"foreground_process_group_id":123,"foreground_processes":[{"pid":123}]}}}';;
  'pane run')
    pane=$3; shift 3
    if jq -e --arg p "$pane" 'any(.[]; .pane_id==$p)' "$panes_file" >/dev/null 2>&1; then
        printf '%s|%s\n' "$pane" "$*" >> "$MOCK_DIR/deliveries"
    else
        printf '%s' "$*" > "$MOCK_DIR/cmd-$pane"
    fi;;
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
python3 - "$HERDR_SOCKET_PATH" <<'PY'
import socket, sys
s = socket.socket(socket.AF_UNIX)
s.bind(sys.argv[1])
s.close()
PY

# Initial live panes: w1:p1 (unnamed) and w1:p9 (unnamed).
jq -n '[
  {pane_id:"w1:p1",terminal_id:"term-p1",workspace_id:"w1",focused:true},
  {pane_id:"w1:p9",terminal_id:"term-p9",workspace_id:"w1",focused:false}
]' > "$MOCK_DIR/panes.json"

cfg="$XDG_CONFIG_HOME/rad-agent/profile.json"
state="$XDG_STATE_HOME/rad-agent"
jq -n '{host_profile:"agent-4070",cpu_quota:400,max_runtime_sec:900,allow_gpu:false,memory_max:"32G",backend:"herdr",enabled:true}' > "$cfg"
unit() { printf 'LoadState=loaded\nActiveState=%s\nSubState=%s\nResult=%s\nControlGroup=\n' "$1" "$2" "$3" > "$MOCK_DIR/unit"; }

# Host limits and explicit dual-lane gates.
if "$runtime" launch forbidden 901 cpu-only -- /bin/true; then exit 1; fi
if "$runtime" launch forbidden 60 gpu-only -- /bin/true; then exit 1; fi
if "$runtime" launch forbidden 60 dual-lane -- /bin/true; then exit 1; fi
if "$runtime" launch forbidden 60 cpu-only --min-cpu 5 -- /bin/true; then exit 1; fi

# Disable blocks launch; enable restores it.
"$runtime" disable
if "$runtime" launch blocked 60 cpu-only -- /bin/true; then exit 1; fi
"$runtime" enable

# init: 0 agents -> error; 1 agent -> auto-rename to <host_profile>-1; >1 agents -> numbered prompt / --pane selection.
echo '[]' > "$MOCK_DIR/agents.json"
if "$runtime" init; then exit 1; fi
jq -n '[{pane_id:"w1:p1",agent:"agy",cwd:"/repo1"}]' > "$MOCK_DIR/agents.json"
"$runtime" init | grep -q 'Named pane w1:p1 as agent-4070-1.'
jq -e 'map(select(.pane_id=="w1:p1"))[0].label=="agent-4070-1"' "$MOCK_DIR/panes.json" >/dev/null
jq -n '[{pane_id:"w1:p1",agent:"agy",cwd:"/repo1"},{pane_id:"w1:p9",agent:"codex",cwd:"/repo2"}]' > "$MOCK_DIR/agents.json"
init_out=$("$runtime" init </dev/null 2>&1 || true)
grep -q 'Choose which pane to name agent-4070-2:' <<<"$init_out"
grep -q '\[1\] w1:p1' <<<"$init_out"
grep -q '\[2\] w1:p9' <<<"$init_out"
"$runtime" init --pane w1:p9 | grep -q 'Named pane w1:p9 as agent-4070-2.'
jq -e 'map(select(.pane_id=="w1:p9"))[0].label=="agent-4070-2"' "$MOCK_DIR/panes.json" >/dev/null
# Reset pane labels to test auto-naming and short launch too.
jq 'map(del(.label))' "$MOCK_DIR/panes.json" > "$MOCK_DIR/panes.tmp"
mv -f "$MOCK_DIR/panes.tmp" "$MOCK_DIR/panes.json"

# Ultra-short launch from unnamed pane auto-names it agent-4070-1 and derives label from command.
unit active running success
out1=$("$runtime" launch -- /bin/printf '%s\n' 'literal $HOME ; "quote"')
id1=$(awk '{print $2}' <<<"$out1")
pane1=$(jq -er .runtime_pane "$state/jobs/$id1/job.json")
jq -e '.backend=="herdr" and .state=="starting" and .label=="printf" and .caller_label=="agent-4070-1"' "$state/jobs/$id1/job.json" >/dev/null
jq -e 'map(select(.pane_id=="w1:p1"))[0].label=="agent-4070-1"' "$MOCK_DIR/panes.json" >/dev/null
grep -Fq 'export XDG_CONFIG_HOME=' "$state/jobs/$id1/launch.sh"

# Launch from unnamed second pane when exactly one named agent exists routes to that agent without error.
out_shell=$(HERDR_PANE_ID=w1:p9 "$runtime" launch shell-job -- /bin/true)
id_shell=$(awk '{print $2}' <<<"$out_shell")
jq -e '.caller_label=="agent-4070-1" and .label=="shell-job"' "$state/jobs/$id_shell/job.json" >/dev/null
jq -e 'map(select(.pane_id=="w1:p9"))[0] | has("label") | not' "$MOCK_DIR/panes.json" >/dev/null
rm -rf "$state/jobs/$id_shell"

# Second pane with unique --notify names that pane and routes to it.
out2=$(HERDR_PANE_ID=w1:p9 "$runtime" launch job-two 60 cpu-only --notify worker-2 -- /bin/true)
id2=$(awk '{print $2}' <<<"$out2")
pane2=$(jq -er .runtime_pane "$state/jobs/$id2/job.json")
jq -e '.backend=="herdr" and .state=="starting" and .caller_label=="worker-2"' "$state/jobs/$id2/job.json" >/dev/null
jq -e 'map(select(.pane_id=="w1:p9"))[0].label=="worker-2"' "$MOCK_DIR/panes.json" >/dev/null
test "$pane1" != "$pane2"
test "$("$runtime" status | wc -l)" -eq 2

# Execute both launch scripts and verify stdbuf, tee, and verify-start.
bash -c "$(cat "$MOCK_DIR/cmd-$pane1")"
"$runtime" verify-start "$id1"
grep -qx -- '--scope' "$MOCK_DIR/systemd-args"
grep -qx -- '-oL' "$MOCK_DIR/stdbuf-args"
grep -qx -- '-eL' "$MOCK_DIR/stdbuf-args"
grep -Fx 'literal $HOME ; "quote"' "$state/jobs/$id1/worker.log"

bash -c "$(cat "$MOCK_DIR/cmd-$pane2")"
"$runtime" verify-start "$id2"

# Wrapper exit must not complete or stop an active scope.
"$runtime" tick
test -z "$("$runtime" next)"
test ! -e "$MOCK_DIR/stops"

# Simulate closing w1:p1 and reopening a brand-new pane w1:p99 with the same label agent-4070-1.
jq 'map(if .pane_id=="w1:p1" then {pane_id:"w1:p99",terminal_id:"term-new",workspace_id:"w1",label:"agent-4070-1",focused:true} else . end)' "$MOCK_DIR/panes.json" > "$MOCK_DIR/panes.tmp"
mv -f "$MOCK_DIR/panes.tmp" "$MOCK_DIR/panes.json"

# Once inactive, both jobs emit COMPLETED and deliver by unique pane label (including reopened w1:p99).
unit inactive dead success
"$runtime" tick
"$runtime" next | jq -e --arg id "$id1-completed" 'select(.id==$id and .kind=="COMPLETED")' >/dev/null
"$runtime" next | jq -e --arg id "$id2-completed" 'select(.id==$id and .kind=="COMPLETED")' >/dev/null
grep -q "^w1:p99|\[RaD event $id1-completed\]" "$MOCK_DIR/deliveries"
grep -q "^w1:p9|\[RaD event $id2-completed\]" "$MOCK_DIR/deliveries"
test ! -e "$MOCK_DIR/stops"

# Ack archives events and is idempotent.
"$runtime" ack "$id1-completed"
"$runtime" ack "$id1-completed"
"$runtime" ack "$id2-completed"
test -f "$state/events/archive/$id1-completed.json"
test -f "$state/events/archive/$id2-completed.json"
test -z "$("$runtime" next)"

# Ambiguous (duplicate) pane labels must NOT receive delivery; once unique, backoff retry succeeds past 3 attempts.
mkdir -p "$state/jobs/ambig"
jq -n --arg cwd "$PWD" --arg sock "$HERDR_SOCKET_PATH" --arg bin "$tmp/bin/herdr" --argjson last "$(date +%s)" \
    '{id:"ambig",label:"ambig",unit:"mock-a.scope",backend:"herdr",resources:"cpu-only",cwd:$cwd,state:"running",last_active:$last,sample_time:0,cpu_sample:0,min_cpu:0.25,min_gpu:5,caller_label:"agent-4070-1",socket:$sock,herdr:$bin}' \
    > "$state/jobs/ambig/job.json"
jq '. + [{pane_id:"w1:p100",terminal_id:"term-dup",workspace_id:"w1",label:"agent-4070-1",focused:false}]' "$MOCK_DIR/panes.json" > "$MOCK_DIR/panes.tmp"
mv -f "$MOCK_DIR/panes.tmp" "$MOCK_DIR/panes.json"
unit failed failed signal
"$runtime" tick
"$runtime" next | jq -e 'select(.id=="ambig-failed" and .kind=="FAILED")' >/dev/null
if grep -q 'ambig-failed' "$MOCK_DIR/deliveries"; then exit 1; fi
# Remove duplicate label and verify exponential backoff retry past 3 attempts.
jq 'map(select(.pane_id!="w1:p100"))' "$MOCK_DIR/panes.json" > "$MOCK_DIR/panes.tmp"
mv -f "$MOCK_DIR/panes.tmp" "$MOCK_DIR/panes.json"
f="$state/events/ambig-failed.json"
jq --argjson last "$(($(date +%s)-7201))" '.attempts=3 | .last_sent=$last' "$f" > "$f.tmp"; mv "$f.tmp" "$f"
"$runtime" tick
jq -e '.attempts==4 and .transport=="submitted"' "$f" >/dev/null
grep -q "^w1:p99|\[RaD event ambig-failed\]" "$MOCK_DIR/deliveries"
"$runtime" ack ambig-failed

# Unknown sensors preserve last_active and emit TELEMETRY_UNAVAILABLE; low GPU triggers INACTIVITY.
mkdir -p "$state/jobs/sensor"
old=$(($(date +%s)-360))
jq -n --arg cwd "$PWD" --argjson old "$old" \
    '{id:"sensor",label:"sensor",unit:"mock-s.scope",backend:"herdr",resources:"dual-lane",cwd:$cwd,state:"running",last_active:$old,unknown_since:$old,below_since:0,sample_time:0,cpu_sample:0,min_cpu:11,min_gpu:85}' \
    > "$state/jobs/sensor/job.json"
unit active running success
"$runtime" tick
jq -e --argjson old "$old" '.last_active==$old and .resource_health=="unknown"' "$state/jobs/sensor/job.json" >/dev/null
"$runtime" next | jq -e 'select(.kind=="TELEMETRY_UNAVAILABLE")' >/dev/null
echo 4 > "$MOCK_DIR/gpu"
jq --argjson old "$old" '.below_since=$old' "$state/jobs/sensor/job.json" > "$state/jobs/sensor/job.tmp"; mv "$state/jobs/sensor/job.tmp" "$state/jobs/sensor/job.json"
"$runtime" tick
"$runtime" next | jq -e 'select(.kind=="INACTIVITY")' >/dev/null
unit failed failed signal
"$runtime" tick
"$runtime" ack sensor-failed
test -z "$("$runtime" next)"

# Exact resource policy checks.
"$runtime" evaluate-resources dual-lane 1.00 98 11 85 | jq -e '.health=="false" and .cpu=="false" and .gpu=="true" and .missing==false' >/dev/null
"$runtime" evaluate-resources dual-lane 13.9 98 11 85 | jq -e '.health=="true"' >/dev/null
"$runtime" evaluate-resources dual-lane 1.00 unknown 11 85 | jq -e '.health=="false" and .missing==true' >/dev/null
"$runtime" evaluate-resources cpu-or-gpu 1.00 unknown 0.25 85 | jq -e '.health=="true" and .missing==false' >/dev/null

# Finished empty systemd services are stopped to reclaim RemainAfterExit units.
mkdir -p "$state/jobs/svc-done"
jq -n --arg cwd "$PWD" --argjson last "$(date +%s)" \
    '{id:"svc-done",label:"svc-done",unit:"mock-svc.service",backend:"systemd",resources:"cpu-only",cwd:$cwd,state:"running",last_active:$last,sample_time:0,cpu_sample:0,min_cpu:0.25,min_gpu:5}' \
    > "$state/jobs/svc-done/job.json"
jq -n --argjson ts "$(date +%s)" '{exit_code:0,finished:$ts}' > "$state/jobs/svc-done/exit.json"
unit active exited success
"$runtime" tick
"$runtime" next | jq -e 'select(.id=="svc-done-completed" and .kind=="COMPLETED")' >/dev/null
grep -q 'stop mock-svc.service' "$MOCK_DIR/stops"
"$runtime" ack svc-done-completed

echo 'All multi-job, pane-label delivery, reopen-recovery, backoff, telemetry, resource and systemd-cleanup regressions passed.'
