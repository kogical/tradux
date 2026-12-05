# Tradux

Convert between a very large number of file formats, in pure Rust.

**Tradux** (from Latin *traducere*, "to lead across", the root of "translate") is a library crate in the spirit of [Convert to it](https://p2r3.github.io/convert/), but:

- **native and multithreaded** where possible (tokio + rayon), with **web workers** on the web,
- **compiles cleanly to WebAssembly** (`wasm32-unknown-unknown`) and links into a website,
- **pure Rust: no C dependencies**, enforced in CI,
- **every format behind a Cargo feature**, with group features (`images`, `audio`, `archives`, `data`, `documents`, `fonts`, `models3d`, `full`),
- **hub-and-spoke**: each format decodes to and encodes from a universal representation, and a cost-weighted graph picks the conversion path.

> **Status: Alpha (M0, early development).** The crate is in alpha: APIs are unstable and subject to breaking changes, and no format codecs are implemented yet. The design is a living draft in [`docs/`](docs/README.md).

## Workspace

| Crate | Purpose |
|---|---|
| [`tradux`](crates/tradux) | Facade: features, re-exports, tokio async API |
| [`tradux-core`](crates/tradux-core) | Traits, representations, registry, conversion graph |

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

Tradux itself has no copyleft dependencies. Some optional format features may pull in MPL-2.0 crates (file-level copyleft, used unmodified); none do yet, and each one will be listed here.

Unless you explicitly state otherwise, any contribution intentionally submitted for inclusion in the work by you, as defined in the Apache-2.0 license, shall be dual licensed as above, without any additional terms or conditions.
