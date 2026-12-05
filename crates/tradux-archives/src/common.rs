//! Shared helpers for archive and compression format handlers.

/// Canonical entry path used by single-stream compression formats that do not
/// carry an embedded filename.
#[cfg(any(
    feature = "gzip-decode",
    feature = "gzip-encode",
    feature = "zlib-decode",
    feature = "zlib-encode",
    feature = "bzip2-decode",
    feature = "bzip2-encode",
    feature = "xz-decode",
    feature = "xz-encode",
    feature = "lzma-decode",
    feature = "lzma-encode",
    feature = "zstd-decode",
    feature = "zstd-encode",
    feature = "brotli-decode",
    feature = "brotli-encode",
    feature = "lz4-decode",
    feature = "lz4-encode",
))]
pub(crate) const DEFAULT_STREAM_NAME: &str = "data";

/// Extract the [`tradux_core::Archive`] payload from a [`tradux_core::Media`]
/// value, returning [`tradux_core::Error::IncompatibleMedium`] for any other
/// medium.
#[cfg(any(
    feature = "tar-encode",
    feature = "tar-gz-encode",
    feature = "tar-bz2-encode",
    feature = "tar-xz-encode",
    feature = "tar-zst-encode",
    feature = "zip-encode",
    feature = "7z-encode",
    feature = "cpio-encode",
    feature = "ar-encode",
    feature = "gzip-encode",
    feature = "zlib-encode",
    feature = "bzip2-encode",
    feature = "xz-encode",
    feature = "lzma-encode",
    feature = "zstd-encode",
    feature = "brotli-encode",
    feature = "lz4-encode",
))]
pub(crate) fn expect_archive(
    media: &tradux_core::Media,
) -> tradux_core::Result<&tradux_core::Archive> {
    match media {
        tradux_core::Media::Archive { archive, .. } => Ok(archive),
        other => Err(tradux_core::Error::IncompatibleMedium {
            expected: tradux_core::Medium::Archive,
            actual: other.medium(),
        }),
    }
}

/// Normalize an archive entry path to forward slashes without leading `./`,
/// leading `/`, or trailing `/`.
#[cfg(any(
    feature = "tar-decode",
    feature = "tar-gz-decode",
    feature = "tar-bz2-decode",
    feature = "tar-xz-decode",
    feature = "tar-zst-decode",
    feature = "zip-decode",
    feature = "7z-decode",
    feature = "lzh-decode",
    feature = "cpio-decode",
    feature = "ar-decode",
    feature = "gzip-decode",
))]
pub(crate) fn normalize_path(raw: &str) -> String {
    let replaced = raw.replace('\\', "/");
    let mut s = replaced.as_str();
    loop {
        if let Some(rest) = s.strip_prefix("./") {
            s = rest;
        } else if let Some(rest) = s.strip_prefix('/') {
            s = rest;
        } else {
            break;
        }
    }
    s.trim_end_matches('/').to_owned()
}

/// Read all remaining bytes from a [`tradux_core::ReadSeek`] stream.
#[cfg(any(
    feature = "tar-xz-decode",
    feature = "zip-decode",
    feature = "7z-decode",
    feature = "lzh-decode",
    feature = "cpio-decode",
    feature = "ar-decode",
    feature = "xz-decode",
    feature = "lzma-decode",
    feature = "zstd-decode",
    feature = "brotli-decode",
    feature = "lz4-decode",
))]
pub(crate) fn read_all(src: &mut dyn tradux_core::ReadSeek) -> tradux_core::Result<Vec<u8>> {
    let mut buf = Vec::new();
    src.read_to_end(&mut buf)?;
    Ok(buf)
}

/// Construct a single-entry [`tradux_core::Media::Archive`] from decompressed
/// stream bytes.
#[cfg(any(
    feature = "gzip-decode",
    feature = "zlib-decode",
    feature = "bzip2-decode",
    feature = "xz-decode",
    feature = "lzma-decode",
    feature = "zstd-decode",
    feature = "brotli-decode",
    feature = "lz4-decode",
))]
pub(crate) fn single_entry_media(
    path: String,
    data: Vec<u8>,
    mtime: Option<i64>,
) -> tradux_core::Media {
    let mut entry = tradux_core::ArchiveEntry::file(path, data);
    entry.mtime = mtime;
    tradux_core::Media::archive(tradux_core::Archive::new(vec![entry]))
}

/// Extract the primary regular file payload from an [`tradux_core::Archive`]
/// for single-stream encoders.
#[cfg(any(
    feature = "gzip-encode",
    feature = "zlib-encode",
    feature = "bzip2-encode",
    feature = "xz-encode",
    feature = "lzma-encode",
    feature = "zstd-encode",
    feature = "brotli-encode",
    feature = "lz4-encode",
))]
pub(crate) fn single_stream_entry(
    archive: &tradux_core::Archive,
) -> Option<&tradux_core::ArchiveEntry> {
    archive
        .entries
        .iter()
        .find(|entry| entry.kind == tradux_core::ArchiveEntryKind::File)
}

/// Compute declared [`tradux_core::Lossiness`] for a single-stream compression
/// encoder.
#[cfg(any(
    feature = "gzip-encode",
    feature = "zlib-encode",
    feature = "bzip2-encode",
    feature = "xz-encode",
    feature = "lzma-encode",
    feature = "zstd-encode",
    feature = "brotli-encode",
    feature = "lz4-encode",
))]
pub(crate) fn single_stream_lossiness(
    media: &tradux_core::Media,
    supports_name: bool,
    supports_mtime: bool,
) -> tradux_core::Lossiness {
    let tradux_core::Media::Archive { archive, .. } = media else {
        return tradux_core::Lossiness::lossless();
    };
    let mut reasons = Vec::new();
    if archive.entries.len() != 1 {
        reasons.push("single-stream compression only preserves one file entry");
    }
    if let Some(entry) = archive.entries.first() {
        if entry.kind != tradux_core::ArchiveEntryKind::File {
            reasons.push("single-stream compression only stores regular file payloads");
        }
        if !supports_name && entry.path != DEFAULT_STREAM_NAME {
            reasons.push("single-stream compression does not store entry filenames");
        }
        if supports_mtime {
            if let Some(mtime) = entry.mtime
                && u32::try_from(mtime).is_err()
            {
                reasons.push("timestamp does not fit in unsigned 32-bit Unix seconds");
            }
        } else if entry.mtime.is_some() {
            reasons.push("single-stream compression does not store modification timestamps");
        }
        if entry.mode.is_some()
            || entry.uid.is_some()
            || entry.gid.is_some()
            || entry.uname.is_some()
            || entry.gname.is_some()
            || entry.link_target.is_some()
        {
            reasons.push("single-stream compression does not store POSIX permissions or ownership");
        }
    }
    if reasons.is_empty() {
        tradux_core::Lossiness::lossless()
    } else {
        tradux_core::Lossiness::lossy(tradux_core::Cost::LOSSY, reasons)
    }
}
