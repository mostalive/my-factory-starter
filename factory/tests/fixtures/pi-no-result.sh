#!/bin/sh
set -eu

printf 'called: %s\n' "$*" >> '@CALLS@'
printf '%s\n' '{"type":"message_end","message":{"role":"assistant","content":[{"type":"text","text":"I did not return a result."}]}}'
