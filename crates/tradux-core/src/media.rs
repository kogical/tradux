//! Universal media representations.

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
/// Marked `#[non_exhaustive]` so additional media families (images, audio,
/// archives, documents, 3D, fonts, ...) can be added in subsequent milestones
/// without breaking downstream matches.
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

    /// Return the [`Medium`] carried by this [`Media`] value.
    #[must_use]
    pub const fn medium(&self) -> Medium {
        match self {
            Self::Data { .. } => Medium::Data,
            Self::Opaque { medium, .. } => Medium::Other(medium),
        }
    }

    /// Borrow the metadata side bag attached to this value.
    #[must_use]
    pub const fn metadata(&self) -> &Metadata {
        match self {
            Self::Data { metadata, .. } | Self::Opaque { metadata, .. } => metadata,
        }
    }

    /// Mutably borrow the metadata side bag attached to this value.
    #[must_use]
    pub const fn metadata_mut(&mut self) -> &mut Metadata {
        match self {
            Self::Data { metadata, .. } | Self::Opaque { metadata, .. } => metadata,
        }
    }

    /// Apply `policy` to strip side-bag metadata (and any medium-specific
    /// embedded metadata), returning the total number of stripped items.
    pub fn anonymize(&mut self, policy: &AnonymizePolicy) -> usize {
        self.metadata_mut().anonymize(policy)
    }
}
