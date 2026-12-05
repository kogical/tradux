//! Cross-medium [`ImageToDocumentAdapter`] rendering [`Media::Image`] as an
//! ASCII-art [`Block::CodeBlock`] inside a [`Media::Document`].

use tradux_core::Adapter;
use tradux_core::Block;
use tradux_core::Cost;
use tradux_core::Document;
use tradux_core::Error;
use tradux_core::Lossiness;
use tradux_core::Media;
use tradux_core::Medium;
use tradux_core::Result;

const ADAPTER_ID: &str = "image-to-document";
const DEFAULT_COLUMNS: u32 = 80;
const DEFAULT_ASPECT_RATIO: f32 = 0.5;
const DEFAULT_CHARSET: &str = " .:-=+*#%@";

/// Cross-medium adapter converting [`Media::Image`] into a monochrome ASCII-art
/// [`Block::CodeBlock`] inside a [`Media::Document`].
#[derive(Debug, Clone, PartialEq)]
pub struct ImageToDocumentAdapter {
    columns: u32,
    aspect_ratio: f32,
    charset: String,
    invert: bool,
}

impl Default for ImageToDocumentAdapter {
    fn default() -> Self {
        Self::new()
    }
}

impl ImageToDocumentAdapter {
    /// Construct an [`ImageToDocumentAdapter`] with 80 columns and the default
    /// 10-level ASCII luminance ramp (`" .:-=+*#%@"`).
    #[must_use]
    pub fn new() -> Self {
        Self {
            columns: DEFAULT_COLUMNS,
            aspect_ratio: DEFAULT_ASPECT_RATIO,
            charset: DEFAULT_CHARSET.to_owned(),
            invert: false,
        }
    }

    /// Override the target ASCII-art width in character columns.
    #[must_use]
    pub const fn with_columns(mut self, columns: u32) -> Self {
        self.columns = columns;
        self
    }

    /// Override the vertical character aspect-ratio correction factor
    /// (default `0.5`, compensating for monospace glyphs being roughly twice as
    /// tall as they are wide).
    #[must_use]
    pub const fn with_aspect_ratio(mut self, aspect_ratio: f32) -> Self {
        self.aspect_ratio = aspect_ratio;
        self
    }

    /// Override the luminance character ramp (ordered darkest to brightest).
    #[must_use]
    pub fn with_charset(mut self, charset: impl Into<String>) -> Self {
        self.charset = charset.into();
        self
    }

    /// Invert the luminance ramp (bright pixels map to dense characters).
    #[must_use]
    pub const fn with_invert(mut self, invert: bool) -> Self {
        self.invert = invert;
        self
    }

    /// Configured output width in columns.
    #[must_use]
    pub const fn columns(&self) -> u32 {
        self.columns
    }
}

impl Adapter for ImageToDocumentAdapter {
    fn id(&self) -> &'static str {
        ADAPTER_ID
    }

    fn source_medium(&self) -> Medium {
        Medium::Image
    }

    fn target_medium(&self) -> Medium {
        Medium::Document
    }

    fn cost(&self) -> Cost {
        Cost::CROSS_MEDIUM
    }

    fn lossiness(&self, _media: &Media) -> Lossiness {
        Lossiness::lossy(
            self.cost(),
            vec![
                "cross-medium image-to-document adaptation",
                "raster image downsampled to monochrome ASCII art",
            ],
        )
    }

    fn adapt(&self, media: Media) -> Result<Media> {
        let Media::Image { image, metadata } = media else {
            return Err(Error::IncompatibleMedium {
                expected: Medium::Image,
                actual: media.medium(),
            });
        };

        if self.columns == 0 {
            return Err(Error::adapt(
                ADAPTER_ID,
                "ASCII art column width must be non-zero",
            ));
        }

        if !self.aspect_ratio.is_finite() || self.aspect_ratio <= 0.0 {
            return Err(Error::adapt(
                ADAPTER_ID,
                "aspect ratio must be a positive finite number",
            ));
        }

        let palette: Vec<char> = self.charset.chars().collect();
        if palette.is_empty() {
            return Err(Error::adapt(ADAPTER_ID, "ASCII charset must not be empty"));
        }

        let Some(frame) = image.frames.first() else {
            return Err(Error::adapt(ADAPTER_ID, "image has no frames"));
        };
        if frame.width == 0 || frame.height == 0 {
            return Err(Error::adapt(
                ADAPTER_ID,
                "image dimensions must be non-zero",
            ));
        }

        let rgba = frame.to_rgba8(image.layout);
        let src_w = usize::try_from(frame.width)
            .map_err(|_| Error::adapt(ADAPTER_ID, "image width overflows usize"))?;
        let src_h = usize::try_from(frame.height)
            .map_err(|_| Error::adapt(ADAPTER_ID, "image height overflows usize"))?;
        if rgba.len() < src_w.saturating_mul(src_h).saturating_mul(4) {
            return Err(Error::adapt(
                ADAPTER_ID,
                "image pixel buffer is smaller than declared dimensions",
            ));
        }

        let cols = usize::try_from(self.columns)
            .map_err(|_| Error::adapt(ADAPTER_ID, "columns overflows usize"))?;
        let rows_f = (f64::from(frame.height) / f64::from(frame.width))
            * f64::from(self.columns)
            * f64::from(self.aspect_ratio);
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "rows_f is clamped to >= 1.0 before cast"
        )]
        let rows = (rows_f.round().max(1.0) as usize).max(1);

        let art = render_ascii_art(&rgba, src_w, src_h, cols, rows, &palette, self.invert);

        let document = Document::new(vec![Block::CodeBlock {
            language: Some("text".to_owned()),
            code: art,
        }]);

        let mut out = Media::document(document);
        *out.metadata_mut() = metadata;
        Ok(out)
    }
}

fn render_ascii_art(
    rgba: &[u8],
    src_w: usize,
    src_h: usize,
    cols: usize,
    rows: usize,
    palette: &[char],
    invert: bool,
) -> String {
    let max_idx = palette.len() - 1;
    #[expect(
        clippy::cast_precision_loss,
        reason = "palette length is small and fits in f64"
    )]
    let max_idx_f = max_idx as f64;

    let mut art = String::with_capacity(rows * (cols + 1));

    for row in 0..rows {
        if row > 0 {
            art.push('\n');
        }
        let y0 = row * src_h / rows;
        let y1 = ((row + 1) * src_h / rows).max(y0 + 1).min(src_h);

        for col in 0..cols {
            let x0 = col * src_w / cols;
            let x1 = ((col + 1) * src_w / cols).max(x0 + 1).min(src_w);

            let mut luma_sum = 0.0_f64;
            let mut count = 0_usize;
            for y in y0..y1 {
                for x in x0..x1 {
                    let base = (y * src_w + x) * 4;
                    let r = f64::from(rgba[base]) / 255.0;
                    let g = f64::from(rgba[base + 1]) / 255.0;
                    let b = f64::from(rgba[base + 2]) / 255.0;
                    let a = f64::from(rgba[base + 3]) / 255.0;
                    // Rec. 709 relative luminance, composited over black.
                    let luma = (0.2126 * r + 0.7152 * g + 0.0722 * b) * a;
                    luma_sum += luma;
                    count += 1;
                }
            }

            #[expect(
                clippy::cast_precision_loss,
                reason = "pixel sample count per cell fits in f64"
            )]
            let avg = if count > 0 {
                (luma_sum / count as f64).clamp(0.0, 1.0)
            } else {
                0.0
            };
            let normalized = if invert { 1.0 - avg } else { avg };
            #[expect(
                clippy::cast_possible_truncation,
                clippy::cast_sign_loss,
                reason = "normalized is in 0.0..=1.0"
            )]
            let idx = ((normalized * max_idx_f).round() as usize).min(max_idx);
            art.push(palette[idx]);
        }
    }

    art
}
