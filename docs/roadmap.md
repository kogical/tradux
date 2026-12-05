# Roadmap

## Milestones

- **M0:** core traits, representations, binary/categorised metadata + unified anonymisation/stripping design, registry, graph, error type, CI gates and the test harness. *(Complete.)*
- **M1:** structured data formats — `tradux-data` (**9 formats**: JSON, YAML, TOML, BSON, CBOR, MessagePack, CSV, plist, NBT). *(Complete.)*
- **M2:** images, including HDR, animation, SVG rasterisation, and colour-space handling — `tradux-images` (**17 formats**: PNG, JPEG, GIF, WebP, TIFF, BMP, TGA, PNM, Farbfeld, QOI, ICO, ICNS, DDS, OpenEXR, JXL decode, PSD decode, SVG decode). *(Complete; AVIF remains in Later while pure-Rust `rav1d`/`rav1e` without C/assembly deps mature.)*
- **M3:** audio, symbolic MIDI, and SoundFont synthesis — `tradux-audio` (**11 formats + `midi-synth` adapter**: WAV, FLAC, AIFF, AU, PCM, MIDI, plus Ogg Vorbis, MP3, AAC, ALAC, and CAF decode). *(Complete.)*
- **M4:** archives and compression — `tradux-archives` (**18 formats**: TAR, TAR.GZ, TAR.BZ2, TAR.XZ, TAR.ZST, ZIP, 7z, LZH decode, CPIO, AR, Gzip, Zlib, Bzip2, XZ, LZMA, Zstd, Brotli, LZ4). *(Complete.)*
- **M5:** documents, spreadsheets, and PDF — `tradux-documents` (**12 formats + `Document <-> FixedDocument` adapters**: Markdown, HTML, Typst, DOCX, EPUB, TXT, RTF, SRT, VTT, XLSX, ODS, PDF). *(Complete.)*
- **M6:** fonts, 3D meshes, code, niche spec formats, and cross-medium adapters — `tradux-fonts` (**5 formats**: TTF, OTF, WOFF, WOFF2, BDF), `tradux-models3d` (**6 formats**: OBJ, STL, PLY, glTF, GLB, OFF), `tradux-code` (**2 formats**: WAT, WASM), `tradux-niche` (**9 formats**: VOX, INI, Java properties, dotenv, Bencode, S-Expressions, XBM, Intel HEX, Motorola S-record), and `tradux-adapters` (**9 cross-medium adapters**). *(Complete.)*
- **Later:** Fluent typestate & builder API (`Tradux::convert()` + one-shot `tradux::convert()`, compile-time-checked `Pipeline<M>` chains with typed codec markers & per-codec options, inline `.map(|media| ...)` transform closures, `Anonymize` builder / `.anonymize(|a| ...)` config closures, pure-Rust tuple stages `tradux::run(&bytes, (A, B, C))` with `rustfmt`-friendly `pipeline![A, B, C]` and `convert!(&bytes, [A, B, C])` macros desugaring down to the typed tuple/pipeline layer, `.plan()`, `.execute().await` / `.execute_sync()`, and reusable `.run(...)` / `.run_io(...)`), AVIF & video (AV1 via `rav1e`/`rav1d` without C/assembly deps, plus MP4/MKV muxing), PDF rasterisation, lossy audio/image encoder gaps, bounded-memory streaming pipelines (chunked `Audio` PCM, entry-by-entry `Archive` & single-stream compression, and streaming `AsyncRead`/`AsyncWrite` without full buffering), web-worker pool runtime, CLI crate (`tradux-cli`), external-oracle validation in CI (verifying generated outputs—especially self-written encode/decode pairs like `aiff`, `au`, `cpio`, `ar`, `docx`, `epub`, `ods`, `rtf`, `srt`, `vtt`, `bdf`, `off`, `vox`, `xbm`, `ihex`, `srec`—against real third-party tools such as `ffmpeg`, ImageMagick, `qpdf`/`pdftotext`, LibreOffice, `bsdtar`/`unzip`/`7z`, GNU `cpio`/`ar`, and `wasm-tools`), and headless WASM runtime test execution (`wasm-bindgen-test` / `wasmtime`).

## Current coverage

M1–M6 deliver **89 pure-Rust, WASM-clean formats** across 9 handler crates plus **12 cross-medium adapters** (`midi-synth` in `tradux-audio`, `Document <-> FixedDocument` in `tradux-documents`, and 9 adapters in `tradux-adapters`), all wired into the `tradux` facade with zero C dependencies.

## Known gaps

No clean permissive pure-Rust option found yet for: AVIF (blocked by `rav1d`/`rav1e` C/assembly deps), lossy WebP encoding, MP3 encoding, Ogg Vorbis encoding, Opus, H.264, VP8/VP9, video in general, pandoc-class document conversion (LaTeX, RST, org, DocBook, MediaWiki), PDF rasterisation, speech synthesis, and ImageMagick's long tail (~100+ exotic raster formats).
