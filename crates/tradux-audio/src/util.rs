//! Shared PCM sample conversion and validation helpers.

#[cfg(any(
    feature = "wav-encode",
    feature = "flac-encode",
    feature = "aiff-encode",
    feature = "au-encode",
    feature = "pcm-encode",
))]
use tradux_core::Audio;
#[cfg(any(
    feature = "wav-encode",
    feature = "flac-encode",
    feature = "aiff-encode",
    feature = "au-encode",
    feature = "pcm-encode",
))]
use tradux_core::Error;
#[cfg(any(
    feature = "wav-encode",
    feature = "flac-encode",
    feature = "aiff-encode",
    feature = "au-encode",
    feature = "pcm-encode",
))]
use tradux_core::FormatId;
#[cfg(any(
    feature = "wav-encode",
    feature = "flac-encode",
    feature = "aiff-encode",
    feature = "au-encode",
    feature = "pcm-encode",
))]
use tradux_core::Media;
#[cfg(any(
    feature = "wav-encode",
    feature = "flac-encode",
    feature = "aiff-encode",
    feature = "au-encode",
    feature = "pcm-encode",
))]
use tradux_core::Medium;
#[cfg(any(
    feature = "wav-encode",
    feature = "flac-encode",
    feature = "aiff-encode",
    feature = "au-encode",
    feature = "pcm-encode",
))]
use tradux_core::Result;

/// Extract a borrowed [`Audio`] reference from [`Media`], validating that the
/// buffer has a non-zero sample rate and at least one channel.
#[cfg(any(
    feature = "wav-encode",
    feature = "flac-encode",
    feature = "aiff-encode",
    feature = "au-encode",
    feature = "pcm-encode",
))]
pub(crate) fn extract_audio<'a>(media: &'a Media, format: &FormatId) -> Result<&'a Audio> {
    let audio = match media {
        Media::Audio { audio, .. } => audio,
        other => {
            return Err(Error::IncompatibleMedium {
                expected: Medium::Audio,
                actual: other.medium(),
            });
        }
    };
    if audio.sample_rate == 0 {
        return Err(Error::encode(
            format.clone(),
            "sample rate must be non-zero",
        ));
    }
    if audio.channels.is_empty() {
        return Err(Error::encode(
            format.clone(),
            "audio must have at least one channel",
        ));
    }
    Ok(audio)
}

/// Convert a signed 8-bit PCM sample to `f32` in `-1.0..=1.0`.
#[cfg(any(feature = "wav-decode", feature = "aiff-decode", feature = "au-decode",))]
#[inline]
pub(crate) fn i8_to_f32(sample: i8) -> f32 {
    f32::from(sample) / 128.0
}

/// Convert a signed 16-bit PCM sample to `f32` in `-1.0..=1.0`.
///
/// Because `32768.0` is an exact power of two, every `i16` maps injectively
/// into `f32` and round-trips losslessly with [`f32_to_i16`].
#[cfg(any(
    feature = "wav-decode",
    feature = "flac-decode",
    feature = "ogg-decode",
    feature = "aiff-decode",
    feature = "au-decode",
    feature = "pcm-decode",
))]
#[inline]
pub(crate) fn i16_to_f32(sample: i16) -> f32 {
    f32::from(sample) / 32_768.0
}

/// Quantise an `f32` sample in `-1.0..=1.0` to signed 16-bit PCM.
///
/// Exact inverse of [`i16_to_f32`] for all 65,536 `i16` values.
#[cfg(any(
    feature = "wav-encode",
    feature = "flac-encode",
    feature = "aiff-encode",
    feature = "au-encode",
    feature = "pcm-encode",
))]
#[inline]
pub(crate) fn f32_to_i16(sample: f32) -> i16 {
    let scaled = (sample * 32_768.0).round().clamp(-32_768.0, 32_767.0);
    #[expect(
        clippy::cast_possible_truncation,
        reason = "scaled is clamped to i16::MIN..=i16::MAX"
    )]
    {
        scaled as i16
    }
}

/// Convert a signed 24-bit PCM sample (sign-extended in `i32`) to `f32`.
///
/// Because `8_388_608.0 = 2^23` is a power of two and `f32` has 24 bits of
/// significand precision, every 24-bit signed integer round-trips losslessly
/// with [`f32_to_i24`].
#[cfg(any(
    feature = "wav-decode",
    feature = "aiff-decode",
    feature = "au-decode",
    feature = "pcm-decode",
))]
#[inline]
pub(crate) fn i24_to_f32(sample: i32) -> f32 {
    #[expect(
        clippy::cast_precision_loss,
        reason = "24-bit signed integers fit exactly in IEEE 754 f32 significand"
    )]
    {
        (sample as f32) / 8_388_608.0
    }
}

/// Quantise an `f32` sample to a signed 24-bit integer (in `-8_388_608..=8_388_607`).
#[cfg(any(
    feature = "wav-encode",
    feature = "flac-encode",
    feature = "aiff-encode",
    feature = "au-encode",
    feature = "pcm-encode",
))]
#[inline]
pub(crate) fn f32_to_i24(sample: f32) -> i32 {
    let scaled = (f64::from(sample) * 8_388_608.0)
        .round()
        .clamp(-8_388_608.0, 8_388_607.0);
    #[expect(
        clippy::cast_possible_truncation,
        reason = "scaled is clamped to -8_388_608..=8_388_607"
    )]
    {
        scaled as i32
    }
}

/// Convert a signed 32-bit PCM sample to `f32`.
#[cfg(any(
    feature = "wav-decode",
    feature = "aiff-decode",
    feature = "au-decode",
    feature = "pcm-decode",
))]
#[inline]
pub(crate) fn i32_to_f32(sample: i32) -> f32 {
    #[expect(
        clippy::cast_possible_truncation,
        reason = "downcasting normalized f64 audio sample to f32"
    )]
    {
        (f64::from(sample) / 2_147_483_648.0) as f32
    }
}

/// Quantise an `f32` sample to a signed 32-bit PCM integer.
#[cfg(any(
    feature = "wav-encode",
    feature = "aiff-encode",
    feature = "au-encode",
    feature = "pcm-encode",
))]
#[inline]
pub(crate) fn f32_to_i32(sample: f32) -> i32 {
    let scaled = (f64::from(sample) * 2_147_483_648.0)
        .round()
        .clamp(f64::from(i32::MIN), f64::from(i32::MAX));
    #[expect(
        clippy::cast_possible_truncation,
        reason = "scaled is clamped to i32::MIN..=i32::MAX"
    )]
    {
        scaled as i32
    }
}

/// Convert an arbitrary-bit-depth signed integer PCM sample to `f32`.
#[cfg(feature = "flac-decode")]
#[inline]
pub(crate) fn signed_pcm_to_f32(sample: i32, bits_per_sample: u32) -> f32 {
    if bits_per_sample == 0 {
        return 0.0;
    }
    let shift = i32::try_from(bits_per_sample.min(32) - 1).unwrap_or(15);
    let scale = 2.0_f64.powi(shift);
    #[expect(
        clippy::cast_possible_truncation,
        reason = "downcasting normalized f64 audio sample to f32"
    )]
    {
        (f64::from(sample) / scale) as f32
    }
}
