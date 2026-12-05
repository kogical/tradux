//! FLAC (Free Lossless Audio Codec) decoder and encoder.
//!
//! Implemented clean-room using `claxon` (decode) and `flacenc` (encode)
//! against RFC 9639: <https://datatracker.ietf.org/doc/html/rfc9639>.

#[cfg(feature = "flac-encode")]
use std::io;

#[cfg(feature = "flac-decode")]
use tradux_core::Audio;
#[cfg(feature = "flac-decode")]
use tradux_core::Decoder;
#[cfg(feature = "flac-encode")]
use tradux_core::Encoder;
use tradux_core::Error;
use tradux_core::FormatId;
use tradux_core::FormatInfo;
use tradux_core::Media;
use tradux_core::Medium;
#[cfg(feature = "flac-decode")]
use tradux_core::ReadSeek;
use tradux_core::Result;

#[cfg(feature = "flac-encode")]
use crate::util::extract_audio;
#[cfg(feature = "flac-encode")]
use crate::util::f32_to_i16;
#[cfg(feature = "flac-encode")]
use crate::util::f32_to_i24;
#[cfg(feature = "flac-decode")]
use crate::util::i16_to_f32;
#[cfg(feature = "flac-decode")]
use crate::util::signed_pcm_to_f32;

/// Static format descriptor for FLAC.
pub static FLAC_FORMAT: FormatInfo = FormatInfo {
    id: FormatId::new("flac"),
    name: "FLAC",
    medium: Medium::Audio,
    extensions: &["flac"],
    mime_types: &["audio/flac", "audio/x-flac"],
    lossless: true,
};

/// Decodes FLAC streams into [`Media::Audio`].
#[cfg(feature = "flac-decode")]
#[derive(Debug, Default, Clone, Copy)]
pub struct FlacDecoder;

#[cfg(feature = "flac-decode")]
impl FlacDecoder {
    /// Construct a new [`FlacDecoder`].
    #[must_use]
    pub const fn new() -> Self {
        Self
    }
}

#[cfg(feature = "flac-decode")]
impl Decoder for FlacDecoder {
    fn format(&self) -> &FormatInfo {
        &FLAC_FORMAT
    }

    fn decode(&self, src: &mut dyn ReadSeek) -> Result<Media> {
        let mut reader = claxon::FlacReader::new(src)
            .map_err(|err| Error::decode(FLAC_FORMAT.id.clone(), err.to_string()))?;
        let info = reader.streaminfo();
        let ch_count = usize::try_from(info.channels).unwrap_or(0);
        if ch_count == 0 {
            return Err(Error::decode(
                FLAC_FORMAT.id.clone(),
                "FLAC stream reports zero channels",
            ));
        }

        let bits = info.bits_per_sample;
        let mut channels = vec![Vec::new(); ch_count];
        let mut frame_reader = reader.blocks();
        let mut buffer = Vec::new();
        while let Some(block) = frame_reader
            .read_next_or_eof(buffer)
            .map_err(|err| Error::decode(FLAC_FORMAT.id.clone(), err.to_string()))?
        {
            for (ch_idx, ch_out) in channels.iter_mut().enumerate() {
                let ch_u32 = u32::try_from(ch_idx).unwrap_or(0);
                for &sample in block.channel(ch_u32) {
                    let f = if bits == 16 {
                        #[expect(
                            clippy::cast_possible_truncation,
                            reason = "16-bit FLAC samples fit in i16"
                        )]
                        i16_to_f32(sample as i16)
                    } else {
                        signed_pcm_to_f32(sample, bits)
                    };
                    ch_out.push(f);
                }
            }
            buffer = block.into_buffer();
        }

        let audio = Audio::new(info.sample_rate, channels);
        Ok(Media::audio(audio))
    }
}

/// Bit depth used by [`FlacEncoder`].
#[cfg(feature = "flac-encode")]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum FlacBitDepth {
    /// 16-bit signed PCM (default).
    #[default]
    Bits16,
    /// 24-bit signed PCM.
    Bits24,
}

/// Encodes [`Media::Audio`] into FLAC format using pure-Rust `flacenc`.
#[cfg(feature = "flac-encode")]
#[derive(Debug, Default, Clone, Copy)]
pub struct FlacEncoder {
    bit_depth: FlacBitDepth,
}

#[cfg(feature = "flac-encode")]
impl FlacEncoder {
    /// Construct a [`FlacEncoder`] using default 16-bit PCM.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            bit_depth: FlacBitDepth::Bits16,
        }
    }

    /// Construct a [`FlacEncoder`] with the specified [`FlacBitDepth`].
    #[must_use]
    pub const fn with_bit_depth(bit_depth: FlacBitDepth) -> Self {
        Self { bit_depth }
    }
}

#[cfg(feature = "flac-encode")]
impl Encoder for FlacEncoder {
    fn format(&self) -> &FormatInfo {
        &FLAC_FORMAT
    }

    fn encode(&self, media: &Media, dst: &mut dyn io::Write) -> Result<()> {
        use flacenc::bitsink::ByteSink;
        use flacenc::component::BitRepr;
        use flacenc::config::Encoder as FlacConfig;
        use flacenc::error::Verify;
        use flacenc::source::MemSource;

        let audio = extract_audio(media, &FLAC_FORMAT.id)?;
        let ch_count = audio.channel_count();
        if ch_count > 8 {
            return Err(Error::encode(
                FLAC_FORMAT.id.clone(),
                format!("FLAC supports at most 8 channels, got {ch_count}"),
            ));
        }

        let bits_per_sample = match self.bit_depth {
            FlacBitDepth::Bits16 => 16,
            FlacBitDepth::Bits24 => 24,
        };

        let frames = audio.frame_count();
        let mut interleaved = Vec::with_capacity(frames * ch_count);
        for frame in 0..frames {
            for ch in &audio.channels {
                let sample = ch.get(frame).copied().unwrap_or(0.0);
                let val = match self.bit_depth {
                    FlacBitDepth::Bits16 => i32::from(f32_to_i16(sample)),
                    FlacBitDepth::Bits24 => f32_to_i24(sample),
                };
                interleaved.push(val);
            }
        }

        let config = FlacConfig::default()
            .into_verified()
            .map_err(|(_, err)| Error::encode(FLAC_FORMAT.id.clone(), format!("{err:?}")))?;

        let sample_rate = usize::try_from(audio.sample_rate)
            .map_err(|_| Error::encode(FLAC_FORMAT.id.clone(), "sample rate overflows usize"))?;

        let source = MemSource::from_samples(&interleaved, ch_count, bits_per_sample, sample_rate);
        let stream = flacenc::encode_with_fixed_block_size(&config, source, config.block_size)
            .map_err(|err| Error::encode(FLAC_FORMAT.id.clone(), format!("{err:?}")))?;

        let mut sink = ByteSink::new();
        stream
            .write(&mut sink)
            .map_err(|err| Error::encode(FLAC_FORMAT.id.clone(), format!("{err:?}")))?;
        dst.write_all(sink.as_slice())?;
        Ok(())
    }
}
