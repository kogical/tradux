//! Cross-medium [`FontToImageAdapter`] rasterising a glyph specimen preview of
//! [`Media::Font`] into an RGBA8 [`Media::Image`] using `fontdue`.

use tradux_core::Adapter;
use tradux_core::Cost;
use tradux_core::Error;
use tradux_core::Image;
use tradux_core::Lossiness;
use tradux_core::Media;
use tradux_core::Medium;
use tradux_core::Result;

const ADAPTER_ID: &str = "font-to-image";
const DEFAULT_FONT_SIZE_PX: f32 = 32.0;
const DEFAULT_PADDING: u32 = 24;
const MIN_CANVAS_DIM: u32 = 64;
const DEFAULT_BACKGROUND: [u8; 4] = [255, 255, 255, 255];
const DEFAULT_FOREGROUND: [u8; 4] = [24, 24, 27, 255];

const DEFAULT_SPECIMEN_LINES: &[&str] = &[
    "ABCDEFGHIJKLMNOPQRSTUVWXYZ",
    "abcdefghijklmnopqrstuvwxyz",
    "0123456789 !@#$%^&*()",
    "The quick brown fox jumps over the lazy dog.",
];

/// Cross-medium adapter rasterising a [`Media::Font`] (`raw_sfnt` TTF/OTF
/// payload) into a glyph specimen preview [`Media::Image`].
#[derive(Debug, Clone, PartialEq)]
pub struct FontToImageAdapter {
    specimen_text: Option<String>,
    font_size_px: f32,
    padding: u32,
    background: [u8; 4],
    foreground: [u8; 4],
}

impl Default for FontToImageAdapter {
    fn default() -> Self {
        Self::new()
    }
}

impl FontToImageAdapter {
    /// Construct a [`FontToImageAdapter`] with default specimen text and 32 px
    /// glyph size.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            specimen_text: None,
            font_size_px: DEFAULT_FONT_SIZE_PX,
            padding: DEFAULT_PADDING,
            background: DEFAULT_BACKGROUND,
            foreground: DEFAULT_FOREGROUND,
        }
    }

    /// Override the specimen text rendered into the preview image. Lines are
    /// separated by `'\n'`.
    #[must_use]
    pub fn with_text(mut self, text: impl Into<String>) -> Self {
        self.specimen_text = Some(text.into());
        self
    }

    /// Override the rasterisation size in pixels.
    #[must_use]
    pub const fn with_font_size(mut self, font_size_px: f32) -> Self {
        self.font_size_px = font_size_px;
        self
    }

    /// Override outer canvas padding in pixels.
    #[must_use]
    pub const fn with_padding(mut self, padding: u32) -> Self {
        self.padding = padding;
        self
    }

    /// Override RGBA8 background and foreground glyph colors.
    #[must_use]
    pub const fn with_colors(mut self, background: [u8; 4], foreground: [u8; 4]) -> Self {
        self.background = background;
        self.foreground = foreground;
        self
    }

    /// Configured font size in pixels.
    #[must_use]
    pub const fn font_size(&self) -> f32 {
        self.font_size_px
    }
}

impl Adapter for FontToImageAdapter {
    fn id(&self) -> &'static str {
        ADAPTER_ID
    }

    fn source_medium(&self) -> Medium {
        Medium::Font
    }

    fn target_medium(&self) -> Medium {
        Medium::Image
    }

    fn cost(&self) -> Cost {
        Cost::CROSS_MEDIUM
    }

    fn lossiness(&self, _media: &Media) -> Lossiness {
        Lossiness::lossy(
            self.cost(),
            vec![
                "cross-medium font-to-image adaptation",
                "font outlines rasterised into static specimen bitmap; vector glyph data lost",
            ],
        )
    }

    fn adapt(&self, media: Media) -> Result<Media> {
        let Media::Font { font, metadata } = media else {
            return Err(Error::IncompatibleMedium {
                expected: Medium::Font,
                actual: media.medium(),
            });
        };

        if !self.font_size_px.is_finite() || self.font_size_px <= 0.0 {
            return Err(Error::adapt(
                ADAPTER_ID,
                "font size must be a positive finite number",
            ));
        }

        if font.raw_sfnt.is_empty() {
            return Err(Error::adapt(ADAPTER_ID, "font raw_sfnt payload is empty"));
        }

        let parsed = fontdue::Font::from_bytes(
            font.raw_sfnt.as_slice(),
            fontdue::FontSettings::default(),
        )
        .map_err(|err| Error::adapt(ADAPTER_ID, format!("failed to parse SFNT font: {err}")))?;

        let lines = build_specimen_lines(
            self.specimen_text.as_deref(),
            font.family.as_deref(),
            font.subfamily.as_deref(),
        );

        let (ascent, line_height) = parsed
            .horizontal_line_metrics(self.font_size_px)
            .map_or_else(
                || (self.font_size_px * 0.8, self.font_size_px * 1.35),
                |m| {
                    let asc = if m.ascent > 0.0 {
                        m.ascent
                    } else {
                        self.font_size_px * 0.8
                    };
                    let lh = if m.new_line_size > 0.0 {
                        m.new_line_size
                    } else {
                        self.font_size_px * 1.35
                    };
                    (asc, lh)
                },
            );

        let (rasterised_lines, max_line_width) =
            rasterise_specimen_lines(&parsed, &lines, self.font_size_px);

        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "max_line_width is non-negative and bounded"
        )]
        let content_width = max_line_width.ceil().max(0.0) as u32;
        #[expect(
            clippy::cast_precision_loss,
            reason = "specimen line count is small and fits in f32"
        )]
        let line_count_f = rasterised_lines.len().max(1) as f32;
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "line_height and line_count_f are positive"
        )]
        let content_height = (line_count_f * line_height).ceil().max(0.0) as u32;

        let double_pad = self.padding.saturating_mul(2);
        let width = content_width.saturating_add(double_pad).max(MIN_CANVAS_DIM);
        let height = content_height
            .saturating_add(double_pad)
            .max(MIN_CANVAS_DIM);

        let width_usize = usize::try_from(width)
            .map_err(|_| Error::adapt(ADAPTER_ID, "canvas width overflows usize"))?;
        let height_usize = usize::try_from(height)
            .map_err(|_| Error::adapt(ADAPTER_ID, "canvas height overflows usize"))?;
        let buf_len = width_usize
            .checked_mul(height_usize)
            .and_then(|n| n.checked_mul(4))
            .ok_or_else(|| Error::adapt(ADAPTER_ID, "canvas buffer size overflow"))?;

        let mut pixels = vec![0_u8; buf_len];
        for px in pixels.as_chunks_mut::<4>().0 {
            *px = self.background;
        }

        let canvas = CanvasSpec {
            width: width_usize,
            height: height_usize,
            padding: self.padding,
            ascent,
            line_height,
            foreground: self.foreground,
        };
        blit_lines(&mut pixels, &canvas, &rasterised_lines);

        let mut out = Media::image(Image::from_rgba8(width, height, pixels));
        *out.metadata_mut() = metadata;
        Ok(out)
    }
}

struct CanvasSpec {
    width: usize,
    height: usize,
    padding: u32,
    ascent: f32,
    line_height: f32,
    foreground: [u8; 4],
}

fn blit_lines(pixels: &mut [u8], canvas: &CanvasSpec, rasterised_lines: &[Vec<PlacedGlyph>]) {
    #[expect(
        clippy::cast_precision_loss,
        reason = "padding is small and fits in f32"
    )]
    let pad_f = canvas.padding as f32;

    for (line_idx, glyphs) in rasterised_lines.iter().enumerate() {
        #[expect(
            clippy::cast_precision_loss,
            reason = "specimen line index is small and fits in f32"
        )]
        let baseline_y = pad_f + canvas.ascent + (line_idx as f32) * canvas.line_height;

        for glyph in glyphs {
            blit_glyph(pixels, canvas, pad_f, baseline_y, glyph);
        }
    }
}

fn blit_glyph(
    pixels: &mut [u8],
    canvas: &CanvasSpec,
    pad_f: f32,
    baseline_y: f32,
    glyph: &PlacedGlyph,
) {
    if glyph.metrics.width == 0 || glyph.metrics.height == 0 {
        return;
    }

    #[expect(
        clippy::cast_possible_truncation,
        reason = "pixel coordinates fit in i32 for specimen images"
    )]
    let origin_x = (pad_f + glyph.pen_x).round() as i32 + glyph.metrics.xmin;
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_possible_wrap,
        reason = "glyph bitmap height fits in i32"
    )]
    let origin_y = baseline_y.round() as i32 - glyph.metrics.height as i32 - glyph.metrics.ymin;

    for gy in 0..glyph.metrics.height {
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_possible_wrap,
            reason = "gy is bounded by glyph height"
        )]
        let Ok(px_row) = usize::try_from(origin_y + gy as i32) else {
            continue;
        };
        if px_row >= canvas.height {
            continue;
        }

        for gx in 0..glyph.metrics.width {
            let coverage = glyph.bitmap[gy * glyph.metrics.width + gx];
            if coverage == 0 {
                continue;
            }
            #[expect(
                clippy::cast_possible_truncation,
                clippy::cast_possible_wrap,
                reason = "gx is bounded by glyph width"
            )]
            let Ok(px_col) = usize::try_from(origin_x + gx as i32) else {
                continue;
            };
            if px_col >= canvas.width {
                continue;
            }

            let idx = (px_row * canvas.width + px_col) * 4;
            if let Some(dst_px) = pixels.get_mut(idx..idx + 4) {
                blend_coverage(dst_px, canvas.foreground, coverage);
            }
        }
    }
}

struct PlacedGlyph {
    pen_x: f32,
    metrics: fontdue::Metrics,
    bitmap: Vec<u8>,
}

fn rasterise_specimen_lines(
    parsed: &fontdue::Font,
    lines: &[String],
    font_size_px: f32,
) -> (Vec<Vec<PlacedGlyph>>, f32) {
    let mut rasterised_lines = Vec::with_capacity(lines.len());
    let mut max_line_width = 0.0_f32;

    for line in lines {
        let mut pen_x = 0.0_f32;
        let mut glyphs = Vec::with_capacity(line.len());
        for ch in line.chars() {
            let (metrics, bitmap) = parsed.rasterize(ch, font_size_px);
            let advance = if metrics.advance_width > 0.0 {
                metrics.advance_width
            } else {
                #[expect(
                    clippy::cast_precision_loss,
                    reason = "glyph bitmap width is small and fits in f32"
                )]
                let fallback = (metrics.width as f32).max(font_size_px * 0.35);
                fallback
            };
            glyphs.push(PlacedGlyph {
                pen_x,
                metrics,
                bitmap,
            });
            pen_x += advance;
        }
        max_line_width = max_line_width.max(pen_x);
        rasterised_lines.push(glyphs);
    }

    (rasterised_lines, max_line_width)
}

fn build_specimen_lines(
    custom_text: Option<&str>,
    family: Option<&str>,
    subfamily: Option<&str>,
) -> Vec<String> {
    if let Some(text) = custom_text {
        let lines: Vec<String> = text.lines().map(ToOwned::to_owned).collect();
        if lines.is_empty() {
            return vec![String::new()];
        }
        return lines;
    }

    let mut lines = Vec::with_capacity(DEFAULT_SPECIMEN_LINES.len() + 1);
    if let Some(fam) = family
        && !fam.is_empty()
    {
        let header = match subfamily {
            Some(sub) if !sub.is_empty() => format!("{fam} {sub}"),
            _ => fam.to_owned(),
        };
        lines.push(header);
    }
    for &line in DEFAULT_SPECIMEN_LINES {
        lines.push(line.to_owned());
    }
    lines
}

fn blend_coverage(dst: &mut [u8], fg: [u8; 4], coverage: u8) {
    let alpha = (u16::from(coverage) * u16::from(fg[3]) + 127) / 255;
    let inv = 255_u16.saturating_sub(alpha);
    for ch in 0..3 {
        let blended = (u16::from(fg[ch]) * alpha + u16::from(dst[ch]) * inv + 127) / 255;
        #[expect(
            clippy::cast_possible_truncation,
            reason = "blended channel value is guaranteed to be in 0..=255"
        )]
        {
            dst[ch] = blended as u8;
        }
    }
    let out_a = (alpha + (u16::from(dst[3]) * inv + 127) / 255).min(255);
    dst[3] = u8::try_from(out_a).unwrap_or(255);
}
