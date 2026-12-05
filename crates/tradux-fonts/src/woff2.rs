//! WOFF 2.0 (`.woff2`) web font decoder and encoder.
//!
//! Clean-room implementation based on the W3C WOFF File Format 2.0 Recommendation:
//! - WOFF 2.0 specification: <https://www.w3.org/TR/WOFF2/>

#[cfg(feature = "woff2-encode")]
use std::io::Write;

#[cfg(feature = "woff2-decode")]
use tradux_core::Decoder;
#[cfg(feature = "woff2-encode")]
use tradux_core::Encoder;
#[cfg(any(feature = "woff2-decode", feature = "woff2-encode"))]
use tradux_core::Error;
#[cfg(feature = "woff2-decode")]
use tradux_core::FontFormat;
use tradux_core::FormatId;
use tradux_core::FormatInfo;
#[cfg(any(feature = "woff2-decode", feature = "woff2-encode"))]
use tradux_core::Media;
use tradux_core::Medium;
#[cfg(feature = "woff2-decode")]
use tradux_core::ReadSeek;
#[cfg(any(feature = "woff2-decode", feature = "woff2-encode"))]
use tradux_core::Result;

#[cfg(feature = "woff2-decode")]
use crate::sfnt::parse_font_from_sfnt;
#[cfg(feature = "woff2-encode")]
use crate::sfnt::parse_sfnt_directory;

/// WOFF 2.0 header magic (`"wOF2"`).
#[cfg(feature = "woff2-decode")]
const WOFF2_MAGIC: [u8; 4] = *b"wOF2";

/// Static format descriptor for WOFF 2.0 (`woff2`).
pub static FORMAT_INFO: FormatInfo = FormatInfo {
    id: FormatId::new("woff2"),
    name: "WOFF 2.0",
    medium: Medium::Font,
    extensions: &["woff2"],
    mime_types: &["font/woff2"],
    lossless: true,
};

/// Decodes WOFF 2.0 web font files (`.woff2`) into [`Media::Font`].
#[cfg(feature = "woff2-decode")]
#[derive(Debug, Default, Clone, Copy)]
pub struct Woff2Decoder;

#[cfg(feature = "woff2-decode")]
impl Decoder for Woff2Decoder {
    fn format(&self) -> &FormatInfo {
        &FORMAT_INFO
    }

    fn decode(&self, src: &mut dyn ReadSeek) -> Result<Media> {
        let mut bytes = Vec::new();
        src.read_to_end(&mut bytes)?;
        if bytes.len() < 48 || bytes[..4] != WOFF2_MAGIC {
            return Err(Error::decode(
                "woff2",
                "missing or truncated WOFF 2.0 header",
            ));
        }
        let sfnt = wuff::decompress_woff2(&bytes).map_err(|err| {
            Error::decode("woff2", format!("WOFF 2.0 decompression failed: {err}"))
        })?;
        let font = parse_font_from_sfnt(sfnt, "woff2", Some(FontFormat::Woff2))?;
        Ok(Media::font(font))
    }
}

/// Encodes [`Media::Font`] into a WOFF 2.0 web font container (`.woff2`).
#[cfg(feature = "woff2-encode")]
#[derive(Debug, Default, Clone, Copy)]
pub struct Woff2Encoder;

#[cfg(feature = "woff2-encode")]
impl Encoder for Woff2Encoder {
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
        let _dir = parse_sfnt_directory(&font.raw_sfnt, "woff2")?;
        let encoded = ttf2woff2::encode(&font.raw_sfnt, ttf2woff2::BrotliQuality::default())
            .map_err(|err| Error::encode("woff2", format!("WOFF 2.0 encoding failed: {err}")))?;
        dst.write_all(&encoded)?;
        Ok(())
    }
}
