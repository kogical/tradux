# Dependencies: verified shortlist and exclusions

Licence policy: [licensing.md](licensing.md). Every new dependency must pass `just deny` and `just no-c-deps`.

## Compile-tested: `wasm32-unknown-unknown`, no C or assembly build dependency

Tested on 2026-12-05 with `cargo check --target wasm32-unknown-unknown` using default features, plus a dependency-tree scan for C build crates. This proves it **builds**, not that every feature works at runtime. Licences were read from the crates.io registry.

- **Images:** `image` 0.25.10, `png` 0.18.1, `gif` 0.14.2, `tiff` 0.11.3, `image-webp` 0.2.5 (lossless encode only), `jxl-oxide` 0.12.6 (decode only), `exr` 1.74.3, `ddsfile` 0.6.0, `ico` 0.6.0, `icns` 0.5.0, `psd` 0.3.5 (read only), `qoi` 0.4.1, `bmp` 0.5.0, `zune-image` 0.5.0, `zune-jpeg` 0.5.15, `fast_image_resize` 6.2.0, `resvg`/`usvg` 0.50.0, `tiny-skia` 0.12.0
- **Audio:** `symphonia` 0.6.1 (MPL-2.0; decoders, MP3 and AAC are decode only), `hound` 3.5.1, `claxon` 0.4.3 (decode), `flacenc` 0.5.1 (encode), `lewton` 0.10.2 (Vorbis decode), `ogg` 0.9.2, `midly` 0.5.3 (Unlicense), `rustysynth` 1.3.8 (SoundFont MIDI synth)
- **Video containers only:** `mp4` 0.14.0, `matroska-demuxer` 0.8.1 (demux only)
- **Documents:** `typst` 0.15.1 (Apache-2.0), `pulldown-cmark` 0.13.6, `html5ever` 0.40.1, `pdf` 0.10.0, `pdf-writer` 0.15.0, `printpdf` 0.13.1, `docx-rs` 0.4.22, `calamine` 0.39.0, `rust_xlsxwriter` 0.105.0, `quick-xml` 0.42.0
- **Compression and archives:** `tar` 0.4.46, `flate2` 1.1.11, `miniz_oxide` 0.9.1, `bzip2` 0.6.1 (uses pure-Rust `libbz2-rs-sys`), `lzma-rs` 0.3.0, `ruzstd` 0.9.1, `brotli` 9.1.5, `lz4_flex` 0.14.2, `sevenz-rust` 0.6.1, `delharc` 0.8.0 (LZH)
- **Data:** `serde_json` 1.0.154, `serde_yaml` 0.9.34 (deprecated, find a successor), `toml` 1.2.3, `bson` 3.1.0, `ciborium` 0.2.2, `rmp-serde` 1.3.1, `csv` 1.4.0, `plist` 1.10.5, `fastnbt` 2.6.3, `encoding_rs` 0.8.44
- **Fonts, 3D, code:** `ttf-parser` 0.25.1, `read-fonts` 0.47.0, `write-fonts` 0.56.0, `fontdue` 0.9.5, `gltf` 1.4.1, `tobj` 4.0.5, `stl_io` 0.11.1, `ply-rs` 0.1.3, `wat`/`wasmprinter` (Apache-2.0 with LLVM exception)

## Excluded or unresolved

- **C-backed (excluded by default):** `webp`, `opus`, `minimp3`, `vpx`, `webm`, `openh264` (also needs Cisco's binary for the patent grant), `xz2`, `zstd`, `woff`, `allsorts` (via zlib), `rusqlite` (via `sqlite-wasm-rs`, compiled C). These may be allowed in an optional native-only feature, never in the default or WASM set (open decision 5).
- **Optional C or assembly in default features; retest with `default-features = false`:** `rav1e`, `rav1d`, `ravif` (nasm assembly), `zip` (zstd-sys), `comrak` (onig). Not yet tested.
- **Failed only on a test-harness gap (`getrandom` 0.4 not configured), retest:** `lopdf`, `epub-builder`.
- **Compiled but unconfirmed:** `jpeg2k` showed no `-sys` crate, but what actually does the decoding was not checked.
- **Compiles but needs an external binary at runtime:** `pdfium-render` (needs a pdfium module), so it is not self-contained.

## WASM gotcha: getrandom

Most crates need `getrandom`'s WASM support configured in the **final binary crate** (and in tests), not in libraries:

- getrandom 0.2: feature `js`.
- getrandom 0.3: feature `wasm_js` **plus** `--cfg getrandom_backend="wasm_js"` in rustflags (e.g. `RUSTFLAGS='--cfg getrandom_backend="wasm_js"'`).
- getrandom 0.4: feature `wasm_js` only (verified against the 0.4.3 README on 2026-12-05; the cfg flag is no longer required). The README strongly recommends **not** enabling `wasm_js` in libraries, except for tests or crates that already depend on `wasm-bindgen`/`js-sys` unconditionally on unknown WASM targets.

The repo's `.cargo/config.toml` sets the 0.3 cfg flag for `wasm32-unknown-unknown`. A `RUSTFLAGS` environment variable *replaces* config rustflags rather than merging, so if you set `RUSTFLAGS`, include `--cfg getrandom_backend="wasm_js"` yourself.
