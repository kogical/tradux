# Per-handler definition of done

A handler is mergeable only when it has all of these:

1. A link to the **public spec** or documentation it was written from (clean-room statement, [licensing.md](licensing.md)).
2. Declared formats (MIME, extension, `decode` and/or `encode`, lossless flag) and declared lossiness.
3. **Sample files** with recorded provenance and a permissive or self-generated licence.
4. The **A → B → A byte-comparison matrix** ([testing.md](testing.md)) passing against every other enabled format, with each pair's result class recorded in the committed report.
5. A **differential test** against a reference tool where one exists ([testing.md](testing.md)).
6. A **fuzz target** for the decoder.
7. Feature wiring, with `cargo check --target wasm32-unknown-unknown` passing for that feature alone (`just check-features`).
8. No `-sys`, `cc`, `cmake`, `nasm-rs` or `bindgen` in its dependency tree (`just no-c-deps`).
9. `cargo deny` passing (`just deny`).
