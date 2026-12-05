//! QOI (Quite OK Image) decoder and encoder.
//!
//! Clean-room implementation based on the public QOI specification:
//! <https://qoiformat.org/qoi-specification.pdf>.

#[cfg(any(feature = "qoi-decode", feature = "qoi-encode"))]
use tradux_core::ChannelLayout;
#[cfg(any(feature = "qoi-decode", feature = "qoi-encode"))]
use tradux_core::ColorSpace;
#[cfg(any(feature = "qoi-decode", feature = "qoi-encode"))]
use tradux_core::Error;
#[cfg(any(feature = "qoi-decode", feature = "qoi-encode"))]
use tradux_core::FormatId;
#[cfg(any(feature = "qoi-decode", feature = "qoi-encode"))]
use tradux_core::FormatInfo;
#[cfg(any(feature = "qoi-decode", feature = "qoi-encode"))]
use tradux_core::Media;
#[cfg(any(feature = "qoi-decode", feature = "qoi-encode"))]
use tradux_core::Medium;
#[cfg(any(feature = "qoi-decode", feature = "qoi-encode"))]
use tradux_core::Result;

#[cfg(feature = "qoi-decode")]
use tradux_core::Decoder;
#[cfg(feature = "qoi-decode")]
use tradux_core::Image;
#[cfg(feature = "qoi-decode")]
use tradux_core::ImageFrame;
#[cfg(feature = "qoi-decode")]
use tradux_core::PixelData;
#[cfg(feature = "qoi-decode")]
use tradux_core::ReadSeek;

#[cfg(feature = "qoi-encode")]
use std::io;
#[cfg(feature = "qoi-encode")]
use tradux_core::Encoder;
#[cfg(feature = "qoi-encode")]
use tradux_core::Lossiness;

#[cfg(feature = "qoi-encode")]
use crate::util;

/// Static format descriptor for QOI.
#[cfg(any(feature = "qoi-decode", feature = "qoi-encode"))]
pub static FORMAT: FormatInfo = FormatInfo {
    id: FormatId::new("qoi"),
    name: "QOI",
    medium: Medium::Image,
    extensions: &["qoi"],
    mime_types: &["image/qoi"],
    lossless: true,
};

/// QOI image decoder.
#[cfg(feature = "qoi-decode")]
#[derive(Debug, Default, Clone, Copy)]
pub struct QoiDecoder;

#[cfg(feature = "qoi-decode")]
impl Decoder for QoiDecoder {
    fn format(&self) -> &FormatInfo {
        &FORMAT
    }

    fn decode(&self, src: &mut dyn ReadSeek) -> Result<Media> {
        let mut bytes = Vec::new();
        src.read_to_end(&mut bytes)?;
        let (header, pixels) =
            qoi::decode_to_vec(&bytes).map_err(|err| Error::decode("qoi", err.to_string()))?;
        let layout = match header.channels {
            qoi::Channels::Rgb => ChannelLayout::Rgb,
            qoi::Channels::Rgba => ChannelLayout::Rgba,
        };
        let mut image = Image::from_frame(
            ImageFrame::new(header.width, header.height, PixelData::U8(pixels)),
            layout,
        );
        image.color_space = match header.colorspace {
            qoi::ColorSpace::Srgb => ColorSpace::Srgb,
            qoi::ColorSpace::Linear => ColorSpace::LinearSrgb,
        };
        Ok(Media::image(image))
    }
}

/// QOI image encoder.
#[cfg(feature = "qoi-encode")]
#[derive(Debug, Default, Clone, Copy)]
pub struct QoiEncoder;

#[cfg(feature = "qoi-encode")]
impl Encoder for QoiEncoder {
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
                linear_srgb: true,
                icc: false,
                dpi: false,
                metadata: false,
            },
        )
    }

    fn encode(&self, media: &Media, dst: &mut dyn io::Write) -> Result<()> {
        let (image, _metadata) = util::expect_image(media)?;
        let frame = util::first_frame(image, "qoi")?;

        let data = match image.layout {
            ChannelLayout::Rgb => util::frame_to_rgb8(frame, image.layout),
            _ => frame.to_rgba8(image.layout),
        };

        let colorspace = match image.color_space {
            ColorSpace::LinearSrgb => qoi::ColorSpace::Linear,
            _ => qoi::ColorSpace::Srgb,
        };

        let encoder = qoi::Encoder::new(&data, frame.width, frame.height)
            .map_err(|err| Error::encode("qoi", err.to_string()))?
            .with_colorspace(colorspace);
        let bytes = encoder
            .encode_to_vec()
            .map_err(|err| Error::encode("qoi", err.to_string()))?;
        dst.write_all(&bytes)?;
        Ok(())
    }
}
