//! Tradux converts between a very large number of file formats.
//!
//! **Status: Alpha.** APIs are unstable and subject to breaking changes.
//!
//! Pure Rust (no C dependencies), builds for `wasm32-unknown-unknown`, and every
//! format sits behind its own Cargo feature. This facade crate re-exports
//! [`tradux_core`] and the handler crates enabled by features, and provides the
//! tokio-based async API.
//!
//! All M1–M6 format families (89 formats across 9 handler crates) plus 9
//! cross-medium adapters are wired behind per-format and group Cargo features;
//! see `docs/roadmap.md` and `docs/features.md`.

use std::io::Cursor;

use tokio::io::AsyncRead;
use tokio::io::AsyncReadExt as _;
use tokio::io::AsyncWrite;
use tokio::io::AsyncWriteExt as _;

#[cfg(feature = "tradux-adapters")]
pub use tradux_adapters;
#[cfg(feature = "tradux-archives")]
pub use tradux_archives;
#[cfg(feature = "tradux-audio")]
pub use tradux_audio;
#[cfg(feature = "tradux-code")]
pub use tradux_code;
pub use tradux_core;
pub use tradux_core::Adapter;
pub use tradux_core::AnonymizePolicy;
pub use tradux_core::ConversionGraph;
pub use tradux_core::ConversionOptions;
pub use tradux_core::ConversionPlan;
pub use tradux_core::ConversionReport;
pub use tradux_core::Cost;
pub use tradux_core::DataValue;
pub use tradux_core::Decoder;
pub use tradux_core::Encoder;
pub use tradux_core::Error;
pub use tradux_core::FormatId;
pub use tradux_core::FormatInfo;
pub use tradux_core::Lossiness;
pub use tradux_core::Media;
pub use tradux_core::Medium;
pub use tradux_core::Metadata;
pub use tradux_core::MetadataCategory;
pub use tradux_core::MetadataEntry;
pub use tradux_core::MetadataValue;
pub use tradux_core::PlanStep;
pub use tradux_core::ReadSeek;
pub use tradux_core::Registry;
pub use tradux_core::Result;
#[cfg(feature = "tradux-data")]
pub use tradux_data;
#[cfg(feature = "tradux-documents")]
pub use tradux_documents;
#[cfg(feature = "tradux-fonts")]
pub use tradux_fonts;
#[cfg(feature = "tradux-images")]
pub use tradux_images;
#[cfg(feature = "tradux-models3d")]
pub use tradux_models3d;
#[cfg(feature = "tradux-niche")]
pub use tradux_niche;

/// High-level async converter facade backed by a [`ConversionGraph`].
#[derive(Debug, Clone)]
pub struct Tradux {
    graph: ConversionGraph,
}

impl Tradux {
    /// Construct a [`Tradux`] instance with all compiled-in format handlers.
    #[must_use]
    pub fn new() -> Self {
        Self::with_registry(default_registry())
    }

    /// Construct a [`Tradux`] instance from a custom [`Registry`].
    #[must_use]
    pub const fn with_registry(registry: Registry) -> Self {
        Self {
            graph: ConversionGraph::new(registry),
        }
    }

    /// Borrow the underlying [`ConversionGraph`].
    #[must_use]
    pub const fn graph(&self) -> &ConversionGraph {
        &self.graph
    }

    /// Borrow the underlying [`Registry`].
    #[must_use]
    pub const fn registry(&self) -> &Registry {
        self.graph.registry()
    }

    /// Compute the cheapest conversion plan between two formats.
    ///
    /// # Errors
    ///
    /// Returns [`Error::UnknownFormat`] if either format is not registered, or
    /// [`Error::NoPath`] if no path exists.
    pub fn plan(
        &self,
        from: impl Into<FormatId>,
        to: impl Into<FormatId>,
    ) -> Result<ConversionPlan> {
        self.graph.plan(&from.into(), &to.into())
    }

    /// Synchronously convert an in-memory byte slice from `from` to `to`.
    ///
    /// # Errors
    ///
    /// Returns an [`Error`] if planning or every candidate conversion path
    /// fails.
    pub fn convert_bytes(
        &self,
        from: impl Into<FormatId>,
        to: impl Into<FormatId>,
        input: &[u8],
    ) -> Result<(Vec<u8>, ConversionReport)> {
        self.convert_bytes_with_options(from, to, input, &ConversionOptions::new())
    }

    /// Synchronously convert an in-memory byte slice from `from` to `to` with
    /// explicit [`ConversionOptions`].
    ///
    /// # Errors
    ///
    /// Returns an [`Error`] if planning or every candidate conversion path
    /// fails.
    pub fn convert_bytes_with_options(
        &self,
        from: impl Into<FormatId>,
        to: impl Into<FormatId>,
        input: &[u8],
        options: &ConversionOptions,
    ) -> Result<(Vec<u8>, ConversionReport)> {
        let mut src = Cursor::new(input);
        let mut dst = Vec::new();
        let report = self.graph.convert_with_options(
            &from.into(),
            &to.into(),
            &mut src,
            &mut dst,
            options,
        )?;
        Ok((dst, report))
    }

    /// Asynchronously convert from a tokio [`AsyncRead`] stream to a tokio
    /// [`AsyncWrite`] stream.
    ///
    /// # Errors
    ///
    /// Returns [`Error::Io`] on stream I/O failure, or any conversion error
    /// from [`ConversionGraph::convert`].
    pub async fn convert<R, W>(
        &self,
        from: impl Into<FormatId>,
        to: impl Into<FormatId>,
        src: R,
        dst: W,
    ) -> Result<ConversionReport>
    where
        R: AsyncRead + Unpin,
        W: AsyncWrite + Unpin,
    {
        self.convert_with_options(from, to, src, dst, &ConversionOptions::new())
            .await
    }

    /// Asynchronously convert from a tokio [`AsyncRead`] stream to a tokio
    /// [`AsyncWrite`] stream with explicit [`ConversionOptions`].
    ///
    /// # Errors
    ///
    /// Returns [`Error::Io`] on stream I/O failure, or any conversion error
    /// from [`ConversionGraph::convert_with_options`].
    pub async fn convert_with_options<R, W>(
        &self,
        from: impl Into<FormatId>,
        to: impl Into<FormatId>,
        mut src: R,
        mut dst: W,
        options: &ConversionOptions,
    ) -> Result<ConversionReport>
    where
        R: AsyncRead + Unpin,
        W: AsyncWrite + Unpin,
    {
        let mut input = Vec::new();
        src.read_to_end(&mut input).await?;

        let (output, report) = self.convert_bytes_with_options(from, to, &input, options)?;
        dst.write_all(&output).await?;
        dst.flush().await?;
        Ok(report)
    }
}

impl Default for Tradux {
    fn default() -> Self {
        Self::new()
    }
}

/// Build the default [`Registry`] containing every format handler and adapter
/// enabled by Cargo features.
#[must_use]
pub fn default_registry() -> Registry {
    let mut registry = Registry::new();
    let _ = &mut registry;

    #[cfg(feature = "tradux-data")]
    tradux_data::register_all(&mut registry);

    #[cfg(feature = "tradux-images")]
    tradux_images::register_all(&mut registry);

    #[cfg(feature = "tradux-audio")]
    tradux_audio::register_all(&mut registry);

    #[cfg(feature = "tradux-archives")]
    tradux_archives::register_all(&mut registry);

    #[cfg(feature = "tradux-documents")]
    tradux_documents::register_all(&mut registry);

    #[cfg(feature = "tradux-fonts")]
    tradux_fonts::register_all(&mut registry);

    #[cfg(feature = "tradux-models3d")]
    tradux_models3d::register_all(&mut registry);

    #[cfg(feature = "tradux-code")]
    tradux_code::register_all(&mut registry);

    #[cfg(feature = "tradux-niche")]
    tradux_niche::register_all(&mut registry);

    #[cfg(feature = "tradux-adapters")]
    tradux_adapters::register_all(&mut registry);

    registry
}
