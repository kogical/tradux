//! Core of [Tradux](https://crates.io/crates/tradux): traits, universal media
//! representations, the handler registry and the conversion graph.
//!
//! **Status: Alpha.** APIs are unstable and subject to breaking changes.
//!
//! Codec crates depend on this crate only. It must stay free of tokio and of
//! any C dependency, and must build for `wasm32-unknown-unknown`.
//! Design: `docs/architecture.md` in the repository.

pub mod codec;
pub mod cost;
pub mod error;
pub mod format;
pub mod graph;
pub mod media;
pub mod metadata;
pub mod registry;

pub use codec::Adapter;
pub use codec::Decoder;
pub use codec::Encoder;
pub use codec::ReadSeek;
pub use cost::Cost;
pub use cost::Lossiness;
pub use error::Error;
pub use error::Result;
pub use format::FormatId;
pub use format::FormatInfo;
pub use format::Medium;
pub use graph::ConversionGraph;
pub use graph::ConversionOptions;
pub use graph::ConversionPlan;
pub use graph::ConversionReport;
pub use graph::PlanStep;
pub use media::DataValue;
pub use media::Media;
pub use metadata::AnonymizePolicy;
pub use metadata::Metadata;
pub use metadata::MetadataCategory;
pub use metadata::MetadataEntry;
pub use metadata::MetadataValue;
pub use registry::Registry;
