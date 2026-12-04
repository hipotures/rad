#!/usr/bin/env bash
# Automated GPU stall watchdog for a Herdr-managed coding agent pane.
#
# Monitors GPU utilization every POLL_SECS (default 30s) and sends graduated
# prompts to the target Herdr pane (resolved by pane label, agent name, or
# pane_id) if the GPU stays idle (< UTIL_THRESH%) or if the same GPU PID
# runs past STUCK_SECS without any update to the newest cycle run.log.
#
# Usage:
#   code/gpu_watchdog.sh [target_label_or_pane_id]
#   DRY_RUN=1 ONCE=1 code/gpu_watchdog.sh agent-4090
#
# Environment overrides:
#   WATCHDOG_TARGET=agent-4090  Target Herdr pane label, agent name, or pane_id
#   POLL_SECS=30                Sampling interval in seconds when target pane is present
#   MISSING_SLEEP_SECS=300      Sleep interval in seconds when target pane (or Herdr) is absent (5 min)
#   UTIL_THRESH=10              GPU utilization % below which a sample counts as idle
#   WARN1_SAMPLES=10            Consecutive idle samples for soft Warning #1 (10*30s = 5 min)
#   WARN2_SAMPLES=20            Consecutive idle samples for Warning #2 (20*30s = 10 min)
#   REPEAT_SAMPLES=20           Samples between subsequent reminders after Warning #2 (10 min)
#   MAX_ALERTS=5                Max idle alerts per stall episode before staying quiet
#   STUCK_SECS=1200             Seconds a single GPU PID may run with stale run.log before STUCK alert (20 min)
#   LOG_STALE_SECS=900          Minimum age of newest run.log to trigger STUCK alert (15 min)
#   GPU_INDEX=0                 GPU index for nvidia-smi (-i)
#   DRY_RUN=0                   If 1, log alerts instead of calling `herdr agent prompt`
#   ONCE=0                      If 1, run one probe + sample print and exit (for testing)

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ROOT="$(cd "$SCRIPT_DIR/.." && pwd)"
SCRIPT_REL="${ROOT/#$HOME/\~}/code/$(basename "${BASH_SOURCE[0]}")"

TARGET="${1:-${WATCHDOG_TARGET:-agent-4090}}"
POLL_SECS="${POLL_SECS:-30}"
MISSING_SLEEP_SECS="${MISSING_SLEEP_SECS:-300}"
UTIL_THRESH="${UTIL_THRESH:-10}"
WARN1_SAMPLES="${WARN1_SAMPLES:-10}"
WARN2_SAMPLES="${WARN2_SAMPLES:-20}"
REPEAT_SAMPLES="${REPEAT_SAMPLES:-20}"
MAX_ALERTS="${MAX_ALERTS:-5}"
STUCK_SECS="${STUCK_SECS:-1200}"
LOG_STALE_SECS="${LOG_STALE_SECS:-900}"
GPU_INDEX="${GPU_INDEX:-0}"
DRY_RUN="${DRY_RUN:-0}"
ONCE="${ONCE:-0}"

export HERDR_ENV="${HERDR_ENV:-1}"
export HERDR_SOCKET_PATH="${HERDR_SOCKET_PATH:-$HOME/.config/herdr/herdr.sock}"
HERDR_BIN="${HERDR_BIN_PATH:-$(command -v herdr 2>/dev/null || echo "$HOME/.local/bin/herdr")}"
LOG_DIR="${LOG_DIR:-$ROOT/work/logs}"
LOG_FILE="${LOG_FILE:-$LOG_DIR/gpu_watchdog.log}"
PID_FILE="${PID_FILE:-$LOG_DIR/gpu_watchdog_${TARGET//[^a-zA-Z0-9_.-]/_}.pid}"

mkdir -p "$LOG_DIR"

ts() { date -u +"%Y-%m-%dT%H:%M:%SZ"; }

log() {
  printf "[%s] %s\n" "$(ts)" "$*" | tee -a "$LOG_FILE"
}

# Single-instance guard (skip for ONCE=1 dry-run checks)
if [[ "$ONCE" != "1" ]]; then
  if [[ -f "$PID_FILE" ]]; then
    old_pid=$(cat "$PID_FILE" 2>/dev/null || true)
    if [[ -n "$old_pid" ]] && kill -0 "$old_pid" 2>/dev/null; then
      log "ERROR: watchdog for '$TARGET' already running (pid=$old_pid, pidfile=$PID_FILE)."
      exit 1
    fi
  fi
  echo "$$" > "$PID_FILE"
  cleanup() {
    rm -f "$PID_FILE"
  }
  trap cleanup EXIT INT TERM
fi

# Resolve target pane_id, agent_status, and agent_kind from `herdr pane list` JSON.
# Outputs: "<pane_id>\t<agent_status>\t<agent_kind>\t<ready>" where <ready> is
# "1" ONLY if a recognized coding agent (any kind: claude, agy, codex, gemini, ...)
# is running in the pane with a known lifecycle status (idle/working/blocked/done).
# This guarantees we never send text into a bare shell or unready pane.
resolve_target() {
  [[ -x "$HERDR_BIN" ]] || return 0
  local json
  json=$("$HERDR_BIN" pane list 2>/dev/null || true)
  [[ -n "$json" ]] || return 0
  python3 -c '
import json, sys
target = sys.argv[1]
VALID_STATUSES = {"idle", "working", "blocked", "done"}
try:
    data = json.load(sys.stdin)
except Exception:
    sys.exit(0)
for p in data.get("result", {}).get("panes", []):
    if target in (p.get("label"), p.get("pane_id"), p.get("agent_name"), p.get("terminal_title_stripped")):
        pane_id = p.get("pane_id", "")
        status = p.get("agent_status", "unknown") or "unknown"
        kind = p.get("agent", "") or ""
        ready = "1" if (bool(kind) and status in VALID_STATUSES) else "0"
        print(pane_id, status, kind, ready, sep="\t")
        sys.exit(0)
' "$TARGET" <<< "$json"
}

# Read GPU utilization (%) and power draw (W). Outputs: "<util>\t<power>"
read_gpu_metrics() {
  local line util power
  line=$(nvidia-smi -i "$GPU_INDEX" --query-gpu=utilization.gpu,power.draw --format=csv,noheader,nounits 2>/dev/null | head -n 1 || true)
  util=$(awk -F',' '{gsub(/[^0-9]/,"",$1); print ($1=="" ? -1 : $1)}' <<< "$line")
  power=$(awk -F',' '{gsub(/^[ \t]+|[ \t]+$/,"",$2); print ($2=="" ? "?" : $2)}' <<< "$line")
  printf "%s\t%s\n" "${util:--1}" "${power:-?}"
}

# Read active compute processes on GPU. Outputs compact summary and first PID.
# Outputs: "<first_pid>\t<summary>"
read_compute_apps() {
  local raw first_pid summary
  raw=$(nvidia-smi -i "$GPU_INDEX" --query-compute-apps=pid,process_name,used_memory --format=csv,noheader 2>/dev/null || true)
  if [[ -z "${raw//[[:space:]]/}" ]]; then
    printf "\tnone\n"
    return 0
  fi
  first_pid=$(awk -F',' 'NR==1 {gsub(/[^0-9]/,"",$1); print $1}' <<< "$raw")
  summary=$(awk -F',' '{
    gsub(/^[ \t]+|[ \t]+$/,"",$1);
    gsub(/^[ \t]+|[ \t]+$/,"",$2);
    gsub(/^[ \t]+|[ \t]+$/,"",$3);
    n=split($2, a, "/");
    printf "%spid=%s(%s,%s)", (NR>1 ? "; " : ""), $1, a[n], $3
  }' <<< "$raw")
  printf "%s\t%s\n" "$first_pid" "$summary"
}

# Inspect newest run.log under work/raw/rtx4090-screen-v*/run.log.
# Outputs: "<age_secs>\t<rel_path>\t<last_line>"
read_latest_run_log() {
  python3 - "$ROOT" <<'PY'
import glob, os, sys, time
root = sys.argv[1]
logs = glob.glob(os.path.join(root, "work", "raw", "rtx4090-screen-v*", "run.log"))
if not logs:
    print("-1\tnone\t-")
    sys.exit(0)
newest = max(logs, key=os.path.getmtime)
age = int(time.time() - os.path.getmtime(newest))
rel = os.path.relpath(newest, root)
last = "-"
try:
    with open(newest, "rb") as f:
        f.seek(0, os.SEEK_END)
        size = f.tell()
        f.seek(max(0, size - 4096))
        lines = [l.strip() for l in f.read().decode("utf-8", errors="replace").splitlines() if l.strip()]
        if lines:
            last = lines[-1].replace("\t", " ")[:180]
except Exception:
    pass
print(f"{age}\t{rel}\t{last}")
PY
}

send_alert() {
  local msg="$1"
  local info pane_id status kind ready
  info=$(resolve_target)
  pane_id=$(cut -f1 <<< "$info")
  status=$(cut -f2 <<< "$info")
  kind=$(cut -f3 <<< "$info")
  ready=$(cut -f4 <<< "$info")
  if [[ -z "$pane_id" || "$ready" != "1" ]]; then
    log "WARN: target '$TARGET' has no active agent (pane='${pane_id:-none}', kind='${kind:-none}', status='${status:-unknown}'); refusing to send prompt."
    return 1
  fi
  if [[ "$DRY_RUN" == "1" ]]; then
    log "DRY_RUN -> herdr agent prompt $pane_id (status=$status kind=$kind): $msg"
    return 0
  fi
  if "$HERDR_BIN" agent prompt "$pane_id" "$msg" >/dev/null 2>&1; then
    log "SENT -> $pane_id ($TARGET, kind=$kind, status=$status): $msg"
  else
    log "ERROR: 'herdr agent prompt $pane_id' failed (kind=$kind, status=$status)."
    return 1
  fi
}

format_diag() {
  local util="$1" power="$2" apps="$3" log_age="$4" log_rel="$5" log_last="$6"
  local age_str="n/a"
  if [[ "$log_age" -ge 0 ]]; then
    age_str="${log_age}s ago"
  fi
  printf "Diagnostics: gpu=%s%% (%sW), compute_apps=[%s], latest_log=%s (%s), last_line=\"%s\"." \
    "$util" "$power" "$apps" "$log_rel" "$age_str" "$log_last"
}

log "START gpu_watchdog target='$TARGET' poll=${POLL_SECS}s missing_sleep=${MISSING_SLEEP_SECS}s util_thresh=${UTIL_THRESH}% warn1=${WARN1_SAMPLES} warn2=${WARN2_SAMPLES} repeat=${REPEAT_SAMPLES} max_alerts=${MAX_ALERTS} stuck=${STUCK_SECS}s dry_run=${DRY_RUN}"

idle_streak=0
idle_alerts_sent=0
tracked_pid=""
tracked_pid_since=0
stuck_alert_sent=0
target_present=-1

while true; do
  target_info=$(resolve_target)
  pane_id=$(cut -f1 <<< "$target_info")
  agent_status=$(cut -f2 <<< "$target_info")
  agent_kind=$(cut -f3 <<< "$target_info")
  target_ready=$(cut -f4 <<< "$target_info")

  if [[ -z "$pane_id" || "$target_ready" != "1" ]]; then
    idle_streak=0
    idle_alerts_sent=0
    tracked_pid=""
    tracked_pid_since=0
    stuck_alert_sent=0
    if (( target_present != 0 )); then
      if [[ -z "$pane_id" ]]; then
        log "WAITING: target pane '$TARGET' not found (or Herdr unavailable); sleeping ${MISSING_SLEEP_SECS}s."
      else
        log "WAITING: pane '$TARGET' ($pane_id) exists, but no active agent is running (kind='${agent_kind:-none}', status='${agent_status:-unknown}'); sleeping ${MISSING_SLEEP_SECS}s."
      fi
      target_present=0
    fi
    if [[ "$ONCE" == "1" ]]; then
      exit 0
    fi
    sleep "$MISSING_SLEEP_SECS"
    continue
  fi

  if (( target_present != 1 )); then
    log "ATTACHED: target '$TARGET' -> $pane_id (status=${agent_status:-unknown}, kind=${agent_kind:-unknown}); monitoring every ${POLL_SECS}s."
    target_present=1
  fi

  IFS=$'\t' read -r util power < <(read_gpu_metrics)
  IFS=$'\t' read -r first_pid apps_summary < <(read_compute_apps)
  IFS=$'\t' read -r log_age log_rel log_last < <(read_latest_run_log)
  now=$(date +%s)

  if [[ "$ONCE" == "1" ]]; then
    log "PROBE target='$TARGET' resolved='${target_info:-NOT_FOUND}' gpu=${util}% (${power}W) apps=[${apps_summary}] log=${log_rel} age=${log_age}s"
    if [[ "$DRY_RUN" == "1" ]]; then
      diag=$(format_diag "$util" "$power" "$apps_summary" "$log_age" "$log_rel" "$log_last")
      send_alert "[AUTOMATED GPU WATCHDOG | 5 min idle | script: $SCRIPT_REL] Notice: GPU utilization has been <${UTIL_THRESH}% for 5 min. Do NOT interrupt your current work if you are intentionally doing CPU post-processing, verification, analysis, or git operations while the GPU waits for the next batch — you may safely ignore this message. Next warning in 5 min (at 10 min total idle) if the GPU is still idle. $diag"
    fi
    exit 0
  fi

  if [[ "$util" -lt 0 ]]; then
    log "WARN: nvidia-smi query failed; skipping sample."
    sleep "$POLL_SECS"
    continue
  fi

  if (( util < UTIL_THRESH )); then
    idle_streak=$((idle_streak + 1))
    tracked_pid=""
    tracked_pid_since=0
    stuck_alert_sent=0

    idle_mins=$(( (idle_streak * POLL_SECS) / 60 ))
    diag=$(format_diag "$util" "$power" "$apps_summary" "$log_age" "$log_rel" "$log_last")

    if (( idle_streak == WARN1_SAMPLES )) && (( idle_alerts_sent < MAX_ALERTS )); then
      next_mins=$(( ((WARN2_SAMPLES - WARN1_SAMPLES) * POLL_SECS) / 60 ))
      total2_mins=$(( (WARN2_SAMPLES * POLL_SECS) / 60 ))
      msg="[AUTOMATED GPU WATCHDOG | ${idle_mins}m idle | script: $SCRIPT_REL] Notice: GPU utilization has been <${UTIL_THRESH}% for ${idle_mins} min. Do NOT interrupt ongoing work if you are intentionally running CPU post-processing, verification, analysis, or git tasks while GPU waits for the next batch — you may safely ignore this message. Next warning in ${next_mins} min (at ${total2_mins} min total idle) if GPU stays idle. $diag"
      send_alert "$msg" || true
      idle_alerts_sent=$((idle_alerts_sent + 1))
    elif (( idle_streak == WARN2_SAMPLES )) && (( idle_alerts_sent < MAX_ALERTS )); then
      rep_mins=$(( (REPEAT_SAMPLES * POLL_SECS) / 60 ))
      msg="[AUTOMATED GPU WATCHDOG | ${idle_mins}m idle | script: $SCRIPT_REL] WARNING: GPU has been idle (<${UTIL_THRESH}%) for ${idle_mins} min continuously. Please check active processes (ps) and the latest run.log — a post-processing step may be hung, a CUDA process may be wedged at 0%, or the next cycle was not launched. Next reminder in ${rep_mins} min. $diag"
      send_alert "$msg" || true
      idle_alerts_sent=$((idle_alerts_sent + 1))
    elif (( idle_streak > WARN2_SAMPLES )) && (( (idle_streak - WARN2_SAMPLES) % REPEAT_SAMPLES == 0 )) && (( idle_alerts_sent < MAX_ALERTS )); then
      msg="[AUTOMATED GPU WATCHDOG | ${idle_mins}m idle | script: $SCRIPT_REL] REMINDER (${idle_alerts_sent}/${MAX_ALERTS}): GPU is still idle (<${UTIL_THRESH}%) after ${idle_mins} min. Please inspect ps and the latest run.log, or check the watchdog script if this is a false positive. $diag"
      send_alert "$msg" || true
      idle_alerts_sent=$((idle_alerts_sent + 1))
    fi
  else
    # GPU is active
    if (( idle_streak >= WARN1_SAMPLES )); then
      log "RECOVERED: GPU active again (${util}%, ${power}W) after ${idle_streak} idle samples; resetting counters."
    fi
    idle_streak=0
    idle_alerts_sent=0

    # Secondary check: same GPU PID running unusually long with stale run.log
    if [[ -n "$first_pid" ]]; then
      if [[ "$first_pid" != "$tracked_pid" ]]; then
        tracked_pid="$first_pid"
        tracked_pid_since="$now"
        stuck_alert_sent=0
      else
        pid_elapsed=$((now - tracked_pid_since))
        if (( pid_elapsed >= STUCK_SECS )) && (( log_age >= LOG_STALE_SECS )) && (( stuck_alert_sent == 0 )); then
          pid_mins=$((pid_elapsed / 60))
          log_mins=$((log_age / 60))
          diag=$(format_diag "$util" "$power" "$apps_summary" "$log_age" "$log_rel" "$log_last")
          msg="[AUTOMATED GPU WATCHDOG | POSSIBLE STUCK JOB | script: $SCRIPT_REL] Notice: GPU PID ${tracked_pid} has been running continuously for ${pid_mins} min while the latest run.log has had no updates for ${log_mins} min. Ignore if you intentionally launched a long >${pid_mins} min single GPU run; otherwise please inspect whether the job is stuck. $diag"
          send_alert "$msg" || true
          stuck_alert_sent=1
        fi
      fi
    fi
  fi

  sleep "$POLL_SECS"
done
