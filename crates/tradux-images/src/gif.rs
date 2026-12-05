//! GIF (Graphics Interchange Format) decoder and encoder with animation support.
//!
//! Clean-room implementation based on the `CompuServe` `GIF89a` specification:
//! <https://www.w3.org/Graphics/GIF/spec-gif89a.txt>.
//!
//! Supports multi-frame animations, per-frame delays, canvas offsets, and
//! loop counts. Because GIF is limited to a 256-colour palette per frame with
//! 1-bit transparency, encoding arbitrary true-colour images is inherently
//! lossy.

#[cfg(any(feature = "gif-decode", feature = "gif-encode"))]
use tradux_core::Error;
#[cfg(any(feature = "gif-decode", feature = "gif-encode"))]
use tradux_core::FormatId;
#[cfg(any(feature = "gif-decode", feature = "gif-encode"))]
use tradux_core::FormatInfo;
#[cfg(any(feature = "gif-decode", feature = "gif-encode"))]
use tradux_core::Media;
#[cfg(any(feature = "gif-decode", feature = "gif-encode"))]
use tradux_core::Medium;
#[cfg(any(feature = "gif-decode", feature = "gif-encode"))]
use tradux_core::Result;

#[cfg(feature = "gif-decode")]
use tradux_core::ChannelLayout;
#[cfg(feature = "gif-decode")]
use tradux_core::Decoder;
#[cfg(feature = "gif-decode")]
use tradux_core::Image;
#[cfg(feature = "gif-decode")]
use tradux_core::ImageFrame;
#[cfg(feature = "gif-decode")]
use tradux_core::PixelData;
#[cfg(feature = "gif-decode")]
use tradux_core::ReadSeek;

#[cfg(feature = "gif-encode")]
use std::io;
#[cfg(feature = "gif-encode")]
use tradux_core::Encoder;
#[cfg(feature = "gif-encode")]
use tradux_core::Lossiness;

#[cfg(any(feature = "gif-decode", feature = "gif-encode"))]
use crate::util;

/// Static format descriptor for GIF.
#[cfg(any(feature = "gif-decode", feature = "gif-encode"))]
pub static FORMAT: FormatInfo = FormatInfo {
    id: FormatId::new("gif"),
    name: "GIF",
    medium: Medium::Image,
    extensions: &["gif"],
    mime_types: &["image/gif"],
    lossless: false,
};

/// GIF image decoder (supports static and animated GIF87a/GIF89a).
#[cfg(feature = "gif-decode")]
#[derive(Debug, Default, Clone, Copy)]
pub struct GifDecoder;

#[cfg(feature = "gif-decode")]
impl Decoder for GifDecoder {
    fn format(&self) -> &FormatInfo {
        &FORMAT
    }

    fn decode(&self, src: &mut dyn ReadSeek) -> Result<Media> {
        let mut options = gif::DecodeOptions::new();
        options.set_color_output(gif::ColorOutput::RGBA);
        if let Some(limit) = std::num::NonZeroU64::new(util::MAX_DECODE_BYTES as u64) {
            options.set_memory_limit(gif::MemoryLimit::Bytes(limit));
        }
        let mut decoder = options
            .read_info(src)
            .map_err(|err| Error::decode("gif", err.to_string()))?;

        let canvas_w = u32::from(decoder.width());
        let canvas_h = u32::from(decoder.height());
        util::check_decode_bytes("gif", canvas_w as usize, canvas_h as usize, 4)?;
        let loop_count = match decoder.repeat() {
            gif::Repeat::Infinite => Some(0),
            gif::Repeat::Finite(n) => Some(u32::from(n)),
        };

        let mut frames = Vec::new();
        let mut total_bytes = 0_usize;
        while let Some(frame) = decoder
            .read_next_frame()
            .map_err(|err| Error::decode("gif", err.to_string()))?
        {
            total_bytes = total_bytes
                .checked_add(frame.buffer.len())
                .ok_or_else(|| Error::decode("gif", "animated GIF total size overflows usize"))?;
            if total_bytes > util::MAX_DECODE_BYTES {
                return Err(Error::decode(
                    "gif",
                    "decoded animated GIF exceeds 256 MiB safety limit",
                ));
            }
            let mut img_frame = ImageFrame::new(
                u32::from(frame.width),
                u32::from(frame.height),
                PixelData::U8(frame.buffer.to_vec()),
            );
            img_frame.delay_ms = u32::from(frame.delay) * 10;
            img_frame.x_offset = u32::from(frame.left);
            img_frame.y_offset = u32::from(frame.top);
            frames.push(img_frame);
        }

        if frames.is_empty() {
            return Err(Error::decode("gif", "GIF contains no frames"));
        }

        let mut image = Image::from_frame(frames.remove(0), ChannelLayout::Rgba);
        image.width = canvas_w;
        image.height = canvas_h;
        image.frames.extend(frames);
        image.loop_count = if image.frames.len() > 1 {
            loop_count
        } else {
            None
        };

        Ok(Media::image(image))
    }
}

/// GIF image encoder (supports static and animated `GIF89a`).
#[cfg(feature = "gif-encode")]
#[derive(Debug, Default, Clone, Copy)]
pub struct GifEncoder;

#[cfg(feature = "gif-encode")]
impl Encoder for GifEncoder {
    fn format(&self) -> &FormatInfo {
        &FORMAT
    }

    fn lossiness(&self, media: &Media) -> Lossiness {
        util::compute_lossiness(
            media,
            util::FormatCaps {
                inherent_lossy: Some("GIF 256-colour palette quantisation"),
                u8_samples: true,
                u16_samples: false,
                f32_samples: false,
                gray: false,
                gray_alpha: false,
                rgb: false,
                rgba: true,
                animation: true,
                srgb: true,
                linear_srgb: false,
                icc: false,
                dpi: false,
                metadata: false,
            },
        )
    }

    fn encode(&self, media: &Media, dst: &mut dyn io::Write) -> Result<()> {
        let (image, _metadata) = util::expect_image(media)?;
        let _first = util::first_frame(image, "gif")?;

        let canvas_w = u16::try_from(image.width)
            .map_err(|_| Error::encode("gif", "image width exceeds u16::MAX"))?;
        let canvas_h = u16::try_from(image.height)
            .map_err(|_| Error::encode("gif", "image height exceeds u16::MAX"))?;

        let mut encoder = gif::Encoder::new(dst, canvas_w, canvas_h, &[])
            .map_err(|err| Error::encode("gif", err.to_string()))?;

        if image.is_animated() {
            let repeat = match image.loop_count {
                None | Some(0) => gif::Repeat::Infinite,
                Some(n) => gif::Repeat::Finite(u16::try_from(n).unwrap_or(u16::MAX)),
            };
            encoder
                .set_repeat(repeat)
                .map_err(|err| Error::encode("gif", err.to_string()))?;
        }

        for frame in &image.frames {
            let w = u16::try_from(frame.width)
                .map_err(|_| Error::encode("gif", "frame width exceeds u16::MAX"))?;
            let h = u16::try_from(frame.height)
                .map_err(|_| Error::encode("gif", "frame height exceeds u16::MAX"))?;
            let mut rgba = frame.to_rgba8(image.layout);
            let mut gif_frame = gif::Frame::from_rgba_speed(w, h, &mut rgba, 10);
            gif_frame.delay = u16::try_from(frame.delay_ms / 10).unwrap_or(u16::MAX);
            gif_frame.left = u16::try_from(frame.x_offset).unwrap_or(0);
            gif_frame.top = u16::try_from(frame.y_offset).unwrap_or(0);
            encoder
                .write_frame(&gif_frame)
                .map_err(|err| Error::encode("gif", err.to_string()))?;
        }

        Ok(())
    }
}
