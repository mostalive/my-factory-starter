#!/usr/bin/env bash
#
# Run the @real-agent example "The work is given a seed and nothing else".
#
# The model is given as provider/id so its tokens come from the provider you
# mean. A bare model id lets Pi resolve through whichever provider has
# credentials, which in this sandbox is OpenRouter.
#
#   scripts/test-nothing-but-seed.sh
#   FACTORY_MODEL=openai-codex/gpt-5.6-luna scripts/test-nothing-but-seed.sh
#
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
model="${FACTORY_MODEL:-openai-codex/gpt-5.6-luna}"
provider="${model%%/*}"
log="${FACTORY_LOG:-$root/real-nothing-but-seed.log}"

if [[ "$provider" == "$model" ]]; then
    echo "warning: FACTORY_MODEL '$model' has no provider; Pi may use OpenRouter" >&2
fi

if ! pi auth check --provider "$provider" >/dev/null 2>&1; then
    echo "warning: provider '$provider' is not authenticated for pi" >&2
    echo "         run: pi auth login $provider   (or pick another FACTORY_MODEL)" >&2
fi

cd "$root"
echo "model: $model"
echo "log:   $log" >&2

FACTORY_MODEL="$model" cargo test \
    --manifest-path factory/Cargo.toml \
    --test features \
    --features real-agent \
    -- --name "The work is given a seed and nothing else" "$@" 2>&1 | tee "$log"
