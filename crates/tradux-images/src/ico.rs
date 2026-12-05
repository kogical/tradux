//! ICO (Windows Icon) decoder and encoder.
//!
//! Clean-room implementation based on the Microsoft ICO file format specification:
//! <https://learn.microsoft.com/en-us/previous-versions/ms997538(v=msdn.10)>.

#[cfg(any(feature = "ico-decode", feature = "ico-encode"))]
use tradux_core::Error;
#[cfg(any(feature = "ico-decode", feature = "ico-encode"))]
use tradux_core::FormatId;
#[cfg(any(feature = "ico-decode", feature = "ico-encode"))]
use tradux_core::FormatInfo;
#[cfg(any(feature = "ico-decode", feature = "ico-encode"))]
use tradux_core::Media;
#[cfg(any(feature = "ico-decode", feature = "ico-encode"))]
use tradux_core::Medium;
#[cfg(any(feature = "ico-decode", feature = "ico-encode"))]
use tradux_core::Result;

#[cfg(feature = "ico-decode")]
use tradux_core::ChannelLayout;
#[cfg(feature = "ico-decode")]
use tradux_core::Decoder;
#[cfg(feature = "ico-decode")]
use tradux_core::Image;
#[cfg(feature = "ico-decode")]
use tradux_core::ImageFrame;
#[cfg(feature = "ico-decode")]
use tradux_core::PixelData;
#[cfg(feature = "ico-decode")]
use tradux_core::ReadSeek;

#[cfg(feature = "ico-encode")]
use std::io;
#[cfg(feature = "ico-encode")]
use tradux_core::Cost;
#[cfg(feature = "ico-encode")]
use tradux_core::Encoder;
#[cfg(feature = "ico-encode")]
use tradux_core::Lossiness;

#[cfg(any(feature = "ico-decode", feature = "ico-encode"))]
use crate::util;

/// Maximum icon dimension supported by ICO (256x256).
#[cfg(feature = "ico-encode")]
const MAX_ICO_DIM: u32 = 256;

/// Static format descriptor for ICO.
#[cfg(any(feature = "ico-decode", feature = "ico-encode"))]
pub static FORMAT: FormatInfo = FormatInfo {
    id: FormatId::new("ico"),
    name: "ICO",
    medium: Medium::Image,
    extensions: &["ico"],
    mime_types: &["image/vnd.microsoft.icon", "image/x-icon"],
    lossless: true,
};

/// ICO image decoder (selects the highest-resolution entry in the icon directory).
#[cfg(feature = "ico-decode")]
#[derive(Debug, Default, Clone, Copy)]
pub struct IcoDecoder;

#[cfg(feature = "ico-decode")]
impl Decoder for IcoDecoder {
    fn format(&self) -> &FormatInfo {
        &FORMAT
    }

    fn decode(&self, src: &mut dyn ReadSeek) -> Result<Media> {
        let icon_dir =
            ico::IconDir::read(src).map_err(|err| Error::decode("ico", err.to_string()))?;
        let best = icon_dir
            .entries()
            .iter()
            .max_by_key(|entry| u64::from(entry.width()) * u64::from(entry.height()))
            .ok_or_else(|| Error::decode("ico", "ICO directory contains no entries"))?;
        util::check_decode_bytes("ico", best.width() as usize, best.height() as usize, 4)?;
        let decoded = best
            .decode()
            .map_err(|err| Error::decode("ico", err.to_string()))?;
        let image = Image::from_frame(
            ImageFrame::new(
                decoded.width(),
                decoded.height(),
                PixelData::U8(decoded.rgba_data().to_vec()),
            ),
            ChannelLayout::Rgba,
        );
        Ok(Media::image(image))
    }
}

/// ICO image encoder (encodes up to 256x256 RGBA8; larger inputs are scaled down).
#[cfg(feature = "ico-encode")]
#[derive(Debug, Default, Clone, Copy)]
pub struct IcoEncoder;

#[cfg(feature = "ico-encode")]
impl Encoder for IcoEncoder {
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
        if let Media::Image { image, .. } = media
            && (image.width > MAX_ICO_DIM || image.height > MAX_ICO_DIM)
        {
            let mut reasons = base.reasons().to_vec();
            reasons.push("resizes image to fit 256x256 ICO limit");
            return Lossiness::lossy(Cost::LOSSY, reasons);
        }
        base
    }

    fn encode(&self, media: &Media, dst: &mut dyn io::Write) -> Result<()> {
        let (image, _metadata) = util::expect_image(media)?;
        let frame = util::first_frame(image, "ico")?;
        let rgba = frame.to_rgba8(image.layout);
        let (w, h, data) = if frame.width > MAX_ICO_DIM || frame.height > MAX_ICO_DIM {
            let new_w = frame.width.min(MAX_ICO_DIM);
            let new_h = frame.height.min(MAX_ICO_DIM);
            (
                new_w,
                new_h,
                util::resize_rgba8_nearest(&rgba, frame.width, frame.height, new_w, new_h),
            )
        } else {
            (frame.width, frame.height, rgba)
        };

        let icon_image = ico::IconImage::from_rgba_data(w, h, data);
        let mut icon_dir = ico::IconDir::new(ico::ResourceType::Icon);
        let entry = ico::IconDirEntry::encode(&icon_image)
            .map_err(|err| Error::encode("ico", err.to_string()))?;
        icon_dir.add_entry(entry);
        icon_dir
            .write(dst)
            .map_err(|err| Error::encode("ico", err.to_string()))?;
        Ok(())
    }
}
