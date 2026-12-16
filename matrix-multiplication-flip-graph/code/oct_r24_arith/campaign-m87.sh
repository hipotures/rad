#!/usr/bin/env bash
set -euo pipefail

run=runs/20261216-octonion-r24-m87-and-mod3
scratch=work/oct-cpu/m87-mod3
points="$scratch/harvest-smoke3.jsonl"
status=collab/STATUS_OCT_CPU.md
export CARGO_TARGET_DIR="$PWD/$scratch/build"
bin="$CARGO_TARGET_DIR/release/oct_r24_arith"
git_credential='credential.https://github.com.helper=!gh auth git-credential'
mkdir -p "$scratch"
exec 9>"$scratch/campaign.lock"
flock -n 9
[[ $(git branch --show-current) == main ]]
[[ $(git remote get-url origin) == https://github.com/hipotures/rad.git ]]
[[ $(nproc) == 16 ]]

checkpoint() {
    local description=$1 attempt head
    git add -- code/oct_r24_arith "$run" "$status"
    git diff --cached --check
    git diff --cached --name-only -z |
        while IFS= read -r -d '' path; do
            case "$path" in
                matrix-multiplication-flip-graph/code/oct_r24_arith/*|matrix-multiplication-flip-graph/"$run"/*|matrix-multiplication-flip-graph/"$status") ;;
                *) echo "Unexpected staged path: $path" >&2; exit 1 ;;
            esac
            [[ $(git cat-file -s ":$path") -lt 1048576 ]]
        done
    git -c "$git_credential" -c rebase.autoStash=true pull --rebase origin main
    git add -- code/oct_r24_arith "$run" "$status"
    git diff --cached --check
    if ! git diff --cached --quiet; then
        git commit -m "$description"
    fi
    for attempt in 1 2 3; do
        if git -c "$git_credential" push origin main; then
            head=$(git rev-parse HEAD)
            git -c "$git_credential" fetch origin main
            git merge-base --is-ancestor "$head" origin/main
            return
        fi
        git -c "$git_credential" pull --rebase origin main
    done
    echo "Publication failed after three push attempts." >&2
    return 1
}

check_resources() {
    df -h .
    df -ih .
    free -h
    [[ $(df -P . | awk 'END {gsub(/%/,"",$5); print $5}') -lt 80 ]]
    [[ $(df -Pi . | awk 'END {gsub(/%/,"",$5); print $5}') -lt 70 ]]
    [[ $(awk '/MemAvailable:/ {print $2}' /proc/meminfo) -gt 16777216 ]]
}

promote() {
    local candidate stem ring denominator size nonzeros name proofs scratch_proof scheme
    shopt -s nullglob
    for candidate in "$scratch"/candidate-*.txt; do
        stem=${candidate##*/}
        stem=${stem%.txt}
        [[ ! -e "$scratch/$stem.certified" ]] || continue
        IFS=- read -r _ ring denominator size nonzeros <<< "$stem"
        name="octonion_r24_m87_${ring}_D${denominator}"
        scratch_proof="$scratch/$stem-lean"
        proofs="$run/lean/$stem"
        scheme="$run/results/$name.txt"
        mkdir -p "$scratch_proof"
        "$bin" verify-oct "$candidate" > "$scratch_proof/verify-oct.log"
        "$bin" gen-lean "$candidate" --out-lean "$scratch_proof/OctR24Exact.lean" --out-audit "$scratch_proof/AuditOctR24.lean"
        if rg -n '\b(native_decide|sorry|axiom)\b' "$scratch_proof"/*.lean; then
            echo "Disallowed proof declaration." >&2
            return 1
        fi
        "$bin" verify-lean-artifact "$scratch_proof/OctR24Exact.lean" > "$scratch_proof/roundtrip.log"
        lean -o "$scratch_proof/OctR24Exact.olean" "$scratch_proof/OctR24Exact.lean"
        LEAN_PATH="$scratch_proof" lean "$scratch_proof/AuditOctR24.lean" > "$scratch_proof/axioms.txt"
        [[ $(rg -c '\[propext, Classical.choice, Quot.sound\]' "$scratch_proof/axioms.txt") == 3 ]]
        mkdir -p "$proofs"
        cp -- "$candidate" "$scheme"
        cp -- "$scratch_proof/OctR24Exact.lean" "$scratch_proof/AuditOctR24.lean" "$scratch_proof/axioms.txt" "$proofs/"
        printf '\n### Certified record\n\n- Ring `%s`, denominator %s, max_abs %s, nnz %s.\n- [Scheme](results/%s.txt) and [Lean proof](lean/%s/OctR24Exact.lean).\n' "$ring" "$denominator" "$size" "$nonzeros" "$name" "$stem" >> "$run/report.md"
        printf '\n- Category-A record %s, D=%s, max_abs=%s, nnz=%s.\n' "$ring" "$denominator" "$size" "$nonzeros" >> "$status"
        checkpoint "oct-cpu(record): certify $ring D=$denominator on M87"
        touch "$scratch/$stem.certified"
        if [[ $ring == Z || $ring == Z1_2 ]]; then
            touch "$scratch/stop-after-record"
        fi
    done
}

waves_finished() {
    [[ -s "$run/waves.jsonl" ]] && wc -l < "$run/waves.jsonl" || printf '0\n'
}

update_report() {
    local completed=$1 current=$2
    local pivot='<!-- Campaign wave summaries -->'
    if ! rg -qF "$pivot" "$run/report.md"; then
        printf '\n%s\n' "$pivot" >> "$run/report.md"
    fi
    local wave_summary
    wave_summary=$(jq -r '[
        .wave, (.wall_sec|floor), (.sum_cpu_sec|floor), ((.eff_par*100|round)/100),
        ([.groups[].fields[].attempts]|add), ([.groups[].fields[].consistent]|add),
        .tangent.accepted_steps, .tangent.max_snapped, .exact_sieve_hits
      ] | "| " + (map(tostring)|join(" | ")) + " |"' "$current")
    if ! rg -q '^\| Wave \|' "$run/report.md"; then
        printf '\n## Sustained waves\n\n| Wave | Wall s | CPU s | Effective parallelism / 16 | Field checks | Compatible | Tangent steps | Max snapped / 288 | Exact sieve hits |\n| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |\n' >> "$run/report.md"
    fi
    printf '%s\n' "$wave_summary" >> "$run/report.md"
    sed -i '/^- Completed wave /d' "$status"
    printf '\n- Completed wave %s. See the run report for compute and arithmetic results.\n' "$completed" >> "$status"
}

if [[ ! -s "$points" ]]; then
    cargo build --locked --release --manifest-path code/oct_r24_arith/Cargo.toml
    "$bin" harvest-m87 "$points" 220192 512 360 > "$scratch/phase0-reharvest.json"
fi

for ((index=$(waves_finished)+1; index<=8; index++)); do
    [[ ! -e "$scratch/stop-after-record" ]] || break
    wave=$(printf 'wave%02d' "$index")
    check_resources > "$scratch/$wave-resources.log"
    cargo build --locked --release --manifest-path code/oct_r24_arith/Cargo.toml
    seed=$((220704 + 200000000 * (index-1)))
    out="$scratch/$wave-summary.json"
    [[ ! -s "$out" ]]
    "$bin" wave-m87 "$wave" "$points" "$scratch" "$seed" 3600 > "$out" &
    task=$!
    trap 'kill "$task" 2>/dev/null || true' INT TERM EXIT
    while kill -0 "$task" 2>/dev/null; do
        promote
        sleep 5
    done
    wait "$task"
    trap - INT TERM EXIT
    promote
    jq -ce --arg wave "$wave" 'select(.wave == $wave and .eff_par > 0)' "$out" >> "$run/waves.jsonl"
    update_report "$index" "$out"
    checkpoint "oct-cpu($wave): record M87 arithmetic and compute telemetry"
done

wall=$(jq -s 'map(.wall_sec)|add' "$run/waves.jsonl")
cpu=$(jq -s 'map(.sum_cpu_sec)|add' "$run/waves.jsonl")
parallelism=$(jq -n --argjson wall "$wall" --argjson cpu "$cpu" '$cpu/$wall')
printf '\n## Campaign totals\n\nThe wave pool recorded %.2f wall hours and %.2f CPU hours, with %.2f/16 effective parallelism.\n' "$(awk -v v="$wall" 'BEGIN{print v/3600}')" "$(awk -v v="$cpu" 'BEGIN{print v/3600}')" "$parallelism" >> "$run/report.md"
if [[ ! -e "$scratch/stop-after-record" ]]; then
    awk -v wall="$wall" 'BEGIN {exit !(wall >= 28800 && wall <= 43200)}'
    if ! compgen -G "$scratch/candidate-*.certified" > /dev/null; then
        printf '\nThe best verified scheme remains the prior Category-A M89 record over Z[1/6], with D=24, max_abs=8, and nnz=338.\n' >> "$run/report.md"
    fi
fi
printf '\n- Sustained campaign finished.\n' >> "$status"
checkpoint "oct-cpu(final): report M87 arithmetic campaign totals"
date -u > "$scratch/campaign-completed"
