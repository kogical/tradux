//! POSIX/GNU TAR and compressed TAR (`tar-gz`, `tar-bz2`, `tar-xz`, `tar-zst`)
//! format handlers.
//!
//! Clean-room implementation against the POSIX.1-1988 `ustar` / POSIX.1-2001
//! `pax` specification:
//! <https://pubs.opengroup.org/onlinepubs/9699919799/utilities/pax.html>
//! and the GNU tar archive format specification:
//! <https://www.gnu.org/software/tar/manual/html_node/Standard.html>.

#[cfg(any(
    feature = "tar-decode",
    feature = "tar-encode",
    feature = "tar-gz-decode",
    feature = "tar-gz-encode",
    feature = "tar-bz2-decode",
    feature = "tar-bz2-encode",
    feature = "tar-xz-decode",
    feature = "tar-xz-encode",
    feature = "tar-zst-decode",
    feature = "tar-zst-encode",
))]
use std::io;

#[cfg(any(
    feature = "tar-decode",
    feature = "tar-encode",
    feature = "tar-gz-decode",
    feature = "tar-gz-encode",
    feature = "tar-bz2-decode",
    feature = "tar-bz2-encode",
    feature = "tar-xz-decode",
    feature = "tar-xz-encode",
    feature = "tar-zst-decode",
    feature = "tar-zst-encode",
))]
use tradux_core::{Archive, Error, FormatId, FormatInfo, Media, Medium, Result};

#[cfg(any(
    feature = "tar-decode",
    feature = "tar-gz-decode",
    feature = "tar-bz2-decode",
    feature = "tar-xz-decode",
    feature = "tar-zst-decode",
))]
use tradux_core::{ArchiveEntry, Decoder, ReadSeek};

#[cfg(any(
    feature = "tar-encode",
    feature = "tar-gz-encode",
    feature = "tar-bz2-encode",
    feature = "tar-xz-encode",
    feature = "tar-zst-encode",
))]
use tradux_core::{ArchiveEntryKind, Cost, Encoder, Lossiness};

#[cfg(any(
    feature = "tar-decode",
    feature = "tar-gz-decode",
    feature = "tar-bz2-decode",
    feature = "tar-xz-decode",
    feature = "tar-zst-decode",
))]
use crate::common::normalize_path;

#[cfg(any(
    feature = "tar-encode",
    feature = "tar-gz-encode",
    feature = "tar-bz2-encode",
    feature = "tar-xz-encode",
    feature = "tar-zst-encode",
))]
use crate::common::expect_archive;

/// Format descriptor for uncompressed TAR (`tar`).
#[cfg(any(feature = "tar-decode", feature = "tar-encode"))]
pub static TAR_FORMAT: FormatInfo = FormatInfo {
    id: FormatId::new("tar"),
    name: "TAR",
    medium: Medium::Archive,
    extensions: &["tar"],
    mime_types: &["application/x-tar"],
    lossless: true,
};

/// Format descriptor for Gzip-compressed TAR (`tar-gz`).
#[cfg(any(feature = "tar-gz-decode", feature = "tar-gz-encode"))]
pub static TAR_GZ_FORMAT: FormatInfo = FormatInfo {
    id: FormatId::new("tar-gz"),
    name: "Gzip-compressed TAR",
    medium: Medium::Archive,
    extensions: &["tar.gz", "tgz"],
    mime_types: &["application/x-tar+gzip", "application/x-gtar"],
    lossless: true,
};

/// Format descriptor for Bzip2-compressed TAR (`tar-bz2`).
#[cfg(any(feature = "tar-bz2-decode", feature = "tar-bz2-encode"))]
pub static TAR_BZ2_FORMAT: FormatInfo = FormatInfo {
    id: FormatId::new("tar-bz2"),
    name: "Bzip2-compressed TAR",
    medium: Medium::Archive,
    extensions: &["tar.bz2", "tbz2", "tbz"],
    mime_types: &["application/x-bzip2-compressed-tar"],
    lossless: true,
};

/// Format descriptor for XZ-compressed TAR (`tar-xz`).
#[cfg(any(feature = "tar-xz-decode", feature = "tar-xz-encode"))]
pub static TAR_XZ_FORMAT: FormatInfo = FormatInfo {
    id: FormatId::new("tar-xz"),
    name: "XZ-compressed TAR",
    medium: Medium::Archive,
    extensions: &["tar.xz", "txz"],
    mime_types: &["application/x-xz-compressed-tar"],
    lossless: true,
};

/// Format descriptor for Zstandard-compressed TAR (`tar-zst`).
#[cfg(any(feature = "tar-zst-decode", feature = "tar-zst-encode"))]
pub static TAR_ZST_FORMAT: FormatInfo = FormatInfo {
    id: FormatId::new("tar-zst"),
    name: "Zstandard-compressed TAR",
    medium: Medium::Archive,
    extensions: &["tar.zst", "tzst"],
    mime_types: &["application/x-zstd-compressed-tar"],
    lossless: true,
};

#[cfg(any(
    feature = "tar-decode",
    feature = "tar-gz-decode",
    feature = "tar-bz2-decode",
    feature = "tar-xz-decode",
    feature = "tar-zst-decode",
))]
pub(crate) fn decode_tar_reader<R: io::Read>(reader: R, format: &FormatId) -> Result<Media> {
    let mut archive = tar::Archive::new(reader);
    let raw_entries = archive.entries().map_err(|err| {
        Error::decode(format.clone(), format!("failed to read tar entries: {err}"))
    })?;

    let mut entries = Vec::new();
    for entry_res in raw_entries {
        let mut entry = entry_res
            .map_err(|err| Error::decode(format.clone(), format!("invalid tar entry: {err}")))?;
        let raw_path = entry
            .path()
            .map_err(|err| Error::decode(format.clone(), format!("invalid tar entry path: {err}")))?
            .to_string_lossy()
            .into_owned();
        let path = normalize_path(&raw_path);
        if path.is_empty() || path == "." {
            continue;
        }

        let header = entry.header();
        let entry_type = header.entry_type();
        let mode = header.mode().ok().filter(|&m| m != 0).map(|m| m & 0o7777);
        let mtime = header
            .mtime()
            .ok()
            .filter(|&t| t != 0)
            .and_then(|t| i64::try_from(t).ok());
        let uid = header.uid().ok().filter(|&u| u != 0);
        let gid = header.gid().ok().filter(|&g| g != 0);
        let uname = header
            .username()
            .ok()
            .flatten()
            .filter(|s| !s.is_empty())
            .map(str::to_owned);
        let gname = header
            .groupname()
            .ok()
            .flatten()
            .filter(|s| !s.is_empty())
            .map(str::to_owned);

        let mut parsed = if entry_type.is_file() {
            let mut data = Vec::new();
            io::Read::read_to_end(&mut entry, &mut data).map_err(|err| {
                Error::decode(
                    format.clone(),
                    format!("failed to read tar entry data: {err}"),
                )
            })?;
            ArchiveEntry::file(path, data)
        } else if entry_type.is_dir() {
            ArchiveEntry::directory(path)
        } else if entry_type.is_symlink() {
            let target = entry
                .link_name()
                .map_err(|err| {
                    Error::decode(format.clone(), format!("invalid tar symlink target: {err}"))
                })?
                .map_or_default(|p| p.to_string_lossy().into_owned());
            ArchiveEntry::symlink(path, target)
        } else {
            continue;
        };

        parsed.mode = mode;
        parsed.mtime = mtime;
        parsed.uid = uid;
        parsed.gid = gid;
        parsed.uname = uname;
        parsed.gname = gname;
        entries.push(parsed);
    }

    Ok(Media::archive(Archive::new(entries)))
}

#[cfg(any(
    feature = "tar-encode",
    feature = "tar-gz-encode",
    feature = "tar-bz2-encode",
    feature = "tar-xz-encode",
    feature = "tar-zst-encode",
))]
pub(crate) fn tar_lossiness(media: &Media) -> Lossiness {
    let Media::Archive { archive, .. } = media else {
        return Lossiness::lossless();
    };
    let mut reasons = Vec::new();
    if archive
        .entries
        .iter()
        .any(|entry| entry.mtime.is_some_and(|t| t < 0))
    {
        reasons.push("TAR headers cannot represent negative Unix timestamps");
    }
    if reasons.is_empty() {
        Lossiness::lossless()
    } else {
        Lossiness::lossy(Cost::LOSSY, reasons)
    }
}

#[cfg(any(
    feature = "tar-encode",
    feature = "tar-gz-encode",
    feature = "tar-bz2-encode",
    feature = "tar-xz-encode",
    feature = "tar-zst-encode",
))]
pub(crate) fn encode_tar_writer<W: io::Write>(
    archive: &Archive,
    writer: W,
    format: FormatId,
) -> Result<W> {
    let mut builder = tar::Builder::new(writer);
    builder.mode(tar::HeaderMode::Deterministic);

    for entry in &archive.entries {
        let mut header = tar::Header::new_gnu();
        header.set_mode(entry.mode.unwrap_or(0));
        header.set_mtime(entry.mtime.and_then(|t| u64::try_from(t).ok()).unwrap_or(0));
        header.set_uid(entry.uid.unwrap_or(0));
        header.set_gid(entry.gid.unwrap_or(0));
        if let Some(ref uname) = entry.uname {
            let _ = header.set_username(uname);
        }
        if let Some(ref gname) = entry.gname {
            let _ = header.set_groupname(gname);
        }

        match entry.kind {
            ArchiveEntryKind::File => {
                header.set_entry_type(tar::EntryType::Regular);
                header.set_size(entry.data.len() as u64);
                header.set_cksum();
                builder
                    .append_data(&mut header, &entry.path, entry.data.as_slice())
                    .map_err(|err| {
                        Error::encode(
                            format.clone(),
                            format!("failed to write tar file entry `{}`: {err}", entry.path),
                        )
                    })?;
            }
            ArchiveEntryKind::Directory => {
                header.set_entry_type(tar::EntryType::Directory);
                header.set_size(0);
                header.set_cksum();
                builder
                    .append_data(&mut header, &entry.path, io::empty())
                    .map_err(|err| {
                        Error::encode(
                            format.clone(),
                            format!("failed to write tar directory `{}`: {err}", entry.path),
                        )
                    })?;
            }
            ArchiveEntryKind::Symlink => {
                header.set_entry_type(tar::EntryType::Symlink);
                header.set_size(0);
                let target = entry.link_target.as_deref().unwrap_or("");
                builder
                    .append_link(&mut header, &entry.path, target)
                    .map_err(|err| {
                        Error::encode(
                            format.clone(),
                            format!("failed to write tar symlink `{}`: {err}", entry.path),
                        )
                    })?;
            }
            _ => {
                return Err(Error::encode(
                    format,
                    format!("unsupported archive entry kind for `{}`", entry.path),
                ));
            }
        }
    }

    builder
        .into_inner()
        .map_err(|err| Error::encode(format, format!("failed to finalize tar archive: {err}")))
}

/// Decoder for uncompressed TAR archives.
#[cfg(feature = "tar-decode")]
#[derive(Debug, Default, Clone, Copy)]
pub struct TarDecoder;

#[cfg(feature = "tar-decode")]
impl Decoder for TarDecoder {
    fn format(&self) -> &FormatInfo {
        &TAR_FORMAT
    }

    fn decode(&self, src: &mut dyn ReadSeek) -> Result<Media> {
        decode_tar_reader(src, &TAR_FORMAT.id)
    }
}

/// Encoder for uncompressed TAR archives.
#[cfg(feature = "tar-encode")]
#[derive(Debug, Default, Clone, Copy)]
pub struct TarEncoder;

#[cfg(feature = "tar-encode")]
impl Encoder for TarEncoder {
    fn format(&self) -> &FormatInfo {
        &TAR_FORMAT
    }

    fn lossiness(&self, media: &Media) -> Lossiness {
        tar_lossiness(media)
    }

    fn encode(&self, media: &Media, dst: &mut dyn io::Write) -> Result<()> {
        let archive = expect_archive(media)?;
        encode_tar_writer(archive, dst, TAR_FORMAT.id.clone())?;
        Ok(())
    }
}

/// Decoder for Gzip-compressed TAR archives (`.tar.gz` / `.tgz`).
#[cfg(feature = "tar-gz-decode")]
#[derive(Debug, Default, Clone, Copy)]
pub struct TarGzDecoder;

#[cfg(feature = "tar-gz-decode")]
impl Decoder for TarGzDecoder {
    fn format(&self) -> &FormatInfo {
        &TAR_GZ_FORMAT
    }

    fn decode(&self, src: &mut dyn ReadSeek) -> Result<Media> {
        let gz = flate2::read::GzDecoder::new(src);
        decode_tar_reader(gz, &TAR_GZ_FORMAT.id)
    }
}

/// Encoder for Gzip-compressed TAR archives (`.tar.gz` / `.tgz`).
#[cfg(feature = "tar-gz-encode")]
#[derive(Debug, Default, Clone, Copy)]
pub struct TarGzEncoder;

#[cfg(feature = "tar-gz-encode")]
impl Encoder for TarGzEncoder {
    fn format(&self) -> &FormatInfo {
        &TAR_GZ_FORMAT
    }

    fn lossiness(&self, media: &Media) -> Lossiness {
        tar_lossiness(media)
    }

    fn encode(&self, media: &Media, dst: &mut dyn io::Write) -> Result<()> {
        let archive = expect_archive(media)?;
        let gz = flate2::GzBuilder::new()
            .mtime(0)
            .write(dst, flate2::Compression::default());
        let gz = encode_tar_writer(archive, gz, TAR_GZ_FORMAT.id.clone())?;
        gz.finish()?;
        Ok(())
    }
}

/// Decoder for Bzip2-compressed TAR archives (`.tar.bz2` / `.tbz2`).
#[cfg(feature = "tar-bz2-decode")]
#[derive(Debug, Default, Clone, Copy)]
pub struct TarBz2Decoder;

#[cfg(feature = "tar-bz2-decode")]
impl Decoder for TarBz2Decoder {
    fn format(&self) -> &FormatInfo {
        &TAR_BZ2_FORMAT
    }

    fn decode(&self, src: &mut dyn ReadSeek) -> Result<Media> {
        let bz = bzip2::read::BzDecoder::new(src);
        decode_tar_reader(bz, &TAR_BZ2_FORMAT.id)
    }
}

/// Encoder for Bzip2-compressed TAR archives (`.tar.bz2` / `.tbz2`).
#[cfg(feature = "tar-bz2-encode")]
#[derive(Debug, Default, Clone, Copy)]
pub struct TarBz2Encoder;

#[cfg(feature = "tar-bz2-encode")]
impl Encoder for TarBz2Encoder {
    fn format(&self) -> &FormatInfo {
        &TAR_BZ2_FORMAT
    }

    fn lossiness(&self, media: &Media) -> Lossiness {
        tar_lossiness(media)
    }

    fn encode(&self, media: &Media, dst: &mut dyn io::Write) -> Result<()> {
        let archive = expect_archive(media)?;
        let bz = bzip2::write::BzEncoder::new(dst, bzip2::Compression::default());
        let bz = encode_tar_writer(archive, bz, TAR_BZ2_FORMAT.id.clone())?;
        bz.finish()?;
        Ok(())
    }
}

/// Decoder for XZ-compressed TAR archives (`.tar.xz` / `.txz`).
#[cfg(feature = "tar-xz-decode")]
#[derive(Debug, Default, Clone, Copy)]
pub struct TarXzDecoder;

#[cfg(feature = "tar-xz-decode")]
impl Decoder for TarXzDecoder {
    fn format(&self) -> &FormatInfo {
        &TAR_XZ_FORMAT
    }

    fn decode(&self, src: &mut dyn ReadSeek) -> Result<Media> {
        let raw = crate::common::read_all(src)?;
        let mut tar_bytes = Vec::new();
        lzma_rs::xz_decompress(&mut io::Cursor::new(&raw), &mut tar_bytes).map_err(|err| {
            Error::decode(
                TAR_XZ_FORMAT.id.clone(),
                format!("failed to decompress xz stream: {err}"),
            )
        })?;
        decode_tar_reader(io::Cursor::new(tar_bytes), &TAR_XZ_FORMAT.id)
    }
}

/// Encoder for XZ-compressed TAR archives (`.tar.xz` / `.txz`).
#[cfg(feature = "tar-xz-encode")]
#[derive(Debug, Default, Clone, Copy)]
pub struct TarXzEncoder;

#[cfg(feature = "tar-xz-encode")]
impl Encoder for TarXzEncoder {
    fn format(&self) -> &FormatInfo {
        &TAR_XZ_FORMAT
    }

    fn lossiness(&self, media: &Media) -> Lossiness {
        tar_lossiness(media)
    }

    fn encode(&self, media: &Media, mut dst: &mut dyn io::Write) -> Result<()> {
        let archive = expect_archive(media)?;
        let tar_bytes = encode_tar_writer(archive, Vec::new(), TAR_XZ_FORMAT.id.clone())?;
        lzma_rs::xz_compress(&mut io::Cursor::new(&tar_bytes), &mut dst).map_err(|err| {
            Error::encode(
                TAR_XZ_FORMAT.id.clone(),
                format!("failed to compress xz stream: {err}"),
            )
        })?;
        Ok(())
    }
}

/// Decoder for Zstandard-compressed TAR archives (`.tar.zst` / `.tzst`).
#[cfg(feature = "tar-zst-decode")]
#[derive(Debug, Default, Clone, Copy)]
pub struct TarZstDecoder;

#[cfg(feature = "tar-zst-decode")]
impl Decoder for TarZstDecoder {
    fn format(&self) -> &FormatInfo {
        &TAR_ZST_FORMAT
    }

    fn decode(&self, src: &mut dyn ReadSeek) -> Result<Media> {
        let zst = ruzstd::decoding::StreamingDecoder::new(src).map_err(|err| {
            Error::decode(
                TAR_ZST_FORMAT.id.clone(),
                format!("failed to open zstd stream: {err}"),
            )
        })?;
        decode_tar_reader(zst, &TAR_ZST_FORMAT.id)
    }
}

/// Encoder for Zstandard-compressed TAR archives (`.tar.zst` / `.tzst`).
#[cfg(feature = "tar-zst-encode")]
#[derive(Debug, Default, Clone, Copy)]
pub struct TarZstEncoder;

#[cfg(feature = "tar-zst-encode")]
impl Encoder for TarZstEncoder {
    fn format(&self) -> &FormatInfo {
        &TAR_ZST_FORMAT
    }

    fn lossiness(&self, media: &Media) -> Lossiness {
        tar_lossiness(media)
    }

    fn encode(&self, media: &Media, dst: &mut dyn io::Write) -> Result<()> {
        let archive = expect_archive(media)?;
        let tar_bytes = encode_tar_writer(archive, Vec::new(), TAR_ZST_FORMAT.id.clone())?;
        let compressed = ruzstd::encoding::compress_to_vec(
            tar_bytes.as_slice(),
            ruzstd::encoding::CompressionLevel::Fastest,
        );
        dst.write_all(&compressed)?;
        Ok(())
    }
}
