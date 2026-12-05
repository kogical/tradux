//! WebP decoder (lossy and lossless) and lossless VP8L encoder.
//!
//! Clean-room implementation based on the public Google WebP container, VP8,
//! and VP8L specifications:
//! <https://developers.google.com/speed/webp/docs/riff_container>.

#[cfg(any(feature = "webp-decode", feature = "webp-encode"))]
use std::io;
#[cfg(any(feature = "webp-decode", feature = "webp-encode"))]
use tradux_core::ChannelLayout;
#[cfg(any(feature = "webp-decode", feature = "webp-encode"))]
use tradux_core::Error;
#[cfg(any(feature = "webp-decode", feature = "webp-encode"))]
use tradux_core::FormatId;
#[cfg(any(feature = "webp-decode", feature = "webp-encode"))]
use tradux_core::FormatInfo;
#[cfg(any(feature = "webp-decode", feature = "webp-encode"))]
use tradux_core::Media;
#[cfg(any(feature = "webp-decode", feature = "webp-encode"))]
use tradux_core::Medium;
#[cfg(any(feature = "webp-decode", feature = "webp-encode"))]
use tradux_core::Result;

#[cfg(feature = "webp-decode")]
use tradux_core::ColorSpace;
#[cfg(feature = "webp-decode")]
use tradux_core::Decoder;
#[cfg(feature = "webp-decode")]
use tradux_core::Image;
#[cfg(feature = "webp-decode")]
use tradux_core::ImageFrame;
#[cfg(feature = "webp-decode")]
use tradux_core::PixelData;
#[cfg(feature = "webp-decode")]
use tradux_core::ReadSeek;

#[cfg(feature = "webp-encode")]
use tradux_core::Encoder;
#[cfg(feature = "webp-encode")]
use tradux_core::Lossiness;

#[cfg(feature = "webp-encode")]
use crate::util;

/// Static format descriptor for WebP (lossless VP8L encoder).
#[cfg(any(feature = "webp-decode", feature = "webp-encode"))]
pub static FORMAT: FormatInfo = FormatInfo {
    id: FormatId::new("webp"),
    name: "WebP",
    medium: Medium::Image,
    extensions: &["webp"],
    mime_types: &["image/webp"],
    lossless: true,
};

/// Maximum decoded image buffer size (256 MiB) to guard against malformed headers.
#[cfg(feature = "webp-decode")]
const MAX_DECODE_BYTES: usize = 256 * 1024 * 1024;

/// WebP image decoder (supports VP8 lossy, VP8L lossless, and animated WebP).
#[cfg(feature = "webp-decode")]
#[derive(Debug, Default, Clone, Copy)]
pub struct WebpDecoder;

#[cfg(feature = "webp-decode")]
impl Decoder for WebpDecoder {
    fn format(&self) -> &FormatInfo {
        &FORMAT
    }

    fn decode(&self, src: &mut dyn ReadSeek) -> Result<Media> {
        let mut decoder = image_webp::WebPDecoder::new(io::BufReader::new(src))
            .map_err(|err| Error::decode("webp", err.to_string()))?;
        let (width, height) = decoder.dimensions();
        let has_alpha = decoder.has_alpha();
        let layout = if has_alpha {
            ChannelLayout::Rgba
        } else {
            ChannelLayout::Rgb
        };

        let buf_len = decoder
            .output_buffer_size()
            .ok_or_else(|| Error::decode("webp", "output buffer size overflow"))?;
        if buf_len > MAX_DECODE_BYTES {
            return Err(Error::decode(
                "webp",
                format!("decoded image buffer ({buf_len} bytes) exceeds 256 MiB safety limit"),
            ));
        }
        let mut buf = vec![0_u8; buf_len];
        decoder
            .read_image(&mut buf)
            .map_err(|err| Error::decode("webp", err.to_string()))?;

        let mut image =
            Image::from_frame(ImageFrame::new(width, height, PixelData::U8(buf)), layout);

        if let Ok(Some(icc)) = decoder.icc_profile() {
            image.color_space = ColorSpace::Icc(icc);
        }

        Ok(Media::image(image))
    }
}

/// WebP lossless (VP8L) image encoder.
#[cfg(feature = "webp-encode")]
#[derive(Debug, Default, Clone, Copy)]
pub struct WebpEncoder;

#[cfg(feature = "webp-encode")]
impl Encoder for WebpEncoder {
    fn format(&self) -> &FormatInfo {
        &FORMAT
    }

    fn lossiness(&self, media: &Media) -> Lossiness {
        util::compute_lossiness(
            media,
            util::FormatCaps {
                inherent_lossy: None,
                u8_samples: true,
                u16_samples: false,
                f32_samples: false,
                gray: false,
                gray_alpha: false,
                rgb: true,
                rgba: true,
                animation: false,
                srgb: true,
                linear_srgb: false,
                icc: false,
                dpi: false,
                metadata: false,
            },
        )
    }

    fn encode(&self, media: &Media, mut dst: &mut dyn io::Write) -> Result<()> {
        let (image, _metadata) = util::expect_image(media)?;
        let frame = util::first_frame(image, "webp")?;

        let (color_type, data) = match image.layout {
            ChannelLayout::Rgb => (
                image_webp::ColorType::Rgb8,
                util::frame_to_rgb8(frame, image.layout),
            ),
            _ => (image_webp::ColorType::Rgba8, frame.to_rgba8(image.layout)),
        };

        let encoder = image_webp::WebPEncoder::new(&mut dst);
        encoder
            .encode(&data, frame.width, frame.height, color_type)
            .map_err(|err| Error::encode("webp", err.to_string()))?;
        Ok(())
    }
}
