# Dependencies: active crates and exclusions

Licence policy: [licensing.md](licensing.md). Every dependency must pass `just deny` and `just no-c-deps` on `wasm32-unknown-unknown`.

## Active pure-Rust, WASM-clean dependencies (M1–M6)

All crates below are in active use across the workspace, pass `just check-features` on `wasm32-unknown-unknown`, and have zero C or assembly build dependencies:

- **Core & Facade:** `tokio` 1.54 (`rt`, `sync`, `macros`, `io-util`; facade only), `thiserror` 2
- **Data (`tradux-data`):** `serde_json` 1.0 (`preserve_order`), `yaml-rust2` 0.13 (replaced deprecated `serde_yaml`), `toml` 1.2 (`preserve_order`), `bson` 3.1, `ciborium` 0.2, `rmp-serde` 1.3, `csv` 1.4, `plist` 1.10 (`default-features = false`), `fastnbt` 2.6
- **Images (`tradux-images`):** `png` 0.18.1, `image` 0.25.10 (`default-features = false`, per-format features for JPEG/BMP/TGA/PNM/Farbfeld), `gif` 0.14.2, `image-webp` 0.2.5 (lossless encode), `tiff` 0.11.3, `qoi` 0.4.1, `ico` 0.6.0, `icns` 0.5.0, `ddsfile` 0.6.0, `exr` 1.74.3, `jxl-oxide` 0.12.6 (`default-features = false`, decode only), `psd` 0.3.5 (decode only), `resvg` / `usvg` 0.50.0 + `tiny-skia` 0.12.0 (SVG rasterisation)
- **Audio (`tradux-audio`):** `hound` 3.5.1, `claxon` 0.4.3 (FLAC decode), `flacenc` 0.5.1 (`default-features = false`, FLAC encode), `lewton` 0.10.2 (Ogg Vorbis decode), `symphonia` 0.6.1 (MPL-2.0, per-crate exception in `.deny.toml`; MP3, AAC, ALAC, CAF decode), `midly` 0.5.3 (Unlicense, MIDI decode), `rustysynth` 1.3.8 (SoundFont MIDI synth); AIFF, AU, PCM, and MIDI encode are spec-implemented with zero extra dependencies
- **Archives (`tradux-archives`):** `tar` 0.4.46, `zip` 9.9.0 (`default-features = false`, pure-Rust `deflate-flate2-zlib-rs`, `bzip2`, `lzma`, `xz`, `ppmd`, `deflate64`), `sevenz-rust2` 0.27.0 (`default-features = false`, `bzip2`, `compress`, `ppmd`, `util`), `delharc` 0.8.0 (LZH decode), `flate2` 1.1.11, `bzip2` 0.6.1 (pure-Rust `libbz2-rs-sys`), `lzma-rs` 0.3.0, `ruzstd` 0.9.1, `brotli` 9.1.5, `lz4_flex` 0.14.2; CPIO and AR are spec-implemented
- **Documents (`tradux-documents`):** `pulldown-cmark` 0.13.6, `tl` 0.7.8 (lightweight pure-Rust HTML parser), `typst-syntax` 0.15.1, `quick-xml` 0.42.0, `zip` 9.9.0, `calamine` 0.39.0 (XLSX/ODS decode), `rust_xlsxwriter` 0.105.0 (XLSX encode), `lopdf` 0.48.0 (`wasm_js`, PDF decode), `pdf-writer` 0.15.0 (PDF encode); TXT, RTF, SRT, VTT, and HTML/Markdown/Typst/DOCX/EPUB/ODS writers are spec-implemented
- **Fonts (`tradux-fonts`):** `read-fonts` 0.47, `wuff` 0.2.10 (WOFF/WOFF2 decode), `flate2` 1.1.11 (`rust_backend`, WOFF encode), `ttf2woff2` 0.14.1 (`default-features = false`, WOFF2 encode); BDF decode is spec-implemented
- **3D Models (`tradux-models3d`):** `tobj` 4.0.5 (`default-features = false`), `stl_io` 0.11.1, `ply-rs` 0.1.3, `gltf` 1.4.1 (`default-features = false`, `utils`, `names`); OFF and OBJ/glTF/GLB encoders are spec-implemented
- **Code (`tradux-code`):** `wat` 1.264.0, `wasmprinter` 0.264.0 (Apache-2.0 WITH LLVM-exception)
- **Niche (`tradux-niche`):** zero external dependencies (all 9 formats implemented directly from public specs)
- **Cross-medium adapters (`tradux-adapters`):** `fontdue` 0.9.5 (for `font-image` specimen rasterisation); all other 8 adapters have zero external dependencies

## Excluded or deferred

- **C-backed (excluded):** `webp`, `opus`, `minimp3`, `vpx`, `webm`, `openh264`, `xz2`, `zstd`, `woff`, `allsorts` (via zlib), `rusqlite`, `imagequant` (GPL), `epub` (GPL), `mupdf` (AGPL).
- **C/assembly in default features (deferred to Later):** `rav1e`, `rav1d`, `ravif` (AVIF / AV1 video), `comrak` (`onig`).
- **Needs external runtime binary:** `pdfium-render` (requires external `pdfium` shared library).
- **Deprecated / superseded:** `serde_yaml` (replaced by `yaml-rust2`), `sevenz-rust` (replaced by maintained `sevenz-rust2`).

## WASM gotcha: `getrandom`

Most crates need `getrandom`'s WASM support configured in the **final binary crate** (and in tests), not in libraries:

- `getrandom` 0.2: feature `js`.
- `getrandom` 0.3: feature `wasm_js` **plus** `--cfg getrandom_backend="wasm_js"` in rustflags.
- `getrandom` 0.4: feature `wasm_js` only (the cfg flag is no longer required).

The repo's `.cargo/config.toml` sets the 0.3 cfg flag for `wasm32-unknown-unknown`. A `RUSTFLAGS` environment variable *replaces* config rustflags rather than merging, so if you set `RUSTFLAGS`, include `--cfg getrandom_backend="wasm_js"` yourself.
