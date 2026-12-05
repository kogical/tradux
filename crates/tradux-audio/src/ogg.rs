//! Ogg Vorbis audio decoder.
//!
//! Implemented clean-room using `lewton` against the public Xiph.Org Vorbis I
//! specification (<https://xiph.org/vorbis/doc/Vorbis_I_spec.html>) and RFC
//! 3533 (<https://datatracker.ietf.org/doc/html/rfc3533>).

use tradux_core::Audio;
use tradux_core::Decoder;
use tradux_core::Error;
use tradux_core::FormatId;
use tradux_core::FormatInfo;
use tradux_core::Media;
use tradux_core::Medium;
use tradux_core::ReadSeek;
use tradux_core::Result;

use crate::util::i16_to_f32;

/// Static format descriptor for Ogg Vorbis (decode-only, lossy).
pub static OGG_FORMAT: FormatInfo = FormatInfo {
    id: FormatId::new("ogg"),
    name: "Ogg Vorbis",
    medium: Medium::Audio,
    extensions: &["ogg", "oga"],
    mime_types: &["audio/ogg", "audio/vorbis"],
    lossless: false,
};

/// Decodes Ogg Vorbis streams into [`Media::Audio`].
#[derive(Debug, Default, Clone, Copy)]
pub struct OggVorbisDecoder;

impl OggVorbisDecoder {
    /// Construct a new [`OggVorbisDecoder`].
    #[must_use]
    pub const fn new() -> Self {
        Self
    }
}

impl Decoder for OggVorbisDecoder {
    fn format(&self) -> &FormatInfo {
        &OGG_FORMAT
    }

    fn decode(&self, src: &mut dyn ReadSeek) -> Result<Media> {
        let mut reader = lewton::inside_ogg::OggStreamReader::new(src)
            .map_err(|err| Error::decode(OGG_FORMAT.id.clone(), err.to_string()))?;
        let sample_rate = reader.ident_hdr.audio_sample_rate;
        let ch_count = usize::from(reader.ident_hdr.audio_channels);
        if ch_count == 0 {
            return Err(Error::decode(
                OGG_FORMAT.id.clone(),
                "Ogg Vorbis stream reports zero channels",
            ));
        }

        let mut channels = vec![Vec::new(); ch_count];
        while let Some(packet) = reader
            .read_dec_packet_itl()
            .map_err(|err| Error::decode(OGG_FORMAT.id.clone(), err.to_string()))?
        {
            for frame in packet.chunks_exact(ch_count) {
                for (ch, &sample) in frame.iter().enumerate() {
                    channels[ch].push(i16_to_f32(sample));
                }
            }
        }

        Ok(Media::audio(Audio::new(sample_rate, channels)))
    }
}
