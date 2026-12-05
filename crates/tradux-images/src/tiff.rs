//! TIFF (Tagged Image File Format) decoder and encoder.
//!
//! Clean-room implementation based on the Adobe TIFF Revision 6.0 specification:
//! <https://www.itu.int/itudoc/itu-t/com16/tiff-fx/docs/tiff6.pdf>.
//!
//! Supports 8-bit, 16-bit, and 32-bit IEEE 754 floating-point samples across
//! grayscale, grayscale+alpha, RGB, and RGBA channel layouts.

#[cfg(any(feature = "tiff-decode", feature = "tiff-encode"))]
use tradux_core::ChannelLayout;
#[cfg(any(feature = "tiff-decode", feature = "tiff-encode"))]
use tradux_core::Error;
#[cfg(any(feature = "tiff-decode", feature = "tiff-encode"))]
use tradux_core::FormatId;
#[cfg(any(feature = "tiff-decode", feature = "tiff-encode"))]
use tradux_core::FormatInfo;
#[cfg(any(feature = "tiff-decode", feature = "tiff-encode"))]
use tradux_core::Media;
#[cfg(any(feature = "tiff-decode", feature = "tiff-encode"))]
use tradux_core::Medium;
#[cfg(any(feature = "tiff-decode", feature = "tiff-encode"))]
use tradux_core::PixelData;
#[cfg(any(feature = "tiff-decode", feature = "tiff-encode"))]
use tradux_core::Result;

#[cfg(feature = "tiff-decode")]
use tradux_core::ColorSpace;
#[cfg(feature = "tiff-decode")]
use tradux_core::Decoder;
#[cfg(feature = "tiff-decode")]
use tradux_core::Image;
#[cfg(feature = "tiff-decode")]
use tradux_core::ImageFrame;
#[cfg(feature = "tiff-decode")]
use tradux_core::ReadSeek;

#[cfg(feature = "tiff-encode")]
use std::io;
#[cfg(feature = "tiff-encode")]
use std::io::Cursor;
#[cfg(feature = "tiff-encode")]
use tradux_core::Encoder;
#[cfg(feature = "tiff-encode")]
use tradux_core::Lossiness;

#[cfg(any(feature = "tiff-decode", feature = "tiff-encode"))]
use crate::util;

/// Static format descriptor for TIFF.
#[cfg(any(feature = "tiff-decode", feature = "tiff-encode"))]
pub static FORMAT: FormatInfo = FormatInfo {
    id: FormatId::new("tiff"),
    name: "TIFF",
    medium: Medium::Image,
    extensions: &["tif", "tiff"],
    mime_types: &["image/tiff"],
    lossless: true,
};

/// TIFF image decoder.
#[cfg(feature = "tiff-decode")]
#[derive(Debug, Default, Clone, Copy)]
pub struct TiffDecoder;

#[cfg(feature = "tiff-decode")]
impl Decoder for TiffDecoder {
    fn format(&self) -> &FormatInfo {
        &FORMAT
    }

    fn decode(&self, src: &mut dyn ReadSeek) -> Result<Media> {
        let mut limits = tiff::decoder::Limits::default();
        limits.decoding_buffer_size = util::MAX_DECODE_BYTES;
        let mut decoder = tiff::decoder::Decoder::new(src)
            .map_err(|err| Error::decode("tiff", err.to_string()))?
            .with_limits(limits);
        let (width, height) = decoder
            .dimensions()
            .map_err(|err| Error::decode("tiff", err.to_string()))?;
        let color_type = decoder
            .colortype()
            .map_err(|err| Error::decode("tiff", err.to_string()))?;
        let result = decoder
            .read_image()
            .map_err(|err| Error::decode("tiff", err.to_string()))?;

        let layout = match color_type {
            tiff::ColorType::Gray(_) => ChannelLayout::Gray,
            tiff::ColorType::GrayA(_) => ChannelLayout::GrayAlpha,
            tiff::ColorType::RGB(_) => ChannelLayout::Rgb,
            tiff::ColorType::RGBA(_) => ChannelLayout::Rgba,
            other => {
                return Err(Error::decode(
                    "tiff",
                    format!("unsupported TIFF colour type: {other:?}"),
                ));
            }
        };

        let (pixels, is_float) = match result {
            tiff::decoder::DecodingResult::U8(v) => (PixelData::U8(v), false),
            tiff::decoder::DecodingResult::U16(v) => (PixelData::U16(v), false),
            tiff::decoder::DecodingResult::F32(v) => (PixelData::F32(v), true),
            tiff::decoder::DecodingResult::F64(v) => {
                #[expect(
                    clippy::cast_possible_truncation,
                    reason = "downcasting f64 TIFF samples to universal f32 representation"
                )]
                let f32_buf = v.into_iter().map(|s| s as f32).collect();
                (PixelData::F32(f32_buf), true)
            }
            other => {
                return Err(Error::decode(
                    "tiff",
                    format!("unsupported TIFF sample buffer: {other:?}"),
                ));
            }
        };

        let mut image = Image::from_frame(ImageFrame::new(width, height, pixels), layout);
        if is_float {
            image.color_space = ColorSpace::LinearSrgb;
        }
        Ok(Media::image(image))
    }
}

/// TIFF image encoder.
#[cfg(feature = "tiff-encode")]
#[derive(Debug, Default, Clone, Copy)]
pub struct TiffEncoder;

#[cfg(feature = "tiff-encode")]
impl Encoder for TiffEncoder {
    fn format(&self) -> &FormatInfo {
        &FORMAT
    }

    fn lossiness(&self, media: &Media) -> Lossiness {
        util::compute_lossiness(
            media,
            util::FormatCaps {
                inherent_lossy: None,
                u8_samples: true,
                u16_samples: true,
                f32_samples: true,
                gray: true,
                gray_alpha: false,
                rgb: true,
                rgba: true,
                animation: false,
                srgb: true,
                linear_srgb: true,
                icc: false,
                dpi: false,
                metadata: false,
            },
        )
    }

    fn encode(&self, media: &Media, dst: &mut dyn io::Write) -> Result<()> {
        use tiff::encoder::colortype;

        let (image, _metadata) = util::expect_image(media)?;
        let frame = util::first_frame(image, "tiff")?;

        let mut buf = Cursor::new(Vec::new());
        let mut encoder = tiff::encoder::TiffEncoder::new(&mut buf)
            .map_err(|err| Error::encode("tiff", err.to_string()))?;

        match (&frame.pixels, image.layout) {
            (PixelData::U8(v), ChannelLayout::Gray) => {
                encoder.write_image::<colortype::Gray8>(frame.width, frame.height, v)
            }
            (PixelData::U8(v), ChannelLayout::Rgb) => {
                encoder.write_image::<colortype::RGB8>(frame.width, frame.height, v)
            }
            (PixelData::U8(v), ChannelLayout::Rgba) => {
                encoder.write_image::<colortype::RGBA8>(frame.width, frame.height, v)
            }
            (PixelData::U16(v), ChannelLayout::Gray) => {
                encoder.write_image::<colortype::Gray16>(frame.width, frame.height, v)
            }
            (PixelData::U16(v), ChannelLayout::GrayAlpha) => {
                let mut rgba = Vec::with_capacity(v.len() * 2);
                for px in v.as_chunks::<2>().0 {
                    rgba.extend_from_slice(&[px[0], px[0], px[0], px[1]]);
                }
                encoder.write_image::<colortype::RGBA16>(frame.width, frame.height, &rgba)
            }
            (PixelData::U16(v), ChannelLayout::Rgb) => {
                encoder.write_image::<colortype::RGB16>(frame.width, frame.height, v)
            }
            (PixelData::U16(v), ChannelLayout::Rgba) => {
                encoder.write_image::<colortype::RGBA16>(frame.width, frame.height, v)
            }
            (PixelData::F32(v), ChannelLayout::Gray) => {
                encoder.write_image::<colortype::Gray32Float>(frame.width, frame.height, v)
            }
            (PixelData::F32(v), ChannelLayout::Rgb) => {
                encoder.write_image::<colortype::RGB32Float>(frame.width, frame.height, v)
            }
            (PixelData::F32(v), ChannelLayout::Rgba) => {
                encoder.write_image::<colortype::RGBA32Float>(frame.width, frame.height, v)
            }
            (PixelData::F32(_), _) => {
                let rgba = frame.to_rgba32f(image.layout);
                encoder.write_image::<colortype::RGBA32Float>(frame.width, frame.height, &rgba)
            }
            _ => {
                let rgba = frame.to_rgba8(image.layout);
                encoder.write_image::<colortype::RGBA8>(frame.width, frame.height, &rgba)
            }
        }
        .map_err(|err| Error::encode("tiff", err.to_string()))?;

        dst.write_all(&buf.into_inner())?;
        Ok(())
    }
}
