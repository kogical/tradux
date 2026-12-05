# Development

## Toolchain

- Stable Rust, pinned in `rust-toolchain.toml` (1.100.1, latest stable on 2026-12-05) with `rustfmt`, `clippy`, `rust-src`, `rust-analyzer` and the `wasm32-unknown-unknown` target. `rustup` installs it automatically.
- Edition 2024, resolver 3, MSRV = `rust-version` in `Cargo.toml`. Bump the toolchain and MSRV together, deliberately.
- No nightly. See [decisions.md](decisions.md#settled).

## Repository layout

```
crates/                 workspace members (tradux, tradux-core, handler crates)
docs/                   design docs (this folder)
scripts/just/           just modules, one per area (style, clippy, tests, wasm, policy, docs, tools)
scripts/bash/           shell scripts called by the just modules
justfile                public entry points; each recipe delegates to a module in scripts/just/
.github/workflows/      CI (calls the root just recipes only)
.cargo/config.toml      WASM runner and getrandom cfg
rust-toolchain.toml     pinned toolchain
.deny.toml              cargo-deny policy
.clippy.toml            clippy config (disallowed WASM-unsafe methods, test allowances)
.rustfmt.toml           rustfmt config
.taplo.toml             TOML formatting
.typos.toml             spelling exceptions
.editorconfig
```

Tool configs are dotfiles to keep the root short; every tool here also finds the dotted name (`.deny.toml`, `.clippy.toml`, `.rustfmt.toml`, `.taplo.toml`, `.typos.toml`). Config files carry no comments: the rationale for every setting lives in these docs, so update the doc when you change a setting.

## Task runner: `just`

The root `justfile` is the only interface: it holds one documented recipe per action, and each recipe delegates to a recipe in a private module under `scripts/just/` (modules run from the repo root via `set working-directory`). Logic that is more than a command line goes in `scripts/bash/`. CI runs the same root recipes, so `just ci` locally means a green CI.

| Recipe | Module | What it does |
|---|---|---|
| `just` | | List recipes |
| `just setup` | `tools` | Install cargo-deny, cargo-hack, cargo-nextest, taplo-cli, typos-cli (`just` itself is needed first) |
| `just fmt` | `style` | Format Rust (`cargo fmt`) and TOML (`taplo fmt`) |
| `just fmt-check` | `style` | Check Rust and TOML formatting, spelling (`typos`) |
| `just lint` | `clippy` | Clippy, native (all targets, all features) and WASM, `-D warnings` |
| `just test [filter]` | `tests` | `cargo nextest run` + doctests, all features |
| `just check-wasm` | `wasm` | `cargo check` for `wasm32-unknown-unknown`, default features |
| `just check-features` | `wasm` | `cargo hack check --each-feature` for WASM |
| `just build-wasm` | `wasm` | Size-optimised WASM build (`release-wasm` profile) |
| `just no-c-deps` | `policy` | `scripts/bash/check-no-c-deps.sh` with default and all features |
| `just deny` | `policy` | `cargo deny check` (licences, bans, advisories, sources) |
| `just doc` | `docs` | rustdoc with `-D warnings` |
| `just ci` | | All of the gates above |

To add an action: write the recipe in the matching `scripts/just/<area>.just` (or a new module, declared `[private] mod` in the root `justfile`), add a one-line-documented root recipe that depends on it, and, if it is a gate, add it to `ci` and to `.github/workflows/ci.yml`. Never put ad-hoc commands in CI.

## Lints and formatting

- `[workspace.lints]` in the root `Cargo.toml`: rustc (`unsafe_code` denied, `missing_docs`, `unreachable_pub`, `unused_crate_dependencies`, ...), clippy `all` + `pedantic` + `cargo` and selected restriction lints (`unwrap_used`, `dbg_macro`, `print_*`, `todo`, ...), rustdoc link lints. Every crate sets `[lints] workspace = true`.
- `.clippy.toml`: unwrap/expect/dbg/print allowed in tests; `disallowed-methods` for calls that panic or don't exist on `wasm32-unknown-unknown` (`std::thread::spawn`, `Instant::now`, `SystemTime::now`, `tokio::task::spawn_blocking`; add `tokio::time::sleep` once a crate enables tokio `time`: clippy warns about paths that are not reachable). Native-only code uses `#[expect(clippy::disallowed_methods, reason = "...")]` under a cfg.
- Suppress lints with `#[expect(..., reason = "...")]`, not bare `#[allow]` (`allow_attributes_without_reason`).
- `.rustfmt.toml`: stable options only (edition/style edition 2024, Unix newlines, field-init and `?` shorthands).
- `.taplo.toml`: TOML formatting (2-space indent, 100 columns). `.typos.toml`: spelling exceptions (e.g. *traducere*). `.editorconfig`: LF, UTF-8, 4-space Rust, 2-space TOML/YAML/Markdown.
- `.deny.toml`: licence allowlist (unused allowances are not reported, since the list anticipates future dependencies), per-crate MPL-2.0 exceptions, bans for C build crates and known licence traps, crates.io as the only source ([licensing.md](licensing.md)).
- The tokio dependency and its WASM-safe feature set are pinned once in `[workspace.dependencies]` ([async-and-threading.md](async-and-threading.md#tokio-required)).

## Build profiles

Defined in the root `Cargo.toml`; they only affect this workspace, never downstream users.

| Profile | Settings | Use |
|---|---|---|
| `dev` | `debug = "line-tables-only"`; dependencies at `opt-level = 2` | Day-to-day. Codec deps are far too slow unoptimised for round-trip tests. |
| `release` | `lto = "fat"`, `codegen-units = 1`, `strip = "debuginfo"`, `panic = "unwind"` | Native releases. Unwind is kept so the graph can catch a failing step and re-route. |
| `bench` | release + line tables | `cargo bench` |
| `profiling` | release + full debug info | perf / samply |
| `release-wasm` | release + `opt-level = "s"`, `panic = "abort"`, symbols stripped | Web builds (`just build-wasm`). Run `wasm-opt -Os` afterwards (wasm-pack/wasm-bindgen tooling does). |

Optional, per machine (not committed): a faster linker such as mold or wild via your user-level `~/.cargo/config.toml`.

## WASM setup

- `.cargo/config.toml` sets `wasm-bindgen-test-runner` as the runner for `wasm32-unknown-unknown` (so `cargo test --target wasm32-unknown-unknown` runs under wasm-bindgen-test) and the getrandom 0.3 backend cfg. See [dependencies.md](dependencies.md#wasm-gotcha-getrandom).
- Never enable getrandom's `wasm_js` feature in a library crate; only in tests and final binaries.
- Tokio on WASM: only `rt`, `sync`, `macros`, `io-util`, `time` build, and timers / `spawn_blocking` panic on `wasm32-unknown-unknown` ([async-and-threading.md](async-and-threading.md#tokio-required)).
