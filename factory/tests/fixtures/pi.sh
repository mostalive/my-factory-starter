#!/bin/sh
set -eu

printf "%s called: %s\n" "$(basename "$0")" "$*" >> '@CALLS@'

# pi --mode json writes JSONL events; the answer is the final assistant text.
answer() {
    printf '{"type":"message_end","message":{"role":"assistant","content":[{"type":"text","text":"%s"}]}}\n' \
        "$(printf '%s' "$1" | sed 's/\\/\\\\/g; s/"/\\"/g')"
}

if [ ! -f .factory/plan.md ]; then
    mkdir -p .factory
    cat > .factory/plan.md <<'EOF'
- [ ] alpha
- [ ] beta
EOF

    answer '{"complete":false}'
    exit 0
fi

for task in alpha beta gamma; do
    if grep -qF -- "- [ ] $task" .factory/plan.md; then
        printf 'work for %s\n' "$task" > "$task.txt"

        sed "s/- \[ \] $task/- [x] $task/" \
            .factory/plan.md > .factory/plan.tmp
        mv .factory/plan.tmp .factory/plan.md

        answer "{\"complete\":false,\"task\":\"$task\"}"
        exit 0
    fi
done

answer '{"complete":true}'
