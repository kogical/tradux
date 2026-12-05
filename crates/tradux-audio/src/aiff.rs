//! AIFF (Audio Interchange File Format) pure-Rust decoder and encoder.
//!
//! Implemented clean-room from the Apple Computer / Electronic Arts IFF 85
//! Audio Interchange File Format v1.3 specification:
//! <https://www.mmsp.ece.mcgill.ca/Documents/AudioFormats/AIFF/Docs/AIFF-1.3.pdf>.

#[cfg(feature = "aiff-encode")]
use std::io;

#[cfg(feature = "aiff-decode")]
use tradux_core::Audio;
#[cfg(feature = "aiff-decode")]
use tradux_core::Decoder;
#[cfg(feature = "aiff-encode")]
use tradux_core::Encoder;
use tradux_core::Error;
use tradux_core::FormatId;
use tradux_core::FormatInfo;
use tradux_core::Media;
use tradux_core::Medium;
#[cfg(feature = "aiff-decode")]
use tradux_core::ReadSeek;
use tradux_core::Result;

#[cfg(feature = "aiff-encode")]
use crate::util::extract_audio;
#[cfg(feature = "aiff-encode")]
use crate::util::f32_to_i16;
#[cfg(feature = "aiff-encode")]
use crate::util::f32_to_i24;
#[cfg(feature = "aiff-encode")]
use crate::util::f32_to_i32;
#[cfg(feature = "aiff-decode")]
use crate::util::i8_to_f32;
#[cfg(feature = "aiff-decode")]
use crate::util::i16_to_f32;
#[cfg(feature = "aiff-decode")]
use crate::util::i24_to_f32;
#[cfg(feature = "aiff-decode")]
use crate::util::i32_to_f32;

/// Static format descriptor for AIFF.
pub static AIFF_FORMAT: FormatInfo = FormatInfo {
    id: FormatId::new("aiff"),
    name: "AIFF",
    medium: Medium::Audio,
    extensions: &["aiff", "aif"],
    mime_types: &["audio/aiff", "audio/x-aiff"],
    lossless: true,
};

/// Sample bit depth used by [`AiffEncoder`].
#[cfg(feature = "aiff-encode")]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AiffBitDepth {
    /// Big-endian signed 16-bit PCM (default).
    #[default]
    Bits16,
    /// Big-endian signed 24-bit PCM.
    Bits24,
    /// Big-endian signed 32-bit PCM.
    Bits32,
}

/// Decodes uncompressed AIFF (`FORM`/`AIFF`) files (8/16/24/32-bit big-endian
/// signed PCM) into [`Media::Audio`].
#[cfg(feature = "aiff-decode")]
#[derive(Debug, Default, Clone, Copy)]
pub struct AiffDecoder;

#[cfg(feature = "aiff-decode")]
impl AiffDecoder {
    /// Construct a new [`AiffDecoder`].
    #[must_use]
    pub const fn new() -> Self {
        Self
    }
}

#[cfg(feature = "aiff-decode")]
struct CommChunk {
    channels: usize,
    sample_frames: usize,
    sample_size: u16,
    sample_rate: u32,
}

#[cfg(feature = "aiff-decode")]
fn decode_ieee_extended80(bytes: [u8; 10]) -> Result<u32> {
    let sign = (bytes[0] & 0x80) != 0;
    let exponent = i32::from(u16::from_be_bytes([bytes[0] & 0x7F, bytes[1]]));
    let mantissa = u64::from_be_bytes([
        bytes[2], bytes[3], bytes[4], bytes[5], bytes[6], bytes[7], bytes[8], bytes[9],
    ]);

    if sign || (exponent == 0 && mantissa == 0) || exponent == 0x7FFF {
        return Err(Error::decode(
            AIFF_FORMAT.id.clone(),
            "invalid AIFF sample rate in COMM chunk",
        ));
    }

    // Value = mantissa * 2^(exponent - 16383 - 63)
    let shift = exponent - 16383 - 63;
    #[expect(
        clippy::cast_precision_loss,
        reason = "audio sample rates fit well within f64 mantissa"
    )]
    let rate = (mantissa as f64) * 2.0_f64.powi(shift);
    if !rate.is_finite() || rate <= 0.0 || rate > f64::from(u32::MAX) {
        return Err(Error::decode(
            AIFF_FORMAT.id.clone(),
            "AIFF sample rate out of u32 range",
        ));
    }
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "rate is verified finite, positive, and <= u32::MAX"
    )]
    Ok(rate.round() as u32)
}

#[cfg(feature = "aiff-encode")]
fn encode_ieee_extended80(sample_rate: u32) -> [u8; 10] {
    if sample_rate == 0 {
        return [0; 10];
    }
    let val = u64::from(sample_rate);
    let leading = val.leading_zeros();
    let msb_bit = 63 - leading;
    let mantissa = val << leading;
    let exponent = u16::try_from(16383 + msb_bit).unwrap_or(0x7FFE);
    let exp_bytes = exponent.to_be_bytes();
    let man_bytes = mantissa.to_be_bytes();
    [
        exp_bytes[0],
        exp_bytes[1],
        man_bytes[0],
        man_bytes[1],
        man_bytes[2],
        man_bytes[3],
        man_bytes[4],
        man_bytes[5],
        man_bytes[6],
        man_bytes[7],
    ]
}

#[cfg(feature = "aiff-decode")]
impl Decoder for AiffDecoder {
    fn format(&self) -> &FormatInfo {
        &AIFF_FORMAT
    }

    fn decode(&self, src: &mut dyn ReadSeek) -> Result<Media> {
        let mut data = Vec::new();
        src.read_to_end(&mut data)?;

        if data.len() < 12 || &data[0..4] != b"FORM" {
            return Err(Error::decode(
                AIFF_FORMAT.id.clone(),
                "missing AIFF FORM header",
            ));
        }
        let form_type = &data[8..12];
        if form_type != b"AIFF" {
            return Err(Error::decode(
                AIFF_FORMAT.id.clone(),
                "unsupported FORM type (only uncompressed AIFF is supported)",
            ));
        }

        let mut pos = 12_usize;
        let mut comm: Option<CommChunk> = None;
        let mut ssnd_pcm: Option<&[u8]> = None;

        while pos + 8 <= data.len() {
            let chunk_id = &data[pos..pos + 4];
            let chunk_size =
                u32::from_be_bytes([data[pos + 4], data[pos + 5], data[pos + 6], data[pos + 7]])
                    as usize;
            let body_start = pos + 8;
            let body_end = body_start
                .checked_add(chunk_size)
                .ok_or_else(|| Error::decode(AIFF_FORMAT.id.clone(), "AIFF chunk size overflow"))?;
            if body_end > data.len() {
                return Err(Error::decode(
                    AIFF_FORMAT.id.clone(),
                    "truncated AIFF chunk",
                ));
            }
            let body = &data[body_start..body_end];

            if chunk_id == b"COMM" {
                comm = Some(parse_comm_chunk(body)?);
            } else if chunk_id == b"SSND" {
                if body.len() < 8 {
                    return Err(Error::decode(
                        AIFF_FORMAT.id.clone(),
                        "AIFF SSND chunk too short",
                    ));
                }
                let offset = u32::from_be_bytes([body[0], body[1], body[2], body[3]]) as usize;
                let pcm_start = 8_usize.checked_add(offset).ok_or_else(|| {
                    Error::decode(AIFF_FORMAT.id.clone(), "AIFF SSND offset overflow")
                })?;
                if pcm_start > body.len() {
                    return Err(Error::decode(
                        AIFF_FORMAT.id.clone(),
                        "AIFF SSND offset exceeds chunk size",
                    ));
                }
                ssnd_pcm = Some(&body[pcm_start..]);
            }

            // IFF chunks are padded to even byte boundaries.
            pos = body_end + (chunk_size & 1);
        }

        let comm =
            comm.ok_or_else(|| Error::decode(AIFF_FORMAT.id.clone(), "missing AIFF COMM chunk"))?;
        if comm.channels == 0 || comm.channels > 256 {
            return Err(Error::decode(
                AIFF_FORMAT.id.clone(),
                format!(
                    "AIFF channel count {} out of supported range 1..=256",
                    comm.channels
                ),
            ));
        }

        let bytes_per_sample: usize = match comm.sample_size {
            8 => 1,
            16 => 2,
            24 => 3,
            32 => 4,
            other => {
                return Err(Error::decode(
                    AIFF_FORMAT.id.clone(),
                    format!("unsupported AIFF sample size: {other} bits"),
                ));
            }
        };

        let pcm = ssnd_pcm.unwrap_or(&[]);
        let frame_bytes = comm
            .channels
            .checked_mul(bytes_per_sample)
            .ok_or_else(|| Error::decode(AIFF_FORMAT.id.clone(), "AIFF frame size overflow"))?;
        let available_frames = pcm.len().checked_div(frame_bytes).unwrap_or(0);
        let frames = comm.sample_frames.min(available_frames);
        let channels = decode_aiff_samples(pcm, &comm, frames, bytes_per_sample);

        Ok(Media::audio(Audio::new(comm.sample_rate, channels)))
    }
}

#[cfg(feature = "aiff-decode")]
fn parse_comm_chunk(body: &[u8]) -> Result<CommChunk> {
    if body.len() < 18 {
        return Err(Error::decode(
            AIFF_FORMAT.id.clone(),
            "AIFF COMM chunk too short",
        ));
    }
    let channels = usize::from(u16::from_be_bytes([body[0], body[1]]));
    let sample_frames = u32::from_be_bytes([body[2], body[3], body[4], body[5]]) as usize;
    let sample_size = u16::from_be_bytes([body[6], body[7]]);
    let mut rate_bytes = [0_u8; 10];
    rate_bytes.copy_from_slice(&body[8..18]);
    let sample_rate = decode_ieee_extended80(rate_bytes)?;
    Ok(CommChunk {
        channels,
        sample_frames,
        sample_size,
        sample_rate,
    })
}

#[cfg(feature = "aiff-decode")]
fn decode_aiff_samples(
    pcm: &[u8],
    comm: &CommChunk,
    frames: usize,
    bytes_per_sample: usize,
) -> Vec<Vec<f32>> {
    let mut channels = vec![Vec::with_capacity(frames); comm.channels];
    let mut cursor = 0_usize;
    for _ in 0..frames {
        for ch in &mut channels {
            let sample = match comm.sample_size {
                8 =>
                {
                    #[expect(
                        clippy::cast_possible_wrap,
                        reason = "AIFF 8-bit PCM is two's-complement signed"
                    )]
                    i8_to_f32(pcm[cursor] as i8)
                }
                16 => i16_to_f32(i16::from_be_bytes([pcm[cursor], pcm[cursor + 1]])),
                24 => {
                    let b0 = i32::from(pcm[cursor]);
                    let b1 = i32::from(pcm[cursor + 1]);
                    let b2 = i32::from(pcm[cursor + 2]);
                    let raw = ((b0 << 24) | (b1 << 16) | (b2 << 8)) >> 8;
                    i24_to_f32(raw)
                }
                32 => i32_to_f32(i32::from_be_bytes([
                    pcm[cursor],
                    pcm[cursor + 1],
                    pcm[cursor + 2],
                    pcm[cursor + 3],
                ])),
                _ => 0.0,
            };
            ch.push(sample);
            cursor += bytes_per_sample;
        }
    }
    channels
}

/// Encodes [`Media::Audio`] into uncompressed AIFF (`FORM`/`AIFF`) format.
#[cfg(feature = "aiff-encode")]
#[derive(Debug, Default, Clone, Copy)]
pub struct AiffEncoder {
    bit_depth: AiffBitDepth,
}

#[cfg(feature = "aiff-encode")]
impl AiffEncoder {
    /// Construct an [`AiffEncoder`] using default 16-bit big-endian PCM.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            bit_depth: AiffBitDepth::Bits16,
        }
    }

    /// Construct an [`AiffEncoder`] with the specified [`AiffBitDepth`].
    #[must_use]
    pub const fn with_bit_depth(bit_depth: AiffBitDepth) -> Self {
        Self { bit_depth }
    }
}

#[cfg(feature = "aiff-encode")]
impl Encoder for AiffEncoder {
    fn format(&self) -> &FormatInfo {
        &AIFF_FORMAT
    }

    fn encode(&self, media: &Media, dst: &mut dyn io::Write) -> Result<()> {
        let audio = extract_audio(media, &AIFF_FORMAT.id)?;
        let ch_count = u16::try_from(audio.channel_count())
            .map_err(|_| Error::encode(AIFF_FORMAT.id.clone(), "too many channels for AIFF"))?;
        let frames = audio.frame_count();
        let frames_u32 = u32::try_from(frames)
            .map_err(|_| Error::encode(AIFF_FORMAT.id.clone(), "too many frames for AIFF"))?;

        let (sample_size, bytes_per_sample): (u16, usize) = match self.bit_depth {
            AiffBitDepth::Bits16 => (16, 2),
            AiffBitDepth::Bits24 => (24, 3),
            AiffBitDepth::Bits32 => (32, 4),
        };

        let pcm_len = frames
            .checked_mul(audio.channel_count())
            .and_then(|n| n.checked_mul(bytes_per_sample))
            .ok_or_else(|| Error::encode(AIFF_FORMAT.id.clone(), "AIFF data size overflow"))?;
        let ssnd_size = u32::try_from(8 + pcm_len)
            .map_err(|_| Error::encode(AIFF_FORMAT.id.clone(), "AIFF SSND size exceeds 4 GiB"))?;
        let ssnd_pad = pcm_len & 1;

        // FORM body = "AIFF" (4) + COMM chunk (8 + 18) + SSND chunk (8 + 8 + pcm_len + pad)
        let form_size = u32::try_from(4 + 26 + 8 + 8 + pcm_len + ssnd_pad)
            .map_err(|_| Error::encode(AIFF_FORMAT.id.clone(), "AIFF FORM size exceeds 4 GiB"))?;

        dst.write_all(b"FORM")?;
        dst.write_all(&form_size.to_be_bytes())?;
        dst.write_all(b"AIFF")?;

        // COMM chunk
        dst.write_all(b"COMM")?;
        dst.write_all(&18_u32.to_be_bytes())?;
        dst.write_all(&ch_count.to_be_bytes())?;
        dst.write_all(&frames_u32.to_be_bytes())?;
        dst.write_all(&sample_size.to_be_bytes())?;
        dst.write_all(&encode_ieee_extended80(audio.sample_rate))?;

        // SSND chunk
        dst.write_all(b"SSND")?;
        dst.write_all(&ssnd_size.to_be_bytes())?;
        dst.write_all(&0_u32.to_be_bytes())?; // offset
        dst.write_all(&0_u32.to_be_bytes())?; // blockSize

        for frame in 0..frames {
            for ch in &audio.channels {
                let sample = ch.get(frame).copied().unwrap_or(0.0);
                match self.bit_depth {
                    AiffBitDepth::Bits16 => {
                        dst.write_all(&f32_to_i16(sample).to_be_bytes())?;
                    }
                    AiffBitDepth::Bits24 => {
                        let v = f32_to_i24(sample).to_be_bytes();
                        dst.write_all(&v[1..4])?;
                    }
                    AiffBitDepth::Bits32 => {
                        dst.write_all(&f32_to_i32(sample).to_be_bytes())?;
                    }
                }
            }
        }
        if ssnd_pad == 1 {
            dst.write_all(&[0])?;
        }

        Ok(())
    }
}
