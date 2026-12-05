# Goal and hard requirements

## Goal

A Rust library crate that converts between a very large number of file formats, like https://p2r3.github.io/convert/ ("Convert to it", source: https://github.com/p2r3/convert), but:

- native and multithreaded where possible,
- compiles cleanly to WebAssembly and links into a website,
- licensed **Apache-2.0 OR MIT**,
- pure Rust: **no C dependencies**,
- every format behind a Cargo feature.

## Hard requirements

1. <a id="no-c-dependencies"></a>**No C dependencies.** No `*-sys` crates, no `cc`, `cmake`, `bindgen`, `pkg-config` or `nasm-rs` anywhere in the default dependency tree, build dependencies included. CI enforces this ([testing.md](testing.md#build-and-policy-gates), `just no-c-deps`).
2. **Full WASM compatibility:** every default feature must `cargo check` for `wasm32-unknown-unknown`.
3. **Feature-based toggles** per format ([features.md](features.md)).
4. **Streaming** wherever the format allows ([async-and-threading.md](async-and-threading.md)).
5. **Tokio is the async runtime. This is a firm requirement, from the start** ([async-and-threading.md](async-and-threading.md#tokio-required)). No other async runtime (no async-std, smol or runtime-specific alternatives).
6. **Multithreading where possible** ([async-and-threading.md](async-and-threading.md#multithreading)). On WebAssembly, "multithreading" means **web workers** (decided).
7. **Ready for all kinds of formats:** images, audio, video, archives, data, documents, fonts, 3D, code, and long-tail game or niche formats. The core design must not assume a fixed set.
