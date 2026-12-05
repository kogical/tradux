//! Raw headerless linear PCM audio decoder and encoder.
//!
//! Implemented clean-room against the public Linear PCM conventions
//! (RFC 2586: <https://datatracker.ietf.org/doc/html/rfc2586>).

#[cfg(feature = "pcm-encode")]
use std::io;

#[cfg(feature = "pcm-decode")]
use tradux_core::Audio;
#[cfg(feature = "pcm-encode")]
use tradux_core::Cost;
#[cfg(feature = "pcm-decode")]
use tradux_core::Decoder;
#[cfg(feature = "pcm-encode")]
use tradux_core::Encoder;
#[cfg(feature = "pcm-decode")]
use tradux_core::Error;
use tradux_core::FormatId;
use tradux_core::FormatInfo;
#[cfg(feature = "pcm-encode")]
use tradux_core::Lossiness;
use tradux_core::Media;
use tradux_core::Medium;
#[cfg(feature = "pcm-decode")]
use tradux_core::ReadSeek;
use tradux_core::Result;

#[cfg(feature = "pcm-encode")]
use crate::util::extract_audio;
#[cfg(feature = "pcm-encode")]
use crate::util::f32_to_i16;
#[cfg(feature = "pcm-encode")]
use crate::util::f32_to_i24;
#[cfg(feature = "pcm-encode")]
use crate::util::f32_to_i32;
#[cfg(feature = "pcm-decode")]
use crate::util::i16_to_f32;
#[cfg(feature = "pcm-decode")]
use crate::util::i24_to_f32;
#[cfg(feature = "pcm-decode")]
use crate::util::i32_to_f32;

/// Static format descriptor for headerless Raw PCM.
pub static PCM_FORMAT: FormatInfo = FormatInfo {
    id: FormatId::new("pcm"),
    name: "Raw PCM",
    medium: Medium::Audio,
    extensions: &["pcm", "raw"],
    mime_types: &["audio/L16", "audio/pcm"],
    lossless: true,
};

/// Sample representation for headerless raw PCM streams.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PcmSampleFormat {
    /// Signed 16-bit little-endian integer PCM (default).
    #[default]
    I16Le,
    /// Signed 16-bit big-endian integer PCM.
    I16Be,
    /// Signed 24-bit little-endian integer PCM.
    I24Le,
    /// Signed 32-bit little-endian integer PCM.
    I32Le,
    /// 32-bit little-endian IEEE 754 float PCM.
    F32Le,
}

/// Configuration describing the out-of-band layout of headerless raw PCM.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PcmConfig {
    /// Sample rate in Hz (default: `44_100`).
    pub sample_rate: u32,
    /// Number of interleaved channels (default: `2`).
    pub channels: usize,
    /// Sample layout (default: [`PcmSampleFormat::I16Le`]).
    pub sample_format: PcmSampleFormat,
}

impl Default for PcmConfig {
    fn default() -> Self {
        Self {
            sample_rate: 44_100,
            channels: 2,
            sample_format: PcmSampleFormat::I16Le,
        }
    }
}

/// Decodes raw headerless PCM bytes into [`Media::Audio`] using a [`PcmConfig`].
#[cfg(feature = "pcm-decode")]
#[derive(Debug, Default, Clone, Copy)]
pub struct PcmDecoder {
    config: PcmConfig,
}

#[cfg(feature = "pcm-decode")]
impl PcmDecoder {
    /// Construct a [`PcmDecoder`] with default parameters (44.1 kHz, stereo, 16-bit LE).
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Construct a [`PcmDecoder`] with a custom [`PcmConfig`].
    #[must_use]
    pub const fn with_config(config: PcmConfig) -> Self {
        Self { config }
    }
}

#[cfg(feature = "pcm-decode")]
impl Decoder for PcmDecoder {
    fn format(&self) -> &FormatInfo {
        &PCM_FORMAT
    }

    fn decode(&self, src: &mut dyn ReadSeek) -> Result<Media> {
        if self.config.sample_rate == 0 || self.config.channels == 0 {
            return Err(Error::decode(
                PCM_FORMAT.id.clone(),
                "PCM config must specify non-zero sample rate and channel count",
            ));
        }

        let mut data = Vec::new();
        src.read_to_end(&mut data)?;

        let bps: usize = match self.config.sample_format {
            PcmSampleFormat::I16Le | PcmSampleFormat::I16Be => 2,
            PcmSampleFormat::I24Le => 3,
            PcmSampleFormat::I32Le | PcmSampleFormat::F32Le => 4,
        };
        let frame_bytes = self
            .config
            .channels
            .checked_mul(bps)
            .ok_or_else(|| Error::decode(PCM_FORMAT.id.clone(), "PCM frame size overflow"))?;
        let frames = data.len() / frame_bytes;
        let mut channels = vec![Vec::with_capacity(frames); self.config.channels];

        let mut cursor = 0_usize;
        for _ in 0..frames {
            for ch in &mut channels {
                let sample = match self.config.sample_format {
                    PcmSampleFormat::I16Le => {
                        i16_to_f32(i16::from_le_bytes([data[cursor], data[cursor + 1]]))
                    }
                    PcmSampleFormat::I16Be => {
                        i16_to_f32(i16::from_be_bytes([data[cursor], data[cursor + 1]]))
                    }
                    PcmSampleFormat::I24Le => {
                        let b0 = i32::from(data[cursor]);
                        let b1 = i32::from(data[cursor + 1]);
                        let b2 = i32::from(data[cursor + 2]);
                        let raw = ((b2 << 24) | (b1 << 16) | (b0 << 8)) >> 8;
                        i24_to_f32(raw)
                    }
                    PcmSampleFormat::I32Le => i32_to_f32(i32::from_le_bytes([
                        data[cursor],
                        data[cursor + 1],
                        data[cursor + 2],
                        data[cursor + 3],
                    ])),
                    PcmSampleFormat::F32Le => f32::from_le_bytes([
                        data[cursor],
                        data[cursor + 1],
                        data[cursor + 2],
                        data[cursor + 3],
                    ]),
                };
                ch.push(sample);
                cursor += bps;
            }
        }

        Ok(Media::audio(Audio::new(self.config.sample_rate, channels)))
    }
}

/// Encodes [`Media::Audio`] into raw headerless PCM bytes.
#[cfg(feature = "pcm-encode")]
#[derive(Debug, Default, Clone, Copy)]
pub struct PcmEncoder {
    config: PcmConfig,
}

#[cfg(feature = "pcm-encode")]
impl PcmEncoder {
    /// Construct a [`PcmEncoder`] with default parameters (44.1 kHz, stereo, 16-bit LE).
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Construct a [`PcmEncoder`] with a custom [`PcmConfig`].
    #[must_use]
    pub const fn with_config(config: PcmConfig) -> Self {
        Self { config }
    }
}

#[cfg(feature = "pcm-encode")]
impl Encoder for PcmEncoder {
    fn format(&self) -> &FormatInfo {
        &PCM_FORMAT
    }

    fn lossiness(&self, media: &Media) -> Lossiness {
        if let Media::Audio { audio, .. } = media
            && (audio.sample_rate != self.config.sample_rate
                || audio.channel_count() != self.config.channels)
        {
            return Lossiness::lossy(
                Cost::LOSSY,
                vec!["raw PCM headerless format does not store sample rate or channel count"],
            );
        }
        Lossiness::lossless()
    }

    fn encode(&self, media: &Media, dst: &mut dyn io::Write) -> Result<()> {
        let audio = extract_audio(media, &PCM_FORMAT.id)?;
        let frames = audio.frame_count();
        for frame in 0..frames {
            for ch in &audio.channels {
                let sample = ch.get(frame).copied().unwrap_or(0.0);
                match self.config.sample_format {
                    PcmSampleFormat::I16Le => {
                        dst.write_all(&f32_to_i16(sample).to_le_bytes())?;
                    }
                    PcmSampleFormat::I16Be => {
                        dst.write_all(&f32_to_i16(sample).to_be_bytes())?;
                    }
                    PcmSampleFormat::I24Le => {
                        let v = f32_to_i24(sample).to_le_bytes();
                        dst.write_all(&v[0..3])?;
                    }
                    PcmSampleFormat::I32Le => {
                        dst.write_all(&f32_to_i32(sample).to_le_bytes())?;
                    }
                    PcmSampleFormat::F32Le => {
                        dst.write_all(&sample.to_le_bytes())?;
                    }
                }
            }
        }
        Ok(())
    }
}
