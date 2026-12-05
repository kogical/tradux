//! Farbfeld (16-bit big-endian RGBA) decoder and encoder.
//!
//! Clean-room implementation based on the suckless Farbfeld specification:
//! <https://tools.suckless.org/farbfeld/>.

#[cfg(any(feature = "farbfeld-decode", feature = "farbfeld-encode"))]
use std::io;
#[cfg(any(feature = "farbfeld-decode", feature = "farbfeld-encode"))]
use tradux_core::Error;
#[cfg(any(feature = "farbfeld-decode", feature = "farbfeld-encode"))]
use tradux_core::FormatId;
#[cfg(any(feature = "farbfeld-decode", feature = "farbfeld-encode"))]
use tradux_core::FormatInfo;
#[cfg(any(feature = "farbfeld-decode", feature = "farbfeld-encode"))]
use tradux_core::Media;
#[cfg(any(feature = "farbfeld-decode", feature = "farbfeld-encode"))]
use tradux_core::Medium;
#[cfg(any(feature = "farbfeld-decode", feature = "farbfeld-encode"))]
use tradux_core::Result;

#[cfg(feature = "farbfeld-decode")]
use tradux_core::ChannelLayout;
#[cfg(feature = "farbfeld-decode")]
use tradux_core::Decoder;
#[cfg(feature = "farbfeld-decode")]
use tradux_core::Image;
#[cfg(feature = "farbfeld-decode")]
use tradux_core::ImageFrame;
#[cfg(feature = "farbfeld-decode")]
use tradux_core::PixelData;
#[cfg(feature = "farbfeld-decode")]
use tradux_core::ReadSeek;

#[cfg(feature = "farbfeld-encode")]
use tradux_core::Encoder;
#[cfg(feature = "farbfeld-encode")]
use tradux_core::Lossiness;

#[cfg(any(feature = "farbfeld-decode", feature = "farbfeld-encode"))]
use crate::util;

/// Static format descriptor for Farbfeld.
#[cfg(any(feature = "farbfeld-decode", feature = "farbfeld-encode"))]
pub static FORMAT: FormatInfo = FormatInfo {
    id: FormatId::new("farbfeld"),
    name: "Farbfeld",
    medium: Medium::Image,
    extensions: &["ff"],
    mime_types: &["image/x-farbfeld"],
    lossless: true,
};

/// Farbfeld image decoder (produces 16-bit RGBA `U16` samples).
#[cfg(feature = "farbfeld-decode")]
#[derive(Debug, Default, Clone, Copy)]
pub struct FarbfeldDecoder;

#[cfg(feature = "farbfeld-decode")]
impl Decoder for FarbfeldDecoder {
    fn format(&self) -> &FormatInfo {
        &FORMAT
    }

    fn decode(&self, src: &mut dyn ReadSeek) -> Result<Media> {
        use image::ImageDecoder as _;

        let mut reader = io::BufReader::new(src);
        let mut decoder = image::codecs::farbfeld::FarbfeldDecoder::new(&mut reader)
            .map_err(|err| Error::decode("farbfeld", err.to_string()))?;
        decoder
            .set_limits(util::image_decode_limits())
            .map_err(|err| Error::decode("farbfeld", err.to_string()))?;
        let dyn_img = image::DynamicImage::from_decoder(decoder)
            .map_err(|err| Error::decode("farbfeld", err.to_string()))?;
        let (width, height) = (dyn_img.width(), dyn_img.height());
        let rgba16 = dyn_img.to_rgba16();
        let image = Image::from_frame(
            ImageFrame::new(width, height, PixelData::U16(rgba16.into_raw())),
            ChannelLayout::Rgba,
        );
        Ok(Media::image(image))
    }
}

/// Farbfeld image encoder (writes 16-bit big-endian RGBA).
#[cfg(feature = "farbfeld-encode")]
#[derive(Debug, Default, Clone, Copy)]
pub struct FarbfeldEncoder;

#[cfg(feature = "farbfeld-encode")]
impl Encoder for FarbfeldEncoder {
    fn format(&self) -> &FormatInfo {
        &FORMAT
    }

    fn lossiness(&self, media: &Media) -> Lossiness {
        util::compute_lossiness(
            media,
            util::FormatCaps {
                inherent_lossy: None,
                u8_samples: false,
                u16_samples: true,
                f32_samples: false,
                gray: false,
                gray_alpha: false,
                rgb: false,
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
        let frame = util::first_frame(image, "farbfeld")?;
        let rgba16 = util::frame_to_rgba16(frame, image.layout);
        let mut raw = Vec::with_capacity(rgba16.len() * 2);
        for sample in rgba16 {
            raw.extend_from_slice(&sample.to_ne_bytes());
        }
        let encoder = image::codecs::farbfeld::FarbfeldEncoder::new(&mut dst);
        encoder
            .encode(&raw, frame.width, frame.height)
            .map_err(|err| Error::encode("farbfeld", err.to_string()))?;
        Ok(())
    }
}
