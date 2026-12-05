//! LZH / LHA archive format handler (decode-only).
//!
//! Clean-room implementation against the public LHA/LZH header and compression
//! documentation:
//! <https://www.fileformat.info/format/lha/egff.htm>
//! and <https://github.com/jca02266/lha/blob/master/header.doc.euc>.

#[cfg(feature = "lzh-decode")]
use delharc::Read as _;
#[cfg(feature = "lzh-decode")]
use tradux_core::Archive;
#[cfg(feature = "lzh-decode")]
use tradux_core::ArchiveEntry;
#[cfg(feature = "lzh-decode")]
use tradux_core::Decoder;
#[cfg(feature = "lzh-decode")]
use tradux_core::Error;
#[cfg(feature = "lzh-decode")]
use tradux_core::FormatId;
#[cfg(feature = "lzh-decode")]
use tradux_core::FormatInfo;
#[cfg(feature = "lzh-decode")]
use tradux_core::Media;
#[cfg(feature = "lzh-decode")]
use tradux_core::Medium;
#[cfg(feature = "lzh-decode")]
use tradux_core::ReadSeek;
#[cfg(feature = "lzh-decode")]
use tradux_core::Result;

/// Format descriptor for LZH/LHA archives (`lzh`, decode-only).
#[cfg(feature = "lzh-decode")]
pub static LZH_FORMAT: FormatInfo = FormatInfo {
    id: FormatId::new("lzh"),
    name: "LZH",
    medium: Medium::Archive,
    extensions: &["lzh", "lha"],
    mime_types: &["application/x-lzh-compressed"],
    lossless: true,
};

/// Decoder for LZH/LHA archives.
#[cfg(feature = "lzh-decode")]
#[derive(Debug, Default, Clone, Copy)]
pub struct LzhDecoder;

#[cfg(feature = "lzh-decode")]
impl Decoder for LzhDecoder {
    fn format(&self) -> &FormatInfo {
        &LZH_FORMAT
    }

    fn decode(&self, src: &mut dyn ReadSeek) -> Result<Media> {
        let raw = crate::common::read_all(src)?;
        let mut reader = delharc::LhaDecodeReader::new(raw.as_slice()).map_err(|err| {
            Error::decode(LZH_FORMAT.id.clone(), format!("invalid lzh archive: {err}"))
        })?;

        let mut entries = Vec::new();
        loop {
            let header = reader.header();
            let path = crate::common::normalize_path(&header.parse_pathname_to_str());
            let is_dir = header.is_directory();
            let mode = header
                .parse_unix_permissions()
                .map(|p| u32::from(p.bits()) & 0o7777)
                .filter(|&m| m != 0);
            let (uid, gid) = header.parse_unix_uid_gid().map_or((None, None), |(u, g)| {
                (
                    (u != 0).then_some(u64::from(u)),
                    (g != 0).then_some(u64::from(g)),
                )
            });
            let mtime = match header.parse_last_modified() {
                delharc::header::TimestampResult::Utc(dt) => Some(dt.timestamp()),
                delharc::header::TimestampResult::Naive(ndt) => Some(ndt.and_utc().timestamp()),
                delharc::header::TimestampResult::None => None,
            };

            if !path.is_empty() && path != "." {
                let mut entry = if is_dir {
                    ArchiveEntry::directory(path)
                } else if reader.is_decoder_supported() {
                    let mut data = Vec::new();
                    let mut chunk = [0_u8; 8192];
                    loop {
                        let read = reader.read_all(&mut chunk).map_err(|err| {
                            Error::decode(
                                LZH_FORMAT.id.clone(),
                                format!("failed to decompress lzh entry `{path}`: {err}"),
                            )
                        })?;
                        if read == 0 {
                            break;
                        }
                        data.extend_from_slice(&chunk[..read]);
                    }
                    reader.crc_check().map_err(|err| {
                        Error::decode(
                            LZH_FORMAT.id.clone(),
                            format!("lzh CRC mismatch for `{path}`: {err}"),
                        )
                    })?;
                    ArchiveEntry::file(path, data)
                } else {
                    return Err(Error::decode(
                        LZH_FORMAT.id.clone(),
                        format!("unsupported lzh compression method for `{path}`"),
                    ));
                };
                entry.mode = mode;
                entry.mtime = mtime;
                entry.uid = uid;
                entry.gid = gid;
                entries.push(entry);
            }

            let has_next = reader.next_file().map_err(|err| {
                Error::decode(
                    LZH_FORMAT.id.clone(),
                    format!("failed to advance to next lzh entry: {err}"),
                )
            })?;
            if !has_next {
                break;
            }
        }

        Ok(Media::archive(Archive::new(entries)))
    }
}
