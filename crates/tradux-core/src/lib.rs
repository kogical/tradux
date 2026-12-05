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
pub use media::Alignment;
pub use media::AlphaMode;
pub use media::Archive;
pub use media::ArchiveEntry;
pub use media::ArchiveEntryKind;
pub use media::Audio;
pub use media::Block;
pub use media::CellValue;
pub use media::ChannelConfig;
pub use media::ChannelLayout;
pub use media::Code;
pub use media::ColorSpace;
pub use media::DataValue;
pub use media::Document;
pub use media::FixedDocument;
pub use media::FixedImage;
pub use media::FixedPage;
pub use media::FixedTextRun;
pub use media::Font;
pub use media::FontFormat;
pub use media::Image;
pub use media::ImageFrame;
pub use media::Inline;
pub use media::Material3d;
pub use media::Media;
pub use media::Mesh;
pub use media::Mesh3d;
pub use media::MidiEvent;
pub use media::MidiTrack;
pub use media::Orientation;
pub use media::PixelData;
pub use media::SampleType;
pub use media::Sheet;
pub use media::Spreadsheet;
pub use media::SymbolicAudio;
pub use media::TimedMidiEvent;
pub use metadata::AnonymizePolicy;
pub use metadata::Metadata;
pub use metadata::MetadataCategory;
pub use metadata::MetadataEntry;
pub use metadata::MetadataValue;
pub use registry::Registry;
