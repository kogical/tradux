//! Cross-medium [`AudioToImageAdapter`] rendering planar PCM [`Media::Audio`]
//! as an RGBA8 waveform visualization [`Media::Image`].

use tradux_core::Adapter;
use tradux_core::Cost;
use tradux_core::Error;
use tradux_core::Image;
use tradux_core::Lossiness;
use tradux_core::Media;
use tradux_core::Medium;
use tradux_core::Result;

const ADAPTER_ID: &str = "audio-to-image";
const DEFAULT_WIDTH: u32 = 800;
const DEFAULT_HEIGHT: u32 = 200;
const DEFAULT_BACKGROUND: [u8; 4] = [18, 22, 30, 255];
const DEFAULT_WAVEFORM: [u8; 4] = [56, 189, 248, 255];
const DEFAULT_CENTERLINE: [u8; 4] = [51, 65, 85, 255];

/// Cross-medium adapter rendering [`Media::Audio`] planar PCM samples into a
/// static RGBA8 waveform [`Media::Image`].
///
/// Multi-channel audio is rendered in stacked horizontal lanes (one lane per
/// channel). Defaults to an `800×200` dark-slate canvas with cyan waveform
/// bars.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AudioToImageAdapter {
    width: u32,
    height: u32,
    background: [u8; 4],
    waveform: [u8; 4],
    centerline: [u8; 4],
}

impl Default for AudioToImageAdapter {
    fn default() -> Self {
        Self::new()
    }
}

impl AudioToImageAdapter {
    /// Construct an [`AudioToImageAdapter`] with default `800×200` dimensions.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            width: DEFAULT_WIDTH,
            height: DEFAULT_HEIGHT,
            background: DEFAULT_BACKGROUND,
            waveform: DEFAULT_WAVEFORM,
            centerline: DEFAULT_CENTERLINE,
        }
    }

    /// Override output image dimensions in pixels.
    #[must_use]
    pub const fn with_dimensions(mut self, width: u32, height: u32) -> Self {
        self.width = width;
        self.height = height;
        self
    }

    /// Override RGBA8 colors for background, waveform bars, and channel centerlines.
    #[must_use]
    pub const fn with_colors(
        mut self,
        background: [u8; 4],
        waveform: [u8; 4],
        centerline: [u8; 4],
    ) -> Self {
        self.background = background;
        self.waveform = waveform;
        self.centerline = centerline;
        self
    }

    /// Configured output width in pixels.
    #[must_use]
    pub const fn width(&self) -> u32 {
        self.width
    }

    /// Configured output height in pixels.
    #[must_use]
    pub const fn height(&self) -> u32 {
        self.height
    }
}

impl Adapter for AudioToImageAdapter {
    fn id(&self) -> &'static str {
        ADAPTER_ID
    }

    fn source_medium(&self) -> Medium {
        Medium::Audio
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
                "cross-medium audio-to-image adaptation",
                "audio waveform rasterised to static image; audio signal cannot be reconstructed",
            ],
        )
    }

    fn adapt(&self, media: Media) -> Result<Media> {
        let Media::Audio { audio, metadata } = media else {
            return Err(Error::IncompatibleMedium {
                expected: Medium::Audio,
                actual: media.medium(),
            });
        };

        if self.width == 0 || self.height == 0 {
            return Err(Error::adapt(
                ADAPTER_ID,
                "waveform image dimensions must be non-zero",
            ));
        }

        let width_usize = usize::try_from(self.width)
            .map_err(|_| Error::adapt(ADAPTER_ID, "waveform width overflows usize"))?;
        let height_usize = usize::try_from(self.height)
            .map_err(|_| Error::adapt(ADAPTER_ID, "waveform height overflows usize"))?;
        let pixel_count = width_usize
            .checked_mul(height_usize)
            .and_then(|n| n.checked_mul(4))
            .ok_or_else(|| Error::adapt(ADAPTER_ID, "waveform pixel buffer size overflow"))?;

        let mut pixels = vec![0_u8; pixel_count];
        for px in pixels.as_chunks_mut::<4>().0 {
            *px = self.background;
        }

        if audio.channels.is_empty() || audio.frame_count() == 0 {
            let mid_y = height_usize / 2;
            draw_horizontal_line(&mut pixels, width_usize, mid_y, self.centerline);
            let mut out = Media::image(Image::from_rgba8(self.width, self.height, pixels));
            *out.metadata_mut() = metadata;
            return Ok(out);
        }

        let lane_count = audio.channels.len().min(height_usize);
        for (ch_idx, channel) in audio.channels.iter().take(lane_count).enumerate() {
            let lane_top = ch_idx * height_usize / lane_count;
            let lane_bottom = ((ch_idx + 1) * height_usize / lane_count).max(lane_top + 1);
            let lane_height = lane_bottom - lane_top;
            let lane_mid = lane_top + lane_height / 2;

            draw_horizontal_line(&mut pixels, width_usize, lane_mid, self.centerline);

            let frame_count = channel.len();
            if frame_count == 0 {
                continue;
            }

            #[expect(
                clippy::cast_precision_loss,
                reason = "lane height is bounded by image height and fits in f64"
            )]
            let half_amp = ((lane_height.saturating_sub(2)) as f64) * 0.45;
            #[expect(
                clippy::cast_precision_loss,
                reason = "lane midpoint is bounded by image height and fits in f64"
            )]
            let mid_f = lane_mid as f64;

            for x in 0..width_usize {
                let start = x * frame_count / width_usize;
                let end = ((x + 1) * frame_count / width_usize)
                    .max(start + 1)
                    .min(frame_count);

                let mut min_s = 0.0_f32;
                let mut max_s = 0.0_f32;
                let mut initialized = false;
                for &sample in &channel[start..end] {
                    if !sample.is_finite() {
                        continue;
                    }
                    let clamped = sample.clamp(-1.0, 1.0);
                    if initialized {
                        min_s = min_s.min(clamped);
                        max_s = max_s.max(clamped);
                    } else {
                        min_s = clamped;
                        max_s = clamped;
                        initialized = true;
                    }
                }

                if !initialized {
                    continue;
                }

                let y_top_f = (mid_f - f64::from(max_s) * half_amp).round();
                let y_bot_f = (mid_f - f64::from(min_s) * half_amp).round();

                #[expect(
                    clippy::cast_possible_truncation,
                    clippy::cast_sign_loss,
                    reason = "clamped to non-negative lane bounds before cast"
                )]
                let y_top = (y_top_f.max(0.0) as usize).clamp(lane_top, lane_bottom - 1);
                #[expect(
                    clippy::cast_possible_truncation,
                    clippy::cast_sign_loss,
                    reason = "clamped to non-negative lane bounds before cast"
                )]
                let y_bot = (y_bot_f.max(0.0) as usize).clamp(y_top, lane_bottom - 1);

                for y in y_top..=y_bot {
                    set_pixel(&mut pixels, width_usize, x, y, self.waveform);
                }
            }
        }

        let mut out = Media::image(Image::from_rgba8(self.width, self.height, pixels));
        *out.metadata_mut() = metadata;
        Ok(out)
    }
}

fn draw_horizontal_line(pixels: &mut [u8], width: usize, y: usize, color: [u8; 4]) {
    let row_start = y * width * 4;
    if let Some(row) = pixels.get_mut(row_start..row_start + width * 4) {
        for px in row.as_chunks_mut::<4>().0 {
            *px = color;
        }
    }
}

fn set_pixel(pixels: &mut [u8], width: usize, x: usize, y: usize, color: [u8; 4]) {
    let idx = (y * width + x) * 4;
    if let Some(px) = pixels.get_mut(idx..idx + 4) {
        px.copy_from_slice(&color);
    }
}
