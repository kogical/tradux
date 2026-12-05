set working-directory := "../.."
set shell := ["bash", "-euo", "pipefail", "-c"]

install:
    rustup show active-toolchain
    cargo install --locked cargo-deny cargo-hack cargo-nextest taplo-cli typos-cli
