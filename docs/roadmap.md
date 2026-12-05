# Roadmap

## Milestones (suggested)

- **M0:** core traits, representations, binary/categorised metadata + unified anonymisation/stripping design, registry, graph, error type, CI gates and the test harness. *(Complete. M1 data formats are next.)*
- **M1:** data formats (JSON, YAML, TOML, BSON, CBOR, MessagePack, CSV, plist, NBT). Cheapest, and good for proving the architecture.
- **M2:** images, including HDR, animation and colour-space handling.
- **M3:** audio (PCM chunks, symbolic MIDI and the synth adapter).
- **M4:** archives and compression.
- **M5:** documents (Typst, Markdown, HTML, DOCX, XLSX, PDF write and text extraction).
- **M6:** fonts, 3D, code (WAT), then the long tail of game and niche formats written from specs, then cross-medium adapters.
- **Later:** video (AV1 via `rav1e`/`rav1d` without assembly, plus MP4/MKV muxing), PDF rasterisation, lossy codec gaps.

## Expected coverage

With only permissive, pure-Rust, WASM-clean crates: roughly **100-130 formats**, including ones we write ourselves, versus the reference's 212 static plus dynamic. Estimate, not a measurement.

## Known gaps

No clean permissive pure-Rust option found for: lossy WebP encoding, MP3 encoding, Ogg Vorbis encoding, Opus, H.264, VP8/VP9, video in general (AV1 pending), pandoc-class document conversion (LaTeX, RST, org, DocBook, MediaWiki), PDF rasterisation, speech synthesis, ImageMagick's long tail (~100+ exotic raster formats), and the game or niche formats (write each from its spec).
