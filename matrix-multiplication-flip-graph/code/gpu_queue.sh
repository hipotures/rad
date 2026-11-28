#!/usr/bin/env bash
# Sequential GPU job queue: runs the first line of QUEUE (a shell command, executed from the topic
# directory), removes it, appends it with start/end times and exit code to QUEUE.done, repeats.
# Waits while QUEUE is empty; a line "END" stops the runner.
#   code/gpu_queue.sh work/queue/gpu.txt
set -u
TOPIC="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$TOPIC"
Q=$1
touch "$Q"
while true; do
  line=$(head -n 1 "$Q")
  if [[ -z "$line" ]]; then sleep 20; continue; fi
  sed -i 1d "$Q"
  [[ "$line" == END ]] && break
  start=$(date -u +%FT%TZ)
  bash -c "$line"
  code=$?
  printf '%s\t%s\t%s\t%s\n' "$start" "$(date -u +%FT%TZ)" "$code" "$line" >> "$Q.done"
done
