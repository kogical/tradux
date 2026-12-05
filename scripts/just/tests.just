set working-directory := "../.."
set shell := ["bash", "-euo", "pipefail", "-c"]

all *args: (unit args) doc

unit *args:
    cargo nextest run --workspace --all-features --no-tests=pass {{ args }}

doc:
    cargo test --workspace --all-features --doc
