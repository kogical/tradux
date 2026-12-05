[private]
mod tools "scripts/just/tools.just"
[private]
mod style "scripts/just/style.just"
[private]
mod clippy "scripts/just/clippy.just"
[private]
mod tests "scripts/just/tests.just"
[private]
mod wasm "scripts/just/wasm.just"
[private]
mod policy "scripts/just/policy.just"
[private]
mod docs "scripts/just/docs.just"

[private]
default:
    @just --list

# Install dev tools (cargo-deny, cargo-hack, cargo-nextest, taplo, typos)
setup: tools::install

# Format Rust and TOML
fmt: style::write

# Check Rust/TOML formatting and spelling
fmt-check: style::check

# Clippy for native and WASM, warnings are errors
lint: clippy::all

# Tests (nextest + doctests); args filter, e.g. `just test core`
test *args: (tests::all args)

# cargo check for wasm32-unknown-unknown, default features
check-wasm: wasm::check

# Every feature checks alone for WASM
check-features: wasm::features

# Size-optimised WASM build
build-wasm: wasm::build

# cargo-deny: licences, bans, advisories, sources
deny: policy::deny

# No C build crates or *-sys crates in the tree
no-c-deps: policy::no-c-deps

# rustdoc, warnings are errors
doc: docs::build

# Every CI gate
ci: fmt-check lint test check-wasm check-features no-c-deps deny doc
