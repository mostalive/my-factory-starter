#!/bin/sh
set -eu

printf "%s called: %s\n" "$(basename "$0")" "$*" >> '@CALLS@'
printf '%s\n' '{"type":"message_end","message":{"role":"assistant","content":[{"type":"text","text":"I did not return a result."}]}}'
