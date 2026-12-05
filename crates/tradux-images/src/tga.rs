//! TGA (Truevision Targa) decoder and encoder.
//!
//! Clean-room implementation based on the Truevision TGA 2.0 specification:
//! <https://www.dca.fee.unicamp.br/~martino/disciplinas/ea978/tgaffs.pdf>.

#[cfg(any(feature = "tga-decode", feature = "tga-encode"))]
use std::io;
#[cfg(any(feature = "tga-decode", feature = "tga-encode"))]
use tradux_core::ChannelLayout;
#[cfg(any(feature = "tga-decode", feature = "tga-encode"))]
use tradux_core::Error;
#[cfg(any(feature = "tga-decode", feature = "tga-encode"))]
use tradux_core::FormatId;
#[cfg(any(feature = "tga-decode", feature = "tga-encode"))]
use tradux_core::FormatInfo;
#[cfg(any(feature = "tga-decode", feature = "tga-encode"))]
use tradux_core::Media;
#[cfg(any(feature = "tga-decode", feature = "tga-encode"))]
use tradux_core::Medium;
#[cfg(any(feature = "tga-decode", feature = "tga-encode"))]
use tradux_core::Result;

#[cfg(feature = "tga-decode")]
use tradux_core::Decoder;
#[cfg(feature = "tga-decode")]
use tradux_core::Image;
#[cfg(feature = "tga-decode")]
use tradux_core::ImageFrame;
#[cfg(feature = "tga-decode")]
use tradux_core::PixelData;
#[cfg(feature = "tga-decode")]
use tradux_core::ReadSeek;

#[cfg(feature = "tga-encode")]
use image::ImageEncoder as _;
#[cfg(feature = "tga-encode")]
use tradux_core::Encoder;
#[cfg(feature = "tga-encode")]
use tradux_core::Lossiness;

#[cfg(any(feature = "tga-decode", feature = "tga-encode"))]
use crate::util;

/// Static format descriptor for TGA.
#[cfg(any(feature = "tga-decode", feature = "tga-encode"))]
pub static FORMAT: FormatInfo = FormatInfo {
    id: FormatId::new("tga"),
    name: "TGA",
    medium: Medium::Image,
    extensions: &["tga", "icb", "vda", "vst"],
    mime_types: &["image/x-tga", "image/x-targa"],
    lossless: true,
};

/// TGA image decoder.
#[cfg(feature = "tga-decode")]
#[derive(Debug, Default, Clone, Copy)]
pub struct TgaDecoder;

#[cfg(feature = "tga-decode")]
impl Decoder for TgaDecoder {
    fn format(&self) -> &FormatInfo {
        &FORMAT
    }

    fn decode(&self, src: &mut dyn ReadSeek) -> Result<Media> {
        use image::ImageDecoder as _;

        let mut reader = io::BufReader::new(src);
        let mut decoder = image::codecs::tga::TgaDecoder::new(&mut reader)
            .map_err(|err| Error::decode("tga", err.to_string()))?;
        decoder
            .set_limits(util::image_decode_limits())
            .map_err(|err| Error::decode("tga", err.to_string()))?;
        let dyn_img = image::DynamicImage::from_decoder(decoder)
            .map_err(|err| Error::decode("tga", err.to_string()))?;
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
            other => {
                let rgba = other.to_rgba8();
                (ChannelLayout::Rgba, PixelData::U8(rgba.into_raw()))
            }
        };
        let image = Image::from_frame(ImageFrame::new(width, height, pixels), layout);
        Ok(Media::image(image))
    }
}

/// TGA image encoder.
#[cfg(feature = "tga-encode")]
#[derive(Debug, Default, Clone, Copy)]
pub struct TgaEncoder;

#[cfg(feature = "tga-encode")]
impl Encoder for TgaEncoder {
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
                gray: true,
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
        let frame = util::first_frame(image, "tga")?;
        let encoder = image::codecs::tga::TgaEncoder::new(&mut dst);
        match image.layout {
            ChannelLayout::Gray => {
                let gray = util::frame_to_gray8(frame, image.layout);
                encoder.write_image(
                    &gray,
                    frame.width,
                    frame.height,
                    image::ExtendedColorType::L8,
                )
            }
            ChannelLayout::Rgb => {
                let rgb = util::frame_to_rgb8(frame, image.layout);
                encoder.write_image(
                    &rgb,
                    frame.width,
                    frame.height,
                    image::ExtendedColorType::Rgb8,
                )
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
        .map_err(|err| Error::encode("tga", err.to_string()))?;
        Ok(())
    }
}
