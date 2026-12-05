//! Pure-Rust Unix `ar` archive format handler (GNU/SVR4 & BSD extensions).
//!
//! Clean-room implementation against the public Unix `ar(5)` format
//! specification:
//! <https://man7.org/linux/man-pages/man5/ar.5.html>.

#[cfg(feature = "ar-encode")]
use std::io;

#[cfg(any(feature = "ar-decode", feature = "ar-encode"))]
use tradux_core::Error;
#[cfg(any(feature = "ar-decode", feature = "ar-encode"))]
use tradux_core::FormatId;
#[cfg(any(feature = "ar-decode", feature = "ar-encode"))]
use tradux_core::FormatInfo;
#[cfg(any(feature = "ar-decode", feature = "ar-encode"))]
use tradux_core::Media;
#[cfg(any(feature = "ar-decode", feature = "ar-encode"))]
use tradux_core::Medium;
#[cfg(any(feature = "ar-decode", feature = "ar-encode"))]
use tradux_core::Result;

#[cfg(feature = "ar-decode")]
use tradux_core::{Archive, ArchiveEntry, Decoder, ReadSeek};
#[cfg(feature = "ar-encode")]
use tradux_core::{ArchiveEntryKind, Cost, Encoder, Lossiness};

/// Format descriptor for Unix AR archives (`ar`).
#[cfg(any(feature = "ar-decode", feature = "ar-encode"))]
pub static AR_FORMAT: FormatInfo = FormatInfo {
    id: FormatId::new("ar"),
    name: "Unix AR",
    medium: Medium::Archive,
    extensions: &["ar", "a"],
    mime_types: &["application/x-archive"],
    lossless: true,
};

#[cfg(any(feature = "ar-decode", feature = "ar-encode"))]
const AR_MAGIC: &[u8; 8] = b"!<arch>\n";
#[cfg(any(feature = "ar-decode", feature = "ar-encode"))]
const AR_HEADER_LEN: usize = 60;
#[cfg(any(feature = "ar-decode", feature = "ar-encode"))]
const AR_HEADER_END: &[u8; 2] = b"`\n";

#[cfg(feature = "ar-decode")]
fn parse_ascii_trimmed(slice: &[u8], field: &str) -> Result<String> {
    let text = std::str::from_utf8(slice).map_err(|_| {
        Error::decode(
            AR_FORMAT.id.clone(),
            format!("non-UTF-8 bytes in ar header field `{field}`"),
        )
    })?;
    Ok(text.trim().to_owned())
}

#[cfg(feature = "ar-decode")]
fn resolve_gnu_long_name(table: &[u8], offset: usize) -> Result<String> {
    let slice = table.get(offset..).ok_or_else(|| {
        Error::decode(
            AR_FORMAT.id.clone(),
            format!("ar GNU filename offset {offset} out of bounds"),
        )
    })?;
    let end = slice
        .iter()
        .position(|&b| b == b'\n' || b == b'\0')
        .unwrap_or(slice.len());
    let name_bytes = slice[..end].strip_suffix(b"/").unwrap_or(&slice[..end]);
    std::str::from_utf8(name_bytes)
        .map(str::to_owned)
        .map_err(|_| Error::decode(AR_FORMAT.id.clone(), "non-UTF-8 ar GNU long filename"))
}

#[cfg(feature = "ar-decode")]
fn resolve_member_name<'a>(
    raw_ident: &str,
    gnu_names: &[u8],
    payload: &'a [u8],
) -> Result<(String, &'a [u8])> {
    if let Some(rest) = raw_ident.strip_prefix("#1/") {
        let name_len = rest.parse::<usize>().map_err(|_| {
            Error::decode(
                AR_FORMAT.id.clone(),
                format!("invalid BSD ar long name length `{rest}`"),
            )
        })?;
        if name_len > payload.len() {
            return Err(Error::decode(
                AR_FORMAT.id.clone(),
                "BSD ar long filename exceeds member payload",
            ));
        }
        let name_slice = &payload[..name_len];
        let trimmed = name_slice
            .iter()
            .position(|&b| b == 0)
            .map_or(name_slice, |end| &name_slice[..end]);
        let parsed_name = std::str::from_utf8(trimmed)
            .map(str::to_owned)
            .map_err(|_| Error::decode(AR_FORMAT.id.clone(), "non-UTF-8 BSD ar long filename"))?;
        Ok((parsed_name, &payload[name_len..]))
    } else if let Some(offset_str) = raw_ident.strip_prefix('/') {
        let offset = offset_str.parse::<usize>().map_err(|_| {
            Error::decode(
                AR_FORMAT.id.clone(),
                format!("invalid GNU ar filename offset `{offset_str}`"),
            )
        })?;
        Ok((resolve_gnu_long_name(gnu_names, offset)?, payload))
    } else {
        let name = raw_ident.strip_suffix('/').unwrap_or(raw_ident).to_owned();
        Ok((name, payload))
    }
}

/// Decoder for Unix `ar` archives (supporting GNU `//` and BSD `#1/` long names).
#[cfg(feature = "ar-decode")]
#[derive(Debug, Default, Clone, Copy)]
pub struct ArDecoder;

#[cfg(feature = "ar-decode")]
impl Decoder for ArDecoder {
    fn format(&self) -> &FormatInfo {
        &AR_FORMAT
    }

    fn decode(&self, src: &mut dyn ReadSeek) -> Result<Media> {
        let raw = crate::common::read_all(src)?;
        if raw.len() < AR_MAGIC.len() || &raw[..AR_MAGIC.len()] != AR_MAGIC {
            return Err(Error::decode(
                AR_FORMAT.id.clone(),
                "invalid ar magic header (expected `!<arch>\\n`)",
            ));
        }

        let mut pos = AR_MAGIC.len();
        let mut gnu_names: Vec<u8> = Vec::new();
        let mut entries = Vec::new();

        while pos < raw.len() {
            let header = raw
                .get(pos..pos + AR_HEADER_LEN)
                .ok_or_else(|| Error::decode(AR_FORMAT.id.clone(), "truncated ar member header"))?;
            if &header[58..60] != AR_HEADER_END {
                return Err(Error::decode(
                    AR_FORMAT.id.clone(),
                    "invalid ar member header terminator",
                ));
            }

            let raw_ident = parse_ascii_trimmed(&header[0..16], "identifier")?;
            let mtime_str = parse_ascii_trimmed(&header[16..28], "mtime")?;
            let uid_str = parse_ascii_trimmed(&header[28..34], "uid")?;
            let gid_str = parse_ascii_trimmed(&header[34..40], "gid")?;
            let mode_str = parse_ascii_trimmed(&header[40..48], "mode")?;
            let size_str = parse_ascii_trimmed(&header[48..58], "size")?;

            let size = size_str.parse::<usize>().map_err(|_| {
                Error::decode(
                    AR_FORMAT.id.clone(),
                    format!("invalid ar member size `{size_str}`"),
                )
            })?;

            let data_start = pos + AR_HEADER_LEN;
            let data_end = data_start
                .checked_add(size)
                .ok_or_else(|| Error::decode(AR_FORMAT.id.clone(), "ar member size overflow"))?;
            let payload = raw
                .get(data_start..data_end)
                .ok_or_else(|| Error::decode(AR_FORMAT.id.clone(), "truncated ar member data"))?;

            pos = data_end + (size % 2);
            if pos > raw.len() {
                pos = raw.len();
            }

            // GNU extended filename table
            if raw_ident == "//" {
                gnu_names = payload.to_vec();
                continue;
            }
            // GNU / SVR4 symbol table
            if raw_ident == "/" || raw_ident == "/SYM64/" {
                continue;
            }

            let (name, file_data) = resolve_member_name(&raw_ident, &gnu_names, payload)?;

            let path = crate::common::normalize_path(&name);
            if path.is_empty() || path == "." {
                continue;
            }

            let mtime = mtime_str.parse::<i64>().ok().filter(|&t| t != 0);
            let uid = uid_str.parse::<u64>().ok().filter(|&u| u != 0);
            let gid = gid_str.parse::<u64>().ok().filter(|&g| g != 0);
            let mode = u32::from_str_radix(&mode_str, 8)
                .ok()
                .map(|m| m & 0o7777)
                .filter(|&m| m != 0);

            let mut entry = ArchiveEntry::file(path, file_data.to_vec());
            entry.mode = mode;
            entry.mtime = mtime;
            entry.uid = uid;
            entry.gid = gid;
            entries.push(entry);
        }

        Ok(Media::archive(Archive::new(entries)))
    }
}

/// Encoder for Unix `ar` archives using GNU `//` long filename table when needed.
#[cfg(feature = "ar-encode")]
#[derive(Debug, Default, Clone, Copy)]
pub struct ArEncoder;

#[cfg(feature = "ar-encode")]
fn write_ar_member(
    dst: &mut dyn io::Write,
    ident: &str,
    mtime: u64,
    uid: u64,
    gid: u64,
    mode: u32,
    data: &[u8],
) -> Result<()> {
    writeln!(
        dst,
        "{ident:<16}{mtime:<12}{uid:<6}{gid:<6}{mode:<8o}{:<10}`",
        data.len()
    )?;
    dst.write_all(data)?;
    if data.len() % 2 == 1 {
        dst.write_all(b"\n")?;
    }
    Ok(())
}

#[cfg(feature = "ar-encode")]
impl Encoder for ArEncoder {
    fn format(&self) -> &FormatInfo {
        &AR_FORMAT
    }

    fn lossiness(&self, media: &Media) -> Lossiness {
        let Media::Archive { archive, .. } = media else {
            return Lossiness::lossless();
        };
        let mut reasons = Vec::new();
        if archive
            .entries
            .iter()
            .any(|e| e.kind != ArchiveEntryKind::File)
        {
            reasons
                .push("Unix AR only stores regular files (directories and symlinks are omitted)");
        }
        if archive
            .entries
            .iter()
            .any(|e| e.uname.is_some() || e.gname.is_some())
        {
            reasons.push("Unix AR does not store owner user/group names");
        }
        if archive.entries.iter().any(|e| {
            e.mtime.is_some_and(|t| !(0..=999_999_999_999).contains(&t))
                || e.uid.is_some_and(|u| u > 999_999)
                || e.gid.is_some_and(|g| g > 999_999)
        }) {
            reasons.push("Unix AR header fields have fixed decimal width limits");
        }
        if reasons.is_empty() {
            Lossiness::lossless()
        } else {
            Lossiness::lossy(Cost::LOSSY, reasons)
        }
    }

    fn encode(&self, media: &Media, dst: &mut dyn io::Write) -> Result<()> {
        let archive = crate::common::expect_archive(media)?;
        dst.write_all(AR_MAGIC)?;

        let files: Vec<_> = archive
            .entries
            .iter()
            .filter(|e| e.kind == ArchiveEntryKind::File)
            .collect();

        // Build GNU `//` extended filename table for any name > 15 bytes or containing '/'.
        let mut gnu_table = Vec::new();
        let mut idents = Vec::with_capacity(files.len());
        for entry in &files {
            if entry.path.len() > 15 || entry.path.contains('/') {
                let offset = gnu_table.len();
                gnu_table.extend_from_slice(entry.path.as_bytes());
                gnu_table.extend_from_slice(b"/\n");
                idents.push(format!("/{offset}"));
            } else {
                idents.push(format!("{}/", entry.path));
            }
        }

        if !gnu_table.is_empty() {
            write_ar_member(dst, "//", 0, 0, 0, 0, &gnu_table)?;
        }

        for (entry, ident) in files.iter().zip(idents.iter()) {
            let mtime = entry
                .mtime
                .and_then(|t| u64::try_from(t).ok())
                .map_or(0, |t| t.min(999_999_999_999));
            let uid = entry.uid.map_or(0, |u| u.min(999_999));
            let gid = entry.gid.map_or(0, |g| g.min(999_999));
            let mode = entry.mode.map_or(0, |m| m & 0o7777);
            write_ar_member(dst, ident, mtime, uid, gid, mode, &entry.data)?;
        }

        Ok(())
    }
}
