# Decisions

## Open

1. ~~Split decoder and encoder features, or one feature per format~~ **Decided: hybrid per-format features** (`<format>` enables both decode and encode, with optional `<format>-decode` / `<format>-encode` split where decode and encode pull distinct heavy dependencies; see [features.md](features.md#open-decision-split-parser-and-writer)).
2. ~~Whether to allow MPL-2.0 dependencies~~ **Decided: allowed per crate**, unmodified, behind format features, approved one by one in `.deny.toml` ([licensing.md](licensing.md#dependency-licence-policy)).
3. ~~Image representation~~ **Decided: typed `PixelData` enum (`U8`, `U16`, `F32`)** with `SampleType`, `ChannelLayout`, `ColorSpace`, `AlphaMode`, EXIF `Orientation`, and `frames: Vec<ImageFrame>`. Palette and CMYK inputs convert into `ChannelLayout` + `ColorSpace` on decode; layered formats flatten on decode unless a dedicated layered representation is added later.
4. ~~Threading strategy on WASM~~ **Decided: web workers** ([async-and-threading.md](async-and-threading.md#multithreading)). Open detail: the exact worker-pool abstraction and message format.
5. Whether to offer an optional native-only feature set with C-backed crates for lossy WebP, MP3, Opus and so on.
6. ~~Crate and project name~~ **Decided: Tradux.** GitHub repo: https://github.com/kogical/tradux. Still to check: sub-crate names (beyond `tradux-core`/`tradux-cli`, free on 2026-12-05), domain, trademark.
7. ~~Workspace layout: one handler crate per format or per family~~ **Decided: one handler crate per media family** (`tradux-data`, `tradux-image`, `tradux-audio`, `tradux-archive`, `tradux-document`, `tradux-font`, `tradux-mesh`, `tradux-code`), each exposing one Cargo feature per format (never paired features).
8. ~~Metadata anonymisation API shape~~ **Decided: `ConversionOptions::with_anonymize(AnonymizePolicy)`** applied as a built-in stage before encoding (plus `Media::anonymize` for direct use), with presets `none`, `all` (preserves rendering-critical `ColorProfile` and `Orientation`), `all_strict`, `pii` (strips `Pii` and `Opaque`), and `sizing`, and key-level overrides where `keep_key` > `strip_key` > category rules.

## Settled

- **Async runtime: tokio.** Firm requirement, not open for change.
- **Licence: MIT OR Apache-2.0.**
- **MPL-2.0 dependencies: per-crate exceptions only** (see open decision 2 and [licensing.md](licensing.md)).
- **WASM parallelism: web workers**, no shared-memory threads.
- **Toolchain: pinned stable** (`rust-toolchain.toml`), edition 2024, resolver 3. Nightly is not needed: no `build-std`, and only stable rustfmt options are used. Revisit only if a concrete need appears.
- **Task runner: `just`.** All checks are `justfile` recipes; CI calls the same recipes.
- **`unsafe_code` is denied workspace-wide.** A crate that needs `unsafe` must justify it, allow it locally, and document every block (`undocumented_unsafe_blocks`).
- **Universal representations in `tradux-core`:** `DataValue`, `Image` (typed `PixelData::{U8, U16, F32}`), `Audio` (planar `f32` PCM), `SymbolicAudio` (MIDI), `Archive`, `Document` (semantic AST), `Spreadsheet`, `FixedDocument`, `Font`, `Mesh3d`, `Code`, and `Opaque` (`Medium::Other`), all `#[non_exhaustive]`.
- **Workspace layout:** one handler crate per media family, with per-format Cargo features (and optional `-decode`/`-encode` splits where dependencies diverge).
