//! Typed, categorised side-channel metadata and unified anonymisation policy.

use std::collections::BTreeMap;
use std::collections::BTreeSet;

/// Classification of a metadata entry used by [`AnonymizePolicy`] presets.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[non_exhaustive]
pub enum MetadataCategory {
    /// Personally identifying or tracking metadata (GPS coordinates,
    /// author/artist/owner, device/camera serial numbers, timestamps, user
    /// comments, creator/producer/software tags, archive UID/GID/usernames).
    Pii,
    /// Physical sizing, DPI/resolution hints, embedded thumbnails/previews,
    /// and non-essential layout hints.
    Sizing,
    /// Rendering-critical colour information (ICC colour profiles,
    /// chromaticity or gamma chunks).
    ColorProfile,
    /// Rendering-critical orientation or rotation hints (for example EXIF
    /// orientation).
    Orientation,
    /// Other structured technical metadata not covered by the categories above.
    Technical,
    /// Uncategorised or opaque chunks (for example raw EXIF/XMP/IPTC blobs or
    /// unknown ancillary chunks).
    Opaque,
}

impl MetadataCategory {
    /// Whether this category is considered rendering-critical and therefore
    /// preserved by default under [`AnonymizePolicy::all`].
    #[must_use]
    pub const fn is_rendering_critical(self) -> bool {
        matches!(self, Self::ColorProfile | Self::Orientation)
    }

    const ALL: [Self; 6] = [
        Self::Pii,
        Self::Sizing,
        Self::ColorProfile,
        Self::Orientation,
        Self::Technical,
        Self::Opaque,
    ];
}

/// Payload carried by a [`MetadataEntry`].
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum MetadataValue {
    /// Structured UTF-8 string value.
    Text(String),
    /// Raw binary blob preserved verbatim for lossless round-trips (for
    /// example raw EXIF, XMP, IPTC, or ICC chunks).
    Bytes(Vec<u8>),
}

impl MetadataValue {
    /// Borrow the value as a UTF-8 string slice if it is [`Self::Text`].
    #[must_use]
    pub fn as_str(&self) -> Option<&str> {
        match self {
            Self::Text(text) => Some(text.as_str()),
            Self::Bytes(_) => None,
        }
    }

    /// Borrow the value as a byte slice if it is [`Self::Bytes`].
    #[must_use]
    pub fn as_bytes(&self) -> Option<&[u8]> {
        match self {
            Self::Bytes(bytes) => Some(bytes.as_slice()),
            Self::Text(_) => None,
        }
    }
}

/// A single categorised metadata entry stored in [`Metadata`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MetadataEntry {
    category: MetadataCategory,
    value: MetadataValue,
}

impl MetadataEntry {
    /// Construct a text metadata entry with the given category.
    #[must_use]
    pub fn text(category: MetadataCategory, value: impl Into<String>) -> Self {
        Self {
            category,
            value: MetadataValue::Text(value.into()),
        }
    }

    /// Construct a binary metadata entry with the given category.
    #[must_use]
    pub fn bytes(category: MetadataCategory, value: impl Into<Vec<u8>>) -> Self {
        Self {
            category,
            value: MetadataValue::Bytes(value.into()),
        }
    }

    /// Category of this metadata entry.
    #[must_use]
    pub const fn category(&self) -> MetadataCategory {
        self.category
    }

    /// Underlying [`MetadataValue`].
    #[must_use]
    pub const fn value(&self) -> &MetadataValue {
        &self.value
    }

    /// Borrow the text payload if this entry holds [`MetadataValue::Text`].
    #[must_use]
    pub fn as_str(&self) -> Option<&str> {
        self.value.as_str()
    }

    /// Borrow the binary payload if this entry holds [`MetadataValue::Bytes`].
    #[must_use]
    pub fn as_bytes(&self) -> Option<&[u8]> {
        self.value.as_bytes()
    }
}

/// Configurable policy controlling which metadata entries are stripped during
/// conversion or direct anonymisation.
///
/// Precedence rules:
/// 1. Keys explicitly listed via [`Self::keep_key`] are always preserved.
/// 2. Keys explicitly listed via [`Self::strip_key`] are always stripped.
/// 3. Otherwise, an entry is stripped if its [`MetadataCategory`] is marked for
///    stripping.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AnonymizePolicy {
    strip_categories: BTreeSet<MetadataCategory>,
    strip_keys: BTreeSet<String>,
    keep_keys: BTreeSet<String>,
}

impl AnonymizePolicy {
    /// Keep all metadata (no-op policy).
    #[must_use]
    pub const fn none() -> Self {
        Self {
            strip_categories: BTreeSet::new(),
            strip_keys: BTreeSet::new(),
            keep_keys: BTreeSet::new(),
        }
    }

    /// Strip all non-essential metadata while keeping rendering-critical
    /// categories ([`MetadataCategory::ColorProfile`] and
    /// [`MetadataCategory::Orientation`]).
    #[must_use]
    pub fn all() -> Self {
        let mut policy = Self::none();
        for category in MetadataCategory::ALL {
            if !category.is_rendering_critical() {
                policy.strip_categories.insert(category);
            }
        }
        policy
    }

    /// Strip every metadata category, including rendering-critical ones
    /// (colour profiles and orientation).
    #[must_use]
    pub fn all_strict() -> Self {
        let mut policy = Self::none();
        for category in MetadataCategory::ALL {
            policy.strip_categories.insert(category);
        }
        policy
    }

    /// Strip personally identifying metadata ([`MetadataCategory::Pii`]) and
    /// unparsed opaque blobs ([`MetadataCategory::Opaque`]) that may embed PII.
    #[must_use]
    pub fn pii() -> Self {
        Self::none()
            .strip_category(MetadataCategory::Pii)
            .strip_category(MetadataCategory::Opaque)
    }

    /// Strip physical sizing, DPI/resolution hints, thumbnails, and layout
    /// hints ([`MetadataCategory::Sizing`]).
    #[must_use]
    pub fn sizing() -> Self {
        Self::none().strip_category(MetadataCategory::Sizing)
    }

    /// Mark `category` to be stripped.
    #[must_use]
    pub fn strip_category(mut self, category: MetadataCategory) -> Self {
        self.strip_categories.insert(category);
        self
    }

    /// Unmark `category` so entries in it are preserved unless explicitly
    /// listed in [`Self::strip_key`].
    #[must_use]
    pub fn keep_category(mut self, category: MetadataCategory) -> Self {
        self.strip_categories.remove(&category);
        self
    }

    /// Strip a specific metadata key regardless of its category (unless also
    /// listed in [`Self::keep_key`]).
    #[must_use]
    pub fn strip_key(mut self, key: impl Into<String>) -> Self {
        let key = key.into();
        self.keep_keys.remove(&key);
        self.strip_keys.insert(key);
        self
    }

    /// Always keep a specific metadata key, overriding category rules and
    /// [`Self::strip_key`].
    #[must_use]
    pub fn keep_key(mut self, key: impl Into<String>) -> Self {
        let key = key.into();
        self.strip_keys.remove(&key);
        self.keep_keys.insert(key);
        self
    }

    /// Returns `true` if this policy strips neither any category nor any key.
    #[must_use]
    pub fn is_noop(&self) -> bool {
        self.strip_categories.is_empty() && self.strip_keys.is_empty()
    }

    /// Evaluate whether an entry with the given `key` should be stripped.
    #[must_use]
    pub fn should_strip(&self, key: &str, entry: &MetadataEntry) -> bool {
        if self.keep_keys.contains(key) {
            return false;
        }
        if self.strip_keys.contains(key) {
            return true;
        }
        self.strip_categories.contains(&entry.category)
    }

    /// Evaluate whether an embedded medium-specific field in `category` with
    /// logical `key` should be stripped.
    #[must_use]
    pub fn should_strip_field(&self, key: &str, category: MetadataCategory) -> bool {
        if self.keep_keys.contains(key) {
            return false;
        }
        if self.strip_keys.contains(key) {
            return true;
        }
        self.strip_categories.contains(&category)
    }
}

/// Side-channel metadata travelling alongside a universal [`crate::Media`]
/// value (for example EXIF, XMP, IPTC, ICC, ID3, or document properties).
///
/// Supports both structured UTF-8 text entries and raw binary blobs, each
/// tagged with a [`MetadataCategory`] for unified anonymisation.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Metadata {
    entries: BTreeMap<String, MetadataEntry>,
}

impl Metadata {
    /// Create an empty metadata bag.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            entries: BTreeMap::new(),
        }
    }

    /// Insert or replace a categorised [`MetadataEntry`].
    pub fn insert_entry(
        &mut self,
        key: impl Into<String>,
        entry: MetadataEntry,
    ) -> Option<MetadataEntry> {
        self.entries.insert(key.into(), entry)
    }

    /// Insert or replace a UTF-8 text entry with an explicit
    /// [`MetadataCategory`].
    pub fn insert_text(
        &mut self,
        key: impl Into<String>,
        category: MetadataCategory,
        value: impl Into<String>,
    ) -> Option<MetadataEntry> {
        self.insert_entry(key, MetadataEntry::text(category, value))
    }

    /// Insert or replace a raw binary blob entry with an explicit
    /// [`MetadataCategory`].
    pub fn insert_bytes(
        &mut self,
        key: impl Into<String>,
        category: MetadataCategory,
        value: impl Into<Vec<u8>>,
    ) -> Option<MetadataEntry> {
        self.insert_entry(key, MetadataEntry::bytes(category, value))
    }

    /// Convenience helper inserting a UTF-8 text entry under
    /// [`MetadataCategory::Opaque`].
    pub fn insert(
        &mut self,
        key: impl Into<String>,
        value: impl Into<String>,
    ) -> Option<MetadataEntry> {
        self.insert_text(key, MetadataCategory::Opaque, value)
    }

    /// Retrieve a metadata entry by key.
    #[must_use]
    pub fn get(&self, key: &str) -> Option<&MetadataEntry> {
        self.entries.get(key)
    }

    /// Retrieve a UTF-8 text metadata value by key.
    #[must_use]
    pub fn get_text(&self, key: &str) -> Option<&str> {
        self.entries.get(key).and_then(MetadataEntry::as_str)
    }

    /// Retrieve a raw binary metadata blob by key.
    #[must_use]
    pub fn get_bytes(&self, key: &str) -> Option<&[u8]> {
        self.entries.get(key).and_then(MetadataEntry::as_bytes)
    }

    /// Remove a metadata entry by key.
    pub fn remove(&mut self, key: &str) -> Option<MetadataEntry> {
        self.entries.remove(key)
    }

    /// Retain only entries matching `predicate`.
    pub fn retain(&mut self, mut predicate: impl FnMut(&str, &MetadataEntry) -> bool) {
        self.entries.retain(|k, v| predicate(k.as_str(), v));
    }

    /// Remove all metadata entries.
    pub fn clear(&mut self) {
        self.entries.clear();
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

    /// Iterate over metadata `(key, entry)` pairs in sorted key order.
    pub fn iter(&self) -> impl Iterator<Item = (&str, &MetadataEntry)> {
        self.entries.iter().map(|(k, v)| (k.as_str(), v))
    }

    /// Apply `policy`, stripping matching entries and returning the number of
    /// removed entries.
    pub fn anonymize(&mut self, policy: &AnonymizePolicy) -> usize {
        if policy.is_noop() {
            return 0;
        }
        let before = self.entries.len();
        self.entries
            .retain(|key, entry| !policy.should_strip(key, entry));
        before - self.entries.len()
    }
}
