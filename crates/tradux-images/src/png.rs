//! PNG (Portable Network Graphics) decoder and encoder.
//!
//! Clean-room implementation based on the public W3C PNG specification:
//! <https://www.w3.org/TR/png/>.
//!
//! Supports 8-bit and 16-bit grayscale, grayscale+alpha, RGB, and RGBA images,
//! embedded ICC colour profiles (`iCCP`), physical pixel dimensions (`pHYs`),
//! and textual metadata chunks (`tEXt` / `zTXt` / `iTXt`).

#[cfg(any(feature = "png-decode", feature = "png-encode"))]
use std::io;
#[cfg(any(feature = "png-decode", feature = "png-encode"))]
use tradux_core::FormatId;
#[cfg(any(feature = "png-decode", feature = "png-encode"))]
use tradux_core::FormatInfo;
#[cfg(any(feature = "png-decode", feature = "png-encode"))]
use tradux_core::Medium;

#[cfg(any(feature = "png-decode", feature = "png-encode"))]
use tradux_core::ChannelLayout;
#[cfg(any(feature = "png-decode", feature = "png-encode"))]
use tradux_core::ColorSpace;
#[cfg(any(feature = "png-decode", feature = "png-encode"))]
use tradux_core::Error;
#[cfg(any(feature = "png-decode", feature = "png-encode"))]
use tradux_core::Media;
#[cfg(any(feature = "png-decode", feature = "png-encode"))]
use tradux_core::PixelData;
#[cfg(any(feature = "png-decode", feature = "png-encode"))]
use tradux_core::Result;

#[cfg(feature = "png-decode")]
use tradux_core::Decoder;
#[cfg(feature = "png-decode")]
use tradux_core::Image;
#[cfg(feature = "png-decode")]
use tradux_core::ImageFrame;
#[cfg(feature = "png-decode")]
use tradux_core::Metadata;
#[cfg(feature = "png-decode")]
use tradux_core::MetadataCategory;
#[cfg(feature = "png-decode")]
use tradux_core::ReadSeek;

#[cfg(feature = "png-encode")]
use std::borrow::Cow;
#[cfg(feature = "png-encode")]
use tradux_core::Encoder;
#[cfg(feature = "png-encode")]
use tradux_core::Lossiness;
#[cfg(feature = "png-encode")]
use tradux_core::MetadataValue;

#[cfg(feature = "png-encode")]
use crate::util;

/// Static format descriptor for PNG.
#[cfg(any(feature = "png-decode", feature = "png-encode"))]
pub static FORMAT: FormatInfo = FormatInfo {
    id: FormatId::new("png"),
    name: "PNG",
    medium: Medium::Image,
    extensions: &["png"],
    mime_types: &["image/png"],
    lossless: true,
};

/// Metres per inch for `pHYs` chunk DPI conversion.
#[cfg(any(feature = "png-decode", feature = "png-encode"))]
const METRES_PER_INCH: f32 = 0.0254;

/// Maximum decoded image buffer size (256 MiB) to guard against malformed headers.
#[cfg(feature = "png-decode")]
const MAX_DECODE_BYTES: usize = 256 * 1024 * 1024;

/// PNG image decoder.
#[cfg(feature = "png-decode")]
#[derive(Debug, Default, Clone, Copy)]
pub struct PngDecoder;

#[cfg(feature = "png-decode")]
impl Decoder for PngDecoder {
    fn format(&self) -> &FormatInfo {
        &FORMAT
    }

    fn decode(&self, src: &mut dyn ReadSeek) -> Result<Media> {
        let mut decoder = png::Decoder::new(io::BufReader::new(src));
        decoder.set_transformations(png::Transformations::EXPAND);
        let mut reader = decoder
            .read_info()
            .map_err(|err| Error::decode("png", err.to_string()))?;

        let buf_len = reader
            .output_buffer_size()
            .ok_or_else(|| Error::decode("png", "image buffer size overflows usize"))?;
        if buf_len > MAX_DECODE_BYTES {
            return Err(Error::decode(
                "png",
                format!("decoded image buffer ({buf_len} bytes) exceeds 256 MiB safety limit"),
            ));
        }
        let mut buf = vec![0_u8; buf_len];
        let output_info = reader
            .next_frame(&mut buf)
            .map_err(|err| Error::decode("png", err.to_string()))?;
        buf.truncate(output_info.buffer_size());

        let layout = match output_info.color_type {
            png::ColorType::Grayscale => ChannelLayout::Gray,
            png::ColorType::GrayscaleAlpha => ChannelLayout::GrayAlpha,
            png::ColorType::Rgb => ChannelLayout::Rgb,
            png::ColorType::Rgba => ChannelLayout::Rgba,
            png::ColorType::Indexed => {
                return Err(Error::decode(
                    "png",
                    "indexed colour type remained after EXPAND transformation",
                ));
            }
        };

        let pixels = match output_info.bit_depth {
            png::BitDepth::Eight => PixelData::U8(buf),
            png::BitDepth::Sixteen => {
                let mut u16_buf = Vec::with_capacity(buf.len() / 2);
                for &pair in buf.as_chunks::<2>().0 {
                    u16_buf.push(u16::from_be_bytes(pair));
                }
                PixelData::U16(u16_buf)
            }
            other => {
                return Err(Error::decode(
                    "png",
                    format!("unexpected bit depth after EXPAND: {other:?}"),
                ));
            }
        };

        let info = reader.info();
        let mut image = Image::from_frame(
            ImageFrame::new(output_info.width, output_info.height, pixels),
            layout,
        );

        if let Some(icc) = &info.icc_profile {
            image.color_space = ColorSpace::Icc(icc.to_vec());
        } else if info.srgb.is_some() {
            image.color_space = ColorSpace::Srgb;
        }

        if let Some(dims) = info.pixel_dims
            && dims.unit == png::Unit::Meter
            && dims.xppu > 0
            && dims.yppu > 0
        {
            #[expect(
                clippy::cast_precision_loss,
                reason = "DPI precision loss on large u32 pixel density is acceptable"
            )]
            let x_dpi = (dims.xppu as f32) * METRES_PER_INCH;
            #[expect(
                clippy::cast_precision_loss,
                reason = "DPI precision loss on large u32 pixel density is acceptable"
            )]
            let y_dpi = (dims.yppu as f32) * METRES_PER_INCH;
            image.dpi = Some((x_dpi, y_dpi));
        }

        let metadata = extract_png_metadata(info);
        Ok(Media::Image { image, metadata })
    }
}

#[cfg(feature = "png-decode")]
fn extract_png_metadata(info: &png::Info<'_>) -> Metadata {
    let mut metadata = Metadata::new();
    for chunk in &info.uncompressed_latin1_text {
        metadata.insert_text(
            chunk.keyword.clone(),
            classify_png_keyword(&chunk.keyword),
            chunk.text.clone(),
        );
    }
    for chunk in &info.compressed_latin1_text {
        if let Ok(text) = chunk.get_text() {
            metadata.insert_text(
                chunk.keyword.clone(),
                classify_png_keyword(&chunk.keyword),
                text,
            );
        }
    }
    for chunk in &info.utf8_text {
        if let Ok(text) = chunk.get_text() {
            metadata.insert_text(
                chunk.keyword.clone(),
                classify_png_keyword(&chunk.keyword),
                text,
            );
        }
    }
    metadata
}

#[cfg(feature = "png-decode")]
fn classify_png_keyword(keyword: &str) -> MetadataCategory {
    let lower = keyword.to_ascii_lowercase();
    if lower.contains("author")
        || lower.contains("creator")
        || lower.contains("artist")
        || lower.contains("software")
        || lower.contains("source")
        || lower.contains("time")
        || lower.contains("date")
        || lower.contains("comment")
        || lower.contains("description")
        || lower.contains("title")
        || lower.contains("copyright")
    {
        MetadataCategory::Pii
    } else {
        MetadataCategory::Technical
    }
}

/// PNG image encoder.
#[cfg(feature = "png-encode")]
#[derive(Debug, Default, Clone, Copy)]
pub struct PngEncoder;

#[cfg(feature = "png-encode")]
impl Encoder for PngEncoder {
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
                f32_samples: false,
                gray: true,
                gray_alpha: true,
                rgb: true,
                rgba: true,
                animation: false,
                srgb: true,
                linear_srgb: false,
                icc: true,
                dpi: true,
                metadata: true,
            },
        )
    }

    fn encode(&self, media: &Media, dst: &mut dyn io::Write) -> Result<()> {
        let (image, metadata) = util::expect_image(media)?;
        let frame = util::first_frame(image, "png")?;

        let color_type = match image.layout {
            ChannelLayout::Gray => png::ColorType::Grayscale,
            ChannelLayout::GrayAlpha => png::ColorType::GrayscaleAlpha,
            ChannelLayout::Rgb => png::ColorType::Rgb,
            ChannelLayout::Rgba => png::ColorType::Rgba,
            _ => {
                return Err(Error::encode(
                    "png",
                    format!("unsupported channel layout: {:?}", image.layout),
                ));
            }
        };

        let (bit_depth, raw_bytes): (png::BitDepth, Vec<u8>) = match &frame.pixels {
            PixelData::U8(v) => (png::BitDepth::Eight, v.clone()),
            PixelData::U16(v) => {
                let mut bytes = Vec::with_capacity(v.len() * 2);
                for &sample in v {
                    bytes.extend_from_slice(&sample.to_be_bytes());
                }
                (png::BitDepth::Sixteen, bytes)
            }
            PixelData::F32(v) => {
                let mut bytes = Vec::with_capacity(v.len() * 2);
                for &sample in v {
                    bytes.extend_from_slice(&util::f32_to_u16(sample).to_be_bytes());
                }
                (png::BitDepth::Sixteen, bytes)
            }
            _ => {
                return Err(Error::encode(
                    "png",
                    format!("unsupported sample type: {:?}", image.sample_type),
                ));
            }
        };

        let mut info = png::Info::with_size(frame.width, frame.height);
        info.color_type = color_type;
        info.bit_depth = bit_depth;
        if let ColorSpace::Icc(profile) = &image.color_space {
            info.icc_profile = Some(Cow::Owned(profile.clone()));
        } else if image.color_space == ColorSpace::Srgb {
            info.srgb = Some(png::SrgbRenderingIntent::Perceptual);
        }

        let mut encoder = png::Encoder::with_info(dst, info)
            .map_err(|err| Error::encode("png", err.to_string()))?;
        encoder.set_compression(png::Compression::Fast);

        if let Some((x_dpi, y_dpi)) = image.dpi
            && x_dpi.is_finite()
            && y_dpi.is_finite()
            && x_dpi > 0.0
            && y_dpi > 0.0
        {
            #[expect(
                clippy::cast_possible_truncation,
                clippy::cast_sign_loss,
                reason = "positive finite DPI converted to pixels per metre"
            )]
            let xppu = (x_dpi / METRES_PER_INCH).round() as u32;
            #[expect(
                clippy::cast_possible_truncation,
                clippy::cast_sign_loss,
                reason = "positive finite DPI converted to pixels per metre"
            )]
            let yppu = (y_dpi / METRES_PER_INCH).round() as u32;
            encoder.set_pixel_dims(Some(png::PixelDimensions {
                xppu,
                yppu,
                unit: png::Unit::Meter,
            }));
        }

        for (key, entry) in metadata.iter() {
            if let MetadataValue::Text(text) = entry.value()
                && !key.is_empty()
                && key.len() <= 79
                && key.is_ascii()
            {
                let _ = encoder.add_text_chunk(key.to_owned(), text.clone());
            }
        }

        let mut writer = encoder
            .write_header()
            .map_err(|err| Error::encode("png", err.to_string()))?;
        writer
            .write_image_data(&raw_bytes)
            .map_err(|err| Error::encode("png", err.to_string()))?;

        Ok(())
    }
}
