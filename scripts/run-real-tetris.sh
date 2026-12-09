#!/usr/bin/env bash
#
# Build Tetris with a real agent and check it: the @real-agent example
# "A Tetris with different details".
#
# The model is given as provider/id so its tokens come from the provider you
# mean. A bare model id lets Pi resolve through whichever provider has
# credentials, which in this sandbox is OpenRouter.
#
#   scripts/run-real-tetris.sh
#   FACTORY_MODEL=openai-codex/gpt-5.6-luna scripts/run-real-tetris.sh
#
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
model="${FACTORY_MODEL:-openai-codex/gpt-5.6-luna}"
provider="${model%%/*}"

if [[ "$provider" == "$model" ]]; then
    echo "warning: FACTORY_MODEL '$model' has no provider; Pi may use OpenRouter" >&2
fi

if ! pi auth check --provider "$provider" >/dev/null 2>&1; then
    echo "warning: provider '$provider' is not authenticated for pi" >&2
    echo "         run: pi auth login $provider   (or pick another FACTORY_MODEL)" >&2
fi

cd "$root"
FACTORY_MODEL="$model" cargo test \
    --manifest-path factory/Cargo.toml \
    --test features \
    --features real-agent 
