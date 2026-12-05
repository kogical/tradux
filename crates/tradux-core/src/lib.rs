//! Core of [Tradux](https://crates.io/crates/tradux): traits, universal media
//! representations, the handler registry and the conversion graph.
//!
//! Codec crates depend on this crate only. It must stay free of tokio and of
//! any C dependency, and must build for `wasm32-unknown-unknown`.
//! Design: `docs/architecture.md` in the repository.
