//! Pure-Rust CPIO (`newc` / SVR4 portable format) archive handler.
//!
//! Clean-room implementation against the public SVR4 / Linux `newc` CPIO
//! format specification:
//! <https://www.kernel.org/doc/html/latest/driver-api/early-userspace/buffer-format.html>
//! and <https://man.freebsd.org/cgi/man.cgi?query=cpio&sektion=5>.

#[cfg(feature = "cpio-encode")]
use std::io;

#[cfg(any(feature = "cpio-decode", feature = "cpio-encode"))]
use tradux_core::Error;
#[cfg(any(feature = "cpio-decode", feature = "cpio-encode"))]
use tradux_core::FormatId;
#[cfg(any(feature = "cpio-decode", feature = "cpio-encode"))]
use tradux_core::FormatInfo;
#[cfg(any(feature = "cpio-decode", feature = "cpio-encode"))]
use tradux_core::Media;
#[cfg(any(feature = "cpio-decode", feature = "cpio-encode"))]
use tradux_core::Medium;
#[cfg(any(feature = "cpio-decode", feature = "cpio-encode"))]
use tradux_core::Result;

#[cfg(feature = "cpio-decode")]
use tradux_core::{Archive, ArchiveEntry, Decoder, ReadSeek};
#[cfg(feature = "cpio-encode")]
use tradux_core::{ArchiveEntryKind, Cost, Encoder, Lossiness};

/// Format descriptor for CPIO `newc` archives (`cpio`).
#[cfg(any(feature = "cpio-decode", feature = "cpio-encode"))]
pub static CPIO_FORMAT: FormatInfo = FormatInfo {
    id: FormatId::new("cpio"),
    name: "CPIO (newc)",
    medium: Medium::Archive,
    extensions: &["cpio"],
    mime_types: &["application/x-cpio"],
    lossless: true,
};

#[cfg(any(feature = "cpio-decode", feature = "cpio-encode"))]
const MAGIC_NEWC: &[u8; 6] = b"070701";
#[cfg(feature = "cpio-decode")]
const MAGIC_CRC: &[u8; 6] = b"070702";
#[cfg(any(feature = "cpio-decode", feature = "cpio-encode"))]
const HEADER_LEN: usize = 110;
#[cfg(any(feature = "cpio-decode", feature = "cpio-encode"))]
const TRAILER_NAME: &str = "TRAILER!!!";

#[cfg(feature = "cpio-decode")]
const S_IFMT: u32 = 0o170_000;
#[cfg(any(feature = "cpio-decode", feature = "cpio-encode"))]
const S_IFDIR: u32 = 0o040_000;
#[cfg(any(feature = "cpio-decode", feature = "cpio-encode"))]
const S_IFREG: u32 = 0o100_000;
#[cfg(any(feature = "cpio-decode", feature = "cpio-encode"))]
const S_IFLNK: u32 = 0o120_000;

#[cfg(any(feature = "cpio-decode", feature = "cpio-encode"))]
const fn pad4(len: usize) -> usize {
    (4 - (len % 4)) % 4
}

#[cfg(feature = "cpio-decode")]
fn parse_hex_u32(slice: &[u8], field: &str) -> Result<u32> {
    let text = std::str::from_utf8(slice).map_err(|_| {
        Error::decode(
            CPIO_FORMAT.id.clone(),
            format!("non-UTF-8 hex in cpio field `{field}`"),
        )
    })?;
    u32::from_str_radix(text, 16).map_err(|_| {
        Error::decode(
            CPIO_FORMAT.id.clone(),
            format!("invalid hex `{text}` in cpio field `{field}`"),
        )
    })
}

#[cfg(feature = "cpio-decode")]
struct CpioHeaderFields {
    has_crc: bool,
    mode: u32,
    user_id: u32,
    group_id: u32,
    mtime: u32,
    filesize: usize,
    namesize: usize,
    check: u32,
}

#[cfg(feature = "cpio-decode")]
fn parse_cpio_header(header: &[u8]) -> Result<CpioHeaderFields> {
    let magic = &header[0..6];
    let has_crc = if magic == MAGIC_NEWC {
        false
    } else if magic == MAGIC_CRC {
        true
    } else {
        return Err(Error::decode(
            CPIO_FORMAT.id.clone(),
            "invalid cpio magic (expected 070701 or 070702)",
        ));
    };

    let mode = parse_hex_u32(&header[14..22], "c_mode")?;
    let user_id = parse_hex_u32(&header[22..30], "c_uid")?;
    let group_id = parse_hex_u32(&header[30..38], "c_gid")?;
    let mtime = parse_hex_u32(&header[46..54], "c_mtime")?;
    let c_filesize = parse_hex_u32(&header[54..62], "c_filesize")?;
    let c_namesize = parse_hex_u32(&header[94..102], "c_namesize")?;
    let check = parse_hex_u32(&header[102..110], "c_check")?;

    let namesize = usize::try_from(c_namesize)
        .map_err(|_| Error::decode(CPIO_FORMAT.id.clone(), "cpio name size overflow"))?;
    let filesize = usize::try_from(c_filesize)
        .map_err(|_| Error::decode(CPIO_FORMAT.id.clone(), "cpio file size overflow"))?;
    if namesize == 0 {
        return Err(Error::decode(
            CPIO_FORMAT.id.clone(),
            "cpio entry has zero namesize",
        ));
    }

    Ok(CpioHeaderFields {
        has_crc,
        mode,
        user_id,
        group_id,
        mtime,
        filesize,
        namesize,
        check,
    })
}

/// Decoder for CPIO `newc` (`070701` and `070702` CRC) archives.
#[cfg(feature = "cpio-decode")]
#[derive(Debug, Default, Clone, Copy)]
pub struct CpioDecoder;

#[cfg(feature = "cpio-decode")]
impl Decoder for CpioDecoder {
    fn format(&self) -> &FormatInfo {
        &CPIO_FORMAT
    }

    fn decode(&self, src: &mut dyn ReadSeek) -> Result<Media> {
        let raw = crate::common::read_all(src)?;
        let mut pos = 0_usize;
        let mut entries = Vec::new();
        let mut saw_trailer = false;

        while pos < raw.len() {
            let header = raw.get(pos..pos + HEADER_LEN).ok_or_else(|| {
                Error::decode(CPIO_FORMAT.id.clone(), "truncated cpio newc header")
            })?;
            let fields = parse_cpio_header(header)?;

            let name_start = pos + HEADER_LEN;
            let name_end = name_start.checked_add(fields.namesize).ok_or_else(|| {
                Error::decode(CPIO_FORMAT.id.clone(), "cpio name offset overflow")
            })?;
            let name_bytes = raw.get(name_start..name_end).ok_or_else(|| {
                Error::decode(CPIO_FORMAT.id.clone(), "truncated cpio entry name")
            })?;
            let name_trimmed = name_bytes.strip_suffix(b"\0").unwrap_or(name_bytes);
            let raw_name = std::str::from_utf8(name_trimmed)
                .map_err(|_| Error::decode(CPIO_FORMAT.id.clone(), "non-UTF-8 cpio entry name"))?;

            let data_start = name_end
                .checked_add(pad4(HEADER_LEN + fields.namesize))
                .ok_or_else(|| Error::decode(CPIO_FORMAT.id.clone(), "cpio padding overflow"))?;
            let data_end = data_start.checked_add(fields.filesize).ok_or_else(|| {
                Error::decode(CPIO_FORMAT.id.clone(), "cpio data offset overflow")
            })?;
            let data = raw.get(data_start..data_end).ok_or_else(|| {
                Error::decode(CPIO_FORMAT.id.clone(), "truncated cpio entry data")
            })?;

            if fields.has_crc {
                let checksum = data
                    .iter()
                    .fold(0_u32, |acc, &byte| acc.wrapping_add(u32::from(byte)));
                if checksum != fields.check {
                    return Err(Error::decode(
                        CPIO_FORMAT.id.clone(),
                        format!(
                            "cpio CRC mismatch for `{raw_name}`: expected {:#010x}, got {checksum:#010x}",
                            fields.check
                        ),
                    ));
                }
            }

            pos = data_end
                .checked_add(pad4(fields.filesize))
                .ok_or_else(|| Error::decode(CPIO_FORMAT.id.clone(), "cpio end offset overflow"))?;
            if pos > raw.len() {
                return Err(Error::decode(
                    CPIO_FORMAT.id.clone(),
                    "truncated cpio data padding",
                ));
            }

            if raw_name == TRAILER_NAME {
                saw_trailer = true;
                break;
            }

            let path = crate::common::normalize_path(raw_name);
            if path.is_empty() || path == "." {
                continue;
            }

            let file_type = fields.mode & S_IFMT;
            let perm = fields.mode & 0o7777;
            let mut entry = match file_type {
                S_IFDIR => ArchiveEntry::directory(path),
                S_IFLNK => {
                    let target = String::from_utf8_lossy(data).into_owned();
                    ArchiveEntry::symlink(path, target)
                }
                S_IFREG | 0 => ArchiveEntry::file(path, data.to_vec()),
                _ => continue,
            };
            entry.mode = (perm != 0).then_some(perm);
            entry.mtime = (fields.mtime != 0).then_some(i64::from(fields.mtime));
            entry.uid = (fields.user_id != 0).then_some(u64::from(fields.user_id));
            entry.gid = (fields.group_id != 0).then_some(u64::from(fields.group_id));
            entries.push(entry);
        }

        if !saw_trailer {
            return Err(Error::decode(
                CPIO_FORMAT.id.clone(),
                "missing cpio TRAILER!!! sentinel",
            ));
        }

        Ok(Media::archive(Archive::new(entries)))
    }
}

/// Encoder for CPIO `newc` (`070701`) archives.
#[cfg(feature = "cpio-encode")]
#[derive(Debug, Default, Clone, Copy)]
pub struct CpioEncoder;

#[cfg(feature = "cpio-encode")]
struct CpioRecord<'a> {
    ino: u32,
    mode: u32,
    uid: u32,
    gid: u32,
    nlink: u32,
    mtime: u32,
    name: &'a str,
    data: &'a [u8],
}

#[cfg(feature = "cpio-encode")]
fn write_cpio_record(dst: &mut dyn io::Write, rec: &CpioRecord<'_>) -> Result<()> {
    let name_bytes = rec.name.as_bytes();
    let namesize = u32::try_from(name_bytes.len() + 1)
        .map_err(|_| Error::encode(CPIO_FORMAT.id.clone(), "cpio entry name exceeds u32 length"))?;
    let filesize = u32::try_from(rec.data.len())
        .map_err(|_| Error::encode(CPIO_FORMAT.id.clone(), "cpio entry payload exceeds 4 GiB"))?;

    write!(
        dst,
        "{}{:08X}{:08X}{:08X}{:08X}{:08X}{:08X}{filesize:08X}{:08X}{:08X}{:08X}{:08X}{namesize:08X}{:08X}",
        std::str::from_utf8(MAGIC_NEWC).unwrap_or("070701"),
        rec.ino,
        rec.mode,
        rec.uid,
        rec.gid,
        rec.nlink,
        rec.mtime,
        0_u32,
        0_u32,
        0_u32,
        0_u32,
        0_u32,
    )?;
    dst.write_all(name_bytes)?;
    dst.write_all(&[0])?;
    let name_pad = pad4(HEADER_LEN + name_bytes.len() + 1);
    if name_pad > 0 {
        dst.write_all(&[0_u8; 3][..name_pad])?;
    }
    dst.write_all(rec.data)?;
    let data_pad = pad4(rec.data.len());
    if data_pad > 0 {
        dst.write_all(&[0_u8; 3][..data_pad])?;
    }
    Ok(())
}

#[cfg(feature = "cpio-encode")]
impl Encoder for CpioEncoder {
    fn format(&self) -> &FormatInfo {
        &CPIO_FORMAT
    }

    fn lossiness(&self, media: &Media) -> Lossiness {
        let Media::Archive { archive, .. } = media else {
            return Lossiness::lossless();
        };
        let mut reasons = Vec::new();
        if archive
            .entries
            .iter()
            .any(|e| e.uname.is_some() || e.gname.is_some())
        {
            reasons.push("CPIO newc does not store owner user/group names");
        }
        if archive.entries.iter().any(|e| {
            e.uid.is_some_and(|u| u32::try_from(u).is_err())
                || e.gid.is_some_and(|g| u32::try_from(g).is_err())
                || e.mtime.is_some_and(|t| u32::try_from(t).is_err())
        }) {
            reasons.push("CPIO newc uid/gid/mtime must fit in unsigned 32-bit integers");
        }
        if reasons.is_empty() {
            Lossiness::lossless()
        } else {
            Lossiness::lossy(Cost::LOSSY, reasons)
        }
    }

    fn encode(&self, media: &Media, dst: &mut dyn io::Write) -> Result<()> {
        let archive = crate::common::expect_archive(media)?;
        for (idx, entry) in archive.entries.iter().enumerate() {
            let ino = u32::try_from(idx + 1).unwrap_or(u32::MAX);
            let perm = entry.mode.unwrap_or(0) & 0o7777;
            let uid = entry.uid.and_then(|u| u32::try_from(u).ok()).unwrap_or(0);
            let gid = entry.gid.and_then(|g| u32::try_from(g).ok()).unwrap_or(0);
            let mtime = entry.mtime.and_then(|t| u32::try_from(t).ok()).unwrap_or(0);

            match entry.kind {
                ArchiveEntryKind::File => {
                    write_cpio_record(
                        dst,
                        &CpioRecord {
                            ino,
                            mode: S_IFREG | perm,
                            uid,
                            gid,
                            nlink: 1,
                            mtime,
                            name: &entry.path,
                            data: &entry.data,
                        },
                    )?;
                }
                ArchiveEntryKind::Directory => {
                    write_cpio_record(
                        dst,
                        &CpioRecord {
                            ino,
                            mode: S_IFDIR | perm,
                            uid,
                            gid,
                            nlink: 2,
                            mtime,
                            name: &entry.path,
                            data: &[],
                        },
                    )?;
                }
                ArchiveEntryKind::Symlink => {
                    let target = entry.link_target.as_deref().unwrap_or("");
                    write_cpio_record(
                        dst,
                        &CpioRecord {
                            ino,
                            mode: S_IFLNK | perm,
                            uid,
                            gid,
                            nlink: 1,
                            mtime,
                            name: &entry.path,
                            data: target.as_bytes(),
                        },
                    )?;
                }
                _ => {
                    return Err(Error::encode(
                        CPIO_FORMAT.id.clone(),
                        format!("unsupported archive entry kind for `{}`", entry.path),
                    ));
                }
            }
        }

        write_cpio_record(
            dst,
            &CpioRecord {
                ino: 0,
                mode: 0,
                uid: 0,
                gid: 0,
                nlink: 1,
                mtime: 0,
                name: TRAILER_NAME,
                data: &[],
            },
        )?;
        Ok(())
    }
}
