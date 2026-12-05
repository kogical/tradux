# Cargo features and workspace layout

## Rules

- **Never pair features** such as `png-jpeg`. N formats would need N×(N−1) features (100 formats is 9,900), and crates.io caps a crate at 300 features. Pairs also duplicate code. Pairs fall out of the graph.
- One feature per **format**, lowercase: `png`, `jpeg`, `flac`, `zip`.
- **Group features:** `data`, `images`, `audio`, `archives`, `documents`, `fonts`, `models3d`, `code`, `niche`, `adapters`, `full`.
- **Policy features:** `wasm-safe` (the default pure-Rust set), `parallel`.
- **Fast paths** (for example lossless JPEG recompression to JPEG XL) are extra graph edges registered by a handler, not features.
- Cargo features are **additive and unified** across the whole dependency tree. Do not use features to switch behaviour.

## Decoder / encoder split and crates.io's 300-feature cap

Every handler crate (`tradux-data`, `tradux-images`, `tradux-audio`, `tradux-archives`, `tradux-documents`, `tradux-fonts`, `tradux-models3d`, `tradux-code`, `tradux-niche`) exposes `<fmt>-decode`, `<fmt>-encode`, and `<fmt>` (omitting `-encode` for decode-only formats such as `jxl`, `psd`, `svg`, `ogg`, `mp3`, `aac`, `alac`, `caf`, and `lzh`).

On the `tradux` facade crate, exposing all three features per format across 89 formats plus adapters and groups would already consume 281 of crates.io's 300-feature limit, leaving room for only ~6 more formats. Therefore:

- The **`tradux` facade** exposes one feature per format (`<fmt>`), one feature per adapter (`midi-synth`, `data-spreadsheet`, `data-document`, `spreadsheet-document`, `archive-data`, `audio-image`, `font-image`, `image-document`, `code-document`), the 10 group features, `full`, `default`, `wasm-safe`, `parallel`, and the 10 optional handler-crate features (**122 features total**, leaving 178 features of headroom under crates.io's 300-feature cap).
- Callers that need decode-only or encode-only builds can depend directly on the relevant handler crate (for example `tradux-images = { version = "...", features = ["png-decode"] }`) and register its codecs into a [`Registry`].

## Workspace layout

One handler crate per media family, plus `tradux-core`, `tradux-adapters`, `tradux-test-harness`, and the `tradux` facade:

```
crates/tradux-core/          traits, representations, metadata/anonymisation, registry, graph, errors (no tokio)
crates/tradux/               facade: features, re-exports, default_registry(), tokio async API
crates/tradux-data/          M1: 9 structured data formats
crates/tradux-images/        M2: 17 image formats (raster, HDR, animated, SVG)
crates/tradux-audio/         M3: 11 audio/MIDI formats + midi-synth adapter
crates/tradux-archives/      M4: 18 archive and single-stream compression formats
crates/tradux-documents/     M5: 12 document, spreadsheet, and PDF formats + PDF<->Document adapters
crates/tradux-fonts/         M6: 5 font formats
crates/tradux-models3d/      M6: 6 3D mesh formats
crates/tradux-code/          M6: 2 code formats (WAT, WASM)
crates/tradux-niche/         M6: 9 spec-implemented niche & retro formats
crates/tradux-adapters/      M6: 9 cross-medium adapters
crates/tradux-test-harness/  round-trip matrix, differential, and property test harness
```

New crates go under `crates/` and are picked up by the `crates/*` workspace glob. Inherit `[workspace.package]` fields and `[lints] workspace = true`.
