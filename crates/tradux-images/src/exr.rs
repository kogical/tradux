//! `OpenEXR` HDR (`F32` linear-sRGB RGBA) decoder and encoder.
//!
//! Clean-room implementation based on the Academy Software Foundation `OpenEXR`
//! file format specification:
//! <https://openexr.com/en/latest/OpenEXRFileLayout.html>.

#[cfg(any(feature = "exr-decode", feature = "exr-encode"))]
use std::io;
#[cfg(any(feature = "exr-decode", feature = "exr-encode"))]
use tradux_core::Error;
#[cfg(any(feature = "exr-decode", feature = "exr-encode"))]
use tradux_core::FormatId;
#[cfg(any(feature = "exr-decode", feature = "exr-encode"))]
use tradux_core::FormatInfo;
#[cfg(any(feature = "exr-decode", feature = "exr-encode"))]
use tradux_core::Media;
#[cfg(any(feature = "exr-decode", feature = "exr-encode"))]
use tradux_core::Medium;
#[cfg(any(feature = "exr-decode", feature = "exr-encode"))]
use tradux_core::Result;

#[cfg(feature = "exr-decode")]
use tradux_core::Decoder;
#[cfg(feature = "exr-decode")]
use tradux_core::Image;
#[cfg(feature = "exr-decode")]
use tradux_core::ReadSeek;

#[cfg(feature = "exr-encode")]
use std::io::Cursor;
#[cfg(feature = "exr-encode")]
use tradux_core::Encoder;
#[cfg(feature = "exr-encode")]
use tradux_core::Lossiness;

#[cfg(any(feature = "exr-decode", feature = "exr-encode"))]
use crate::util;

/// Static format descriptor for `OpenEXR`.
#[cfg(any(feature = "exr-decode", feature = "exr-encode"))]
pub static FORMAT: FormatInfo = FormatInfo {
    id: FormatId::new("exr"),
    name: "OpenEXR",
    medium: Medium::Image,
    extensions: &["exr"],
    mime_types: &["image/x-exr"],
    lossless: true,
};

/// `OpenEXR` HDR image decoder (produces 32-bit float linear-sRGB RGBA).
#[cfg(feature = "exr-decode")]
#[derive(Debug, Default, Clone, Copy)]
pub struct ExrDecoder;

#[cfg(feature = "exr-decode")]
impl Decoder for ExrDecoder {
    fn format(&self) -> &FormatInfo {
        &FORMAT
    }

    fn decode(&self, src: &mut dyn ReadSeek) -> Result<Media> {
        use exr::prelude::ReadChannels as _;
        use exr::prelude::ReadLayers as _;

        // Pre-validate EXR header dimensions before allocating any pixel buffer.
        let start = src.stream_position()?;
        {
            let mut header_reader = io::BufReader::new(&mut *src);
            let meta = exr::meta::MetaData::read_from_buffered(&mut header_reader, false)
                .map_err(|err| Error::decode("exr", err.to_string()))?;
            for header in &meta.headers {
                let size = header.layer_size;
                util::check_decode_bytes("exr", size.width(), size.height(), 16)?;
            }
        }
        src.seek(io::SeekFrom::Start(start))?;

        let reader = io::BufReader::new(src);
        let exr_image = exr::prelude::read()
            .no_deep_data()
            .largest_resolution_level()
            .rgba_channels(
                |resolution, _channels| {
                    let count = resolution
                        .width()
                        .checked_mul(resolution.height())
                        .and_then(|px| px.checked_mul(4))
                        .unwrap_or(0)
                        .min(util::MAX_DECODE_BYTES / 4);
                    (
                        resolution.width(),
                        resolution.height(),
                        vec![0.0_f32; count],
                    )
                },
                |buf, pos, (r, g, b, a): (f32, f32, f32, f32)| {
                    if let Some(idx) = pos
                        .y()
                        .checked_mul(buf.0)
                        .and_then(|row| row.checked_add(pos.x()))
                        .and_then(|px| px.checked_mul(4))
                        && idx + 3 < buf.2.len()
                    {
                        buf.2[idx] = r;
                        buf.2[idx + 1] = g;
                        buf.2[idx + 2] = b;
                        buf.2[idx + 3] = a;
                    }
                },
            )
            .first_valid_layer()
            .all_attributes()
            .from_buffered(reader)
            .map_err(|err| Error::decode("exr", err.to_string()))?;

        let (w, h, pixels) = exr_image.layer_data.channel_data.pixels;
        let width =
            u32::try_from(w).map_err(|_| Error::decode("exr", "image width exceeds u32::MAX"))?;
        let height =
            u32::try_from(h).map_err(|_| Error::decode("exr", "image height exceeds u32::MAX"))?;
        let image = Image::from_rgba32f(width, height, pixels);
        Ok(Media::image(image))
    }
}

/// `OpenEXR` HDR image encoder (writes 32-bit float RGBA).
#[cfg(feature = "exr-encode")]
#[derive(Debug, Default, Clone, Copy)]
pub struct ExrEncoder;

#[cfg(feature = "exr-encode")]
impl Encoder for ExrEncoder {
    fn format(&self) -> &FormatInfo {
        &FORMAT
    }

    fn lossiness(&self, media: &Media) -> Lossiness {
        util::compute_lossiness(
            media,
            util::FormatCaps {
                inherent_lossy: None,
                u8_samples: false,
                u16_samples: false,
                f32_samples: true,
                gray: false,
                gray_alpha: false,
                rgb: false,
                rgba: true,
                animation: false,
                srgb: false,
                linear_srgb: true,
                icc: false,
                dpi: false,
                metadata: false,
            },
        )
    }

    fn encode(&self, media: &Media, dst: &mut dyn io::Write) -> Result<()> {
        use exr::prelude::WritableImage as _;

        let (image, _metadata) = util::expect_image(media)?;
        let frame = util::first_frame(image, "exr")?;
        let rgba = frame.to_rgba32f(image.layout);
        let width = frame.width as usize;
        let height = frame.height as usize;

        let exr_image = exr::prelude::Image::from_channels(
            (width, height),
            exr::prelude::SpecificChannels::rgba(|pos: exr::prelude::Vec2<usize>| {
                let idx = (pos.y() * width + pos.x()) * 4;
                (rgba[idx], rgba[idx + 1], rgba[idx + 2], rgba[idx + 3])
            }),
        );

        let mut cursor = Cursor::new(Vec::new());
        exr_image
            .write()
            .to_buffered(&mut cursor)
            .map_err(|err| Error::encode("exr", err.to_string()))?;
        dst.write_all(&cursor.into_inner())?;
        Ok(())
    }
}
