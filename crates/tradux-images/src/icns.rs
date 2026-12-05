//! ICNS (Apple Icon Image) decoder and encoder.
//!
//! Clean-room implementation based on the public Apple ICNS format documentation:
//! <https://en.wikipedia.org/wiki/Apple_Icon_Image_format>.

#[cfg(any(feature = "icns-decode", feature = "icns-encode"))]
use tradux_core::Error;
#[cfg(any(feature = "icns-decode", feature = "icns-encode"))]
use tradux_core::FormatId;
#[cfg(any(feature = "icns-decode", feature = "icns-encode"))]
use tradux_core::FormatInfo;
#[cfg(any(feature = "icns-decode", feature = "icns-encode"))]
use tradux_core::Media;
#[cfg(any(feature = "icns-decode", feature = "icns-encode"))]
use tradux_core::Medium;
#[cfg(any(feature = "icns-decode", feature = "icns-encode"))]
use tradux_core::Result;

#[cfg(feature = "icns-decode")]
use tradux_core::ChannelLayout;
#[cfg(feature = "icns-decode")]
use tradux_core::Decoder;
#[cfg(feature = "icns-decode")]
use tradux_core::Image;
#[cfg(feature = "icns-decode")]
use tradux_core::ImageFrame;
#[cfg(feature = "icns-decode")]
use tradux_core::PixelData;
#[cfg(feature = "icns-decode")]
use tradux_core::ReadSeek;

#[cfg(feature = "icns-encode")]
use std::io;
#[cfg(feature = "icns-encode")]
use tradux_core::Cost;
#[cfg(feature = "icns-encode")]
use tradux_core::Encoder;
#[cfg(feature = "icns-encode")]
use tradux_core::Lossiness;

#[cfg(any(feature = "icns-decode", feature = "icns-encode"))]
use crate::util;

/// Static format descriptor for ICNS.
#[cfg(any(feature = "icns-decode", feature = "icns-encode"))]
pub static FORMAT: FormatInfo = FormatInfo {
    id: FormatId::new("icns"),
    name: "ICNS",
    medium: Medium::Image,
    extensions: &["icns"],
    mime_types: &["image/icns", "image/x-icns"],
    lossless: true,
};

/// ICNS image decoder (selects the largest available icon in the family).
#[cfg(feature = "icns-decode")]
#[derive(Debug, Default, Clone, Copy)]
pub struct IcnsDecoder;

#[cfg(feature = "icns-decode")]
impl Decoder for IcnsDecoder {
    fn format(&self) -> &FormatInfo {
        &FORMAT
    }

    fn decode(&self, src: &mut dyn ReadSeek) -> Result<Media> {
        let family =
            icns::IconFamily::read(src).map_err(|err| Error::decode("icns", err.to_string()))?;
        let best_type = family
            .available_icons()
            .into_iter()
            .max_by_key(|icon_type| {
                u64::from(icon_type.pixel_width()) * u64::from(icon_type.pixel_height())
            })
            .ok_or_else(|| Error::decode("icns", "ICNS family contains no icon entries"))?;
        util::check_decode_bytes(
            "icns",
            best_type.pixel_width() as usize,
            best_type.pixel_height() as usize,
            4,
        )?;
        let icon = family
            .get_icon_with_type(best_type)
            .map_err(|err| Error::decode("icns", err.to_string()))?;
        let rgba = icon.convert_to(icns::PixelFormat::RGBA);
        let image = Image::from_frame(
            ImageFrame::new(
                rgba.width(),
                rgba.height(),
                PixelData::U8(rgba.data().to_vec()),
            ),
            ChannelLayout::Rgba,
        );
        Ok(Media::image(image))
    }
}

#[cfg(feature = "icns-encode")]
fn select_icon_type(width: u32, height: u32) -> (icns::IconType, u32) {
    let max_dim = width.max(height);
    if max_dim <= 16 {
        (icns::IconType::RGBA32_16x16, 16)
    } else if max_dim <= 32 {
        (icns::IconType::RGBA32_32x32, 32)
    } else if max_dim <= 64 {
        (icns::IconType::RGBA32_64x64, 64)
    } else if max_dim <= 128 {
        (icns::IconType::RGBA32_128x128, 128)
    } else if max_dim <= 256 {
        (icns::IconType::RGBA32_256x256, 256)
    } else {
        (icns::IconType::RGBA32_512x512, 512)
    }
}

/// ICNS image encoder (uses standard square icon sizes: 16, 32, 64, 128, 256, 512).
#[cfg(feature = "icns-encode")]
#[derive(Debug, Default, Clone, Copy)]
pub struct IcnsEncoder;

#[cfg(feature = "icns-encode")]
impl Encoder for IcnsEncoder {
    fn format(&self) -> &FormatInfo {
        &FORMAT
    }

    fn lossiness(&self, media: &Media) -> Lossiness {
        let base = util::compute_lossiness(
            media,
            util::FormatCaps {
                inherent_lossy: None,
                u8_samples: true,
                u16_samples: false,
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
        );
        if let Media::Image { image, .. } = media {
            let (_, target_dim) = select_icon_type(image.width, image.height);
            if image.width != target_dim || image.height != target_dim {
                let mut reasons = base.reasons().to_vec();
                reasons.push("resizes image to standard square ICNS icon dimensions");
                return Lossiness::lossy(Cost::LOSSY, reasons);
            }
        }
        base
    }

    fn encode(&self, media: &Media, dst: &mut dyn io::Write) -> Result<()> {
        let (image, _metadata) = util::expect_image(media)?;
        let frame = util::first_frame(image, "icns")?;
        let rgba = frame.to_rgba8(image.layout);
        let (icon_type, dim) = select_icon_type(frame.width, frame.height);
        let data = if frame.width == dim && frame.height == dim {
            rgba
        } else {
            util::resize_rgba8_nearest(&rgba, frame.width, frame.height, dim, dim)
        };
        let icns_img = icns::Image::from_data(icns::PixelFormat::RGBA, dim, dim, data)
            .map_err(|err| Error::encode("icns", err.to_string()))?;
        let mut family = icns::IconFamily::new();
        family
            .add_icon_with_type(&icns_img, icon_type)
            .map_err(|err| Error::encode("icns", err.to_string()))?;
        family
            .write(dst)
            .map_err(|err| Error::encode("icns", err.to_string()))?;
        Ok(())
    }
}
