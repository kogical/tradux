//! Sun/NeXT AU (`.au` / `.snd`) pure-Rust audio decoder and encoder.
//!
//! Implemented clean-room from the public Sun/NeXT audio file specification:
//! <https://www.mmsp.ece.mcgill.ca/Documents/AudioFormats/AU/AU.html>.

#[cfg(feature = "au-encode")]
use std::io;

#[cfg(feature = "au-decode")]
use tradux_core::Audio;
#[cfg(feature = "au-decode")]
use tradux_core::Decoder;
#[cfg(feature = "au-encode")]
use tradux_core::Encoder;
use tradux_core::Error;
use tradux_core::FormatId;
use tradux_core::FormatInfo;
use tradux_core::Media;
use tradux_core::Medium;
#[cfg(feature = "au-decode")]
use tradux_core::ReadSeek;
use tradux_core::Result;

#[cfg(feature = "au-encode")]
use crate::util::extract_audio;
#[cfg(feature = "au-encode")]
use crate::util::f32_to_i16;
#[cfg(feature = "au-encode")]
use crate::util::f32_to_i24;
#[cfg(feature = "au-encode")]
use crate::util::f32_to_i32;
#[cfg(feature = "au-decode")]
use crate::util::i8_to_f32;
#[cfg(feature = "au-decode")]
use crate::util::i16_to_f32;
#[cfg(feature = "au-decode")]
use crate::util::i24_to_f32;
#[cfg(feature = "au-decode")]
use crate::util::i32_to_f32;

/// Static format descriptor for Sun/NeXT AU.
pub static AU_FORMAT: FormatInfo = FormatInfo {
    id: FormatId::new("au"),
    name: "Sun/NeXT AU",
    medium: Medium::Audio,
    extensions: &["au", "snd"],
    mime_types: &["audio/basic", "audio/x-au"],
    lossless: true,
};

#[cfg(feature = "au-decode")]
const AU_MAGIC: u32 = 0x2E73_6E64; // ".snd"
#[cfg(feature = "au-decode")]
const AU_UNKNOWN_SIZE: u32 = 0xFFFF_FFFF;
#[cfg(feature = "au-decode")]
const MAX_AU_CHANNELS: usize = 256;

/// Sample encoding used by [`AuEncoder`].
#[cfg(feature = "au-encode")]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AuEncoding {
    /// 16-bit big-endian signed linear PCM (encoding code 3, default).
    #[default]
    Pcm16,
    /// 24-bit big-endian signed linear PCM (encoding code 4).
    Pcm24,
    /// 32-bit big-endian signed linear PCM (encoding code 5).
    Pcm32,
    /// 32-bit big-endian IEEE 754 float (encoding code 6).
    Float32,
}

/// Decodes Sun/NeXT AU (`.au` / `.snd`) files into [`Media::Audio`].
///
/// Supports ITU-T G.711 mu-law (1), 8/16/24/32-bit linear PCM (2–5),
/// 32/64-bit IEEE float (6–7), and G.711 A-law (27).
#[cfg(feature = "au-decode")]
#[derive(Debug, Default, Clone, Copy)]
pub struct AuDecoder;

#[cfg(feature = "au-decode")]
impl AuDecoder {
    /// Construct a new [`AuDecoder`].
    #[must_use]
    pub const fn new() -> Self {
        Self
    }
}

/// Decode an 8-bit ITU-T G.711 mu-law byte to a signed 16-bit linear PCM sample.
#[cfg(feature = "au-decode")]
fn mulaw_to_i16(byte: u8) -> i16 {
    let inv = !byte;
    let sign = inv & 0x80;
    let exponent = i16::from((inv >> 4) & 0x07);
    let mantissa = i16::from(inv & 0x0F);
    let magnitude = ((mantissa << 3) + 0x84) << exponent;
    let linear = magnitude - 0x84;
    if sign != 0 { -linear } else { linear }
}

/// Decode an 8-bit ITU-T G.711 A-law byte to a signed 16-bit linear PCM sample.
#[cfg(feature = "au-decode")]
fn alaw_to_i16(byte: u8) -> i16 {
    let inv = byte ^ 0x55;
    let sign = inv & 0x80;
    let exponent = (inv >> 4) & 0x07;
    let mantissa = i16::from(inv & 0x0F);
    let linear = if exponent == 0 {
        (mantissa << 4) + 8
    } else {
        ((mantissa << 4) + 0x108) << (exponent - 1)
    };
    if sign != 0 { linear } else { -linear }
}

#[cfg(feature = "au-decode")]
impl Decoder for AuDecoder {
    fn format(&self) -> &FormatInfo {
        &AU_FORMAT
    }

    fn decode(&self, src: &mut dyn ReadSeek) -> Result<Media> {
        let mut data = Vec::new();
        src.read_to_end(&mut data)?;

        if data.len() < 24 {
            return Err(Error::decode(
                AU_FORMAT.id.clone(),
                "AU file shorter than 24-byte header",
            ));
        }

        let magic = u32::from_be_bytes([data[0], data[1], data[2], data[3]]);
        if magic != AU_MAGIC {
            return Err(Error::decode(
                AU_FORMAT.id.clone(),
                "invalid AU magic (expected `.snd`)",
            ));
        }

        let data_offset = u32::from_be_bytes([data[4], data[5], data[6], data[7]]) as usize;
        let data_size = u32::from_be_bytes([data[8], data[9], data[10], data[11]]);
        let encoding = u32::from_be_bytes([data[12], data[13], data[14], data[15]]);
        let sample_rate = u32::from_be_bytes([data[16], data[17], data[18], data[19]]);
        let ch_count = u32::from_be_bytes([data[20], data[21], data[22], data[23]]) as usize;

        if data_offset < 24 || data_offset > data.len() {
            return Err(Error::decode(
                AU_FORMAT.id.clone(),
                "invalid AU data offset",
            ));
        }
        if sample_rate == 0 || ch_count == 0 {
            return Err(Error::decode(
                AU_FORMAT.id.clone(),
                "AU header has zero sample rate or zero channels",
            ));
        }
        if ch_count > MAX_AU_CHANNELS {
            return Err(Error::decode(
                AU_FORMAT.id.clone(),
                format!("AU channel count {ch_count} exceeds maximum {MAX_AU_CHANNELS}"),
            ));
        }

        let pcm = if data_size == AU_UNKNOWN_SIZE {
            &data[data_offset..]
        } else {
            let end = data_offset
                .saturating_add(data_size as usize)
                .min(data.len());
            &data[data_offset..end]
        };

        let bytes_per_sample: usize = match encoding {
            1 | 2 | 27 => 1,
            3 => 2,
            4 => 3,
            5 | 6 => 4,
            7 => 8,
            other => {
                return Err(Error::decode(
                    AU_FORMAT.id.clone(),
                    format!("unsupported AU encoding code: {other}"),
                ));
            }
        };

        let frame_bytes = ch_count
            .checked_mul(bytes_per_sample)
            .ok_or_else(|| Error::decode(AU_FORMAT.id.clone(), "AU frame size overflow"))?;
        let frames = pcm.len() / frame_bytes;
        let mut channels = vec![Vec::with_capacity(frames); ch_count];

        let mut cursor = 0_usize;
        for _ in 0..frames {
            for ch in &mut channels {
                ch.push(decode_au_sample(
                    encoding,
                    &pcm[cursor..cursor + bytes_per_sample],
                ));
                cursor += bytes_per_sample;
            }
        }

        Ok(Media::audio(Audio::new(sample_rate, channels)))
    }
}

#[cfg(feature = "au-decode")]
fn decode_au_sample(encoding: u32, slice: &[u8]) -> f32 {
    match encoding {
        1 => i16_to_f32(mulaw_to_i16(slice[0])),
        2 =>
        {
            #[expect(
                clippy::cast_possible_wrap,
                reason = "AU 8-bit linear PCM is two's-complement signed"
            )]
            i8_to_f32(slice[0] as i8)
        }
        3 => i16_to_f32(i16::from_be_bytes([slice[0], slice[1]])),
        4 => {
            let b0 = i32::from(slice[0]);
            let b1 = i32::from(slice[1]);
            let b2 = i32::from(slice[2]);
            let raw = ((b0 << 24) | (b1 << 16) | (b2 << 8)) >> 8;
            i24_to_f32(raw)
        }
        5 => i32_to_f32(i32::from_be_bytes([slice[0], slice[1], slice[2], slice[3]])),
        6 => f32::from_be_bytes([slice[0], slice[1], slice[2], slice[3]]),
        7 => {
            let val = f64::from_be_bytes([
                slice[0], slice[1], slice[2], slice[3], slice[4], slice[5], slice[6], slice[7],
            ]);
            #[expect(
                clippy::cast_possible_truncation,
                reason = "downcasting f64 audio sample to f32"
            )]
            {
                val as f32
            }
        }
        27 => i16_to_f32(alaw_to_i16(slice[0])),
        _ => 0.0,
    }
}

/// Encodes [`Media::Audio`] into Sun/NeXT AU (`.au` / `.snd`) format.
#[cfg(feature = "au-encode")]
#[derive(Debug, Default, Clone, Copy)]
pub struct AuEncoder {
    encoding: AuEncoding,
}

#[cfg(feature = "au-encode")]
impl AuEncoder {
    /// Construct an [`AuEncoder`] using default 16-bit big-endian linear PCM.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            encoding: AuEncoding::Pcm16,
        }
    }

    /// Construct an [`AuEncoder`] with a specific [`AuEncoding`].
    #[must_use]
    pub const fn with_encoding(encoding: AuEncoding) -> Self {
        Self { encoding }
    }
}

#[cfg(feature = "au-encode")]
impl Encoder for AuEncoder {
    fn format(&self) -> &FormatInfo {
        &AU_FORMAT
    }

    fn encode(&self, media: &Media, dst: &mut dyn io::Write) -> Result<()> {
        let audio = extract_audio(media, &AU_FORMAT.id)?;
        let ch_count = u32::try_from(audio.channel_count())
            .map_err(|_| Error::encode(AU_FORMAT.id.clone(), "too many channels for AU"))?;

        let (encoding_code, bytes_per_sample): (u32, usize) = match self.encoding {
            AuEncoding::Pcm16 => (3, 2),
            AuEncoding::Pcm24 => (4, 3),
            AuEncoding::Pcm32 => (5, 4),
            AuEncoding::Float32 => (6, 4),
        };

        let frames = audio.frame_count();
        let data_size = frames
            .checked_mul(audio.channel_count())
            .and_then(|n| n.checked_mul(bytes_per_sample))
            .ok_or_else(|| Error::encode(AU_FORMAT.id.clone(), "AU data size overflow"))?;
        let data_size_u32 = u32::try_from(data_size).unwrap_or(0xFFFF_FFFF);

        dst.write_all(b".snd")?;
        dst.write_all(&24_u32.to_be_bytes())?; // data_offset
        dst.write_all(&data_size_u32.to_be_bytes())?;
        dst.write_all(&encoding_code.to_be_bytes())?;
        dst.write_all(&audio.sample_rate.to_be_bytes())?;
        dst.write_all(&ch_count.to_be_bytes())?;

        for frame in 0..frames {
            for ch in &audio.channels {
                let sample = ch.get(frame).copied().unwrap_or(0.0);
                match self.encoding {
                    AuEncoding::Pcm16 => {
                        dst.write_all(&f32_to_i16(sample).to_be_bytes())?;
                    }
                    AuEncoding::Pcm24 => {
                        let v = f32_to_i24(sample).to_be_bytes();
                        dst.write_all(&v[1..4])?;
                    }
                    AuEncoding::Pcm32 => {
                        dst.write_all(&f32_to_i32(sample).to_be_bytes())?;
                    }
                    AuEncoding::Float32 => {
                        dst.write_all(&sample.to_be_bytes())?;
                    }
                }
            }
        }

        Ok(())
    }
}
