//! BMP (Windows Bitmap) decoder and encoder.
//!
//! Clean-room implementation based on the Microsoft Bitmap Storage specification:
//! <https://learn.microsoft.com/en-us/windows/win32/gdi/bitmap-storage>.

#[cfg(any(feature = "bmp-decode", feature = "bmp-encode"))]
use std::io;
#[cfg(any(feature = "bmp-decode", feature = "bmp-encode"))]
use tradux_core::ChannelLayout;
#[cfg(any(feature = "bmp-decode", feature = "bmp-encode"))]
use tradux_core::Error;
#[cfg(any(feature = "bmp-decode", feature = "bmp-encode"))]
use tradux_core::FormatId;
#[cfg(any(feature = "bmp-decode", feature = "bmp-encode"))]
use tradux_core::FormatInfo;
#[cfg(any(feature = "bmp-decode", feature = "bmp-encode"))]
use tradux_core::Media;
#[cfg(any(feature = "bmp-decode", feature = "bmp-encode"))]
use tradux_core::Medium;
#[cfg(any(feature = "bmp-decode", feature = "bmp-encode"))]
use tradux_core::Result;

#[cfg(feature = "bmp-decode")]
use tradux_core::Decoder;
#[cfg(feature = "bmp-decode")]
use tradux_core::Image;
#[cfg(feature = "bmp-decode")]
use tradux_core::ImageFrame;
#[cfg(feature = "bmp-decode")]
use tradux_core::PixelData;
#[cfg(feature = "bmp-decode")]
use tradux_core::ReadSeek;

#[cfg(feature = "bmp-encode")]
use tradux_core::Encoder;
#[cfg(feature = "bmp-encode")]
use tradux_core::Lossiness;

#[cfg(any(feature = "bmp-decode", feature = "bmp-encode"))]
use crate::util;

/// Static format descriptor for BMP.
#[cfg(any(feature = "bmp-decode", feature = "bmp-encode"))]
pub static FORMAT: FormatInfo = FormatInfo {
    id: FormatId::new("bmp"),
    name: "BMP",
    medium: Medium::Image,
    extensions: &["bmp", "dib"],
    mime_types: &["image/bmp"],
    lossless: true,
};

/// BMP image decoder.
#[cfg(feature = "bmp-decode")]
#[derive(Debug, Default, Clone, Copy)]
pub struct BmpDecoder;

#[cfg(feature = "bmp-decode")]
impl Decoder for BmpDecoder {
    fn format(&self) -> &FormatInfo {
        &FORMAT
    }

    fn decode(&self, src: &mut dyn ReadSeek) -> Result<Media> {
        use image::ImageDecoder as _;

        let mut reader = io::BufReader::new(src);
        let mut decoder = image::codecs::bmp::BmpDecoder::new(&mut reader)
            .map_err(|err| Error::decode("bmp", err.to_string()))?;
        decoder
            .set_limits(util::image_decode_limits())
            .map_err(|err| Error::decode("bmp", err.to_string()))?;
        let dyn_img = image::DynamicImage::from_decoder(decoder)
            .map_err(|err| Error::decode("bmp", err.to_string()))?;
        let (width, height) = (dyn_img.width(), dyn_img.height());
        let (layout, pixels) = match dyn_img {
            image::DynamicImage::ImageLuma8(g) => {
                (ChannelLayout::Gray, PixelData::U8(g.into_raw()))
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

/// BMP image encoder.
#[cfg(feature = "bmp-encode")]
#[derive(Debug, Default, Clone, Copy)]
pub struct BmpEncoder;

#[cfg(feature = "bmp-encode")]
impl Encoder for BmpEncoder {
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
        let frame = util::first_frame(image, "bmp")?;
        let mut encoder = image::codecs::bmp::BmpEncoder::new(&mut dst);
        match image.layout {
            ChannelLayout::Gray => {
                let gray = util::frame_to_gray8(frame, image.layout);
                encoder.encode(
                    &gray,
                    frame.width,
                    frame.height,
                    image::ExtendedColorType::L8,
                )
            }
            ChannelLayout::Rgb => {
                let rgb = util::frame_to_rgb8(frame, image.layout);
                encoder.encode(
                    &rgb,
                    frame.width,
                    frame.height,
                    image::ExtendedColorType::Rgb8,
                )
            }
            _ => {
                let rgba = frame.to_rgba8(image.layout);
                encoder.encode(
                    &rgba,
                    frame.width,
                    frame.height,
                    image::ExtendedColorType::Rgba8,
                )
            }
        }
        .map_err(|err| Error::encode("bmp", err.to_string()))?;
        Ok(())
    }
}
