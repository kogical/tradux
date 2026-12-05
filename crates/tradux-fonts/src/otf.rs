//! OpenType Font (`.otf`) decoder and encoder.
//!
//! Clean-room implementation based on the public OpenType SFNT specification:
//! - OpenType specification: <https://learn.microsoft.com/en-us/typography/opentype/spec/otff>

#[cfg(feature = "otf-encode")]
use std::io::Write;

#[cfg(feature = "otf-decode")]
use tradux_core::Decoder;
#[cfg(feature = "otf-encode")]
use tradux_core::Encoder;
#[cfg(feature = "otf-encode")]
use tradux_core::Error;
#[cfg(feature = "otf-decode")]
use tradux_core::FontFormat;
use tradux_core::FormatId;
use tradux_core::FormatInfo;
#[cfg(any(feature = "otf-decode", feature = "otf-encode"))]
use tradux_core::Media;
use tradux_core::Medium;
#[cfg(feature = "otf-decode")]
use tradux_core::ReadSeek;
#[cfg(any(feature = "otf-decode", feature = "otf-encode"))]
use tradux_core::Result;

#[cfg(feature = "otf-decode")]
use crate::sfnt::parse_font_from_sfnt;
#[cfg(feature = "otf-encode")]
use crate::sfnt::validate_sfnt_for_encode;

/// Static format descriptor for OpenType (`otf`).
pub static FORMAT_INFO: FormatInfo = FormatInfo {
    id: FormatId::new("otf"),
    name: "OpenType Font",
    medium: Medium::Font,
    extensions: &["otf"],
    mime_types: &["font/otf", "application/x-font-otf"],
    lossless: true,
};

/// Decodes OpenType SFNT font files (`.otf`) into [`Media::Font`].
#[cfg(feature = "otf-decode")]
#[derive(Debug, Default, Clone, Copy)]
pub struct OtfDecoder;

#[cfg(feature = "otf-decode")]
impl Decoder for OtfDecoder {
    fn format(&self) -> &FormatInfo {
        &FORMAT_INFO
    }

    fn decode(&self, src: &mut dyn ReadSeek) -> Result<Media> {
        let mut bytes = Vec::new();
        src.read_to_end(&mut bytes)?;
        let font = parse_font_from_sfnt(bytes, "otf", Some(FontFormat::OpenType))?;
        Ok(Media::font(font))
    }
}

/// Encodes [`Media::Font`] into OpenType SFNT bytes (`.otf`).
#[cfg(feature = "otf-encode")]
#[derive(Debug, Default, Clone, Copy)]
pub struct OtfEncoder;

#[cfg(feature = "otf-encode")]
impl Encoder for OtfEncoder {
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
        validate_sfnt_for_encode(&font.raw_sfnt, "otf")?;
        dst.write_all(&font.raw_sfnt)?;
        Ok(())
    }
}
