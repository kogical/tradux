//! Symphonia-backed audio decoders (MP3, AAC, ALAC, CAF).
//!
//! Implemented clean-room using `symphonia` (MPL-2.0, strictly gated behind
//! per-format Cargo features) against the public format specifications:
//!
//! - **MP3**: ISO/IEC 11172-3 / ISO/IEC 13818-3
//!   (<https://www.iso.org/standard/22412.html>)
//! - **AAC**: ISO/IEC 13818-7 / ISO/IEC 14496-3
//!   (<https://www.iso.org/standard/53943.html>)
//! - **ALAC**: Apple Lossless Audio Codec specification
//!   (<https://macosforge.github.io/alac/>)
//! - **CAF**: Apple Core Audio Format specification
//!   (<https://developer.apple.com/library/archive/documentation/MusicAudio/Reference/CAFSpec/CAF_intro/CAF_intro.html>)

use std::io::Cursor;

use symphonia::core::codecs::CodecParameters;
use symphonia::core::codecs::audio::AudioDecoderOptions;
use symphonia::core::errors::Error as SymphoniaError;
use symphonia::core::formats::FormatOptions;
use symphonia::core::formats::TrackType;
use symphonia::core::formats::probe::Hint;
use symphonia::core::io::MediaSourceStream;
use symphonia::core::meta::MetadataOptions;
use tradux_core::Audio;
use tradux_core::Decoder;
use tradux_core::Error;
use tradux_core::FormatId;
use tradux_core::FormatInfo;
use tradux_core::Media;
use tradux_core::Medium;
use tradux_core::ReadSeek;
use tradux_core::Result;

fn decode_symphonia(
    src: &mut dyn ReadSeek,
    format_id: &FormatId,
    extension_hint: &str,
) -> Result<Media> {
    let mut bytes = Vec::new();
    src.read_to_end(&mut bytes)?;

    let cursor = Cursor::new(bytes);
    let mss = MediaSourceStream::new(
        Box::new(cursor),
        symphonia::core::io::MediaSourceStreamOptions::default(),
    );

    let mut hint = Hint::new();
    hint.with_extension(extension_hint);

    let mut format = symphonia::default::get_probe()
        .probe(
            &hint,
            mss,
            FormatOptions::default(),
            MetadataOptions::default(),
        )
        .map_err(|err| Error::decode(format_id.clone(), err.to_string()))?;

    let track = format
        .default_track(TrackType::Audio)
        .ok_or_else(|| Error::decode(format_id.clone(), "no audio track found"))?;
    let track_id = track.id;

    let audio_params = match track.codec_params.as_ref() {
        Some(CodecParameters::Audio(params)) => params.clone(),
        _ => {
            return Err(Error::decode(
                format_id.clone(),
                "track does not contain audio codec parameters",
            ));
        }
    };

    let mut decoder = symphonia::default::get_codecs()
        .make_audio_decoder(&audio_params, &AudioDecoderOptions::default())
        .map_err(|err| Error::decode(format_id.clone(), err.to_string()))?;

    let mut sample_rate = audio_params.sample_rate.unwrap_or(0);
    let mut channels: Vec<Vec<f32>> = Vec::new();
    let mut scratch: Vec<Vec<f32>> = Vec::new();

    loop {
        let packet = match format.next_packet() {
            Ok(Some(packet)) => packet,
            Ok(None) => break,
            Err(SymphoniaError::IoError(err))
                if err.kind() == std::io::ErrorKind::UnexpectedEof =>
            {
                break;
            }
            Err(err) => return Err(Error::decode(format_id.clone(), err.to_string())),
        };

        if packet.track_id != track_id {
            continue;
        }

        let audio_buf = match decoder.decode(&packet) {
            Ok(buf) => buf,
            Err(SymphoniaError::DecodeError(_)) => continue,
            Err(err) => return Err(Error::decode(format_id.clone(), err.to_string())),
        };

        if sample_rate == 0 {
            sample_rate = audio_buf.spec().rate();
        }
        let plane_count = audio_buf.num_planes();
        if channels.is_empty() && plane_count > 0 {
            channels = vec![Vec::new(); plane_count];
        }

        audio_buf.copy_to_vecs_planar::<f32>(&mut scratch);
        for (dst, src_plane) in channels.iter_mut().zip(scratch.iter()) {
            dst.extend_from_slice(src_plane);
        }
    }

    if sample_rate == 0 || channels.is_empty() {
        return Err(Error::decode(
            format_id.clone(),
            "decoded stream contained no audio frames",
        ));
    }

    Ok(Media::audio(Audio::new(sample_rate, channels)))
}

/// Static format descriptor for MP3 (MPEG-1/2 Audio Layer III, decode-only).
#[cfg(feature = "mp3-decode")]
pub static MP3_FORMAT: FormatInfo = FormatInfo {
    id: FormatId::new("mp3"),
    name: "MP3",
    medium: Medium::Audio,
    extensions: &["mp3"],
    mime_types: &["audio/mpeg", "audio/mp3"],
    lossless: false,
};

/// Decodes MP3 (MPEG-1/2 Audio Layer III) streams into [`Media::Audio`].
#[cfg(feature = "mp3-decode")]
#[derive(Debug, Default, Clone, Copy)]
pub struct Mp3Decoder;

#[cfg(feature = "mp3-decode")]
impl Mp3Decoder {
    /// Construct a new [`Mp3Decoder`].
    #[must_use]
    pub const fn new() -> Self {
        Self
    }
}

#[cfg(feature = "mp3-decode")]
impl Decoder for Mp3Decoder {
    fn format(&self) -> &FormatInfo {
        &MP3_FORMAT
    }

    fn decode(&self, src: &mut dyn ReadSeek) -> Result<Media> {
        decode_symphonia(src, &MP3_FORMAT.id, "mp3")
    }
}

/// Static format descriptor for AAC (ADTS and MP4/M4A, decode-only).
#[cfg(feature = "aac-decode")]
pub static AAC_FORMAT: FormatInfo = FormatInfo {
    id: FormatId::new("aac"),
    name: "AAC",
    medium: Medium::Audio,
    extensions: &["aac", "m4a"],
    mime_types: &["audio/aac", "audio/mp4"],
    lossless: false,
};

/// Decodes AAC (ADTS / ISO MP4) streams into [`Media::Audio`].
#[cfg(feature = "aac-decode")]
#[derive(Debug, Default, Clone, Copy)]
pub struct AacDecoder;

#[cfg(feature = "aac-decode")]
impl AacDecoder {
    /// Construct a new [`AacDecoder`].
    #[must_use]
    pub const fn new() -> Self {
        Self
    }
}

#[cfg(feature = "aac-decode")]
impl Decoder for AacDecoder {
    fn format(&self) -> &FormatInfo {
        &AAC_FORMAT
    }

    fn decode(&self, src: &mut dyn ReadSeek) -> Result<Media> {
        decode_symphonia(src, &AAC_FORMAT.id, "aac")
    }
}

/// Static format descriptor for ALAC (Apple Lossless Audio Codec, decode-only).
#[cfg(feature = "alac-decode")]
pub static ALAC_FORMAT: FormatInfo = FormatInfo {
    id: FormatId::new("alac"),
    name: "ALAC",
    medium: Medium::Audio,
    extensions: &["alac", "m4a"],
    mime_types: &["audio/mp4", "audio/x-alac"],
    lossless: true,
};

/// Decodes ALAC (Apple Lossless Audio Codec in ISO MP4) streams into
/// [`Media::Audio`].
#[cfg(feature = "alac-decode")]
#[derive(Debug, Default, Clone, Copy)]
pub struct AlacDecoder;

#[cfg(feature = "alac-decode")]
impl AlacDecoder {
    /// Construct a new [`AlacDecoder`].
    #[must_use]
    pub const fn new() -> Self {
        Self
    }
}

#[cfg(feature = "alac-decode")]
impl Decoder for AlacDecoder {
    fn format(&self) -> &FormatInfo {
        &ALAC_FORMAT
    }

    fn decode(&self, src: &mut dyn ReadSeek) -> Result<Media> {
        decode_symphonia(src, &ALAC_FORMAT.id, "m4a")
    }
}

/// Static format descriptor for CAF (Apple Core Audio Format, decode-only).
#[cfg(feature = "caf-decode")]
pub static CAF_FORMAT: FormatInfo = FormatInfo {
    id: FormatId::new("caf"),
    name: "CAF",
    medium: Medium::Audio,
    extensions: &["caf"],
    mime_types: &["audio/x-caf"],
    lossless: true,
};

/// Decodes Apple Core Audio Format (`.caf`) streams into [`Media::Audio`].
#[cfg(feature = "caf-decode")]
#[derive(Debug, Default, Clone, Copy)]
pub struct CafDecoder;

#[cfg(feature = "caf-decode")]
impl CafDecoder {
    /// Construct a new [`CafDecoder`].
    #[must_use]
    pub const fn new() -> Self {
        Self
    }
}

#[cfg(feature = "caf-decode")]
impl Decoder for CafDecoder {
    fn format(&self) -> &FormatInfo {
        &CAF_FORMAT
    }

    fn decode(&self, src: &mut dyn ReadSeek) -> Result<Media> {
        decode_symphonia(src, &CAF_FORMAT.id, "caf")
    }
}
