//! Format identity, metadata, and media kinds.

use std::borrow::Cow;
use std::fmt;

/// Canonical lowercase identifier for a file format (for example `"json"`, `"png"`).
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct FormatId(Cow<'static, str>);

impl FormatId {
    /// Construct a [`FormatId`] from a static lowercase string.
    #[must_use]
    pub const fn new(id: &'static str) -> Self {
        Self(Cow::Borrowed(id))
    }

    /// Borrow the underlying format identifier string.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl From<&'static str> for FormatId {
    fn from(id: &'static str) -> Self {
        Self(Cow::Borrowed(id))
    }
}

impl From<String> for FormatId {
    fn from(id: String) -> Self {
        Self(Cow::Owned(id))
    }
}

impl fmt::Display for FormatId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// High-level medium category for a universal representation.
///
/// The core is intentionally open-ended: [`Medium::Other`] lets niche or game
/// formats register custom representations without modifying `tradux-core`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[non_exhaustive]
pub enum Medium {
    /// Structured data tree (JSON, YAML, TOML, CBOR, `MessagePack`, NBT, ...).
    Data,
    /// Raster or animated image buffers.
    Image,
    /// Sampled PCM audio.
    Audio,
    /// Symbolic music (MIDI, tracker modules).
    SymbolicAudio,
    /// Multi-entry archive (tar, zip, ...).
    Archive,
    /// Semantic document AST (Markdown, HTML, DOCX, Typst, ...).
    Document,
    /// Tabular spreadsheet workbook (XLSX, ODS, CSV, ...).
    Spreadsheet,
    /// Fixed-layout document (PDF, PostScript, ...).
    FixedLayout,
    /// Font data (TTF, OTF, WOFF, WOFF2, ...).
    Font,
    /// 3D mesh / scene (OBJ, STL, PLY, glTF, ...).
    Mesh3d,
    /// Source or compiled code (WAT, WASM, ...).
    Code,
    /// Custom or domain-specific medium identified by a static name.
    Other(&'static str),
}

impl fmt::Display for Medium {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Data => f.write_str("data"),
            Self::Image => f.write_str("image"),
            Self::Audio => f.write_str("audio"),
            Self::SymbolicAudio => f.write_str("symbolic-audio"),
            Self::Archive => f.write_str("archive"),
            Self::Document => f.write_str("document"),
            Self::Spreadsheet => f.write_str("spreadsheet"),
            Self::FixedLayout => f.write_str("fixed-layout"),
            Self::Font => f.write_str("font"),
            Self::Mesh3d => f.write_str("mesh3d"),
            Self::Code => f.write_str("code"),
            Self::Other(name) => f.write_str(name),
        }
    }
}

/// Static descriptor for a supported file format.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FormatInfo {
    /// Canonical identifier (matches the Cargo feature name).
    pub id: FormatId,
    /// Human-readable display name (for example `"JSON"`, `"PNG"`).
    pub name: &'static str,
    /// Universal representation medium this format decodes to / encodes from.
    pub medium: Medium,
    /// File extensions without a leading dot, lowercase (for example `["jpg", "jpeg"]`).
    pub extensions: &'static [&'static str],
    /// Associated MIME types (for example `["application/json"]`).
    pub mime_types: &'static [&'static str],
    /// Whether the format is inherently lossless for its medium.
    pub lossless: bool,
}

impl FormatInfo {
    /// Check whether this format matches a file extension (case-insensitive, with or without a
    /// leading dot).
    #[must_use]
    pub fn matches_extension(&self, ext: &str) -> bool {
        let trimmed = ext.strip_prefix('.').unwrap_or(ext);
        self.extensions
            .iter()
            .any(|candidate| candidate.eq_ignore_ascii_case(trimmed))
    }

    /// Check whether this format matches a MIME type (case-insensitive, ignoring parameters after
    /// `;`).
    #[must_use]
    pub fn matches_mime(&self, mime: &str) -> bool {
        let base = mime.split(';').next().unwrap_or(mime).trim();
        self.mime_types
            .iter()
            .any(|candidate| candidate.eq_ignore_ascii_case(base))
    }
}
