//! Shared pixel conversion, validation, and lossiness helpers for image codecs.

#![cfg(any(
    feature = "png-decode",
    feature = "png-encode",
    feature = "jpeg-decode",
    feature = "jpeg-encode",
    feature = "gif-decode",
    feature = "gif-encode",
    feature = "webp-decode",
    feature = "webp-encode",
    feature = "tiff-decode",
    feature = "tiff-encode",
    feature = "bmp-decode",
    feature = "bmp-encode",
    feature = "tga-decode",
    feature = "tga-encode",
    feature = "pnm-decode",
    feature = "pnm-encode",
    feature = "farbfeld-decode",
    feature = "farbfeld-encode",
    feature = "qoi-decode",
    feature = "qoi-encode",
    feature = "ico-decode",
    feature = "ico-encode",
    feature = "icns-decode",
    feature = "icns-encode",
    feature = "dds-decode",
    feature = "dds-encode",
    feature = "exr-decode",
    feature = "exr-encode",
    feature = "jxl-decode",
    feature = "psd-decode",
    feature = "svg-decode",
))]

#[cfg(any(
    feature = "png-encode",
    feature = "jpeg-encode",
    feature = "gif-encode",
    feature = "webp-encode",
    feature = "tiff-encode",
    feature = "bmp-encode",
    feature = "tga-encode",
    feature = "pnm-encode",
    feature = "farbfeld-encode",
    feature = "qoi-encode",
    feature = "ico-encode",
    feature = "icns-encode",
    feature = "dds-encode",
    feature = "exr-encode",
))]
use tradux_core::AlphaMode;
#[cfg(any(
    feature = "png-encode",
    feature = "jpeg-encode",
    feature = "gif-encode",
    feature = "webp-encode",
    feature = "tiff-encode",
    feature = "bmp-encode",
    feature = "tga-encode",
    feature = "pnm-encode",
    feature = "farbfeld-encode",
    feature = "qoi-encode",
    feature = "ico-encode",
    feature = "icns-encode",
    feature = "dds-encode",
    feature = "exr-encode",
))]
use tradux_core::ChannelLayout;
#[cfg(any(
    feature = "png-encode",
    feature = "jpeg-encode",
    feature = "gif-encode",
    feature = "webp-encode",
    feature = "tiff-encode",
    feature = "bmp-encode",
    feature = "tga-encode",
    feature = "pnm-encode",
    feature = "farbfeld-encode",
    feature = "qoi-encode",
    feature = "ico-encode",
    feature = "icns-encode",
    feature = "dds-encode",
    feature = "exr-encode",
))]
use tradux_core::ColorSpace;
#[cfg(any(
    feature = "png-encode",
    feature = "jpeg-encode",
    feature = "gif-encode",
    feature = "webp-encode",
    feature = "tiff-encode",
    feature = "bmp-encode",
    feature = "tga-encode",
    feature = "pnm-encode",
    feature = "farbfeld-encode",
    feature = "qoi-encode",
    feature = "ico-encode",
    feature = "icns-encode",
    feature = "dds-encode",
    feature = "exr-encode",
))]
use tradux_core::Cost;
use tradux_core::Error;
#[cfg(any(
    feature = "png-encode",
    feature = "jpeg-encode",
    feature = "gif-encode",
    feature = "webp-encode",
    feature = "tiff-encode",
    feature = "bmp-encode",
    feature = "tga-encode",
    feature = "pnm-encode",
    feature = "farbfeld-encode",
    feature = "qoi-encode",
    feature = "ico-encode",
    feature = "icns-encode",
    feature = "dds-encode",
    feature = "exr-encode",
))]
use tradux_core::Image;
#[cfg(any(
    feature = "png-encode",
    feature = "jpeg-encode",
    feature = "gif-encode",
    feature = "webp-encode",
    feature = "tiff-encode",
    feature = "bmp-encode",
    feature = "tga-encode",
    feature = "pnm-encode",
    feature = "farbfeld-encode",
    feature = "qoi-encode",
    feature = "ico-encode",
    feature = "icns-encode",
    feature = "dds-encode",
    feature = "exr-encode",
))]
use tradux_core::ImageFrame;
#[cfg(any(
    feature = "png-encode",
    feature = "jpeg-encode",
    feature = "gif-encode",
    feature = "webp-encode",
    feature = "tiff-encode",
    feature = "bmp-encode",
    feature = "tga-encode",
    feature = "pnm-encode",
    feature = "farbfeld-encode",
    feature = "qoi-encode",
    feature = "ico-encode",
    feature = "icns-encode",
    feature = "dds-encode",
    feature = "exr-encode",
))]
use tradux_core::Lossiness;
#[cfg(any(
    feature = "png-encode",
    feature = "jpeg-encode",
    feature = "gif-encode",
    feature = "webp-encode",
    feature = "tiff-encode",
    feature = "bmp-encode",
    feature = "tga-encode",
    feature = "pnm-encode",
    feature = "farbfeld-encode",
    feature = "qoi-encode",
    feature = "ico-encode",
    feature = "icns-encode",
    feature = "dds-encode",
    feature = "exr-encode",
))]
use tradux_core::Media;
#[cfg(any(
    feature = "png-encode",
    feature = "jpeg-encode",
    feature = "gif-encode",
    feature = "webp-encode",
    feature = "tiff-encode",
    feature = "bmp-encode",
    feature = "tga-encode",
    feature = "pnm-encode",
    feature = "farbfeld-encode",
    feature = "qoi-encode",
    feature = "ico-encode",
    feature = "icns-encode",
    feature = "dds-encode",
    feature = "exr-encode",
))]
use tradux_core::Medium;
#[cfg(any(
    feature = "png-encode",
    feature = "jpeg-encode",
    feature = "gif-encode",
    feature = "webp-encode",
    feature = "tiff-encode",
    feature = "bmp-encode",
    feature = "tga-encode",
    feature = "pnm-encode",
    feature = "farbfeld-encode",
    feature = "qoi-encode",
    feature = "ico-encode",
    feature = "icns-encode",
    feature = "dds-encode",
    feature = "exr-encode",
))]
use tradux_core::Metadata;
#[cfg(any(
    feature = "png-encode",
    feature = "jpeg-encode",
    feature = "gif-encode",
    feature = "webp-encode",
    feature = "tiff-encode",
    feature = "bmp-encode",
    feature = "tga-encode",
    feature = "pnm-encode",
    feature = "farbfeld-encode",
    feature = "qoi-encode",
    feature = "ico-encode",
    feature = "icns-encode",
    feature = "dds-encode",
    feature = "exr-encode",
))]
use tradux_core::Orientation;
#[cfg(any(
    feature = "jpeg-encode",
    feature = "webp-encode",
    feature = "bmp-encode",
    feature = "tga-encode",
    feature = "pnm-encode",
    feature = "farbfeld-encode",
    feature = "qoi-encode",
    feature = "dds-encode",
))]
use tradux_core::PixelData;
use tradux_core::Result;
#[cfg(any(
    feature = "png-encode",
    feature = "jpeg-encode",
    feature = "gif-encode",
    feature = "webp-encode",
    feature = "tiff-encode",
    feature = "bmp-encode",
    feature = "tga-encode",
    feature = "pnm-encode",
    feature = "farbfeld-encode",
    feature = "qoi-encode",
    feature = "ico-encode",
    feature = "icns-encode",
    feature = "dds-encode",
    feature = "exr-encode",
))]
use tradux_core::SampleType;

/// Maximum decoded image buffer size (256 MiB) to prevent OOM `DoS` from crafted headers.
#[cfg(any(
    feature = "png-decode",
    feature = "jpeg-decode",
    feature = "gif-decode",
    feature = "webp-decode",
    feature = "tiff-decode",
    feature = "bmp-decode",
    feature = "tga-decode",
    feature = "pnm-decode",
    feature = "farbfeld-decode",
    feature = "ico-decode",
    feature = "icns-decode",
    feature = "exr-decode",
    feature = "jxl-decode",
    feature = "psd-decode",
    feature = "svg-decode",
))]
pub(crate) const MAX_DECODE_BYTES: usize = 256 * 1024 * 1024;

/// Validate that `width * height * bytes_per_pixel` does not overflow or exceed [`MAX_DECODE_BYTES`].
#[cfg(any(
    feature = "gif-decode",
    feature = "ico-decode",
    feature = "icns-decode",
    feature = "exr-decode",
    feature = "jxl-decode",
    feature = "psd-decode",
    feature = "svg-decode",
))]
pub(crate) fn check_decode_bytes(
    format: &'static str,
    width: usize,
    height: usize,
    bytes_per_pixel: usize,
) -> Result<usize> {
    let total = width
        .checked_mul(height)
        .and_then(|px| px.checked_mul(bytes_per_pixel))
        .ok_or_else(|| Error::decode(format, "decoded image dimensions overflow usize"))?;
    if total > MAX_DECODE_BYTES {
        return Err(Error::decode(
            format,
            format!("decoded image buffer ({total} bytes) exceeds 256 MiB safety limit"),
        ));
    }
    Ok(total)
}

/// Default `image::Limits` capping allocations at [`MAX_DECODE_BYTES`].
#[cfg(any(
    feature = "jpeg-decode",
    feature = "bmp-decode",
    feature = "tga-decode",
    feature = "pnm-decode",
    feature = "farbfeld-decode",
))]
pub(crate) fn image_decode_limits() -> image::Limits {
    let mut limits = image::Limits::default();
    limits.max_alloc = Some(MAX_DECODE_BYTES as u64);
    limits
}

/// Extract `(&Image, &Metadata)` from [`Media`], or return [`Error::IncompatibleMedium`].
#[cfg(any(
    feature = "png-encode",
    feature = "jpeg-encode",
    feature = "gif-encode",
    feature = "webp-encode",
    feature = "tiff-encode",
    feature = "bmp-encode",
    feature = "tga-encode",
    feature = "pnm-encode",
    feature = "farbfeld-encode",
    feature = "qoi-encode",
    feature = "ico-encode",
    feature = "icns-encode",
    feature = "dds-encode",
    feature = "exr-encode",
))]
pub(crate) fn expect_image(media: &Media) -> Result<(&Image, &Metadata)> {
    match media {
        Media::Image { image, metadata } => Ok((image, metadata)),
        other => Err(Error::IncompatibleMedium {
            expected: Medium::Image,
            actual: other.medium(),
        }),
    }
}

/// Extract the first frame of `image`, returning an encode error if it has no frames
/// or zero dimensions.
#[cfg(any(
    feature = "png-encode",
    feature = "jpeg-encode",
    feature = "gif-encode",
    feature = "webp-encode",
    feature = "tiff-encode",
    feature = "bmp-encode",
    feature = "tga-encode",
    feature = "pnm-encode",
    feature = "farbfeld-encode",
    feature = "qoi-encode",
    feature = "ico-encode",
    feature = "icns-encode",
    feature = "dds-encode",
    feature = "exr-encode",
))]
pub(crate) fn first_frame<'a>(image: &'a Image, format: &'static str) -> Result<&'a ImageFrame> {
    let frame = image
        .frames
        .first()
        .ok_or_else(|| Error::encode(format, "image contains no frames"))?;
    if frame.width == 0 || frame.height == 0 {
        return Err(Error::encode(format, "image dimensions must be non-zero"));
    }
    Ok(frame)
}

/// Convert `u16` sample to `u8` with rounding.
#[cfg(any(
    feature = "png-encode",
    feature = "jpeg-encode",
    feature = "gif-encode",
    feature = "webp-encode",
    feature = "tiff-encode",
    feature = "bmp-encode",
    feature = "tga-encode",
    feature = "pnm-encode",
    feature = "qoi-encode",
    feature = "ico-encode",
    feature = "icns-encode",
    feature = "dds-encode",
))]
pub(crate) fn u16_to_u8(v: u16) -> u8 {
    let rounded = (u32::from(v) * 255 + 32768) / 65535;
    #[expect(
        clippy::cast_possible_truncation,
        reason = "rounded is guaranteed to be in 0..=255"
    )]
    {
        rounded as u8
    }
}

/// Convert `u8` sample to `u16` by exact replication (`v * 257`).
#[cfg(any(
    feature = "png-encode",
    feature = "tiff-encode",
    feature = "pnm-encode",
    feature = "farbfeld-encode",
))]
pub(crate) fn u8_to_u16(v: u8) -> u16 {
    u16::from(v) * 257
}

/// Convert `f32` sample (`0.0..=1.0`) to `u8` with clamping and rounding.
#[cfg(any(
    feature = "png-encode",
    feature = "jpeg-encode",
    feature = "gif-encode",
    feature = "webp-encode",
    feature = "tiff-encode",
    feature = "bmp-encode",
    feature = "tga-encode",
    feature = "pnm-encode",
    feature = "qoi-encode",
    feature = "ico-encode",
    feature = "icns-encode",
    feature = "dds-encode",
))]
pub(crate) fn f32_to_u8(v: f32) -> u8 {
    let clamped = v.clamp(0.0, 1.0) * 255.0;
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "value is clamped to 0.0..=255.0 before rounding"
    )]
    {
        clamped.round() as u8
    }
}

/// Convert `f32` sample (`0.0..=1.0`) to `u16` with clamping and rounding.
#[cfg(any(
    feature = "png-encode",
    feature = "tiff-encode",
    feature = "pnm-encode",
    feature = "farbfeld-encode",
))]
pub(crate) fn f32_to_u16(v: f32) -> u16 {
    let clamped = v.clamp(0.0, 1.0) * 65535.0;
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "value is clamped to 0.0..=65535.0 before rounding"
    )]
    {
        clamped.round() as u16
    }
}

/// Convert a frame's pixels to packed 8-bit RGB (`[r, g, b, ...]`).
#[cfg(any(
    feature = "jpeg-encode",
    feature = "webp-encode",
    feature = "bmp-encode",
    feature = "tga-encode",
    feature = "pnm-encode",
    feature = "qoi-encode",
    feature = "dds-encode",
))]
pub(crate) fn frame_to_rgb8(frame: &ImageFrame, layout: ChannelLayout) -> Vec<u8> {
    let ch = layout.channels();
    let pixel_count = frame.pixels.len() / ch;
    let mut out = Vec::with_capacity(pixel_count * 3);
    match &frame.pixels {
        PixelData::U8(src) => {
            for px in src.chunks_exact(ch) {
                match layout {
                    ChannelLayout::Rgb | ChannelLayout::Rgba => {
                        out.extend_from_slice(&[px[0], px[1], px[2]]);
                    }
                    _ => {
                        out.extend_from_slice(&[px[0], px[0], px[0]]);
                    }
                }
            }
        }
        PixelData::U16(src) => {
            for px in src.chunks_exact(ch) {
                match layout {
                    ChannelLayout::Rgb | ChannelLayout::Rgba => {
                        out.extend_from_slice(&[
                            u16_to_u8(px[0]),
                            u16_to_u8(px[1]),
                            u16_to_u8(px[2]),
                        ]);
                    }
                    _ => {
                        let g = u16_to_u8(px[0]);
                        out.extend_from_slice(&[g, g, g]);
                    }
                }
            }
        }
        PixelData::F32(src) => {
            for px in src.chunks_exact(ch) {
                match layout {
                    ChannelLayout::Rgb | ChannelLayout::Rgba => {
                        out.extend_from_slice(&[
                            f32_to_u8(px[0]),
                            f32_to_u8(px[1]),
                            f32_to_u8(px[2]),
                        ]);
                    }
                    _ => {
                        let g = f32_to_u8(px[0]);
                        out.extend_from_slice(&[g, g, g]);
                    }
                }
            }
        }
        _ => {}
    }
    out
}

/// Convert a frame's pixels to packed 8-bit grayscale (`[g, ...]`).
#[cfg(any(feature = "bmp-encode", feature = "tga-encode", feature = "pnm-encode",))]
pub(crate) fn frame_to_gray8(frame: &ImageFrame, layout: ChannelLayout) -> Vec<u8> {
    let ch = layout.channels();
    let pixel_count = frame.pixels.len() / ch;
    let mut out = Vec::with_capacity(pixel_count);
    match &frame.pixels {
        PixelData::U8(src) => {
            for px in src.chunks_exact(ch) {
                out.push(px[0]);
            }
        }
        PixelData::U16(src) => {
            for px in src.chunks_exact(ch) {
                out.push(u16_to_u8(px[0]));
            }
        }
        PixelData::F32(src) => {
            for px in src.chunks_exact(ch) {
                out.push(f32_to_u8(px[0]));
            }
        }
        _ => {}
    }
    out
}

/// Convert a frame's pixels to packed 16-bit RGBA (`[r, g, b, a, ...]`).
#[cfg(feature = "farbfeld-encode")]
pub(crate) fn frame_to_rgba16(frame: &ImageFrame, layout: ChannelLayout) -> Vec<u16> {
    let ch = layout.channels();
    let pixel_count = frame.pixels.len() / ch;
    let mut out = Vec::with_capacity(pixel_count * 4);
    match &frame.pixels {
        PixelData::U8(src) => {
            for px in src.chunks_exact(ch) {
                let rgba = match layout {
                    ChannelLayout::Gray => {
                        let g = u8_to_u16(px[0]);
                        [g, g, g, u16::MAX]
                    }
                    ChannelLayout::GrayAlpha => {
                        let g = u8_to_u16(px[0]);
                        [g, g, g, u8_to_u16(px[1])]
                    }
                    ChannelLayout::Rgb => [
                        u8_to_u16(px[0]),
                        u8_to_u16(px[1]),
                        u8_to_u16(px[2]),
                        u16::MAX,
                    ],
                    ChannelLayout::Rgba => [
                        u8_to_u16(px[0]),
                        u8_to_u16(px[1]),
                        u8_to_u16(px[2]),
                        u8_to_u16(px[3]),
                    ],
                    _ => [0, 0, 0, u16::MAX],
                };
                out.extend_from_slice(&rgba);
            }
        }
        PixelData::U16(src) => {
            for px in src.chunks_exact(ch) {
                let rgba = match layout {
                    ChannelLayout::Gray => [px[0], px[0], px[0], u16::MAX],
                    ChannelLayout::GrayAlpha => [px[0], px[0], px[0], px[1]],
                    ChannelLayout::Rgb => [px[0], px[1], px[2], u16::MAX],
                    ChannelLayout::Rgba => [px[0], px[1], px[2], px[3]],
                    _ => [0, 0, 0, u16::MAX],
                };
                out.extend_from_slice(&rgba);
            }
        }
        PixelData::F32(src) => {
            for px in src.chunks_exact(ch) {
                let rgba = match layout {
                    ChannelLayout::Gray => {
                        let g = f32_to_u16(px[0]);
                        [g, g, g, u16::MAX]
                    }
                    ChannelLayout::GrayAlpha => {
                        let g = f32_to_u16(px[0]);
                        [g, g, g, f32_to_u16(px[1])]
                    }
                    ChannelLayout::Rgb => [
                        f32_to_u16(px[0]),
                        f32_to_u16(px[1]),
                        f32_to_u16(px[2]),
                        u16::MAX,
                    ],
                    ChannelLayout::Rgba => [
                        f32_to_u16(px[0]),
                        f32_to_u16(px[1]),
                        f32_to_u16(px[2]),
                        f32_to_u16(px[3]),
                    ],
                    _ => [0, 0, 0, u16::MAX],
                };
                out.extend_from_slice(&rgba);
            }
        }
        _ => {}
    }
    out
}

/// Capabilities of an image format encoder used to compute accurate [`Lossiness`].
#[cfg(any(
    feature = "png-encode",
    feature = "jpeg-encode",
    feature = "gif-encode",
    feature = "webp-encode",
    feature = "tiff-encode",
    feature = "bmp-encode",
    feature = "tga-encode",
    feature = "pnm-encode",
    feature = "farbfeld-encode",
    feature = "qoi-encode",
    feature = "ico-encode",
    feature = "icns-encode",
    feature = "dds-encode",
    feature = "exr-encode",
))]
#[expect(
    clippy::struct_excessive_bools,
    reason = "declarative format capability descriptor table"
)]
#[derive(Debug, Clone, Copy)]
pub(crate) struct FormatCaps {
    /// Inherently lossy compression (e.g. JPEG, GIF palette).
    pub(crate) inherent_lossy: Option<&'static str>,
    /// Supports `SampleType::U8`.
    pub(crate) u8_samples: bool,
    /// Supports `SampleType::U16`.
    pub(crate) u16_samples: bool,
    /// Supports `SampleType::F32`.
    pub(crate) f32_samples: bool,
    /// Supports `ChannelLayout::Gray`.
    pub(crate) gray: bool,
    /// Supports `ChannelLayout::GrayAlpha`.
    pub(crate) gray_alpha: bool,
    /// Supports `ChannelLayout::Rgb`.
    pub(crate) rgb: bool,
    /// Supports `ChannelLayout::Rgba`.
    pub(crate) rgba: bool,
    /// Supports multiple animation frames.
    pub(crate) animation: bool,
    /// Supports `ColorSpace::Srgb`.
    pub(crate) srgb: bool,
    /// Supports `ColorSpace::LinearSrgb`.
    pub(crate) linear_srgb: bool,
    /// Supports `ColorSpace::Icc`.
    pub(crate) icc: bool,
    /// Supports `dpi`.
    pub(crate) dpi: bool,
    /// Supports side-bag `Metadata`.
    pub(crate) metadata: bool,
}

/// Compute [`Lossiness`] for an [`Image`] + [`Metadata`] given encoder [`FormatCaps`].
#[cfg(any(
    feature = "png-encode",
    feature = "jpeg-encode",
    feature = "gif-encode",
    feature = "webp-encode",
    feature = "tiff-encode",
    feature = "bmp-encode",
    feature = "tga-encode",
    feature = "pnm-encode",
    feature = "farbfeld-encode",
    feature = "qoi-encode",
    feature = "ico-encode",
    feature = "icns-encode",
    feature = "dds-encode",
    feature = "exr-encode",
))]
pub(crate) fn compute_lossiness(media: &Media, caps: FormatCaps) -> Lossiness {
    let Media::Image { image, metadata } = media else {
        return Lossiness::lossless();
    };
    let mut reasons = Vec::new();
    if let Some(reason) = caps.inherent_lossy {
        reasons.push(reason);
    }
    match image.sample_type {
        SampleType::U8 if !caps.u8_samples => reasons.push("converts 8-bit samples"),
        SampleType::U16 if !caps.u16_samples => reasons.push("quantises 16-bit samples"),
        SampleType::F32 if !caps.f32_samples => {
            reasons.push("quantises floating-point HDR samples");
        }
        _ => {}
    }
    match image.layout {
        ChannelLayout::Gray if !caps.gray => reasons.push("converts grayscale channel layout"),
        ChannelLayout::GrayAlpha if !caps.gray_alpha => {
            if caps.rgba {
                reasons.push("expands grayscale-alpha to RGBA");
            } else {
                reasons.push("drops alpha channel");
            }
        }
        ChannelLayout::Rgb if !caps.rgb => reasons.push("converts RGB channel layout"),
        ChannelLayout::Rgba if !caps.rgba => reasons.push("drops alpha channel"),
        _ => {}
    }
    if image.is_animated() && !caps.animation {
        reasons.push("drops animation frames");
    }
    if image.loop_count.is_some() && !caps.animation {
        reasons.push("drops animation loop count");
    }
    match &image.color_space {
        ColorSpace::Srgb if !caps.srgb => reasons.push("converts colour space"),
        ColorSpace::LinearSrgb if !caps.linear_srgb => reasons.push("converts linear colour space"),
        ColorSpace::Icc(_) if !caps.icc => reasons.push("drops ICC colour profile"),
        ColorSpace::DisplayP3 | ColorSpace::Rec2020Pq | ColorSpace::Rec2020Hlg => {
            reasons.push("drops wide-gamut colour space");
        }
        _ => {}
    }
    if image.alpha_mode != AlphaMode::Straight {
        reasons.push("normalises premultiplied alpha");
    }
    if image.orientation != Orientation::Normal {
        reasons.push("drops EXIF orientation");
    }
    if image.dpi.is_some() && !caps.dpi {
        reasons.push("drops DPI resolution");
    }
    if image.thumbnail.is_some() {
        reasons.push("drops embedded thumbnail");
    }
    if !metadata.is_empty() && !caps.metadata {
        reasons.push("drops metadata entries");
    }
    if reasons.is_empty() {
        Lossiness::lossless()
    } else {
        Lossiness::lossy(Cost::LOSSY, reasons)
    }
}

/// Nearest-neighbour resize of an RGBA8 buffer (used when icon formats require specific dimensions).
#[cfg(any(feature = "ico-encode", feature = "icns-encode"))]
pub(crate) fn resize_rgba8_nearest(
    src: &[u8],
    src_w: u32,
    src_h: u32,
    dst_w: u32,
    dst_h: u32,
) -> Vec<u8> {
    let mut dst = vec![0_u8; (dst_w as usize) * (dst_h as usize) * 4];
    for y in 0..dst_h {
        let sy = (u64::from(y) * u64::from(src_h)) / u64::from(dst_h);
        for x in 0..dst_w {
            let sx = (u64::from(x) * u64::from(src_w)) / u64::from(dst_w);
            #[expect(
                clippy::cast_possible_truncation,
                reason = "source and destination indices fit within usize"
            )]
            let src_idx = ((sy as usize) * (src_w as usize) + (sx as usize)) * 4;
            let dst_idx = ((y as usize) * (dst_w as usize) + (x as usize)) * 4;
            dst[dst_idx..dst_idx + 4].copy_from_slice(&src[src_idx..src_idx + 4]);
        }
    }
    dst
}
