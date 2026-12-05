set working-directory := "../.."
set shell := ["bash", "-euo", "pipefail", "-c"]

write:
    cargo fmt --all
    RUST_LOG=warn taplo fmt

check:
    cargo fmt --all --check
    RUST_LOG=warn taplo fmt --check
    typos
