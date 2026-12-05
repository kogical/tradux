# Cargo features and workspace layout

## Rules

- **Never pair features** such as `png-jpeg`. N formats would need N×(N−1) features (100 formats is 9,900), and crates.io caps a crate at 300 features. Pairs also duplicate code. Pairs fall out of the graph.
- One feature per **format**, lowercase: `png`, `jpeg`, `flac`, `zip`.
- **Group features:** `images`, `audio`, `archives`, `data`, `documents`, `fonts`, `models3d`, `full`.
- **Policy features:** `wasm-safe` (the default pure-Rust set), `parallel`.
- **Fast paths** (for example lossless JPEG recompression to JPEG XL) are extra graph edges registered by a handler, not features.
- Cargo features are **additive and unified** across the whole dependency tree. Do not use features to switch behaviour.

The group and policy features already exist (empty) in `crates/tradux/Cargo.toml`. Add each format feature there and list it in its group.

## Open decision: split parser and writer?

Whether `png` enables both the decoder and the encoder, or whether they are separate (`png-decode`, `png-encode`):

- **Single feature per format:** simplest for users. Wasteful when only reading is needed.
- **Always split:** smallest builds (a web viewer that only decodes). Some formats really are one-directional (`jxl-oxide` decodes only; `psd` reads only; some audio encoders pull extra dependencies). More features to maintain.
- **Recommended hybrid:** handler crates have `decode` and `encode` features. The facade exposes `png = ["png-decode", "png-encode"]` plus the two sub-features. One-directional formats expose only what exists.

## Workspace layout

`tradux-core` (traits, representations, registry, graph, errors), `tradux-<format>` or `tradux-<family>` handler crates, and a `tradux` facade crate whose features re-export handlers. (Check that these crate names are free before publishing.) This keeps compile times down and allows independent versioning.

Current layout:

```
crates/tradux-core/   traits, representations, registry, graph, errors (no tokio)
crates/tradux/        facade: features, re-exports, tokio async API
crates/tradux-<x>/    handler crates (one per format or family; open decision 7)
```

New crates go under `crates/` and are picked up by the `crates/*` workspace glob. Inherit `[workspace.package]` fields and `[lints] workspace = true`.
