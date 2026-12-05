//! WAV (RIFF/WAVE) audio decoder and encoder.
//!
//! Implemented clean-room using `hound` against the public RIFF/WAVE
//! specification:
//! <https://www.mmsp.ece.mcgill.ca/Documents/AudioFormats/WAVE/WAVE.html>.

#[cfg(feature = "wav-encode")]
use std::io;
#[cfg(feature = "wav-encode")]
use std::io::Cursor;

#[cfg(feature = "wav-decode")]
use tradux_core::Audio;
#[cfg(feature = "wav-decode")]
use tradux_core::Decoder;
#[cfg(feature = "wav-encode")]
use tradux_core::Encoder;
use tradux_core::Error;
use tradux_core::FormatId;
use tradux_core::FormatInfo;
use tradux_core::Media;
use tradux_core::Medium;
#[cfg(feature = "wav-decode")]
use tradux_core::ReadSeek;
use tradux_core::Result;

#[cfg(feature = "wav-encode")]
use crate::util::extract_audio;
#[cfg(feature = "wav-encode")]
use crate::util::f32_to_i16;
#[cfg(feature = "wav-encode")]
use crate::util::f32_to_i24;
#[cfg(feature = "wav-encode")]
use crate::util::f32_to_i32;
#[cfg(feature = "wav-decode")]
use crate::util::i8_to_f32;
#[cfg(feature = "wav-decode")]
use crate::util::i16_to_f32;
#[cfg(feature = "wav-decode")]
use crate::util::i24_to_f32;
#[cfg(feature = "wav-decode")]
use crate::util::i32_to_f32;

/// Static format descriptor for WAV (RIFF/WAVE).
pub static WAV_FORMAT: FormatInfo = FormatInfo {
    id: FormatId::new("wav"),
    name: "WAV",
    medium: Medium::Audio,
    extensions: &["wav", "wave"],
    mime_types: &["audio/wav", "audio/x-wav", "audio/wave"],
    lossless: true,
};

/// Sample encoding used by [`WavEncoder`].
#[cfg(feature = "wav-encode")]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum WavEncoding {
    /// Signed 16-bit integer linear PCM (default).
    #[default]
    Pcm16,
    /// Signed 24-bit integer linear PCM.
    Pcm24,
    /// Signed 32-bit integer linear PCM.
    Pcm32,
    /// 32-bit IEEE 754 floating-point PCM.
    Float32,
}

/// Decodes RIFF/WAVE files (8/16/24/32-bit integer PCM and 32-bit float) into
/// [`Media::Audio`].
#[cfg(feature = "wav-decode")]
#[derive(Debug, Default, Clone, Copy)]
pub struct WavDecoder;

#[cfg(feature = "wav-decode")]
impl WavDecoder {
    /// Construct a new [`WavDecoder`].
    #[must_use]
    pub const fn new() -> Self {
        Self
    }
}

#[cfg(feature = "wav-decode")]
impl Decoder for WavDecoder {
    fn format(&self) -> &FormatInfo {
        &WAV_FORMAT
    }

    fn decode(&self, src: &mut dyn ReadSeek) -> Result<Media> {
        let mut reader = hound::WavReader::new(src)
            .map_err(|err| Error::decode(WAV_FORMAT.id.clone(), err.to_string()))?;
        let spec = reader.spec();
        let ch_count = usize::from(spec.channels);
        if ch_count == 0 {
            return Err(Error::decode(
                WAV_FORMAT.id.clone(),
                "WAV stream reports zero channels",
            ));
        }

        let interleaved: Vec<f32> = match (spec.sample_format, spec.bits_per_sample) {
            (hound::SampleFormat::Float, 32) => reader
                .samples::<f32>()
                .collect::<std::result::Result<Vec<f32>, _>>()
                .map_err(|err| Error::decode(WAV_FORMAT.id.clone(), err.to_string()))?,
            (hound::SampleFormat::Int, 8) => reader
                .samples::<i8>()
                .map(|res| res.map(i8_to_f32))
                .collect::<std::result::Result<Vec<f32>, _>>()
                .map_err(|err| Error::decode(WAV_FORMAT.id.clone(), err.to_string()))?,
            (hound::SampleFormat::Int, 16) => reader
                .samples::<i16>()
                .map(|res| res.map(i16_to_f32))
                .collect::<std::result::Result<Vec<f32>, _>>()
                .map_err(|err| Error::decode(WAV_FORMAT.id.clone(), err.to_string()))?,
            (hound::SampleFormat::Int, 24) => reader
                .samples::<i32>()
                .map(|res| res.map(i24_to_f32))
                .collect::<std::result::Result<Vec<f32>, _>>()
                .map_err(|err| Error::decode(WAV_FORMAT.id.clone(), err.to_string()))?,
            (hound::SampleFormat::Int, 32) => reader
                .samples::<i32>()
                .map(|res| res.map(i32_to_f32))
                .collect::<std::result::Result<Vec<f32>, _>>()
                .map_err(|err| Error::decode(WAV_FORMAT.id.clone(), err.to_string()))?,
            (fmt, bits) => {
                return Err(Error::decode(
                    WAV_FORMAT.id.clone(),
                    format!("unsupported WAV sample format {fmt:?} ({bits} bits)"),
                ));
            }
        };

        let audio = Audio::from_interleaved_f32(spec.sample_rate, ch_count, &interleaved);
        Ok(Media::audio(audio))
    }
}

/// Encodes [`Media::Audio`] into RIFF/WAVE format.
#[cfg(feature = "wav-encode")]
#[derive(Debug, Default, Clone, Copy)]
pub struct WavEncoder {
    encoding: WavEncoding,
}

#[cfg(feature = "wav-encode")]
impl WavEncoder {
    /// Construct a [`WavEncoder`] using default 16-bit linear PCM.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            encoding: WavEncoding::Pcm16,
        }
    }

    /// Construct a [`WavEncoder`] with a specific [`WavEncoding`].
    #[must_use]
    pub const fn with_encoding(encoding: WavEncoding) -> Self {
        Self { encoding }
    }
}

#[cfg(feature = "wav-encode")]
impl Encoder for WavEncoder {
    fn format(&self) -> &FormatInfo {
        &WAV_FORMAT
    }

    fn encode(&self, media: &Media, dst: &mut dyn io::Write) -> Result<()> {
        let audio = extract_audio(media, &WAV_FORMAT.id)?;
        let channels = u16::try_from(audio.channel_count())
            .map_err(|_| Error::encode(WAV_FORMAT.id.clone(), "too many channels for WAV"))?;

        let (bits_per_sample, sample_format) = match self.encoding {
            WavEncoding::Pcm16 => (16, hound::SampleFormat::Int),
            WavEncoding::Pcm24 => (24, hound::SampleFormat::Int),
            WavEncoding::Pcm32 => (32, hound::SampleFormat::Int),
            WavEncoding::Float32 => (32, hound::SampleFormat::Float),
        };

        let spec = hound::WavSpec {
            channels,
            sample_rate: audio.sample_rate,
            bits_per_sample,
            sample_format,
        };

        // `hound::WavWriter` requires `Write + Seek` to patch the RIFF header
        // chunk sizes on finalize, so we buffer into a `Cursor<Vec<u8>>` first.
        let mut buf = Cursor::new(Vec::new());
        {
            let mut writer = hound::WavWriter::new(&mut buf, spec)
                .map_err(|err| Error::encode(WAV_FORMAT.id.clone(), err.to_string()))?;
            let frames = audio.frame_count();
            for frame in 0..frames {
                for ch in &audio.channels {
                    let sample = ch.get(frame).copied().unwrap_or(0.0);
                    let res = match self.encoding {
                        WavEncoding::Pcm16 => writer.write_sample(f32_to_i16(sample)),
                        WavEncoding::Pcm24 => writer.write_sample(f32_to_i24(sample)),
                        WavEncoding::Pcm32 => writer.write_sample(f32_to_i32(sample)),
                        WavEncoding::Float32 => writer.write_sample(sample),
                    };
                    res.map_err(|err| Error::encode(WAV_FORMAT.id.clone(), err.to_string()))?;
                }
            }
            writer
                .finalize()
                .map_err(|err| Error::encode(WAV_FORMAT.id.clone(), err.to_string()))?;
        }
        dst.write_all(&buf.into_inner())?;
        Ok(())
    }
}
