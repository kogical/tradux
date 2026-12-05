//! Tradux converts between a very large number of file formats.
//!
//! Pure Rust (no C dependencies), builds for `wasm32-unknown-unknown`, and every
//! format sits behind its own Cargo feature. This facade crate re-exports
//! [`tradux_core`] and the handler crates enabled by features, and provides the
//! tokio-based async API.
//!
//! The project is at milestone M0 (scaffolding); see `docs/roadmap.md`.

pub use tradux_core;

use tokio as _;
