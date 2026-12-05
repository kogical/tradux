set working-directory := "../.."
set shell := ["bash", "-euo", "pipefail", "-c"]

deny:
    cargo deny check

no-c-deps:
    scripts/bash/check-no-c-deps.sh
    scripts/bash/check-no-c-deps.sh --all-features
