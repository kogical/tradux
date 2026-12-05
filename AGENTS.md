# AGENTS.md

Tradux: pure-Rust, WASM-ready library converting between many file formats. Hub-and-spoke: each format has a decoder to and an encoder from a universal representation; a cost graph picks the path. Everything not here is in [`docs/`](docs/README.md); read the relevant doc before designing anything.

## Non-negotiable

- **Clean-room.** The reference project (p2r3/convert) is GPL. Never copy, port, translate or paraphrase its code; implement formats from public specs only. Details: `docs/licensing.md`.
- **No C dependencies** (no `*-sys`, `cc`, `cmake`, `bindgen`, `pkg-config`, `nasm-rs`) and only permissive licences (no GPL/AGPL/LGPL). MPL-2.0 only via a per-crate `.deny.toml` exception; see `docs/licensing.md`.
- **Must build for `wasm32-unknown-unknown`.** No `std::thread`, `Instant::now`, tokio timers or `spawn_blocking` outside native-only `cfg`.
- **Async runtime is tokio.** No other runtime. Codec crates stay synchronous and tokio-free.
- One Cargo feature per format; never pair features (`png-jpeg`). Features are additive.
- Never downgrade a round-trip test class to make it pass.

## Workflow

- Open a new branch before starting work if currently on `main`. Do not prefix branch names with a harness, provider, or model name (use `fix/fix-something`, not `claude-code/fix/fix-something`).
- Always use Conventional Commits (e.g. `feat:`, `fix:`, `docs:`, `chore:`, `test:`, `refactor:`) for commit messages.
- Use `just` for everything: `just` lists recipes; `just fmt` before committing; `just ci` must pass (it is exactly what CI runs).
- Root `justfile` only delegates: recipe logic goes in `scripts/just/<area>.just`, shell scripts in `scripts/bash/`. See `docs/development.md`.
- Config files stay comment-free; rationale goes in `docs/`.
- Narrower loops: `just lint`, `just test [filter]`, `just check-wasm`.
- Stable toolchain only (pinned in `rust-toolchain.toml`).
- Lints are strict (clippy pedantic, `-D warnings`, `unsafe_code` denied). Suppress with `#[expect(lint, reason = "...")]`, never bare `#[allow]`.
- New crates go in `crates/`, inherit `[workspace.package]`, and set `[lints] workspace = true`.
- New format handlers must meet `docs/handler-checklist.md`.
- The docs are living: if you find a design point wrong, say so and update the doc in the same change.
