set working-directory := "../.."
set shell := ["bash", "-euo", "pipefail", "-c"]

wasm := "wasm32-unknown-unknown"

all: native wasm

native:
    cargo clippy --workspace --all-targets --all-features -- -D warnings

wasm:
    cargo clippy --workspace --target {{ wasm }} -- -D warnings
