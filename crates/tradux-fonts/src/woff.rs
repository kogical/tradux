//! WOFF 1.0 (`.woff`) web font decoder and encoder.
//!
//! Clean-room implementation based on the W3C WOFF File Format 1.0 Recommendation:
//! - WOFF 1.0 specification: <https://www.w3.org/TR/WOFF/>

#[cfg(feature = "woff-encode")]
use std::io::Write;

#[cfg(feature = "woff-decode")]
use tradux_core::Decoder;
#[cfg(feature = "woff-encode")]
use tradux_core::Encoder;
#[cfg(any(feature = "woff-decode", feature = "woff-encode"))]
use tradux_core::Error;
#[cfg(feature = "woff-decode")]
use tradux_core::FontFormat;
use tradux_core::FormatId;
use tradux_core::FormatInfo;
#[cfg(any(feature = "woff-decode", feature = "woff-encode"))]
use tradux_core::Media;
use tradux_core::Medium;
#[cfg(feature = "woff-decode")]
use tradux_core::ReadSeek;
#[cfg(any(feature = "woff-decode", feature = "woff-encode"))]
use tradux_core::Result;

#[cfg(feature = "woff-encode")]
use crate::sfnt::extract_head_revision;
#[cfg(feature = "woff-decode")]
use crate::sfnt::parse_font_from_sfnt;
#[cfg(feature = "woff-encode")]
use crate::sfnt::parse_sfnt_directory;

/// WOFF 1.0 header magic (`"wOFF"`).
#[cfg(any(feature = "woff-decode", feature = "woff-encode"))]
const WOFF1_MAGIC: [u8; 4] = *b"wOFF";

/// Static format descriptor for WOFF 1.0 (`woff`).
pub static FORMAT_INFO: FormatInfo = FormatInfo {
    id: FormatId::new("woff"),
    name: "WOFF 1.0",
    medium: Medium::Font,
    extensions: &["woff"],
    mime_types: &["font/woff", "application/font-woff"],
    lossless: true,
};

/// Decodes WOFF 1.0 web font files (`.woff`) into [`Media::Font`].
#[cfg(feature = "woff-decode")]
#[derive(Debug, Default, Clone, Copy)]
pub struct WoffDecoder;

#[cfg(feature = "woff-decode")]
impl Decoder for WoffDecoder {
    fn format(&self) -> &FormatInfo {
        &FORMAT_INFO
    }

    fn decode(&self, src: &mut dyn ReadSeek) -> Result<Media> {
        let mut bytes = Vec::new();
        src.read_to_end(&mut bytes)?;
        if bytes.len() < 44 || bytes[..4] != WOFF1_MAGIC {
            return Err(Error::decode(
                "woff",
                "missing or truncated WOFF 1.0 header",
            ));
        }
        let sfnt = wuff::decompress_woff1(&bytes).map_err(|err| {
            Error::decode("woff", format!("WOFF 1.0 decompression failed: {err}"))
        })?;
        let font = parse_font_from_sfnt(sfnt, "woff", Some(FontFormat::Woff))?;
        Ok(Media::font(font))
    }
}

/// Encodes [`Media::Font`] into a WOFF 1.0 web font container (`.woff`).
///
/// Implements the W3C WOFF 1.0 specification in pure Rust using zlib (`flate2`)
/// table compression, falling back to uncompressed storage whenever compression
/// does not reduce a table's byte length.
#[cfg(feature = "woff-encode")]
#[derive(Debug, Default, Clone, Copy)]
pub struct WoffEncoder;

#[cfg(feature = "woff-encode")]
impl Encoder for WoffEncoder {
    fn format(&self) -> &FormatInfo {
        &FORMAT_INFO
    }

    fn encode(&self, media: &Media, dst: &mut dyn Write) -> Result<()> {
        let Media::Font { font, .. } = media else {
            return Err(Error::IncompatibleMedium {
                expected: Medium::Font,
                actual: media.medium(),
            });
        };
        let encoded = encode_sfnt_to_woff1(&font.raw_sfnt)?;
        dst.write_all(&encoded)?;
        Ok(())
    }
}

#[cfg(feature = "woff-encode")]
fn encode_sfnt_to_woff1(raw_sfnt: &[u8]) -> Result<Vec<u8>> {
    use flate2::Compression;
    use flate2::write::ZlibEncoder;

    let mut dir = parse_sfnt_directory(raw_sfnt, "woff")?;
    dir.tables.sort_by_key(|t| t.tag);

    let num_tables = u16::try_from(dir.tables.len())
        .map_err(|_| Error::encode("woff", "SFNT table count exceeds u16::MAX"))?;
    let (major_version, minor_version) = extract_head_revision(&dir.tables);

    let mut total_sfnt_size = 12u32
        .checked_add(u32::from(num_tables).saturating_mul(16))
        .ok_or_else(|| Error::encode("woff", "SFNT size overflow"))?;

    let mut prepared: Vec<([u8; 4], u32, u32, Vec<u8>)> = Vec::with_capacity(dir.tables.len());
    for table in &dir.tables {
        let orig_len = u32::try_from(table.data.len())
            .map_err(|_| Error::encode("woff", "SFNT table length exceeds u32::MAX"))?;
        let padded_orig = orig_len
            .checked_add(3)
            .map(|n| n & !3)
            .ok_or_else(|| Error::encode("woff", "SFNT padded table length overflow"))?;
        total_sfnt_size = total_sfnt_size
            .checked_add(padded_orig)
            .ok_or_else(|| Error::encode("woff", "total SFNT size overflow"))?;

        let mut encoder = ZlibEncoder::new(Vec::new(), Compression::default());
        encoder.write_all(table.data)?;
        let compressed = encoder.finish()?;

        // Per WOFF 1.0 Section 5, store uncompressed unless zlib strictly shrinks the table.
        let stored = if compressed.len() < table.data.len() {
            compressed
        } else {
            table.data.to_vec()
        };
        prepared.push((table.tag, orig_len, table.checksum, stored));
    }

    let header_and_dir_len = 44u32
        .checked_add(u32::from(num_tables).saturating_mul(20))
        .ok_or_else(|| Error::encode("woff", "WOFF header size overflow"))?;

    let mut offset = header_and_dir_len;
    let mut table_offsets = Vec::with_capacity(prepared.len());
    for (_, _, _, stored) in &prepared {
        table_offsets.push(offset);
        let comp_len = u32::try_from(stored.len())
            .map_err(|_| Error::encode("woff", "compressed table length exceeds u32::MAX"))?;
        let padded = comp_len
            .checked_add(3)
            .map(|n| n & !3)
            .ok_or_else(|| Error::encode("woff", "WOFF table offset overflow"))?;
        offset = offset
            .checked_add(padded)
            .ok_or_else(|| Error::encode("woff", "WOFF total length overflow"))?;
    }
    let total_woff_len = offset;

    let mut out = Vec::with_capacity(usize::try_from(total_woff_len).unwrap_or(0));
    // WOFFHeader (44 bytes)
    out.extend_from_slice(&WOFF1_MAGIC);
    out.extend_from_slice(&dir.version.to_be_bytes());
    out.extend_from_slice(&total_woff_len.to_be_bytes());
    out.extend_from_slice(&num_tables.to_be_bytes());
    out.extend_from_slice(&0u16.to_be_bytes()); // reserved
    out.extend_from_slice(&total_sfnt_size.to_be_bytes());
    out.extend_from_slice(&major_version.to_be_bytes());
    out.extend_from_slice(&minor_version.to_be_bytes());
    out.extend_from_slice(&0u32.to_be_bytes()); // metaOffset
    out.extend_from_slice(&0u32.to_be_bytes()); // metaLength
    out.extend_from_slice(&0u32.to_be_bytes()); // metaOrigLength
    out.extend_from_slice(&0u32.to_be_bytes()); // privOffset
    out.extend_from_slice(&0u32.to_be_bytes()); // privLength

    // TableDirectory (20 bytes per table)
    for ((tag, orig_len, orig_checksum, stored), tbl_offset) in
        prepared.iter().zip(table_offsets.iter())
    {
        let comp_len = u32::try_from(stored.len())
            .map_err(|_| Error::encode("woff", "compressed table length exceeds u32::MAX"))?;
        out.extend_from_slice(tag);
        out.extend_from_slice(&tbl_offset.to_be_bytes());
        out.extend_from_slice(&comp_len.to_be_bytes());
        out.extend_from_slice(&orig_len.to_be_bytes());
        out.extend_from_slice(&orig_checksum.to_be_bytes());
    }

    // Table data blocks (4-byte padded with zeros)
    for (_, _, _, stored) in &prepared {
        out.extend_from_slice(stored);
        let pad = (4 - (stored.len() % 4)) % 4;
        out.resize(out.len() + pad, 0);
    }

    Ok(out)
}
