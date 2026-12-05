# Tradux design docs

**Tradux** (from Latin *traducere*, "to lead across", the root of "translate") is a Rust library that converts between a very large number of file formats. These docs started as a project handoff brief written on 2026-12-05 from a design discussion. Anything marked "from memory" or "verify" is unconfirmed.

> **Living docs.** **Everything here can change**: architecture, representations, feature layout, crate choices, milestones, names and test strategy. Treat it as the current best direction, not a frozen spec. If something turns out to be wrong, unworkable or worse than an alternative, say so, propose the change with the reason, and update the relevant doc. The one firm requirement is that the async runtime is **tokio** ([async-and-threading.md](async-and-threading.md#tokio-required)).

## Contents

| Doc | Covers |
|---|---|
| [requirements.md](requirements.md) | Goal and hard requirements |
| [licensing.md](licensing.md) | GPL reference boundary (clean-room rules) and dependency licence policy. **Read first.** |
| [architecture.md](architecture.md) | Hub-and-spoke design, universal representations, trait sketch |
| [async-and-threading.md](async-and-threading.md) | Streaming, sync codecs vs async orchestration, tokio, multithreading and web workers |
| [features.md](features.md) | Cargo feature rules and workspace layout |
| [dependencies.md](dependencies.md) | Verified crate shortlist, excluded and unresolved crates, WASM gotchas |
| [handler-checklist.md](handler-checklist.md) | Per-handler definition of done |
| [testing.md](testing.md) | Test suite (round-trip matrix etc.) and CI gates |
| [development.md](development.md) | Toolchain, `just` recipes, lints, build profiles, WASM setup |
| [roadmap.md](roadmap.md) | Milestones, expected coverage, known gaps |
| [reference-project.md](reference-project.md) | What the GPL reference project does (orientation only) |
| [decisions.md](decisions.md) | Open and settled decisions |

## Name status

- The bare crate name `tradux` was free on crates.io on 2026-12-05; `tradux-core` and `tradux-cli` were also free on 2026-12-05 (re-checked during scaffolding).
- Repository: https://github.com/kogical/tradux.
- Other sub-crate names (`tradux-png` and so on), domains and trademarks have **not** been checked.

## Sources

- Reference site: https://p2r3.github.io/convert/
- Reference repo (GPL-2.0-or-later, read for ideas only, never copy code): https://github.com/p2r3/convert
- Crate licences and versions: crates.io registry API, queried 2026-12-05.
- WASM compile results: local `cargo check --target wasm32-unknown-unknown` runs on 2026-12-05 (checks only that the crates build).
- Tokio WASM support: `tokio/src/lib.rs` crate docs on `master`, read 2026-12-05.
- getrandom WASM support: getrandom 0.4.3 README, read 2026-12-05.
- cargo-deny config format: `deny.template.toml` on cargo-deny `main`, read 2026-12-05.
