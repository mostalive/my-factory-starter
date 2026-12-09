#!/usr/bin/env bash
#
# Time one factory run and append the outcome to benchmarks/runs.jsonl.
#
#   scripts/bench-run.sh --seed tetris/spec.md \
#       --target benchmarks/qwen-coder-01 --model llama/qwen-coder
#
# Paths are relative to the repository root. The target must not exist yet:
# a benchmark is one fresh generation, and a resumed target would not be.
#
set -euo pipefail

usage() {
    echo "usage: $0 --seed <file> --target <folder> --model <provider/id> [--agent <name>]" >&2
    exit 2
}

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
seed="" target="" model="" agent="pi"

while [[ $# -gt 0 ]]; do
    case "$1" in
        --seed) seed="$2"; shift 2 ;;
        --target) target="$2"; shift 2 ;;
        --model) model="$2"; shift 2 ;;
        --agent) agent="$2"; shift 2 ;;
        *) usage ;;
    esac
done

[[ -n "$seed" && -n "$target" && -n "$model" ]] || usage

cd "$root"

# The polished generation is kept for the next homework; never benchmark over it.
if [[ "$target" == *"tetris/tetris-001"* ]]; then
    echo "refusing to run over the kept generation: $target" >&2
    exit 2
fi
if [[ -e "$target" ]]; then
    echo "target already exists: $target (use a fresh one)" >&2
    exit 2
fi

record="benchmarks/runs.jsonl"
mkdir -p "$(dirname "$record")"

machine="$(uname -s | tr '[:upper:]' '[:lower:]')"
when="$(date -u +%Y-%m-%dT%H:%M:%SZ)"
head_before="$(git rev-parse HEAD 2>/dev/null || true)"
start="$(date +%s)"

set +e
./bin/factory --seed "$seed" --target "$target" --agent "$agent" --model "$model" --all
status=$?
set -e

seconds=$(( $(date +%s) - start ))
head_after="$(git rev-parse HEAD 2>/dev/null || true)"

plan="$target/.factory/plan.md"
passes=0
if [[ -f "$plan" ]]; then
    passes="$(grep -cE '^- \[[xX]\]' "$plan" || true)"
fi

escape() { printf '%s' "$1" | sed 's/\\/\\\\/g; s/"/\\"/g'; }

printf '{"when":"%s","machine":"%s","agent":"%s","model":"%s","target":"%s","seconds":%s,"passes":%s,"status":%s,"head_before":"%s","head_after":"%s"}\n' \
    "$(escape "$when")" "$(escape "$machine")" "$(escape "$agent")" \
    "$(escape "$model")" "$(escape "$target")" "$seconds" "$passes" "$status" \
    "$(escape "$head_before")" "$(escape "$head_after")" \
    >> "$record"

echo "seconds: $seconds  passes: $passes  status: $status" >&2
echo "recorded in $record — commit it with the generation" >&2
exit "$status"
