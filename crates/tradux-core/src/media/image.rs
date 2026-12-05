//! Universal image representation (SDR/HDR, animation, colour spaces, and orientation).

use crate::metadata::AnonymizePolicy;
use crate::metadata::MetadataCategory;

/// Per-channel sample representation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum SampleType {
    /// Unsigned 8-bit integer per channel (`0..=255`).
    U8,
    /// Unsigned 16-bit integer per channel (`0..=65535`).
    U16,
    /// 32-bit IEEE 754 floating-point per channel (HDR-capable; `0.0..=1.0` for SDR).
    F32,
}

impl SampleType {
    /// Number of bytes occupied by a single sample.
    #[must_use]
    pub const fn bytes_per_sample(self) -> usize {
        match self {
            Self::U8 => 1,
            Self::U16 => 2,
            Self::F32 => 4,
        }
    }
}

/// Colour channel layout for an image buffer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum ChannelLayout {
    /// Single luminance channel.
    Gray,
    /// Luminance plus alpha.
    GrayAlpha,
    /// Red, green, blue.
    Rgb,
    /// Red, green, blue, alpha.
    Rgba,
}

impl ChannelLayout {
    /// Number of channels per pixel.
    #[must_use]
    pub const fn channels(self) -> usize {
        match self {
            Self::Gray => 1,
            Self::GrayAlpha => 2,
            Self::Rgb => 3,
            Self::Rgba => 4,
        }
    }

    /// Whether this layout carries an alpha channel.
    #[must_use]
    pub const fn has_alpha(self) -> bool {
        matches!(self, Self::GrayAlpha | Self::Rgba)
    }
}

/// Colour space and transfer function of pixel values.
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum ColorSpace {
    /// Standard sRGB (IEC 61966-2-1) with sRGB transfer curve.
    #[default]
    Srgb,
    /// Linear-light sRGB / Rec. 709 primaries.
    LinearSrgb,
    /// Display P3 wide-gamut colour space.
    DisplayP3,
    /// Rec. 2020 primaries with Perceptual Quantizer (SMPTE ST 2084 / HDR10) transfer.
    Rec2020Pq,
    /// Rec. 2020 primaries with Hybrid Log-Gamma (ARIB STD-B67) transfer.
    Rec2020Hlg,
    /// Raw embedded ICC colour profile bytes.
    Icc(Vec<u8>),
}

/// Alpha association mode.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum AlphaMode {
    /// Unassociated (straight) alpha.
    #[default]
    Straight,
    /// Associated (premultiplied) alpha.
    Premultiplied,
}

/// EXIF-compatible image orientation (values 1 through 8).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Orientation {
    /// EXIF 1: Normal (top-left).
    #[default]
    Normal,
    /// EXIF 2: Flipped horizontally.
    FlipHorizontal,
    /// EXIF 3: Rotated 180 degrees.
    Rotate180,
    /// EXIF 4: Flipped vertically.
    FlipVertical,
    /// EXIF 5: Transposed (flipped across top-left to bottom-right diagonal).
    Transpose,
    /// EXIF 6: Rotated 90 degrees clockwise.
    Rotate90,
    /// EXIF 7: Transverse (flipped across top-right to bottom-left diagonal).
    Transverse,
    /// EXIF 8: Rotated 270 degrees clockwise (90 degrees counter-clockwise).
    Rotate270,
}

impl Orientation {
    /// Parse an EXIF orientation tag value (`1..=8`).
    #[must_use]
    pub const fn from_exif(value: u16) -> Option<Self> {
        match value {
            1 => Some(Self::Normal),
            2 => Some(Self::FlipHorizontal),
            3 => Some(Self::Rotate180),
            4 => Some(Self::FlipVertical),
            5 => Some(Self::Transpose),
            6 => Some(Self::Rotate90),
            7 => Some(Self::Transverse),
            8 => Some(Self::Rotate270),
            _ => None,
        }
    }

    /// Convert to the corresponding EXIF orientation tag value (`1..=8`).
    #[must_use]
    pub const fn to_exif(self) -> u16 {
        match self {
            Self::Normal => 1,
            Self::FlipHorizontal => 2,
            Self::Rotate180 => 3,
            Self::FlipVertical => 4,
            Self::Transpose => 5,
            Self::Rotate90 => 6,
            Self::Transverse => 7,
            Self::Rotate270 => 8,
        }
    }
}

/// Typed interleaved pixel sample buffer.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub enum PixelData {
    /// 8-bit unsigned samples.
    U8(Vec<u8>),
    /// 16-bit unsigned samples.
    U16(Vec<u16>),
    /// 32-bit floating-point samples.
    F32(Vec<f32>),
}

impl PixelData {
    /// Return the [`SampleType`] of this buffer.
    #[must_use]
    pub const fn sample_type(&self) -> SampleType {
        match self {
            Self::U8(_) => SampleType::U8,
            Self::U16(_) => SampleType::U16,
            Self::F32(_) => SampleType::F32,
        }
    }

    /// Total number of channel samples in this buffer.
    #[must_use]
    pub const fn len(&self) -> usize {
        match self {
            Self::U8(v) => v.len(),
            Self::U16(v) => v.len(),
            Self::F32(v) => v.len(),
        }
    }

    /// Returns `true` if the buffer contains no samples.
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Borrow the underlying `u8` slice if this is [`Self::U8`].
    #[must_use]
    pub fn as_u8(&self) -> Option<&[u8]> {
        match self {
            Self::U8(v) => Some(v.as_slice()),
            _ => None,
        }
    }

    /// Borrow the underlying `u16` slice if this is [`Self::U16`].
    #[must_use]
    pub fn as_u16(&self) -> Option<&[u16]> {
        match self {
            Self::U16(v) => Some(v.as_slice()),
            _ => None,
        }
    }

    /// Borrow the underlying `f32` slice if this is [`Self::F32`].
    #[must_use]
    pub fn as_f32(&self) -> Option<&[f32]> {
        match self {
            Self::F32(v) => Some(v.as_slice()),
            _ => None,
        }
    }
}

/// A single raster frame (static image or one frame of an animation).
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct ImageFrame {
    /// Frame width in pixels.
    pub width: u32,
    /// Frame height in pixels.
    pub height: u32,
    /// Interleaved pixel samples in row-major order.
    pub pixels: PixelData,
    /// Frame display delay in milliseconds (0 for static images).
    pub delay_ms: u32,
    /// Horizontal canvas offset in pixels.
    pub x_offset: u32,
    /// Vertical canvas offset in pixels.
    pub y_offset: u32,
}

impl ImageFrame {
    /// Construct a static frame at `(0, 0)` with zero delay.
    #[must_use]
    pub const fn new(width: u32, height: u32, pixels: PixelData) -> Self {
        Self {
            width,
            height,
            pixels,
            delay_ms: 0,
            x_offset: 0,
            y_offset: 0,
        }
    }

    /// Convert this frame's pixels to packed 8-bit RGBA (`[r, g, b, a, ...]`).
    #[must_use]
    pub fn to_rgba8(&self, layout: ChannelLayout) -> Vec<u8> {
        let ch = layout.channels();
        let pixel_count = self.pixels.len() / ch;
        let mut out = Vec::with_capacity(pixel_count * 4);
        match &self.pixels {
            PixelData::U8(src) => {
                for px in src.chunks_exact(ch) {
                    let rgba = expand_to_rgba_u8(px, layout);
                    out.extend_from_slice(&rgba);
                }
            }
            PixelData::U16(src) => {
                for px in src.chunks_exact(ch) {
                    let rgba = expand_to_rgba_u16(px, layout);
                    out.extend_from_slice(&[
                        u16_to_u8(rgba[0]),
                        u16_to_u8(rgba[1]),
                        u16_to_u8(rgba[2]),
                        u16_to_u8(rgba[3]),
                    ]);
                }
            }
            PixelData::F32(src) => {
                for px in src.chunks_exact(ch) {
                    let rgba = expand_to_rgba_f32(px, layout);
                    out.extend_from_slice(&[
                        f32_to_u8(rgba[0]),
                        f32_to_u8(rgba[1]),
                        f32_to_u8(rgba[2]),
                        f32_to_u8(rgba[3]),
                    ]);
                }
            }
        }
        out
    }

    /// Convert this frame's pixels to packed 32-bit float RGBA (`[r, g, b, a, ...]`).
    #[must_use]
    pub fn to_rgba32f(&self, layout: ChannelLayout) -> Vec<f32> {
        let ch = layout.channels();
        let pixel_count = self.pixels.len() / ch;
        let mut out = Vec::with_capacity(pixel_count * 4);
        match &self.pixels {
            PixelData::U8(src) => {
                for px in src.chunks_exact(ch) {
                    let rgba = expand_to_rgba_u8(px, layout);
                    out.extend_from_slice(&[
                        f32::from(rgba[0]) / 255.0,
                        f32::from(rgba[1]) / 255.0,
                        f32::from(rgba[2]) / 255.0,
                        f32::from(rgba[3]) / 255.0,
                    ]);
                }
            }
            PixelData::U16(src) => {
                for px in src.chunks_exact(ch) {
                    let rgba = expand_to_rgba_u16(px, layout);
                    out.extend_from_slice(&[
                        f32::from(rgba[0]) / 65535.0,
                        f32::from(rgba[1]) / 65535.0,
                        f32::from(rgba[2]) / 65535.0,
                        f32::from(rgba[3]) / 65535.0,
                    ]);
                }
            }
            PixelData::F32(src) => {
                for px in src.chunks_exact(ch) {
                    let rgba = expand_to_rgba_f32(px, layout);
                    out.extend_from_slice(&rgba);
                }
            }
        }
        out
    }
}

/// Universal raster/animated image representation.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct Image {
    /// Canvas width in pixels.
    pub width: u32,
    /// Canvas height in pixels.
    pub height: u32,
    /// Sample type shared by all frames.
    pub sample_type: SampleType,
    /// Channel layout shared by all frames.
    pub layout: ChannelLayout,
    /// Colour space of the pixel values.
    pub color_space: ColorSpace,
    /// Alpha association mode.
    pub alpha_mode: AlphaMode,
    /// EXIF orientation tag.
    pub orientation: Orientation,
    /// Ordered frames (one frame for static images, multiple for animations).
    pub frames: Vec<ImageFrame>,
    /// Animation loop count (`None` for static/unspecified, `Some(0)` for infinite).
    pub loop_count: Option<u32>,
    /// Optional physical resolution hint `(x_dpi, y_dpi)`.
    pub dpi: Option<(f32, f32)>,
    /// Optional embedded thumbnail preview image.
    pub thumbnail: Option<Box<Self>>,
}

impl Image {
    /// Construct a single-frame sRGB image from a frame and channel layout.
    #[must_use]
    pub fn from_frame(frame: ImageFrame, layout: ChannelLayout) -> Self {
        let width = frame.width;
        let height = frame.height;
        let sample_type = frame.pixels.sample_type();
        Self {
            width,
            height,
            sample_type,
            layout,
            color_space: ColorSpace::Srgb,
            alpha_mode: AlphaMode::Straight,
            orientation: Orientation::Normal,
            frames: vec![frame],
            loop_count: None,
            dpi: None,
            thumbnail: None,
        }
    }

    /// Construct a static 8-bit RGBA sRGB image.
    #[must_use]
    pub fn from_rgba8(width: u32, height: u32, pixels: Vec<u8>) -> Self {
        Self::from_frame(
            ImageFrame::new(width, height, PixelData::U8(pixels)),
            ChannelLayout::Rgba,
        )
    }

    /// Construct a static 8-bit RGB sRGB image.
    #[must_use]
    pub fn from_rgb8(width: u32, height: u32, pixels: Vec<u8>) -> Self {
        Self::from_frame(
            ImageFrame::new(width, height, PixelData::U8(pixels)),
            ChannelLayout::Rgb,
        )
    }

    /// Construct a static 32-bit float RGBA linear-sRGB HDR image.
    #[must_use]
    pub fn from_rgba32f(width: u32, height: u32, pixels: Vec<f32>) -> Self {
        let mut image = Self::from_frame(
            ImageFrame::new(width, height, PixelData::F32(pixels)),
            ChannelLayout::Rgba,
        );
        image.color_space = ColorSpace::LinearSrgb;
        image
    }

    /// Returns `true` if this image contains more than one frame.
    #[must_use]
    pub const fn is_animated(&self) -> bool {
        self.frames.len() > 1
    }

    /// Convert the first frame to packed 8-bit RGBA (`[r, g, b, a, ...]`).
    #[must_use]
    pub fn to_rgba8(&self) -> Option<Vec<u8>> {
        self.frames.first().map(|frame| frame.to_rgba8(self.layout))
    }

    /// Convert the first frame to packed 32-bit float RGBA (`[r, g, b, a, ...]`).
    #[must_use]
    pub fn to_rgba32f(&self) -> Option<Vec<f32>> {
        self.frames
            .first()
            .map(|frame| frame.to_rgba32f(self.layout))
    }

    /// Strip embedded image metadata fields according to `policy`, returning
    /// the number of stripped fields.
    ///
    /// Logical field keys evaluated against `policy`:
    /// - `"image.dpi"` ([`MetadataCategory::Sizing`])
    /// - `"image.thumbnail"` ([`MetadataCategory::Sizing`])
    /// - `"image.color_profile"` ([`MetadataCategory::ColorProfile`], resets ICC to sRGB)
    /// - `"image.orientation"` ([`MetadataCategory::Orientation`], resets to [`Orientation::Normal`])
    pub fn anonymize(&mut self, policy: &AnonymizePolicy) -> usize {
        if policy.is_noop() {
            return 0;
        }
        let mut stripped = 0_usize;
        if self.dpi.is_some() && policy.should_strip_field("image.dpi", MetadataCategory::Sizing) {
            self.dpi = None;
            stripped += 1;
        }
        if self.thumbnail.is_some()
            && policy.should_strip_field("image.thumbnail", MetadataCategory::Sizing)
        {
            self.thumbnail = None;
            stripped += 1;
        }
        if matches!(self.color_space, ColorSpace::Icc(_))
            && policy.should_strip_field("image.color_profile", MetadataCategory::ColorProfile)
        {
            self.color_space = ColorSpace::Srgb;
            stripped += 1;
        }
        if self.orientation != Orientation::Normal
            && policy.should_strip_field("image.orientation", MetadataCategory::Orientation)
        {
            self.orientation = Orientation::Normal;
            stripped += 1;
        }
        stripped
    }
}

fn expand_to_rgba_u8(px: &[u8], layout: ChannelLayout) -> [u8; 4] {
    match layout {
        ChannelLayout::Gray => [px[0], px[0], px[0], 255],
        ChannelLayout::GrayAlpha => [px[0], px[0], px[0], px[1]],
        ChannelLayout::Rgb => [px[0], px[1], px[2], 255],
        ChannelLayout::Rgba => [px[0], px[1], px[2], px[3]],
    }
}

fn expand_to_rgba_u16(px: &[u16], layout: ChannelLayout) -> [u16; 4] {
    match layout {
        ChannelLayout::Gray => [px[0], px[0], px[0], u16::MAX],
        ChannelLayout::GrayAlpha => [px[0], px[0], px[0], px[1]],
        ChannelLayout::Rgb => [px[0], px[1], px[2], u16::MAX],
        ChannelLayout::Rgba => [px[0], px[1], px[2], px[3]],
    }
}

fn expand_to_rgba_f32(px: &[f32], layout: ChannelLayout) -> [f32; 4] {
    match layout {
        ChannelLayout::Gray => [px[0], px[0], px[0], 1.0],
        ChannelLayout::GrayAlpha => [px[0], px[0], px[0], px[1]],
        ChannelLayout::Rgb => [px[0], px[1], px[2], 1.0],
        ChannelLayout::Rgba => [px[0], px[1], px[2], px[3]],
    }
}

fn u16_to_u8(v: u16) -> u8 {
    let rounded = (u32::from(v) * 255 + 32768) / 65535;
    #[expect(
        clippy::cast_possible_truncation,
        reason = "rounded is guaranteed to be in 0..=255"
    )]
    {
        rounded as u8
    }
}

fn f32_to_u8(v: f32) -> u8 {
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
