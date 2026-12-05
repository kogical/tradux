//! Universal multi-entry archive representation.

use crate::metadata::AnonymizePolicy;
use crate::metadata::MetadataCategory;

/// Kind of entry stored in an [`Archive`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum ArchiveEntryKind {
    /// Regular file carrying byte data.
    File,
    /// Directory entry.
    Directory,
    /// Symbolic link targeting [`ArchiveEntry::link_target`].
    Symlink,
}

/// A single entry inside an [`Archive`].
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct ArchiveEntry {
    /// Archive-relative path using forward slashes (`/`).
    pub path: String,
    /// Entry kind (file, directory, or symlink).
    pub kind: ArchiveEntryKind,
    /// Raw file payload (empty for directories and symlinks).
    pub data: Vec<u8>,
    /// Optional POSIX permission mode bits (for example `0o644`).
    pub mode: Option<u32>,
    /// Optional modification timestamp as seconds since Unix epoch.
    pub mtime: Option<i64>,
    /// Optional numeric owner user ID.
    pub uid: Option<u64>,
    /// Optional numeric owner group ID.
    pub gid: Option<u64>,
    /// Optional owner user name.
    pub uname: Option<String>,
    /// Optional owner group name.
    pub gname: Option<String>,
    /// Optional target path for [`ArchiveEntryKind::Symlink`].
    pub link_target: Option<String>,
}

impl ArchiveEntry {
    /// Construct a regular file entry with no optional metadata.
    #[must_use]
    pub fn file(path: impl Into<String>, data: impl Into<Vec<u8>>) -> Self {
        Self {
            path: path.into(),
            kind: ArchiveEntryKind::File,
            data: data.into(),
            mode: None,
            mtime: None,
            uid: None,
            gid: None,
            uname: None,
            gname: None,
            link_target: None,
        }
    }

    /// Construct a directory entry with no optional metadata.
    #[must_use]
    pub fn directory(path: impl Into<String>) -> Self {
        Self {
            path: path.into(),
            kind: ArchiveEntryKind::Directory,
            data: Vec::new(),
            mode: None,
            mtime: None,
            uid: None,
            gid: None,
            uname: None,
            gname: None,
            link_target: None,
        }
    }

    /// Construct a symbolic link entry pointing to `target`.
    #[must_use]
    pub fn symlink(path: impl Into<String>, target: impl Into<String>) -> Self {
        Self {
            path: path.into(),
            kind: ArchiveEntryKind::Symlink,
            data: Vec::new(),
            mode: None,
            mtime: None,
            uid: None,
            gid: None,
            uname: None,
            gname: None,
            link_target: Some(target.into()),
        }
    }
}

/// Universal archive container holding an ordered list of [`ArchiveEntry`] values.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct Archive {
    /// Ordered archive entries.
    pub entries: Vec<ArchiveEntry>,
}

impl Archive {
    /// Construct an [`Archive`] from a list of entries.
    #[must_use]
    pub const fn new(entries: Vec<ArchiveEntry>) -> Self {
        Self { entries }
    }

    /// Number of entries in the archive.
    #[must_use]
    pub const fn len(&self) -> usize {
        self.entries.len()
    }

    /// Returns `true` if the archive has no entries.
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Strip embedded per-entry ownership and timestamp metadata according to
    /// `policy`, returning the total number of stripped fields across all entries.
    ///
    /// Logical field keys evaluated against `policy` (all under [`MetadataCategory::Pii`]):
    /// - `"archive.uid"`
    /// - `"archive.gid"`
    /// - `"archive.uname"`
    /// - `"archive.gname"`
    /// - `"archive.mtime"`
    pub fn anonymize(&mut self, policy: &AnonymizePolicy) -> usize {
        if policy.is_noop() {
            return 0;
        }
        let strip_user_id = policy.should_strip_field("archive.uid", MetadataCategory::Pii);
        let strip_group_id = policy.should_strip_field("archive.gid", MetadataCategory::Pii);
        let strip_user_name = policy.should_strip_field("archive.uname", MetadataCategory::Pii);
        let strip_group_name = policy.should_strip_field("archive.gname", MetadataCategory::Pii);
        let strip_mtime = policy.should_strip_field("archive.mtime", MetadataCategory::Pii);

        let mut stripped = 0_usize;
        for entry in &mut self.entries {
            if strip_user_id && entry.uid.take().is_some() {
                stripped += 1;
            }
            if strip_group_id && entry.gid.take().is_some() {
                stripped += 1;
            }
            if strip_user_name && entry.uname.take().is_some() {
                stripped += 1;
            }
            if strip_group_name && entry.gname.take().is_some() {
                stripped += 1;
            }
            if strip_mtime && entry.mtime.take().is_some() {
                stripped += 1;
            }
        }
        stripped
    }
}
