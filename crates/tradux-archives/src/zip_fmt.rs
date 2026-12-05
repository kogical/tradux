//! ZIP archive format handler.
//!
//! Clean-room implementation against the PKWARE `.ZIP` File Format
//! Specification (`APPNOTE.TXT`):
//! <https://pkware.cachefly.net/webdocs/casestudies/APPNOTE.TXT>.

#[cfg(any(feature = "zip-decode", feature = "zip-encode"))]
use std::io;

#[cfg(any(feature = "zip-decode", feature = "zip-encode"))]
use tradux_core::Error;
#[cfg(any(feature = "zip-decode", feature = "zip-encode"))]
use tradux_core::FormatId;
#[cfg(any(feature = "zip-decode", feature = "zip-encode"))]
use tradux_core::FormatInfo;
#[cfg(any(feature = "zip-decode", feature = "zip-encode"))]
use tradux_core::Media;
#[cfg(any(feature = "zip-decode", feature = "zip-encode"))]
use tradux_core::Medium;
#[cfg(any(feature = "zip-decode", feature = "zip-encode"))]
use tradux_core::Result;

#[cfg(feature = "zip-decode")]
use tradux_core::{Archive, ArchiveEntry, Decoder, ReadSeek};
#[cfg(feature = "zip-encode")]
use tradux_core::{ArchiveEntryKind, Cost, Encoder, Lossiness};

/// Format descriptor for ZIP archives (`zip`).
#[cfg(any(feature = "zip-decode", feature = "zip-encode"))]
pub static ZIP_FORMAT: FormatInfo = FormatInfo {
    id: FormatId::new("zip"),
    name: "ZIP",
    medium: Medium::Archive,
    extensions: &["zip"],
    mime_types: &["application/zip"],
    lossless: true,
};

/// Unix timestamp of DOS epoch `1980-01-01 00:00:00 UTC`.
#[cfg(any(feature = "zip-decode", feature = "zip-encode"))]
const DOS_EPOCH_UNIX: i64 = 315_532_800;

/// Maximum representable DOS timestamp (`2107-12-31 23:59:58 UTC`).
#[cfg(feature = "zip-encode")]
const DOS_MAX_UNIX: i64 = 4_354_819_198;

/// Convert a civil UTC date `(year, month, day)` to days since `1970-01-01`.
#[cfg(feature = "zip-decode")]
fn days_from_civil(year: i64, month: u8, day: u8) -> i64 {
    let m = i64::from(month);
    let y = year - i64::from(m <= 2);
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * (m + if m > 2 { -3 } else { 9 }) + 2) / 5 + i64::from(day) - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// Convert days since `1970-01-01` to civil UTC `(year, month, day)`.
#[cfg(feature = "zip-encode")]
fn civil_from_days(days: i64) -> (i64, u8, u8) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = mp + if mp < 10 { 3 } else { -9 };
    let year = y + i64::from(m <= 2);
    let month = u8::try_from(m).unwrap_or(1);
    let day = u8::try_from(d).unwrap_or(1);
    (year, month, day)
}

#[cfg(feature = "zip-decode")]
fn dos_datetime_to_unix(dt: zip::DateTime) -> Option<i64> {
    let days = days_from_civil(i64::from(dt.year()), dt.month(), dt.day());
    let secs = days * 86_400
        + i64::from(dt.hour()) * 3_600
        + i64::from(dt.minute()) * 60
        + i64::from(dt.second());
    if secs <= DOS_EPOCH_UNIX {
        None
    } else {
        Some(secs)
    }
}

#[cfg(feature = "zip-encode")]
fn unix_to_dos_datetime(ts: i64) -> zip::DateTime {
    if !(DOS_EPOCH_UNIX..=DOS_MAX_UNIX).contains(&ts) {
        return zip::DateTime::default();
    }
    let days = ts.div_euclid(86_400);
    let rem = ts.rem_euclid(86_400);
    let (year, month, day) = civil_from_days(days);
    let hour = u8::try_from(rem / 3_600).unwrap_or(0);
    let minute = u8::try_from((rem % 3_600) / 60).unwrap_or(0);
    let second = u8::try_from((rem % 60) & !1).unwrap_or(0);
    let Ok(year_u16) = u16::try_from(year) else {
        return zip::DateTime::default();
    };
    zip::DateTime::from_date_and_time(year_u16, month, day, hour, minute, second)
        .unwrap_or_default()
}

/// Decoder for ZIP archives.
#[cfg(feature = "zip-decode")]
#[derive(Debug, Default, Clone, Copy)]
pub struct ZipDecoder;

#[cfg(feature = "zip-decode")]
impl Decoder for ZipDecoder {
    fn format(&self) -> &FormatInfo {
        &ZIP_FORMAT
    }

    fn decode(&self, src: &mut dyn ReadSeek) -> Result<Media> {
        let raw = crate::common::read_all(src)?;
        let mut archive = zip::ZipArchive::new(io::Cursor::new(raw))
            .map_err(|err| Error::decode(ZIP_FORMAT.id.clone(), format!("invalid zip: {err}")))?;

        let mut entries = Vec::with_capacity(archive.len());
        for idx in 0..archive.len() {
            let mut file = archive.by_index(idx).map_err(|err| {
                Error::decode(
                    ZIP_FORMAT.id.clone(),
                    format!("failed to read zip entry {idx}: {err}"),
                )
            })?;
            let raw_name = file.name().map_err(|err| {
                Error::decode(
                    ZIP_FORMAT.id.clone(),
                    format!("invalid zip entry name at index {idx}: {err}"),
                )
            })?;
            let path = crate::common::normalize_path(&raw_name);
            if path.is_empty() || path == "." {
                continue;
            }

            let mode = file.unix_mode().map(|m| m & 0o7777).filter(|&m| m != 0);
            let mtime = file.last_modified().and_then(dos_datetime_to_unix);

            let mut entry = if file.is_symlink() {
                let mut target_bytes = Vec::new();
                io::Read::read_to_end(&mut file, &mut target_bytes).map_err(|err| {
                    Error::decode(
                        ZIP_FORMAT.id.clone(),
                        format!("failed to read zip symlink `{path}`: {err}"),
                    )
                })?;
                let target = String::from_utf8_lossy(&target_bytes).into_owned();
                ArchiveEntry::symlink(path, target)
            } else if file.is_dir() {
                ArchiveEntry::directory(path)
            } else {
                let mut data = Vec::new();
                io::Read::read_to_end(&mut file, &mut data).map_err(|err| {
                    Error::decode(
                        ZIP_FORMAT.id.clone(),
                        format!("failed to read zip entry `{path}`: {err}"),
                    )
                })?;
                ArchiveEntry::file(path, data)
            };

            entry.mode = mode;
            entry.mtime = mtime;
            entries.push(entry);
        }

        Ok(Media::archive(Archive::new(entries)))
    }
}

/// Encoder for ZIP archives.
#[cfg(feature = "zip-encode")]
#[derive(Debug, Default, Clone, Copy)]
pub struct ZipEncoder;

#[cfg(feature = "zip-encode")]
impl Encoder for ZipEncoder {
    fn format(&self) -> &FormatInfo {
        &ZIP_FORMAT
    }

    fn lossiness(&self, media: &Media) -> Lossiness {
        let Media::Archive { archive, .. } = media else {
            return Lossiness::lossless();
        };
        let mut reasons = Vec::new();
        let has_ownership = archive.entries.iter().any(|entry| {
            entry.uid.is_some()
                || entry.gid.is_some()
                || entry.uname.is_some()
                || entry.gname.is_some()
        });
        if has_ownership {
            reasons.push("ZIP does not store Unix ownership (uid/gid/uname/gname)");
        }
        let has_inexact_mtime = archive.entries.iter().any(|entry| {
            entry
                .mtime
                .is_some_and(|t| t <= DOS_EPOCH_UNIX || t > DOS_MAX_UNIX || (t & 1) != 0)
        });
        if has_inexact_mtime {
            reasons.push("ZIP DOS timestamps have 2-second granularity (1980-2107)");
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
            let mut writer = zip::ZipWriter::new(&mut buf);
            for entry in &archive.entries {
                let dt = entry
                    .mtime
                    .map_or_else(zip::DateTime::default, unix_to_dos_datetime);
                let mut opts = zip::write::SimpleFileOptions::default()
                    .compression_method(zip::CompressionMethod::Deflated)
                    .last_modified_time(dt);
                if let Some(mode) = entry.mode {
                    opts = opts.unix_permissions(mode);
                } else {
                    opts = opts.unix_permissions(0);
                }

                match entry.kind {
                    ArchiveEntryKind::File => {
                        writer.start_file(&entry.path, opts).map_err(|err| {
                            Error::encode(
                                ZIP_FORMAT.id.clone(),
                                format!("failed to start zip entry `{}`: {err}", entry.path),
                            )
                        })?;
                        io::Write::write_all(&mut writer, &entry.data)?;
                    }
                    ArchiveEntryKind::Directory => {
                        writer.add_directory(&entry.path, opts).map_err(|err| {
                            Error::encode(
                                ZIP_FORMAT.id.clone(),
                                format!("failed to add zip directory `{}`: {err}", entry.path),
                            )
                        })?;
                    }
                    ArchiveEntryKind::Symlink => {
                        let target = entry.link_target.as_deref().unwrap_or("");
                        writer
                            .add_symlink(&entry.path, target, opts)
                            .map_err(|err| {
                                Error::encode(
                                    ZIP_FORMAT.id.clone(),
                                    format!("failed to add zip symlink `{}`: {err}", entry.path),
                                )
                            })?;
                    }
                    _ => {
                        return Err(Error::encode(
                            ZIP_FORMAT.id.clone(),
                            format!("unsupported archive entry kind for `{}`", entry.path),
                        ));
                    }
                }
            }
            writer.finish().map_err(|err| {
                Error::encode(
                    ZIP_FORMAT.id.clone(),
                    format!("failed to finalize zip archive: {err}"),
                )
            })?;
        }
        dst.write_all(buf.get_ref())?;
        Ok(())
    }
}
