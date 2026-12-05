//! 7z archive format handler.
//!
//! Clean-room implementation against the public 7z format specification:
//! <https://www.7-zip.org/7z.html>.

#[cfg(any(feature = "7z-decode", feature = "7z-encode"))]
use std::io;

#[cfg(any(feature = "7z-decode", feature = "7z-encode"))]
use tradux_core::Error;
#[cfg(any(feature = "7z-decode", feature = "7z-encode"))]
use tradux_core::FormatId;
#[cfg(any(feature = "7z-decode", feature = "7z-encode"))]
use tradux_core::FormatInfo;
#[cfg(any(feature = "7z-decode", feature = "7z-encode"))]
use tradux_core::Media;
#[cfg(any(feature = "7z-decode", feature = "7z-encode"))]
use tradux_core::Medium;
#[cfg(any(feature = "7z-decode", feature = "7z-encode"))]
use tradux_core::Result;

#[cfg(feature = "7z-decode")]
use tradux_core::{Archive, ArchiveEntry, Decoder, ReadSeek};
#[cfg(feature = "7z-encode")]
use tradux_core::{ArchiveEntryKind, Cost, Encoder, Lossiness};

/// Format descriptor for 7z archives (`7z`).
#[cfg(any(feature = "7z-decode", feature = "7z-encode"))]
pub static SEVENZ_FORMAT: FormatInfo = FormatInfo {
    id: FormatId::new("7z"),
    name: "7z",
    medium: Medium::Archive,
    extensions: &["7z"],
    mime_types: &["application/x-7z-compressed"],
    lossless: true,
};

#[cfg(any(feature = "7z-decode", feature = "7z-encode"))]
const NT_TICKS_PER_SEC: u64 = 10_000_000;
#[cfg(any(feature = "7z-decode", feature = "7z-encode"))]
const NT_UNIX_EPOCH_TICKS: u64 = 134_774 * 86_400 * NT_TICKS_PER_SEC;

#[cfg(feature = "7z-decode")]
fn nt_time_to_unix(nt: sevenz_rust2::NtTime) -> Option<i64> {
    let ticks: u64 = nt.into();
    if ticks == 0 {
        return None;
    }
    if ticks >= NT_UNIX_EPOCH_TICKS {
        i64::try_from((ticks - NT_UNIX_EPOCH_TICKS) / NT_TICKS_PER_SEC).ok()
    } else {
        i64::try_from((NT_UNIX_EPOCH_TICKS - ticks) / NT_TICKS_PER_SEC)
            .ok()
            .map(|secs| -secs)
    }
}

#[cfg(feature = "7z-encode")]
fn unix_to_nt_time(secs: i64) -> Option<sevenz_rust2::NtTime> {
    if secs >= 0 {
        let offset = u64::try_from(secs).ok()?.checked_mul(NT_TICKS_PER_SEC)?;
        Some(sevenz_rust2::NtTime::new(
            NT_UNIX_EPOCH_TICKS.checked_add(offset)?,
        ))
    } else {
        let offset = u64::try_from(secs.checked_neg()?)
            .ok()?
            .checked_mul(NT_TICKS_PER_SEC)?;
        Some(sevenz_rust2::NtTime::new(
            NT_UNIX_EPOCH_TICKS.checked_sub(offset)?,
        ))
    }
}

/// Decoder for 7z archives.
#[cfg(feature = "7z-decode")]
#[derive(Debug, Default, Clone, Copy)]
pub struct SevenZDecoder;

#[cfg(feature = "7z-decode")]
impl Decoder for SevenZDecoder {
    fn format(&self) -> &FormatInfo {
        &SEVENZ_FORMAT
    }

    fn decode(&self, src: &mut dyn ReadSeek) -> Result<Media> {
        let raw = crate::common::read_all(src)?;
        let mut reader =
            sevenz_rust2::ArchiveReader::new(io::Cursor::new(raw), sevenz_rust2::Password::empty())
                .map_err(|err| {
                    Error::decode(SEVENZ_FORMAT.id.clone(), format!("invalid 7z: {err}"))
                })?;

        let mut entries = Vec::new();
        reader
            .for_each_entries(|entry, data_reader| {
                let path = crate::common::normalize_path(entry.name());
                if path.is_empty() || path == "." {
                    return Ok(true);
                }
                let mtime = if entry.has_last_modified_date {
                    nt_time_to_unix(entry.last_modified_date)
                } else {
                    None
                };

                let mut parsed = if entry.is_directory {
                    ArchiveEntry::directory(path)
                } else {
                    let mut data = Vec::new();
                    io::Read::read_to_end(data_reader, &mut data)?;
                    ArchiveEntry::file(path, data)
                };
                parsed.mtime = mtime;
                entries.push(parsed);
                Ok(true)
            })
            .map_err(|err| {
                Error::decode(
                    SEVENZ_FORMAT.id.clone(),
                    format!("failed to decode 7z entries: {err}"),
                )
            })?;

        Ok(Media::archive(Archive::new(entries)))
    }
}

/// Encoder for 7z archives.
#[cfg(feature = "7z-encode")]
#[derive(Debug, Default, Clone, Copy)]
pub struct SevenZEncoder;

#[cfg(feature = "7z-encode")]
impl Encoder for SevenZEncoder {
    fn format(&self) -> &FormatInfo {
        &SEVENZ_FORMAT
    }

    fn lossiness(&self, media: &Media) -> Lossiness {
        let Media::Archive { archive, .. } = media else {
            return Lossiness::lossless();
        };
        let mut reasons = Vec::new();
        if archive
            .entries
            .iter()
            .any(|e| e.kind == ArchiveEntryKind::Symlink)
        {
            reasons.push("7z encoder does not preserve symbolic links");
        }
        if archive.entries.iter().any(|e| e.mode.is_some()) {
            reasons.push("7z encoder does not store POSIX permission bits");
        }
        if archive
            .entries
            .iter()
            .any(|e| e.uid.is_some() || e.gid.is_some() || e.uname.is_some() || e.gname.is_some())
        {
            reasons.push("7z does not store Unix ownership (uid/gid/uname/gname)");
        }
        if archive
            .entries
            .iter()
            .any(|e| e.mtime.is_some_and(|t| unix_to_nt_time(t).is_none()))
        {
            reasons.push("7z NT timestamps cannot represent dates before 1601");
        }
        if reasons.is_empty() {
            Lossiness::lossless()
        } else {
            Lossiness::lossy(Cost::LOSSY, reasons)
        }
    }

    fn encode(&self, media: &Media, dst: &mut dyn io::Write) -> Result<()> {
        let archive = crate::common::expect_archive(media)?;
        let mut buf = io::Cursor::new(Vec::new());
        {
            let mut writer = sevenz_rust2::ArchiveWriter::new(&mut buf).map_err(|err| {
                Error::encode(
                    SEVENZ_FORMAT.id.clone(),
                    format!("failed to initialize 7z writer: {err}"),
                )
            })?;

            for entry in &archive.entries {
                match entry.kind {
                    ArchiveEntryKind::File => {
                        let mut sz_entry = sevenz_rust2::ArchiveEntry::new_file(&entry.path);
                        if let Some(nt) = entry.mtime.and_then(unix_to_nt_time) {
                            sz_entry.has_last_modified_date = true;
                            sz_entry.last_modified_date = nt;
                        }
                        writer
                            .push_archive_entry(sz_entry, Some(entry.data.as_slice()))
                            .map_err(|err| {
                                Error::encode(
                                    SEVENZ_FORMAT.id.clone(),
                                    format!("failed to write 7z file `{}`: {err}", entry.path),
                                )
                            })?;
                    }
                    ArchiveEntryKind::Directory => {
                        let mut sz_entry = sevenz_rust2::ArchiveEntry::new_directory(&entry.path);
                        if let Some(nt) = entry.mtime.and_then(unix_to_nt_time) {
                            sz_entry.has_last_modified_date = true;
                            sz_entry.last_modified_date = nt;
                        }
                        writer
                            .push_archive_entry(sz_entry, None::<&[u8]>)
                            .map_err(|err| {
                                Error::encode(
                                    SEVENZ_FORMAT.id.clone(),
                                    format!("failed to write 7z directory `{}`: {err}", entry.path),
                                )
                            })?;
                    }
                    ArchiveEntryKind::Symlink => {}
                    _ => {
                        return Err(Error::encode(
                            SEVENZ_FORMAT.id.clone(),
                            format!("unsupported archive entry kind for `{}`", entry.path),
                        ));
                    }
                }
            }

            writer.finish().map_err(|err| {
                Error::encode(
                    SEVENZ_FORMAT.id.clone(),
                    format!("failed to finalize 7z archive: {err}"),
                )
            })?;
        }
        dst.write_all(buf.get_ref())?;
        Ok(())
    }
}
