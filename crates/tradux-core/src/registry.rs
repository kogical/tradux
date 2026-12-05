//! Runtime registry of compiled-in decoders, encoders, and adapters.

use std::collections::BTreeMap;
use std::sync::Arc;

use crate::codec::Adapter;
use crate::codec::Decoder;
use crate::codec::Encoder;
use crate::format::FormatId;
use crate::format::FormatInfo;

/// Collection of registered [`Decoder`]s, [`Encoder`]s, and [`Adapter`]s.
///
/// Built at runtime from whichever format features are enabled. Formats whose
/// features are disabled are simply never registered.
#[derive(Debug, Default, Clone)]
pub struct Registry {
    formats: BTreeMap<FormatId, FormatInfo>,
    decoders: Vec<Arc<dyn Decoder>>,
    encoders: Vec<Arc<dyn Encoder>>,
    adapters: Vec<Arc<dyn Adapter>>,
}

impl Registry {
    /// Create an empty registry.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            formats: BTreeMap::new(),
            decoders: Vec::new(),
            encoders: Vec::new(),
            adapters: Vec::new(),
        }
    }

    /// Register a [`Decoder`]. Its [`FormatInfo`] is also recorded if not
    /// already present.
    pub fn register_decoder(&mut self, decoder: impl Decoder + 'static) -> &mut Self {
        let info = decoder.format().clone();
        self.formats.entry(info.id.clone()).or_insert(info);
        self.decoders.push(Arc::new(decoder));
        self
    }

    /// Register an [`Encoder`]. Its [`FormatInfo`] is also recorded if not
    /// already present.
    pub fn register_encoder(&mut self, encoder: impl Encoder + 'static) -> &mut Self {
        let info = encoder.format().clone();
        self.formats.entry(info.id.clone()).or_insert(info);
        self.encoders.push(Arc::new(encoder));
        self
    }

    /// Register a cross-medium or representation [`Adapter`].
    pub fn register_adapter(&mut self, adapter: impl Adapter + 'static) -> &mut Self {
        self.adapters.push(Arc::new(adapter));
        self
    }

    /// Look up a format descriptor by its canonical [`FormatId`].
    #[must_use]
    pub fn format(&self, id: &FormatId) -> Option<&FormatInfo> {
        self.formats.get(id)
    }

    /// Look up the first registered format matching a file extension.
    #[must_use]
    pub fn format_by_extension(&self, ext: &str) -> Option<&FormatInfo> {
        self.formats
            .values()
            .find(|info| info.matches_extension(ext))
    }

    /// Look up the first registered format matching a MIME type.
    #[must_use]
    pub fn format_by_mime(&self, mime: &str) -> Option<&FormatInfo> {
        self.formats.values().find(|info| info.matches_mime(mime))
    }

    /// Iterate over all registered formats in canonical ID order.
    pub fn formats(&self) -> impl Iterator<Item = &FormatInfo> {
        self.formats.values()
    }

    /// Registered decoders.
    #[must_use]
    pub fn decoders(&self) -> &[Arc<dyn Decoder>] {
        &self.decoders
    }

    /// Registered encoders.
    #[must_use]
    pub fn encoders(&self) -> &[Arc<dyn Encoder>] {
        &self.encoders
    }

    /// Registered adapters.
    #[must_use]
    pub fn adapters(&self) -> &[Arc<dyn Adapter>] {
        &self.adapters
    }
}
