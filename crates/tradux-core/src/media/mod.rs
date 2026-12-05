//! Universal media representations.

pub mod archive;
pub mod audio;
pub mod code;
pub mod document;
pub mod font;
pub mod image;
pub mod mesh;

pub use archive::Archive;
pub use archive::ArchiveEntry;
pub use archive::ArchiveEntryKind;
pub use audio::Audio;
pub use audio::ChannelConfig;
pub use audio::MidiEvent;
pub use audio::MidiTrack;
pub use audio::SymbolicAudio;
pub use audio::TimedMidiEvent;
pub use code::Code;
pub use document::Alignment;
pub use document::Block;
pub use document::CellValue;
pub use document::Document;
pub use document::FixedDocument;
pub use document::FixedImage;
pub use document::FixedPage;
pub use document::FixedTextRun;
pub use document::Inline;
pub use document::Sheet;
pub use document::Spreadsheet;
pub use font::Font;
pub use font::FontFormat;
pub use image::AlphaMode;
pub use image::ChannelLayout;
pub use image::ColorSpace;
pub use image::Image;
pub use image::ImageFrame;
pub use image::Orientation;
pub use image::PixelData;
pub use image::SampleType;
pub use mesh::Material3d;
pub use mesh::Mesh;
pub use mesh::Mesh3d;

use crate::format::Medium;
use crate::metadata::AnonymizePolicy;
use crate::metadata::Metadata;

/// Universal structured-data value tree.
///
/// Maps preserve insertion order and allow arbitrary [`DataValue`] keys
/// (required for CBOR, `MessagePack`, and NBT).
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub enum DataValue {
    /// Null / nil / unit value.
    Null,
    /// Boolean value.
    Bool(bool),
    /// Signed 128-bit integer (superset of `i64`/`u64`).
    Int(i128),
    /// IEEE 754 double-precision floating-point number.
    Float(f64),
    /// UTF-8 string.
    String(String),
    /// Raw byte sequence.
    Bytes(Vec<u8>),
    /// Ordered sequence of values.
    Array(Vec<Self>),
    /// Insertion-ordered map with arbitrary [`DataValue`] keys.
    Map(Vec<(Self, Self)>),
}

impl DataValue {
    /// Construct a [`DataValue::Map`] from an iterator of `(key, value)` pairs.
    #[must_use]
    pub fn map(entries: impl IntoIterator<Item = (Self, Self)>) -> Self {
        Self::Map(entries.into_iter().collect())
    }

    /// Look up the first matching key if this value is a [`DataValue::Map`].
    #[must_use]
    pub fn get(&self, key: &Self) -> Option<&Self> {
        match self {
            Self::Map(entries) => entries.iter().find_map(|(k, v)| (k == key).then_some(v)),
            _ => None,
        }
    }
}

/// Universal representation passed between decoders, adapters, and encoders.
///
/// Marked `#[non_exhaustive]` so additional media families can be added without
/// breaking downstream matches.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub enum Media {
    /// Structured data tree with optional metadata.
    Data {
        /// Decoded structured value.
        value: DataValue,
        /// Associated metadata side bag.
        metadata: Metadata,
    },
    /// Raster or animated image buffer with optional metadata.
    Image {
        /// Decoded image.
        image: Image,
        /// Associated metadata side bag.
        metadata: Metadata,
    },
    /// Sampled planar PCM audio with optional metadata.
    Audio {
        /// Decoded audio buffer.
        audio: Audio,
        /// Associated metadata side bag.
        metadata: Metadata,
    },
    /// Symbolic music (MIDI) with optional metadata.
    SymbolicAudio {
        /// Decoded symbolic music sequence.
        symbolic: SymbolicAudio,
        /// Associated metadata side bag.
        metadata: Metadata,
    },
    /// Multi-entry archive with optional metadata.
    Archive {
        /// Decoded archive entries.
        archive: Archive,
        /// Associated metadata side bag.
        metadata: Metadata,
    },
    /// Semantic document AST with optional metadata.
    Document {
        /// Decoded document AST.
        document: Document,
        /// Associated metadata side bag.
        metadata: Metadata,
    },
    /// Tabular spreadsheet workbook with optional metadata.
    Spreadsheet {
        /// Decoded spreadsheet workbook.
        spreadsheet: Spreadsheet,
        /// Associated metadata side bag.
        metadata: Metadata,
    },
    /// Fixed-layout document (PDF) with optional metadata.
    FixedDocument {
        /// Decoded fixed-layout document.
        document: FixedDocument,
        /// Associated metadata side bag.
        metadata: Metadata,
    },
    /// Font data with optional metadata.
    Font {
        /// Decoded font.
        font: Font,
        /// Associated metadata side bag.
        metadata: Metadata,
    },
    /// 3D mesh / scene with optional metadata.
    Mesh3d {
        /// Decoded 3D scene.
        scene: Mesh3d,
        /// Associated metadata side bag.
        metadata: Metadata,
    },
    /// Source or compiled code with optional metadata.
    Code {
        /// Decoded code representation.
        code: Code,
        /// Associated metadata side bag.
        metadata: Metadata,
    },
    /// Opaque custom representation for [`Medium::Other`] extensions.
    Opaque {
        /// Medium identifier name.
        medium: &'static str,
        /// Raw payload bytes.
        payload: Vec<u8>,
        /// Associated metadata side bag.
        metadata: Metadata,
    },
}

impl Media {
    /// Construct a [`Media::Data`] value with empty metadata.
    #[must_use]
    pub const fn data(value: DataValue) -> Self {
        Self::Data {
            value,
            metadata: Metadata::new(),
        }
    }

    /// Construct a [`Media::Image`] value with empty metadata.
    #[must_use]
    pub const fn image(image: Image) -> Self {
        Self::Image {
            image,
            metadata: Metadata::new(),
        }
    }

    /// Construct a [`Media::Audio`] value with empty metadata.
    #[must_use]
    pub const fn audio(audio: Audio) -> Self {
        Self::Audio {
            audio,
            metadata: Metadata::new(),
        }
    }

    /// Construct a [`Media::SymbolicAudio`] value with empty metadata.
    #[must_use]
    pub const fn symbolic_audio(symbolic: SymbolicAudio) -> Self {
        Self::SymbolicAudio {
            symbolic,
            metadata: Metadata::new(),
        }
    }

    /// Construct a [`Media::Archive`] value with empty metadata.
    #[must_use]
    pub const fn archive(archive: Archive) -> Self {
        Self::Archive {
            archive,
            metadata: Metadata::new(),
        }
    }

    /// Construct a [`Media::Document`] value with empty metadata.
    #[must_use]
    pub const fn document(document: Document) -> Self {
        Self::Document {
            document,
            metadata: Metadata::new(),
        }
    }

    /// Construct a [`Media::Spreadsheet`] value with empty metadata.
    #[must_use]
    pub const fn spreadsheet(spreadsheet: Spreadsheet) -> Self {
        Self::Spreadsheet {
            spreadsheet,
            metadata: Metadata::new(),
        }
    }

    /// Construct a [`Media::FixedDocument`] value with empty metadata.
    #[must_use]
    pub const fn fixed_document(document: FixedDocument) -> Self {
        Self::FixedDocument {
            document,
            metadata: Metadata::new(),
        }
    }

    /// Construct a [`Media::Font`] value with empty metadata.
    #[must_use]
    pub const fn font(font: Font) -> Self {
        Self::Font {
            font,
            metadata: Metadata::new(),
        }
    }

    /// Construct a [`Media::Mesh3d`] value with empty metadata.
    #[must_use]
    pub const fn mesh3d(scene: Mesh3d) -> Self {
        Self::Mesh3d {
            scene,
            metadata: Metadata::new(),
        }
    }

    /// Construct a [`Media::Code`] value with empty metadata.
    #[must_use]
    pub const fn code(code: Code) -> Self {
        Self::Code {
            code,
            metadata: Metadata::new(),
        }
    }

    /// Return the [`Medium`] carried by this [`Media`] value.
    #[must_use]
    pub const fn medium(&self) -> Medium {
        match self {
            Self::Data { .. } => Medium::Data,
            Self::Image { .. } => Medium::Image,
            Self::Audio { .. } => Medium::Audio,
            Self::SymbolicAudio { .. } => Medium::SymbolicAudio,
            Self::Archive { .. } => Medium::Archive,
            Self::Document { .. } => Medium::Document,
            Self::Spreadsheet { .. } => Medium::Spreadsheet,
            Self::FixedDocument { .. } => Medium::FixedLayout,
            Self::Font { .. } => Medium::Font,
            Self::Mesh3d { .. } => Medium::Mesh3d,
            Self::Code { .. } => Medium::Code,
            Self::Opaque { medium, .. } => Medium::Other(medium),
        }
    }

    /// Borrow the metadata side bag attached to this value.
    #[must_use]
    pub const fn metadata(&self) -> &Metadata {
        match self {
            Self::Data { metadata, .. }
            | Self::Image { metadata, .. }
            | Self::Audio { metadata, .. }
            | Self::SymbolicAudio { metadata, .. }
            | Self::Archive { metadata, .. }
            | Self::Document { metadata, .. }
            | Self::Spreadsheet { metadata, .. }
            | Self::FixedDocument { metadata, .. }
            | Self::Font { metadata, .. }
            | Self::Mesh3d { metadata, .. }
            | Self::Code { metadata, .. }
            | Self::Opaque { metadata, .. } => metadata,
        }
    }

    /// Mutably borrow the metadata side bag attached to this value.
    #[must_use]
    pub const fn metadata_mut(&mut self) -> &mut Metadata {
        match self {
            Self::Data { metadata, .. }
            | Self::Image { metadata, .. }
            | Self::Audio { metadata, .. }
            | Self::SymbolicAudio { metadata, .. }
            | Self::Archive { metadata, .. }
            | Self::Document { metadata, .. }
            | Self::Spreadsheet { metadata, .. }
            | Self::FixedDocument { metadata, .. }
            | Self::Font { metadata, .. }
            | Self::Mesh3d { metadata, .. }
            | Self::Code { metadata, .. }
            | Self::Opaque { metadata, .. } => metadata,
        }
    }

    /// Apply `policy` to strip side-bag metadata and any medium-specific
    /// embedded metadata, returning the total number of stripped items.
    pub fn anonymize(&mut self, policy: &AnonymizePolicy) -> usize {
        if policy.is_noop() {
            return 0;
        }
        let mut stripped = self.metadata_mut().anonymize(policy);
        match self {
            Self::Image { image, .. } => stripped += image.anonymize(policy),
            Self::Archive { archive, .. } => stripped += archive.anonymize(policy),
            Self::FixedDocument { document, .. } => stripped += document.anonymize(policy),
            _ => {}
        }
        stripped
    }
}
