#!/usr/bin/env bash
# Launch a foreground search from any directory. The same command resumes it.
set -euo pipefail
cd "$(dirname "$0")/.."
mode=${1:-}
target=${2:-}
if [[ ! $mode =~ ^(one-shot|core)$ || ! $target =~ ^5[0-5]$ ]]; then
    echo "Usage: bash code/run.sh one-shot|core 50..55 [--seed N] [--threads N] [--seconds N] [--walks N] [--max-stale-gens N] [--start-stage 0..3]" >&2
    exit 2
fi
shift 2
seed=1
options=("$@")
while (($#)); do
    [[ ${2:-} =~ ^[0-9]+$ ]] || { echo "Expected numeric value for $1" >&2; exit 2; }
    case "$1" in
        --seed) seed=$2 ;;
        --threads|--seconds|--walks|--max-stale-gens|--start-stage) ;;
        *) echo "Unknown option $1" >&2; exit 2 ;;
    esac
    shift 2
done
name="frontier-$mode-$target-$seed"
dir="work/$name"
if [[ -z ${MV_SPOOL:-} ]]; then
    if command -v machina-visualis >/dev/null; then
        MV_SPOOL=$(machina-visualis spool)
    elif [[ -r $HOME/.config/machina-visualis/source.env ]]; then
        MV_SPOOL=$(sed -n 's/^MV_SPOOL=//p' "$HOME/.config/machina-visualis/source.env")
    fi
fi
export MV_SPOOL=${MV_SPOOL:-"$PWD/work/spool"}
mkdir -p "$MV_SPOOL"
[[ -w $MV_SPOOL ]] || exit 1
[[ ! -e $dir/STOP ]] || { echo "Move $dir/STOP before resuming" >&2; exit 1; }
CARGO_TARGET_DIR="$PWD/work/target" cargo build --release --locked --manifest-path code/Cargo.toml
printf 'Spool %s\nCheckpoint %s/checkpoint.json\n' "$MV_SPOOL" "$dir"
exec work/target/release/frontier "$mode" "$target" "$dir" "${options[@]}"
