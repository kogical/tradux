//! Universal media representations and metadata side bag.

use std::collections::BTreeMap;

use crate::format::Medium;

/// Side-channel metadata travelling alongside a universal [`Media`] value
/// (for example EXIF tags, ID3 fields, or document properties).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Metadata {
    entries: BTreeMap<String, String>,
}

impl Metadata {
    /// Create an empty metadata bag.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            entries: BTreeMap::new(),
        }
    }

    /// Insert or replace a metadata entry.
    pub fn insert(&mut self, key: impl Into<String>, value: impl Into<String>) -> Option<String> {
        self.entries.insert(key.into(), value.into())
    }

    /// Retrieve a metadata entry by key.
    #[must_use]
    pub fn get(&self, key: &str) -> Option<&str> {
        self.entries.get(key).map(String::as_str)
    }

    /// Remove a metadata entry by key.
    pub fn remove(&mut self, key: &str) -> Option<String> {
        self.entries.remove(key)
    }

    /// Returns `true` if there are no metadata entries.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Number of metadata entries.
    #[must_use]
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Iterate over metadata `(key, value)` pairs in sorted key order.
    pub fn iter(&self) -> impl Iterator<Item = (&str, &str)> {
        self.entries.iter().map(|(k, v)| (k.as_str(), v.as_str()))
    }
}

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
}
