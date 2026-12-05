<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="assets/brand/tradux-logotype-dark.svg">
    <source media="(prefers-color-scheme: light)" srcset="assets/brand/tradux-logotype-light.svg">
    <img alt="Tradux" src="assets/brand/tradux-logotype-light.svg" width="360">
  </picture>
</p>

<p align="center">
  Convert between a very large number of file formats, in pure Rust.
</p>

**Tradux** (from Latin *traducere*, "to lead across", the root of "translate") is a library crate in the spirit of [Convert to it](https://p2r3.github.io/convert/), but:

- **native and multithreaded** where possible (tokio + rayon), with **web workers** on the web,
- **compiles cleanly to WebAssembly** (`wasm32-unknown-unknown`) and links into a website,
- **pure Rust: no C dependencies**, enforced in CI,
- **every format behind a Cargo feature**, with group features (`data`, `images`, `audio`, `archives`, `documents`, `fonts`, `models3d`, `code`, `niche`, `adapters`, `full`),
- **hub-and-spoke**: each format decodes to and encodes from a universal representation, and a cost-weighted graph picks the conversion path—including cross-medium hops (e.g., `midi -> wav -> png`, `tar -> json -> markdown -> pdf`, `ttf -> png`),
- **built-in metadata anonymisation**: strip PII or non-rendering metadata cleanly before encoding via `ConversionOptions::with_anonymize(AnonymizePolicy::...)`.

> **Status: Alpha (M1–M6 complete — 89 formats + 9 cross-medium adapters).** APIs are still evolving and subject to breaking changes before `0.1.0`. The design is a living document in [`docs/`](docs/README.md).

## Quick start

Enable only the formats (or format groups) you need in `Cargo.toml`:

```toml
[dependencies]
tradux = { version = "0.0.0", features = ["json", "yaml", "png", "webp"] }
```

```rust,no_run
use tradux::{AnonymizePolicy, ConversionOptions, Tradux};

fn main() -> tradux::Result<()> {
    let tradux = Tradux::new();

    // Structured data: JSON -> YAML
    let (yaml, _report) = tradux.convert_bytes("json", "yaml", br#"{"hello":"world"}"#)?;

    // Images with PII metadata stripped: PNG -> WebP
    let options = ConversionOptions::new().with_anonymize(AnonymizePolicy::pii());
    let (_webp, _report) = tradux.convert_bytes_with_options("png", "webp", &[], &options)?;

    let _ = yaml;
    Ok(())
}
```

For async I/O, use `tradux.convert("json", "yaml", reader, writer).await` with any `tokio::io::AsyncRead` / `AsyncWrite`.

## Supported format families

| Group feature | Crate | Count | Formats |
|---|---|---|---|
| `data` | [`tradux-data`](crates/tradux-data) | 9 | `json`, `yaml`, `toml`, `bson`, `cbor`, `msgpack`, `csv`, `plist`, `nbt` |
| `images` | [`tradux-images`](crates/tradux-images) | 17 | `png`, `jpeg`, `gif`, `webp`, `tiff`, `bmp`, `tga`, `pnm`, `farbfeld`, `qoi`, `ico`, `icns`, `dds`, `exr`, `jxl` *(decode)*, `psd` *(decode)*, `svg` *(decode)* |
| `audio` | [`tradux-audio`](crates/tradux-audio) | 11 + synth | `wav`, `flac`, `aiff`, `au`, `pcm`, `midi`, `ogg` *(decode)*, `mp3` *(decode)*, `aac` *(decode)*, `alac` *(decode)*, `caf` *(decode)*, plus `midi-synth` |
| `archives` | [`tradux-archives`](crates/tradux-archives) | 18 | `tar`, `tar-gz`, `tar-bz2`, `tar-xz`, `tar-zst`, `zip`, `7z`, `lzh` *(decode)*, `cpio`, `ar`, `gzip`, `zlib`, `bzip2`, `xz`, `lzma`, `zstd`, `brotli`, `lz4` |
| `documents` | [`tradux-documents`](crates/tradux-documents) | 12 | `markdown`, `html`, `typst`, `docx`, `epub`, `txt`, `rtf`, `srt`, `vtt`, `xlsx`, `ods`, `pdf` (plus `Document <-> FixedDocument` adapters) |
| `fonts` | [`tradux-fonts`](crates/tradux-fonts) | 5 | `ttf`, `otf`, `woff`, `woff2`, `bdf` |
| `models3d` | [`tradux-models3d`](crates/tradux-models3d) | 6 | `obj`, `stl`, `ply`, `gltf`, `glb`, `off` |
| `code` | [`tradux-code`](crates/tradux-code) | 2 | `wat`, `wasm` |
| `niche` | [`tradux-niche`](crates/tradux-niche) | 9 | `vox`, `ini`, `properties`, `dotenv`, `bencode`, `sexp`, `xbm`, `ihex`, `srec` |
| `adapters` | [`tradux-adapters`](crates/tradux-adapters) | 9 adapters | `data-spreadsheet` (bidirectional), `data-document`, `spreadsheet-document`, `archive-data`, `audio-image`, `font-image`, `image-document`, `code-document` |

Enable everything with `features = ["full"]`. See [docs/features.md](docs/features.md) for per-format and sub-crate `-decode`/`-encode` feature granularity.

## Workspace

| Crate | Purpose |
|---|---|
| [`tradux`](crates/tradux) | Facade: features, re-exports, tokio async API |
| [`tradux-core`](crates/tradux-core) | Traits, representations, metadata/anonymisation, registry, conversion graph |
| [`tradux-data`](crates/tradux-data) | Structured data codecs (M1) |
| [`tradux-images`](crates/tradux-images) | Raster, HDR, animated, and SVG image codecs (M2) |
| [`tradux-audio`](crates/tradux-audio) | Audio codecs, MIDI, and SoundFont synth adapter (M3) |
| [`tradux-archives`](crates/tradux-archives) | Archive and single-stream compression codecs (M4) |
| [`tradux-documents`](crates/tradux-documents) | Document, spreadsheet, and PDF codecs + adapters (M5) |
| [`tradux-fonts`](crates/tradux-fonts) | Font codecs (M6) |
| [`tradux-models3d`](crates/tradux-models3d) | 3D mesh codecs (M6) |
| [`tradux-code`](crates/tradux-code) | WebAssembly text/binary codecs (M6) |
| [`tradux-niche`](crates/tradux-niche) | Spec-implemented niche & retro formats (M6) |
| [`tradux-adapters`](crates/tradux-adapters) | Cross-medium conversion adapters (M6) |
| [`tradux-test-harness`](crates/tradux-test-harness) | Round-trip matrix, differential, and property test harness |

## Development

Requires [`rustup`](https://rustup.rs) and [`just`](https://github.com/casey/just).

```sh
just setup   # install cargo-deny, cargo-hack, cargo-nextest, taplo, typos
just ci      # every CI gate, locally
just         # list all recipes
```

See [docs/development.md](docs/development.md). Contributors and AI agents: read [AGENTS.md](AGENTS.md) and [docs/licensing.md](docs/licensing.md) first.

## License

Licensed under either of

- Apache License, Version 2.0 ([LICENSE-APACHE](LICENSE-APACHE) or <https://www.apache.org/licenses/LICENSE-2.0>)
- MIT license ([LICENSE-MIT](LICENSE-MIT) or <https://opensource.org/licenses/MIT>)

at your option.

Tradux itself has no copyleft dependencies. Optional audio decode features (`mp3`, `aac`, `alac`, `caf`) pull in `symphonia` (MPL-2.0, file-level copyleft, used unmodified, approved per-crate in `.deny.toml`; see [docs/licensing.md](docs/licensing.md)).

Unless you explicitly state otherwise, any contribution intentionally submitted for inclusion in the work by you, as defined in the Apache-2.0 license, shall be dual licensed as above, without any additional terms or conditions.
