# Decisions

## Open

1. Split decoder and encoder features, or one feature per format (recommended hybrid in [features.md](features.md#open-decision-split-parser-and-writer)).
2. ~~Whether to allow MPL-2.0 dependencies~~ **Decided: allowed per crate**, unmodified, behind format features, approved one by one in `.deny.toml` ([licensing.md](licensing.md#dependency-licence-policy)).
3. Image representation: enum of sample types (recommended) versus a single f32 RGBA format; how to treat palette, CMYK and layered images.
4. ~~Threading strategy on WASM~~ **Decided: web workers** ([async-and-threading.md](async-and-threading.md#multithreading)). Open detail: the exact worker-pool abstraction and message format.
5. Whether to offer an optional native-only feature set with C-backed crates for lossy WebP, MP3, Opus and so on.
6. ~~Crate and project name~~ **Decided: Tradux.** GitHub repo: https://github.com/kogical/tradux. Still to check: sub-crate names (beyond `tradux-core`/`tradux-cli`, free on 2026-12-05), domain, trademark.
7. Workspace layout: one handler crate per format or per family.

## Settled

- **Async runtime: tokio.** Firm requirement, not open for change.
- **Licence: MIT OR Apache-2.0.**
- **MPL-2.0 dependencies: per-crate exceptions only** (see open decision 2 and [licensing.md](licensing.md)).
- **WASM parallelism: web workers**, no shared-memory threads.
- **Toolchain: pinned stable** (`rust-toolchain.toml`), edition 2024, resolver 3. Nightly is not needed: no `build-std`, and only stable rustfmt options are used. Revisit only if a concrete need appears.
- **Task runner: `just`.** All checks are `justfile` recipes; CI calls the same recipes.
- **`unsafe_code` is denied workspace-wide.** A crate that needs `unsafe` must justify it, allow it locally, and document every block (`undocumented_unsafe_blocks`).
