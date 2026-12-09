#!/bin/sh
set -eu

printf "%s called: %s\n" "$(basename "$0")" "$*" >> '@CALLS@'
printf 'written by the agent\n' > SENTINEL
printf '%s\n' '{"type":"message_end","message":{"role":"assistant","content":[{"type":"text","text":"{\"complete\":false}"}]}}'
