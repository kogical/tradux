# Decisions

## Open

1. Whether to offer an optional native-only feature set with C-backed crates for lossy WebP, MP3, Opus, AVIF, and video.
2. Exact web-worker pool abstraction and message format for WASM parallelism (see [async-and-threading.md](async-and-threading.md#multithreading)).
3. Sub-crate name reservation on crates.io (beyond `tradux-core`/`tradux-cli`), domain, and trademark.

## Settled

- **Async runtime: tokio.** Firm requirement, not open for change. Codec crates stay synchronous and tokio-free.
- **Licence: MIT OR Apache-2.0.**
- **MPL-2.0 dependencies: per-crate exceptions only** (unmodified, behind format features, approved one by one in `.deny.toml`; currently `symphonia*` for MP3/AAC/ALAC/CAF decode — see [licensing.md](licensing.md)).
- **WASM parallelism: web workers**, no shared-memory threads.
- **Toolchain: pinned stable** (`rust-toolchain.toml`), edition 2024, resolver 3. Nightly is not needed: no `build-std`, and only stable rustfmt options are used.
- **Task runner: `just`.** All checks are `justfile` recipes; CI calls the same recipes.
- **`unsafe_code` is denied workspace-wide.** A crate that needs `unsafe` must justify it, allow it locally, and document every block (`undocumented_unsafe_blocks`).
- **Universal representations in `tradux-core`:** `DataValue`, `Image` (typed `PixelData::{U8, U16, F32}`), `Audio` (planar `f32` PCM), `SymbolicAudio` (MIDI), `Archive`, `Document` (semantic AST), `Spreadsheet`, `FixedDocument`, `Font`, `Mesh3d`, `Code`, and `Opaque` (`Medium::Other`), all `#[non_exhaustive]`.
- **Workspace layout:** one handler crate per media family (`tradux-data`, `tradux-images`, `tradux-audio`, `tradux-archives`, `tradux-documents`, `tradux-fonts`, `tradux-models3d`, `tradux-code`, `tradux-niche`, plus `tradux-adapters`).
- **Feature granularity and crates.io 300-feature cap:** every handler crate exposes `<fmt>-decode`, `<fmt>-encode`, and `<fmt>` (omitting `-encode` for decode-only formats). The `tradux` facade exposes one `<fmt>` feature per format plus adapter and group features (122 total features, leaving 178 features of headroom under crates.io's 300-feature cap; see [features.md](features.md)).
- **Metadata anonymisation API:** `ConversionOptions::with_anonymize(AnonymizePolicy)` applied as a built-in stage before encoding (plus `Media::anonymize` for direct use), with presets `none`, `all` (preserves rendering-critical `ColorProfile` and `Orientation`), `all_strict`, `pii` (strips `Pii` and `Opaque`), and `sizing`, and key-level overrides where `keep_key` > `strip_key` > category rules.
- **Crate name and repository:** Tradux (<https://github.com/kogical/tradux>).
