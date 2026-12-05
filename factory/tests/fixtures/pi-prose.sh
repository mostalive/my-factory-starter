#!/bin/sh
set -eu

printf "%s called: %s\n" "$(basename "$0")" "$*" >> '@CALLS@'

# pi --mode json writes JSONL events; the answer is the final assistant text.
answer() {
    printf '{"type":"message_end","message":{"role":"assistant","content":[{"type":"text","text":"%s"}]}}\n' \
        "$(printf '%s' "$1" | sed 's/\\/\\\\/g; s/"/\\"/g')"
}

# This agent keeps its plan in prose: no task markers for anyone to parse.
if [ ! -f .factory/plan.md ]; then
    mkdir -p .factory
    printf 'Two jobs: alpha, then beta.\n' > .factory/plan.md

    answer '{"complete":false}'
    exit 0
fi

for task in alpha beta; do
    if ! grep -qF "did $task" .factory/plan.md; then
        printf 'work for %s\n' "$task" > "$task.txt"
        printf 'Then we did %s.\n' "$task" >> .factory/plan.md

        answer "{\"complete\":false,\"task\":\"$task\"}"
        exit 0
    fi
done

answer '{"complete":true}'
