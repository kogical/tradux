//! X11 Bitmap (`.xbm`) image codec (`xbm`).
//!
//! Decodes X11 XBM 1-bit monochrome C-header bitmaps into
//! [`tradux_core::Media::Image`] (8-bit grayscale with `0` = black foreground
//! and `255` = white background) and encodes [`tradux_core::Media::Image`]
//! into canonical XBM syntax.
//!
//! # Specification
//!
//! Implemented clean-room from the X11 XBM bitmap format specification:
//! <https://www.x.org/releases/X11R7.7/doc/libX11/libX11/libX11.html#Manipulating_Bitmaps>

use tradux_core::FormatId;
use tradux_core::FormatInfo;
use tradux_core::Medium;

/// Static format descriptor for X11 Bitmap (`.xbm`).
pub static FORMAT_INFO: FormatInfo = FormatInfo {
    id: FormatId::new("xbm"),
    name: "X11 Bitmap",
    medium: Medium::Image,
    extensions: &["xbm"],
    mime_types: &["image/x-xbitmap"],
    lossless: false,
};

#[cfg(feature = "xbm-decode")]
mod decode {
    use tradux_core::ChannelLayout;
    use tradux_core::Decoder;
    use tradux_core::Error;
    use tradux_core::FormatId;
    use tradux_core::FormatInfo;
    use tradux_core::Image;
    use tradux_core::ImageFrame;
    use tradux_core::Media;
    use tradux_core::PixelData;
    use tradux_core::ReadSeek;
    use tradux_core::Result;

    use super::FORMAT_INFO;
    use crate::util::read_utf8;

    /// Maximum accepted width or height in pixels to prevent OOM on malformed inputs.
    const MAX_DIM: u32 = 16_384;

    /// Decoder for X11 Bitmap (`.xbm`) files.
    #[derive(Debug, Default, Clone, Copy)]
    pub struct XbmDecoder;

    impl XbmDecoder {
        /// Construct a new [`XbmDecoder`].
        #[must_use]
        pub const fn new() -> Self {
            Self
        }
    }

    impl Decoder for XbmDecoder {
        fn format(&self) -> &FormatInfo {
            &FORMAT_INFO
        }

        fn decode(&self, src: &mut dyn ReadSeek) -> Result<Media> {
            let text = read_utf8(src, "xbm")?;
            let image = parse_xbm(&text)?;
            Ok(Media::image(image))
        }
    }

    fn strip_c_comments(input: &str) -> String {
        let bytes = input.as_bytes();
        let mut out = String::with_capacity(input.len());
        let mut i = 0;
        while i < bytes.len() {
            if i + 1 < bytes.len() && bytes[i] == b'/' && bytes[i + 1] == b'*' {
                i += 2;
                while i + 1 < bytes.len() && !(bytes[i] == b'*' && bytes[i + 1] == b'/') {
                    i += 1;
                }
                i = (i + 2).min(bytes.len());
                out.push(' ');
            } else if i + 1 < bytes.len() && bytes[i] == b'/' && bytes[i + 1] == b'/' {
                i += 2;
                while i < bytes.len() && bytes[i] != b'\n' {
                    i += 1;
                }
            } else {
                let ch = input[i..].chars().next().unwrap_or(' ');
                out.push(ch);
                i += ch.len_utf8();
            }
        }
        out
    }

    fn parse_xbm(input: &str) -> Result<Image> {
        let cleaned = strip_c_comments(input);
        let mut width: Option<u32> = None;
        let mut height: Option<u32> = None;

        for line in cleaned.lines() {
            let trimmed = line.trim();
            if let Some(rest) = trimmed.strip_prefix("#define") {
                let mut parts = rest.split_whitespace();
                if let (Some(name), Some(val_str)) = (parts.next(), parts.next()) {
                    if name.ends_with("_width") {
                        width = Some(val_str.parse::<u32>().map_err(|_| {
                            Error::decode(
                                FormatId::new("xbm"),
                                format!("invalid width `{val_str}`"),
                            )
                        })?);
                    } else if name.ends_with("_height") {
                        height = Some(val_str.parse::<u32>().map_err(|_| {
                            Error::decode(
                                FormatId::new("xbm"),
                                format!("invalid height `{val_str}`"),
                            )
                        })?);
                    }
                }
            }
        }

        let w =
            width.ok_or_else(|| Error::decode(FormatId::new("xbm"), "missing _width #define"))?;
        let h =
            height.ok_or_else(|| Error::decode(FormatId::new("xbm"), "missing _height #define"))?;
        if w == 0 || h == 0 || w > MAX_DIM || h > MAX_DIM {
            return Err(Error::decode(
                FormatId::new("xbm"),
                format!("XBM dimensions {w}x{h} out of valid 1..={MAX_DIM} range"),
            ));
        }

        let open_brace = cleaned
            .find('{')
            .ok_or_else(|| Error::decode(FormatId::new("xbm"), "missing '{' for bitmap array"))?;
        let close_brace = cleaned[open_brace + 1..]
            .find('}')
            .ok_or_else(|| Error::decode(FormatId::new("xbm"), "missing '}' for bitmap array"))?
            + open_brace
            + 1;

        let body = &cleaned[open_brace + 1..close_brace];
        let row_bytes = (w as usize).div_ceil(8);
        let expected_bytes = row_bytes
            .checked_mul(h as usize)
            .ok_or_else(|| Error::decode(FormatId::new("xbm"), "bitmap byte count overflow"))?;

        let mut bitmap = Vec::with_capacity(expected_bytes);
        for token in body.split(',') {
            let tok = token.trim();
            if tok.is_empty() {
                continue;
            }
            let byte = parse_c_byte(tok)?;
            bitmap.push(byte);
            if bitmap.len() > expected_bytes {
                break;
            }
        }

        if bitmap.len() < expected_bytes {
            return Err(Error::decode(
                FormatId::new("xbm"),
                format!(
                    "XBM bitmap has {} bytes, expected at least {expected_bytes}",
                    bitmap.len()
                ),
            ));
        }

        let pixel_count = (w as usize)
            .checked_mul(h as usize)
            .ok_or_else(|| Error::decode(FormatId::new("xbm"), "image pixel count overflow"))?;
        let mut pixels = Vec::with_capacity(pixel_count);
        for y in 0..(h as usize) {
            let row = &bitmap[y * row_bytes..(y + 1) * row_bytes];
            for x in 0..(w as usize) {
                let byte = row[x / 8];
                let bit = (byte >> (x % 8)) & 1;
                // XBM convention: bit 1 = foreground (black), bit 0 = background (white).
                pixels.push(if bit == 1 { 0_u8 } else { 255_u8 });
            }
        }

        let frame = ImageFrame::new(w, h, PixelData::U8(pixels));
        Ok(Image::from_frame(frame, ChannelLayout::Gray))
    }

    fn parse_c_byte(tok: &str) -> Result<u8> {
        let trimmed = tok.trim_end_matches(['u', 'U', 'l', 'L']);
        let val = if let Some(hex) = trimmed
            .strip_prefix("0x")
            .or_else(|| trimmed.strip_prefix("0X"))
        {
            u32::from_str_radix(hex, 16)
        } else if trimmed.len() > 1 && trimmed.starts_with('0') {
            u32::from_str_radix(&trimmed[1..], 8)
        } else {
            trimmed.parse::<u32>()
        }
        .map_err(|_| {
            Error::decode(
                FormatId::new("xbm"),
                format!("invalid XBM byte literal `{tok}`"),
            )
        })?;
        u8::try_from(val).map_err(|_| {
            Error::decode(
                FormatId::new("xbm"),
                format!("XBM byte literal `{tok}` exceeds 0xFF"),
            )
        })
    }
}

#[cfg(feature = "xbm-encode")]
mod encode {
    use std::fmt::Write as _;
    use std::io;

    use tradux_core::ChannelLayout;
    use tradux_core::ColorSpace;
    use tradux_core::Cost;
    use tradux_core::Encoder;
    use tradux_core::Error;
    use tradux_core::FormatId;
    use tradux_core::FormatInfo;
    use tradux_core::Lossiness;
    use tradux_core::Media;
    use tradux_core::Medium;
    use tradux_core::Orientation;
    use tradux_core::PixelData;
    use tradux_core::Result;
    use tradux_core::SampleType;

    use super::FORMAT_INFO;

    /// Encoder for X11 Bitmap (`.xbm`) files.
    #[derive(Debug, Default, Clone, Copy)]
    pub struct XbmEncoder;

    impl XbmEncoder {
        /// Construct a new [`XbmEncoder`].
        #[must_use]
        pub const fn new() -> Self {
            Self
        }
    }

    impl Encoder for XbmEncoder {
        fn format(&self) -> &FormatInfo {
            &FORMAT_INFO
        }

        fn lossiness(&self, media: &Media) -> Lossiness {
            let Media::Image { image, metadata } = media else {
                return Lossiness::lossy(Cost::LOSSY, vec!["incompatible medium"]);
            };
            let mut reasons = Vec::new();
            if !metadata.is_empty() {
                reasons.push("XBM does not store side-bag metadata");
            }
            if image.is_animated() {
                reasons.push("XBM does not support animated multi-frame images");
            }
            if image.layout != ChannelLayout::Gray {
                reasons.push("XBM is 1-bit monochrome and drops colour and alpha channels");
            }
            if image.sample_type != SampleType::U8 {
                reasons.push("XBM quantises sample bit depth to 1-bit monochrome");
            }
            if image.color_space != ColorSpace::Srgb {
                reasons.push("XBM does not preserve colour space profiles");
            }
            if image.orientation != Orientation::Normal {
                reasons.push("XBM does not preserve EXIF orientation");
            }
            if image.dpi.is_some() || image.thumbnail.is_some() {
                reasons.push("XBM does not preserve DPI metadata or embedded thumbnails");
            }
            if image.layout == ChannelLayout::Gray
                && image.sample_type == SampleType::U8
                && let Some(frame) = image.frames.first()
                && let PixelData::U8(px) = &frame.pixels
                && px.iter().any(|&v| v != 0 && v != 255)
            {
                reasons.push("XBM thresholds grayscale values to 1-bit monochrome");
            }

            if reasons.is_empty() {
                Lossiness::lossless()
            } else {
                Lossiness::lossy(Cost::LOSSY, reasons)
            }
        }

        fn encode(&self, media: &Media, dst: &mut dyn io::Write) -> Result<()> {
            let Media::Image { image, .. } = media else {
                return Err(Error::IncompatibleMedium {
                    expected: Medium::Image,
                    actual: media.medium(),
                });
            };
            let frame = image
                .frames
                .first()
                .ok_or_else(|| Error::encode(FormatId::new("xbm"), "image contains no frames"))?;
            let width = frame.width as usize;
            let height = frame.height as usize;
            if width == 0 || height == 0 {
                return Err(Error::encode(
                    FormatId::new("xbm"),
                    "cannot encode zero-dimension XBM image",
                ));
            }

            let rgba = frame.to_rgba8(image.layout);
            if rgba.len() < width * height * 4 {
                return Err(Error::encode(
                    FormatId::new("xbm"),
                    "image frame pixel buffer is shorter than width * height",
                ));
            }

            let row_bytes = width.div_ceil(8);
            let mut bitmap = Vec::with_capacity(row_bytes * height);
            for row in 0..height {
                for bx in 0..row_bytes {
                    let mut byte = 0_u8;
                    for bit in 0..8 {
                        let col = bx * 8 + bit;
                        if col >= width {
                            break;
                        }
                        let off = (row * width + col) * 4;
                        let red = u32::from(rgba[off]);
                        let green = u32::from(rgba[off + 1]);
                        let blue = u32::from(rgba[off + 2]);
                        let luma = (77 * red + 150 * green + 29 * blue) >> 8;
                        if luma < 128 {
                            byte |= 1_u8 << bit;
                        }
                    }
                    bitmap.push(byte);
                }
            }

            let mut out = String::new();
            let _ = writeln!(out, "#define image_width {width}");
            let _ = writeln!(out, "#define image_height {height}");
            out.push_str("static unsigned char image_bits[] = {\n");
            for (i, byte) in bitmap.iter().enumerate() {
                if i % 12 == 0 {
                    out.push_str("   ");
                }
                let _ = write!(out, "0x{byte:02x}");
                if i + 1 < bitmap.len() {
                    if (i + 1) % 12 == 0 {
                        out.push_str(",\n");
                    } else {
                        out.push_str(", ");
                    }
                } else {
                    out.push('\n');
                }
            }
            out.push_str("};\n");

            dst.write_all(out.as_bytes())?;
            Ok(())
        }
    }
}

#[cfg(feature = "xbm-decode")]
pub use decode::XbmDecoder;
#[cfg(feature = "xbm-encode")]
pub use encode::XbmEncoder;
