#!/usr/bin/env bash
# Run numbered octonion waves and publish each completed wave.
set -euo pipefail

start=${1:?first wave number}
finish=${2:?last wave number}
bin=${3:?absolute or topic-relative executable path}
run=runs/20261216-octonion-final-border-complex-m77-m82
scratch=work/oct-4090/oct-final
status=collab/STATUS_OCT_4090.md
root=$(git rev-parse --show-toplevel)

if [[ $(git branch --show-current) != main ]] || [[ $(git remote get-url origin) != https://github.com/hipotures/rad.git ]]; then
    echo "Expected the RaD main branch" >&2
    exit 1
fi

if (( start < 1 || finish > 8 || start > finish )); then
    echo "Wave numbers must run forward from 1 through 8" >&2
    exit 1
fi

publish_checkpoint() {
    local message=$1 audit_name=$2
    if ! git diff --cached --quiet; then
        echo "The shared index already contains staged changes" >&2
        return 1
    fi
    git add -- code/oct_r23_spin8 "$run" "$status"
    git pull --rebase --autostash origin main
    git add -- code/oct_r23_spin8 "$run" "$status"
    git diff --cached --check
    (cd "$root" && PYTHONDONTWRITEBYTECODE=1 python3 tools/archive_workspace.py audit --staged-only) > "$scratch/$audit_name"
    git commit -m "$message"
    if ! git push origin main; then
        git pull --rebase origin main
        git push origin main
    fi
    git fetch origin main
    git merge-base --is-ancestor HEAD origin/main
}

publish_records() {
    local wave=$1 item label bundle stage
    shopt -s nullglob
    for item in "$scratch"/exact-"$wave"-*.txt "$scratch"/gpu-exact-"$wave"-*.txt "$scratch"/gpu-kraw-"$wave"-*.txt; do
        if rg -q '^track=split-rank rank=21|"track":"split-rank".*"rank":21,' "$item"; then
            continue
        fi
        label=${item##*/}
        bundle="$run/evidence/breakthrough-${label%.txt}"
        [[ ! -d $bundle ]] || continue
        stage="$scratch/checkpoint-${label%.txt}"
        mkdir -p "$stage"
        cp "$item" "$stage/"
        (cd "$root" && PYTHONDONTWRITEBYTECODE=1 python3 tools/archive_workspace.py pack-text \
            --source "matrix-multiplication-flip-graph/$stage" \
            --destination "matrix-multiplication-flip-graph/$bundle")
        printf -- '- Wave %s certified [%s](evidence/breakthrough-%s/%s.gz).\n' \
            "$wave" "${label%.txt}" "${label%.txt}" "$label" >> "$run/records.md"
        publish_checkpoint "oct-final(record): preserve certified ${label%.txt}" "record-${label%.txt}-audit.log"
    done
    shopt -u nullglob
}

for (( wave=start; wave<=finish; wave++ )); do
    if [[ -f $run/waves.jsonl ]] && rg -q "\"wave\":$wave," "$run/waves.jsonl"; then
        echo "Wave $wave already completed, publishing its result"
    else
        if [[ -s $scratch/gpu-$wave.jsonl || -s $scratch/cpu-$wave.jsonl ]]; then
            echo "Wave $wave has partial evidence. Preserve it and diagnose the gate before retrying." >&2
            exit 1
        fi
        timeout --signal=TERM --kill-after=20s 90m "$bin" oct-final wave "$wave" 3600 > "$scratch/wave-$wave.log" 2>&1 &
        wave_pid=$!
        while kill -0 "$wave_pid" 2>/dev/null; do
            publish_records "$wave"
            sleep 5
        done
        wait "$wave_pid"
    fi
    publish_records "$wave"
    "$bin" oct-final report
    {
        printf '# Agent 2 (agent-4090)\n\n'
        printf 'Completed and verified the dual-lane gate for wave %s of 8.\n\n' "$wave"
        printf 'The campaign report contains the measured utilization and scientific results.\n\n'
        printf '[Campaign](../%s/report.md) · [Wave ledger](../%s/waves.jsonl)\n' "$run" "$run"
    } > "$status"
    if (( wave == 8 )); then
        message="oct-final(wave08): publish final octonion dual-lane campaign"
    else
        message="oct-final(wave$wave): record dual-lane utilization and octonion search results"
    fi
    publish_checkpoint "$message" "wave-$wave-audit.log"
done
