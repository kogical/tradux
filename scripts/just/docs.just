set working-directory := "../.."
set shell := ["bash", "-euo", "pipefail", "-c"]

build:
    RUSTDOCFLAGS="-D warnings" cargo doc --workspace --all-features --no-deps
