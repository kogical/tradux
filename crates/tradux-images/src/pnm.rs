//! Netpbm (PPM, PGM, PBM, PAM) decoder and encoder.
//!
//! Clean-room implementation based on the Netpbm format specifications:
//! <https://netpbm.sourceforge.net/doc/pam.html> and
//! <https://netpbm.sourceforge.net/doc/ppm.html>.

#[cfg(any(feature = "pnm-decode", feature = "pnm-encode"))]
use std::io;
#[cfg(any(feature = "pnm-decode", feature = "pnm-encode"))]
use tradux_core::ChannelLayout;
#[cfg(any(feature = "pnm-decode", feature = "pnm-encode"))]
use tradux_core::Error;
#[cfg(any(feature = "pnm-decode", feature = "pnm-encode"))]
use tradux_core::FormatId;
#[cfg(any(feature = "pnm-decode", feature = "pnm-encode"))]
use tradux_core::FormatInfo;
#[cfg(any(feature = "pnm-decode", feature = "pnm-encode"))]
use tradux_core::Media;
#[cfg(any(feature = "pnm-decode", feature = "pnm-encode"))]
use tradux_core::Medium;
#[cfg(any(feature = "pnm-decode", feature = "pnm-encode"))]
use tradux_core::PixelData;
#[cfg(any(feature = "pnm-decode", feature = "pnm-encode"))]
use tradux_core::Result;

#[cfg(feature = "pnm-decode")]
use tradux_core::Decoder;
#[cfg(feature = "pnm-decode")]
use tradux_core::Image;
#[cfg(feature = "pnm-decode")]
use tradux_core::ImageFrame;
#[cfg(feature = "pnm-decode")]
use tradux_core::ReadSeek;

#[cfg(feature = "pnm-encode")]
use image::ImageEncoder as _;
#[cfg(feature = "pnm-encode")]
use tradux_core::Encoder;
#[cfg(feature = "pnm-encode")]
use tradux_core::Lossiness;

#[cfg(any(feature = "pnm-decode", feature = "pnm-encode"))]
use crate::util;

/// Static format descriptor for Netpbm (PPM/PGM/PBM/PAM).
#[cfg(any(feature = "pnm-decode", feature = "pnm-encode"))]
pub static FORMAT: FormatInfo = FormatInfo {
    id: FormatId::new("pnm"),
    name: "Netpbm",
    medium: Medium::Image,
    extensions: &["pnm", "ppm", "pgm", "pbm", "pam"],
    mime_types: &[
        "image/x-portable-anymap",
        "image/x-portable-pixmap",
        "image/x-portable-graymap",
        "image/x-portable-bitmap",
        "image/x-portable-arbitrarymap",
    ],
    lossless: true,
};

/// Netpbm image decoder (supports PBM, PGM, PPM, and PAM).
#[cfg(feature = "pnm-decode")]
#[derive(Debug, Default, Clone, Copy)]
pub struct PnmDecoder;

#[cfg(feature = "pnm-decode")]
impl Decoder for PnmDecoder {
    fn format(&self) -> &FormatInfo {
        &FORMAT
    }

    fn decode(&self, src: &mut dyn ReadSeek) -> Result<Media> {
        use image::ImageDecoder as _;

        let mut reader = io::BufReader::new(src);
        let mut decoder = image::codecs::pnm::PnmDecoder::new(&mut reader)
            .map_err(|err| Error::decode("pnm", err.to_string()))?;
        decoder
            .set_limits(util::image_decode_limits())
            .map_err(|err| Error::decode("pnm", err.to_string()))?;
        let dyn_img = image::DynamicImage::from_decoder(decoder)
            .map_err(|err| Error::decode("pnm", err.to_string()))?;
        let (width, height) = (dyn_img.width(), dyn_img.height());
        let (layout, pixels) = match dyn_img {
            image::DynamicImage::ImageLuma8(g) => {
                (ChannelLayout::Gray, PixelData::U8(g.into_raw()))
            }
            image::DynamicImage::ImageLumaA8(ga) => {
                (ChannelLayout::GrayAlpha, PixelData::U8(ga.into_raw()))
            }
            image::DynamicImage::ImageRgb8(rgb) => {
                (ChannelLayout::Rgb, PixelData::U8(rgb.into_raw()))
            }
            image::DynamicImage::ImageRgba8(rgba) => {
                (ChannelLayout::Rgba, PixelData::U8(rgba.into_raw()))
            }
            image::DynamicImage::ImageLuma16(g) => {
                (ChannelLayout::Gray, PixelData::U16(g.into_raw()))
            }
            image::DynamicImage::ImageLumaA16(ga) => {
                (ChannelLayout::GrayAlpha, PixelData::U16(ga.into_raw()))
            }
            image::DynamicImage::ImageRgb16(rgb) => {
                (ChannelLayout::Rgb, PixelData::U16(rgb.into_raw()))
            }
            image::DynamicImage::ImageRgba16(rgba) => {
                (ChannelLayout::Rgba, PixelData::U16(rgba.into_raw()))
            }
            other => {
                let rgba = other.to_rgba8();
                (ChannelLayout::Rgba, PixelData::U8(rgba.into_raw()))
            }
        };
        let image = Image::from_frame(ImageFrame::new(width, height, pixels), layout);
        Ok(Media::image(image))
    }
}

/// Netpbm image encoder (writes binary PGM/PPM or PAM to preserve alpha and 16-bit depth).
#[cfg(feature = "pnm-encode")]
#[derive(Debug, Default, Clone, Copy)]
pub struct PnmEncoder;

#[cfg(feature = "pnm-encode")]
impl Encoder for PnmEncoder {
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
                icc: false,
                dpi: false,
                metadata: false,
            },
        )
    }

    fn encode(&self, media: &Media, mut dst: &mut dyn io::Write) -> Result<()> {
        let (image, _metadata) = util::expect_image(media)?;
        let frame = util::first_frame(image, "pnm")?;

        let encoder = image::codecs::pnm::PnmEncoder::new(&mut dst)
            .with_subtype(image::codecs::pnm::PnmSubtype::ArbitraryMap);

        match (&frame.pixels, image.layout) {
            (PixelData::U8(v), ChannelLayout::Gray) => {
                encoder.write_image(v, frame.width, frame.height, image::ExtendedColorType::L8)
            }
            (PixelData::U8(v), ChannelLayout::GrayAlpha) => {
                encoder.write_image(v, frame.width, frame.height, image::ExtendedColorType::La8)
            }
            (PixelData::U8(v), ChannelLayout::Rgb) => {
                encoder.write_image(v, frame.width, frame.height, image::ExtendedColorType::Rgb8)
            }
            (PixelData::U8(v), ChannelLayout::Rgba) => encoder.write_image(
                v,
                frame.width,
                frame.height,
                image::ExtendedColorType::Rgba8,
            ),
            (PixelData::U16(v), layout) => {
                let mut bytes = Vec::with_capacity(v.len() * 2);
                for &s in v {
                    bytes.extend_from_slice(&s.to_ne_bytes());
                }
                let color_type = match layout {
                    ChannelLayout::Gray => image::ExtendedColorType::L16,
                    ChannelLayout::GrayAlpha => image::ExtendedColorType::La16,
                    ChannelLayout::Rgb => image::ExtendedColorType::Rgb16,
                    _ => image::ExtendedColorType::Rgba16,
                };
                encoder.write_image(&bytes, frame.width, frame.height, color_type)
            }
            (PixelData::F32(v), layout) => {
                let mut bytes = Vec::with_capacity(v.len() * 2);
                for &s in v {
                    bytes.extend_from_slice(&util::f32_to_u16(s).to_ne_bytes());
                }
                let color_type = match layout {
                    ChannelLayout::Gray => image::ExtendedColorType::L16,
                    ChannelLayout::GrayAlpha => image::ExtendedColorType::La16,
                    ChannelLayout::Rgb => image::ExtendedColorType::Rgb16,
                    _ => image::ExtendedColorType::Rgba16,
                };
                encoder.write_image(&bytes, frame.width, frame.height, color_type)
            }
            _ => {
                let rgba = frame.to_rgba8(image.layout);
                encoder.write_image(
                    &rgba,
                    frame.width,
                    frame.height,
                    image::ExtendedColorType::Rgba8,
                )
            }
        }
        .map_err(|err| Error::encode("pnm", err.to_string()))?;
        Ok(())
    }
}
