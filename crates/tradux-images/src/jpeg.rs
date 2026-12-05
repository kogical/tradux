//! JPEG (Joint Photographic Experts Group) decoder and encoder.
//!
//! Clean-room implementation based on ITU-T T.81 / ISO/IEC 10918-1:
//! <https://www.w3.org/Graphics/JPEG/itu-t81.pdf>.
//!
//! JPEG is inherently lossy and does not support alpha transparency or
//! animation. Alpha channels are discarded during encoding with explicit
//! lossiness declaration.

#[cfg(any(feature = "jpeg-decode", feature = "jpeg-encode"))]
use std::io;
#[cfg(any(feature = "jpeg-decode", feature = "jpeg-encode"))]
use tradux_core::Error;
#[cfg(any(feature = "jpeg-decode", feature = "jpeg-encode"))]
use tradux_core::FormatId;
#[cfg(any(feature = "jpeg-decode", feature = "jpeg-encode"))]
use tradux_core::FormatInfo;
#[cfg(any(feature = "jpeg-decode", feature = "jpeg-encode"))]
use tradux_core::Media;
#[cfg(any(feature = "jpeg-decode", feature = "jpeg-encode"))]
use tradux_core::Medium;
#[cfg(any(feature = "jpeg-decode", feature = "jpeg-encode"))]
use tradux_core::Result;

#[cfg(feature = "jpeg-decode")]
use tradux_core::ChannelLayout;
#[cfg(feature = "jpeg-decode")]
use tradux_core::Decoder;
#[cfg(feature = "jpeg-decode")]
use tradux_core::Image;
#[cfg(feature = "jpeg-decode")]
use tradux_core::ImageFrame;
#[cfg(feature = "jpeg-decode")]
use tradux_core::PixelData;
#[cfg(feature = "jpeg-decode")]
use tradux_core::ReadSeek;

#[cfg(feature = "jpeg-encode")]
use tradux_core::Encoder;
#[cfg(feature = "jpeg-encode")]
use tradux_core::Lossiness;

#[cfg(any(feature = "jpeg-decode", feature = "jpeg-encode"))]
use crate::util;

/// Static format descriptor for JPEG.
#[cfg(any(feature = "jpeg-decode", feature = "jpeg-encode"))]
pub static FORMAT: FormatInfo = FormatInfo {
    id: FormatId::new("jpeg"),
    name: "JPEG",
    medium: Medium::Image,
    extensions: &["jpg", "jpeg", "jpe", "jfif"],
    mime_types: &["image/jpeg"],
    lossless: false,
};

/// JPEG image decoder.
#[cfg(feature = "jpeg-decode")]
#[derive(Debug, Default, Clone, Copy)]
pub struct JpegDecoder;

#[cfg(feature = "jpeg-decode")]
impl Decoder for JpegDecoder {
    fn format(&self) -> &FormatInfo {
        &FORMAT
    }

    fn decode(&self, src: &mut dyn ReadSeek) -> Result<Media> {
        use image::ImageDecoder as _;

        let mut reader = io::BufReader::new(src);
        let mut decoder = image::codecs::jpeg::JpegDecoder::new(&mut reader)
            .map_err(|err| Error::decode("jpeg", err.to_string()))?;
        decoder
            .set_limits(util::image_decode_limits())
            .map_err(|err| Error::decode("jpeg", err.to_string()))?;
        let dyn_img = image::DynamicImage::from_decoder(decoder)
            .map_err(|err| Error::decode("jpeg", err.to_string()))?;
        let (width, height) = (dyn_img.width(), dyn_img.height());
        let (layout, pixels) = match dyn_img {
            image::DynamicImage::ImageLuma8(gray) => {
                (ChannelLayout::Gray, PixelData::U8(gray.into_raw()))
            }
            other => {
                let rgb = other.to_rgb8();
                (ChannelLayout::Rgb, PixelData::U8(rgb.into_raw()))
            }
        };
        let image = Image::from_frame(ImageFrame::new(width, height, pixels), layout);
        Ok(Media::image(image))
    }
}

/// JPEG image encoder (default quality 90).
#[cfg(feature = "jpeg-encode")]
#[derive(Debug, Clone, Copy)]
pub struct JpegEncoder {
    quality: u8,
}

#[cfg(feature = "jpeg-encode")]
impl Default for JpegEncoder {
    fn default() -> Self {
        Self { quality: 90 }
    }
}

#[cfg(feature = "jpeg-encode")]
impl JpegEncoder {
    /// Construct a JPEG encoder with a specific quality (`1..=100`).
    #[must_use]
    pub const fn with_quality(quality: u8) -> Self {
        Self { quality }
    }
}

#[cfg(feature = "jpeg-encode")]
impl Encoder for JpegEncoder {
    fn format(&self) -> &FormatInfo {
        &FORMAT
    }

    fn lossiness(&self, media: &Media) -> Lossiness {
        util::compute_lossiness(
            media,
            util::FormatCaps {
                inherent_lossy: Some("JPEG lossy DCT quantisation"),
                u8_samples: true,
                u16_samples: false,
                f32_samples: false,
                gray: true,
                gray_alpha: false,
                rgb: true,
                rgba: false,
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
        let frame = util::first_frame(image, "jpeg")?;
        let rgb = util::frame_to_rgb8(frame, image.layout);
        let mut encoder =
            image::codecs::jpeg::JpegEncoder::new_with_quality(&mut dst, self.quality);
        encoder
            .encode(
                &rgb,
                frame.width,
                frame.height,
                image::ExtendedColorType::Rgb8,
            )
            .map_err(|err| Error::encode("jpeg", err.to_string()))?;
        Ok(())
    }
}
