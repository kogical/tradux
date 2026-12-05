//! TrueType Font (`.ttf`) decoder and encoder.
//!
//! Clean-room implementation based on the public TrueType and OpenType SFNT specifications:
//! - OpenType SFNT specification: <https://learn.microsoft.com/en-us/typography/opentype/spec/otff>
//! - Apple TrueType Reference Manual: <https://developer.apple.com/fonts/TrueType-Reference-Manual/>

#[cfg(feature = "ttf-encode")]
use std::io::Write;

#[cfg(feature = "ttf-decode")]
use tradux_core::Decoder;
#[cfg(feature = "ttf-encode")]
use tradux_core::Encoder;
#[cfg(feature = "ttf-encode")]
use tradux_core::Error;
#[cfg(feature = "ttf-decode")]
use tradux_core::FontFormat;
use tradux_core::FormatId;
use tradux_core::FormatInfo;
#[cfg(any(feature = "ttf-decode", feature = "ttf-encode"))]
use tradux_core::Media;
use tradux_core::Medium;
#[cfg(feature = "ttf-decode")]
use tradux_core::ReadSeek;
#[cfg(any(feature = "ttf-decode", feature = "ttf-encode"))]
use tradux_core::Result;

#[cfg(feature = "ttf-decode")]
use crate::sfnt::parse_font_from_sfnt;
#[cfg(feature = "ttf-encode")]
use crate::sfnt::validate_sfnt_for_encode;

/// Static format descriptor for TrueType (`ttf`).
pub static FORMAT_INFO: FormatInfo = FormatInfo {
    id: FormatId::new("ttf"),
    name: "TrueType Font",
    medium: Medium::Font,
    extensions: &["ttf"],
    mime_types: &["font/ttf", "application/x-font-ttf"],
    lossless: true,
};

/// Decodes TrueType SFNT font files (`.ttf`) into [`Media::Font`].
#[cfg(feature = "ttf-decode")]
#[derive(Debug, Default, Clone, Copy)]
pub struct TtfDecoder;

#[cfg(feature = "ttf-decode")]
impl Decoder for TtfDecoder {
    fn format(&self) -> &FormatInfo {
        &FORMAT_INFO
    }

    fn decode(&self, src: &mut dyn ReadSeek) -> Result<Media> {
        let mut bytes = Vec::new();
        src.read_to_end(&mut bytes)?;
        let font = parse_font_from_sfnt(bytes, "ttf", Some(FontFormat::TrueType))?;
        Ok(Media::font(font))
    }
}

/// Encodes [`Media::Font`] into TrueType SFNT bytes (`.ttf`).
#[cfg(feature = "ttf-encode")]
#[derive(Debug, Default, Clone, Copy)]
pub struct TtfEncoder;

#[cfg(feature = "ttf-encode")]
impl Encoder for TtfEncoder {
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
        validate_sfnt_for_encode(&font.raw_sfnt, "ttf")?;
        dst.write_all(&font.raw_sfnt)?;
        Ok(())
    }
}
