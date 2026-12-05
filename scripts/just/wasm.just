set working-directory := "../.."
set shell := ["bash", "-euo", "pipefail", "-c"]

wasm := "wasm32-unknown-unknown"

check:
    cargo check --workspace --target {{ wasm }}

features:
    cargo hack check --workspace --each-feature --no-dev-deps --target {{ wasm }}

build:
    cargo build -p tradux --profile release-wasm --target {{ wasm }}
